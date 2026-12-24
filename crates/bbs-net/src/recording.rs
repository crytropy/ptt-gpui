use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Write};
use std::net::Ipv4Addr;
use std::ops::Range;
use std::time::{Duration, Instant};

use crate::shown_text::{Passage, ShownByte, passages};

const HEADER: &str = "ptt-gpui-recording 1";
const MASK_BYTE: u8 = b'x';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub at: Duration,
    pub bytes: Vec<u8>,
}

impl Chunk {
    pub fn to_line(&self) -> String {
        let mut line = format!("{} ", self.at.as_millis());
        for byte in &self.bytes {
            line.push_str(&format!("{byte:02x}"));
        }
        line.push('\n');
        line
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recording {
    pub chunks: Vec<Chunk>,
}

impl Recording {
    pub fn parse(text: &str) -> Result<Self, RecordingError> {
        let mut lines = text.lines().enumerate();
        match lines.next() {
            Some((_, first)) if first.trim_end() == HEADER => {}
            _ => return Err(RecordingError::MissingHeader),
        }
        let mut chunks = Vec::new();
        for (index, line) in lines {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let bad_line = || RecordingError::BadLine(index + 1);
            let (millis, hex) = line.split_once(' ').unwrap_or((line, ""));
            if millis.starts_with('+') {
                return Err(bad_line());
            }
            let millis: u64 = millis.parse().map_err(|_| bad_line())?;
            let bytes = decode_hex(hex.trim()).ok_or_else(bad_line)?;
            chunks.push(Chunk {
                at: Duration::from_millis(millis),
                bytes,
            });
        }
        Ok(Self { chunks })
    }

    pub fn chunks_until(&self, until: Duration) -> impl Iterator<Item = &Chunk> {
        self.chunks
            .iter()
            .take_while(move |chunk| chunk.at <= until)
    }

    pub fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for chunk in &self.chunks {
            text.push_str(&chunk.to_line());
        }
        text
    }

    /// Replaces every whole-character, non-telnet match of `pattern` with `x`
    /// bytes of the same length. Returns how many matches were masked.
    pub fn mask(&mut self, pattern: &[u8]) -> usize {
        self.mask_matching(pattern, u8::eq)
    }

    /// [`Self::mask`], but ASCII letters match in either case, so one
    /// `noir3068` also covers `Noir3068`.
    pub fn mask_ignore_ascii_case(&mut self, pattern: &[u8]) -> usize {
        self.mask_matching(pattern, u8::eq_ignore_ascii_case)
    }

    fn mask_matching(&mut self, pattern: &[u8], is_same: fn(&u8, &u8) -> bool) -> usize {
        if pattern.is_empty() {
            return 0;
        }
        let is_address =
            std::str::from_utf8(pattern).is_ok_and(|text| text.parse::<Ipv4Addr>().is_ok());
        let mut matches: BTreeSet<Vec<usize>> = BTreeSet::new();
        for Passage { bytes, .. } in self.passages() {
            for (start, found) in bytes.windows(pattern.len()).enumerate() {
                let is_match = is_whole_text(found)
                    && found
                        .iter()
                        .zip(pattern)
                        .all(|(shown, wanted)| is_same(&shown.byte, wanted));
                let is_part_of_a_longer_address =
                    is_address && has_a_digit_beside(&bytes, start..start + found.len());
                if is_match && !is_part_of_a_longer_address {
                    matches.insert(found.iter().map(|shown| shown.at).collect());
                }
            }
        }
        let masked: BTreeSet<usize> = matches.iter().flatten().copied().collect();
        let bytes = self.chunks.iter_mut().flat_map(|chunk| &mut chunk.bytes);
        for (at, byte) in bytes.enumerate() {
            if masked.contains(&at) {
                *byte = MASK_BYTE;
            }
        }
        matches.len()
    }

    fn passages(&self) -> Vec<Passage> {
        let stream: Vec<u8> = self
            .chunks
            .iter()
            .flat_map(|chunk| chunk.bytes.iter().copied())
            .collect();
        passages(&stream)
    }

    pub fn shown_text(&self) -> Vec<u8> {
        let mut passages = self.passages();
        passages.retain(|passage| !passage.corrected_later);
        one_per_line(passages.iter().map(|passage| &passage.bytes[..]))
    }

    /// Every distinct IPv4 address shown on screen, in order of first appearance.
    pub fn ipv4(&self) -> Vec<Ipv4Addr> {
        let passages = self.passages();
        let whole_and_in_pieces = passages.iter().flat_map(|Passage { bytes, .. }| {
            let pieces = bytes.chunk_by(ShownByte::is_right_before);
            std::iter::once(&bytes[..]).chain(pieces)
        });
        find_ipv4(&one_per_line(whole_and_in_pieces))
    }

    /// [`Self::ipv4`] without [`PTT_ADDRESS`]: addresses that must be masked.
    pub fn foreign_ipv4(&self) -> Vec<Ipv4Addr> {
        let mut found = self.ipv4();
        found.retain(|&address| address != PTT_ADDRESS);
        found
    }
}

/// PTT's own address, shown on its welcome screen. Public, so it needs no mask.
pub const PTT_ADDRESS: Ipv4Addr = Ipv4Addr::new(140, 112, 172, 11);

/// Finds dotted-quad IPv4 addresses in screen bytes.
///
/// Digits and `.` are never Big5 trail bytes, so scanning raw bytes is safe. A
/// run of digits and dots counts only if it is exactly four numbers of 0..=255.
fn find_ipv4(bytes: &[u8]) -> Vec<Ipv4Addr> {
    let mut found = Vec::new();
    let is_part = |byte: &u8| byte.is_ascii_digit() || *byte == b'.';
    for run in bytes.split(|byte| !is_part(byte)) {
        let run = std::str::from_utf8(run).unwrap_or_default();
        let run = run.trim_matches('.');
        let octets: Option<Vec<u8>> = run
            .split('.')
            .map(|octet| (1..=3).contains(&octet.len()).then(|| octet.parse().ok())?)
            .collect();
        if let Some(&[a, b, c, d]) = octets.as_deref() {
            let address = Ipv4Addr::new(a, b, c, d);
            if !found.contains(&address) {
                found.push(address);
            }
        }
    }
    found
}

fn one_per_line<'a>(texts: impl Iterator<Item = &'a [ShownByte]>) -> Vec<u8> {
    let lines: Vec<Vec<u8>> = texts
        .map(|text| text.iter().map(|shown| shown.byte).collect())
        .collect();
    lines.join(&b'\n')
}

