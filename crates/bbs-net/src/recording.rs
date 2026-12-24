use std::fmt;
use std::io::{self, Write};
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use crate::telnet;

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
        self.mask_matching(pattern, |found| found == pattern)
    }

    /// [`Self::mask`], but ASCII letters match in either case, so one
    /// `noir3068` also covers `Noir3068`.
    pub fn mask_ignore_ascii_case(&mut self, pattern: &[u8]) -> usize {
        self.mask_matching(pattern, |found| found.eq_ignore_ascii_case(pattern))
    }

    fn mask_matching(&mut self, pattern: &[u8], matches_at: impl Fn(&[u8]) -> bool) -> usize {
        if pattern.is_empty() {
            return 0;
        }
        let mut stream: Vec<u8> = self
            .chunks
            .iter()
            .flat_map(|chunk| chunk.bytes.iter().copied())
            .collect();
        let boundaries = CharBoundaries::scan(&stream);
        let mut matches = 0;
        let mut start = 0;
        while start + pattern.len() <= stream.len() {
            let end = start + pattern.len();
            if matches_at(&stream[start..end]) && boundaries.is_whole_text(start, end) {
                stream[start..end].fill(MASK_BYTE);
                matches += 1;
                start += pattern.len();
            } else {
                start += 1;
            }
        }
        let mut rest = stream.as_slice();
        for chunk in &mut self.chunks {
            let (head, tail) = rest.split_at(chunk.bytes.len());
            chunk.bytes.copy_from_slice(head);
            rest = tail;
        }
        matches
    }

    /// Every downstream byte with telnet commands removed, as the screen sees it.
    pub fn downstream_data(&self) -> Vec<u8> {
        let mut filter = telnet::TelnetFilter::new();
        self.chunks
            .iter()
            .flat_map(|chunk| filter.feed(&chunk.bytes).downstream_data)
            .collect()
    }

    /// Every distinct IPv4 address shown on screen, in order of first appearance.
    pub fn ipv4(&self) -> Vec<Ipv4Addr> {
        find_ipv4(&self.downstream_data())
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

/// Where characters begin and end in a raw downstream stream.
///
/// Telnet command bytes (IAC sequences) are never text. Text bytes are read as
/// Big5: a lead byte 0x81..=0xFE takes the next text byte as its trail.
struct CharBoundaries {
    is_text: Vec<bool>,
    starts_char: Vec<bool>,
    ends_char: Vec<bool>,
}

impl CharBoundaries {
    fn scan(stream: &[u8]) -> Self {
        let is_text = telnet::text_bytes(stream);
        let mut starts_char = vec![false; stream.len()];
        let mut ends_char = vec![false; stream.len()];
        let mut awaiting_trail = false;
        for (index, &byte) in stream.iter().enumerate() {
            if !is_text[index] {
                continue;
            }
            starts_char[index] = !awaiting_trail;
            awaiting_trail = !awaiting_trail && (0x81..=0xfe).contains(&byte);
            ends_char[index] = !awaiting_trail;
        }
        Self {
            is_text,
            starts_char,
            ends_char,
        }
    }

    fn is_whole_text(&self, start: usize, end: usize) -> bool {
        self.is_text[start..end].iter().all(|&text| text)
            && self.starts_char[start]
            && self.ends_char[end - 1]
    }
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
