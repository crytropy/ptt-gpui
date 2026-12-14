use std::fmt;
use std::io::{self, Write};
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
            let (millis, hex) = line.split_once(' ').ok_or_else(bad_line)?;
            let millis: u64 = millis.parse().map_err(|_| bad_line())?;
            let bytes = decode_hex(hex.trim()).ok_or_else(bad_line)?;
            chunks.push(Chunk {
                at: Duration::from_millis(millis),
                bytes,
            });
        }
        Ok(Self { chunks })
    }

    pub fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for chunk in &self.chunks {
            text.push_str(&chunk.to_line());
        }
        text
    }

    pub fn mask(&mut self, pattern: &[u8]) -> usize {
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
            if &stream[start..end] == pattern && boundaries.is_whole_text(start, end) {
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
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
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
