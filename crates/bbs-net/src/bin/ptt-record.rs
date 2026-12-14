//! `ptt-record`: a debug tool for humans to record a session and mask it.
//!
//! Screen text and typed keys go through `encoding_rs` WHATWG Big5. That is a
//! rough debug viewer only, not the client's text path: the real Big5-UAO
//! conversion lives in `bbs-codec` (#12), per ADR-0001. Typed characters with
//! no WHATWG Big5 code are skipped.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bbs_net::recording::{Recording, decode_hex};
use bbs_net::{ConnectOptions, Endpoint, connect};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};

const USAGE: &str = "\
usage:
  ptt-record connect [--record FILE] [--url wss://...] [--origin ORIGIN]
      Connects to the site (default wss://ws.ptt.cc/bbs), forwards keys, prints what arrives.
      Text is shown and typed as WHATWG Big5 (debug view, not Big5-UAO); keys with no
      Big5 code are skipped.
      With --record, downstream bytes and their times are written to FILE. Keys are never recorded.
      Press F10 to quit.
  ptt-record mask IN OUT [--text TEXT]... [--hex HEX]...
      Copies the recording IN to OUT with every TEXT (ASCII) or HEX (raw bytes, e.g. Big5)
      replaced by the same number of 'x' bytes. Times and other bytes are kept.
      Only whole Big5 characters outside telnet commands are matched; give Chinese as --hex.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("connect") => run_connect(&args[1..]),
        Some("mask") => run_mask(&args[1..]),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run_connect(args: &[String]) -> Result<(), String> {
    let site = Endpoint::ptt();
    let mut url = site.url().to_owned();
    let mut origin = site.origin().to_owned();
    let mut record_to: Option<PathBuf> = None;
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let mut value = || {
            rest.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value\n{USAGE}"))
        };
        match flag.as_str() {
            "--url" => url = value()?,
            "--origin" => origin = value()?,
            "--record" => record_to = Some(PathBuf::from(value()?)),
            _ => return Err(format!("unknown option {flag}\n{USAGE}")),
        }
    }
    let endpoint = Endpoint::secure(&url, &origin).map_err(|error| error.to_string())?;
    let mut options = ConnectOptions::new(endpoint);
    if let Some(path) = &record_to {
        create_parent_dir(path)?;
        options = options.record_to(path);
    }

    let mut connection = connect(options);
    terminal::enable_raw_mode().map_err(|error| error.to_string())?;
    let mut stdout = std::io::stdout();
    let _ = crossterm::execute!(stdout, EnterAlternateScreen);

    let outgoing = connection.outgoing.clone();
    std::thread::spawn(move || {
        while let Ok(event) = crossterm::event::read() {
            match event {
                Event::Key(KeyEvent {
                    code: KeyCode::F(10),
                    kind: KeyEventKind::Press,
                    ..
                }) => break,
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    if let Some(bytes) = key_bytes(key)
                        && outgoing.send(bytes).is_err()
                    {
                        break;
                    }
                }
                _ => {}
            }
        }
        restore_terminal();
        std::process::exit(0);
    });
    drop(connection.outgoing);

    let mut decoder = encoding_rs::BIG5.new_decoder();
    while let Some(bytes) = connection.incoming.blocking_recv() {
        let text = decode_screen(&mut decoder, &bytes);
        let _ = stdout.write_all(text.as_bytes());
        let _ = stdout.flush();
    }
    restore_terminal();
    match connection.worker.join() {
        Ok(Ok(())) => {
            eprintln!("disconnected");
            Ok(())
        }
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err("network thread panicked".to_owned()),
    }
}

/// Decodes downstream bytes for display. A Big5 character split across two
/// packets is kept in `decoder` until its second byte arrives.
fn decode_screen(decoder: &mut encoding_rs::Decoder, mut bytes: &[u8]) -> String {
    let mut text = String::new();
    loop {
        let room = decoder
            .max_utf8_buffer_length(bytes.len())
            .unwrap_or(bytes.len() * 3 + 16);
        text.reserve(room);
        let (result, read, _) = decoder.decode_to_string(bytes, &mut text, false);
        bytes = &bytes[read..];
        if result == encoding_rs::CoderResult::InputEmpty {
            return text;
        }
    }
}

fn restore_terminal() {
    let _ = crossterm::execute!(std::io::stdout(), LeaveAlternateScreen);
    let _ = terminal::disable_raw_mode();
}