fn is_whole_text(found: &[ShownByte]) -> bool {
    found.first().is_some_and(|first| first.starts_character)
        && found.last().is_some_and(|last| last.ends_character)
}

fn has_a_digit_beside(bytes: &[ShownByte], found: Range<usize>) -> bool {
    let before = bytes[..found.start].last();
    let after = bytes.get(found.end);
    before.is_some_and(|before| {
        before.byte.is_ascii_digit() && before.is_right_before(&bytes[found.start])
    }) || after.is_some_and(|after| {
        after.byte.is_ascii_digit() && bytes[found.end - 1].is_right_before(after)
    })
}

pub struct Recorder<W: Write> {
    writer: W,
    start: Instant,
}

impl<W: Write> Recorder<W> {
    pub fn start(mut writer: W) -> io::Result<Self> {
        writeln!(writer, "{HEADER}")?;
        writer.flush()?;
        Ok(Self {
            writer,
            start: Instant::now(),
        })
    }

    pub fn record_downstream(&mut self, bytes: &[u8]) -> io::Result<()> {
        let chunk = Chunk {
            at: self.start.elapsed(),
            bytes: bytes.to_vec(),
        };
        self.writer.write_all(chunk.to_line().as_bytes())?;
        self.writer.flush()
    }
}

pub fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordingError {
    MissingHeader,
    BadLine(usize),
}

impl fmt::Display for RecordingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingHeader => write!(f, "recording does not start with `{HEADER}`"),
            Self::BadLine(line) => write!(f, "recording line {line} is not `<millis> <hex>`"),
        }
    }
}

impl std::error::Error for RecordingError {}