fn key_bytes(key: KeyEvent) -> Option<Vec<u8>> {
    let bytes: &[u8] = match key.code {
        KeyCode::Char(c)
            if key.modifiers.contains(KeyModifiers::CONTROL) && c.is_ascii_alphabetic() =>
        {
            return Some(vec![c.to_ascii_lowercase() as u8 - b'a' + 1]);
        }
        KeyCode::Char(c) => {
            let mut buffer = [0u8; 4];
            let (bytes, _, unmappable) = encoding_rs::BIG5.encode(c.encode_utf8(&mut buffer));
            // A character with no Big5 code would come back as `&#NNNN;`;
            // typing that into PTT is wrong, so the key is skipped.
            return (!unmappable).then(|| bytes.into_owned());
        }
        KeyCode::Enter => b"\r",
        KeyCode::Backspace => b"\x08",
        KeyCode::Tab => b"\t",
        KeyCode::Esc => b"\x1b",
        KeyCode::Up => b"\x1b[A",
        KeyCode::Down => b"\x1b[B",
        KeyCode::Right => b"\x1b[C",
        KeyCode::Left => b"\x1b[D",
        KeyCode::Home => b"\x1b[1~",
        KeyCode::Insert => b"\x1b[2~",
        KeyCode::Delete => b"\x1b[3~",
        KeyCode::End => b"\x1b[4~",
        KeyCode::PageUp => b"\x1b[5~",
        KeyCode::PageDown => b"\x1b[6~",
        _ => return None,
    };
    Some(bytes.to_vec())
}

fn run_mask(args: &[String]) -> Result<(), String> {
    let (Some(input), Some(output)) = (args.first(), args.get(1)) else {
        return Err(USAGE.to_owned());
    };
    let mut patterns: Vec<(String, Vec<u8>)> = Vec::new();
    let mut rest = args[2..].iter();
    while let Some(flag) = rest.next() {
        let value = rest
            .next()
            .ok_or_else(|| format!("{flag} needs a value\n{USAGE}"))?;
        let bytes = match flag.as_str() {
            "--text" if value.is_ascii() => value.as_bytes().to_vec(),
            "--text" => {
                return Err(format!(
                    "--text must be ASCII; use --hex for Big5 bytes: {value}"
                ));
            }
            "--hex" => parse_hex(value).ok_or_else(|| format!("bad hex: {value}"))?,
            _ => return Err(format!("unknown option {flag}\n{USAGE}")),
        };
        patterns.push((value.clone(), bytes));
    }
    if patterns.is_empty() {
        return Err(format!("nothing to mask\n{USAGE}"));
    }
    let text = std::fs::read_to_string(input).map_err(|error| format!("{input}: {error}"))?;
    let mut recording = Recording::parse(&text).map_err(|error| format!("{input}: {error}"))?;
    for (label, bytes) in &patterns {
        let count = recording.mask(bytes);
        eprintln!("{label}: {count} masked");
    }
    create_parent_dir(Path::new(output))?;
    std::fs::write(output, recording.to_text()).map_err(|error| format!("{output}: {error}"))
}

/// Creates the folder a file will be written into, so `recordings\x.rec` works on a fresh clone.
fn create_parent_dir(path: &Path) -> Result<(), String> {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => {
            std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))
        }
        _ => Ok(()),
    }
}

fn parse_hex(hex: &str) -> Option<Vec<u8>> {
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    decode_hex(&hex).filter(|bytes| !bytes.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding_never_drops_text_even_when_it_grows() {
        // Each lone 0x80 becomes U+FFFD, three UTF-8 bytes for one input byte.
        let mut decoder = encoding_rs::BIG5.new_decoder();
        let text = decode_screen(&mut decoder, &[0x80; 40]);
        assert_eq!(text, "\u{fffd}".repeat(40));
    }

    #[test]
    fn decoding_keeps_a_character_split_across_packets() {
        let mut decoder = encoding_rs::BIG5.new_decoder();
        let first = decode_screen(&mut decoder, &[b'a', 0xa4]);
        let second = decode_screen(&mut decoder, &[0xa4, b'b']);
        assert_eq!(first + &second, "a中b");
    }

    fn key(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    #[test]
    fn typed_characters_are_sent_as_big5() {
        assert_eq!(key_bytes(key('a')), Some(b"a".to_vec()));
        assert_eq!(key_bytes(key('中')), Some(vec![0xa4, 0xa4]));
    }

    #[test]
    fn characters_without_a_big5_code_are_skipped() {
        assert_eq!(key_bytes(key('😀')), None);
    }
}
