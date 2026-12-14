use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use bbs_net::recording::{Recording, decode_hex};
use bbs_net::{ConnectOptions, Endpoint, PTT_ORIGIN, PTT_URL, connect};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};

const USAGE: &str = "\
usage:
  ptt-record connect [--record FILE] [--url wss://...] [--origin ORIGIN]
      Connects to the site (default wss://ws.ptt.cc/bbs), forwards keys, prints what arrives.
      With --record, downstream bytes and their times are written to FILE. Keys are never recorded.
      Press F10 to quit.
  ptt-record mask IN OUT [--text TEXT]... [--hex HEX]...
      Copies the recording IN to OUT with every TEXT (ASCII) or HEX (raw bytes, e.g. Big5)
      replaced by the same number of 'x' bytes. Times and other bytes are kept.";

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
    let mut url = PTT_URL.to_owned();
    let mut origin = PTT_ORIGIN.to_owned();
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
        options = options.record_to(path);
    }

    let mut connection = connect(options);
    terminal::enable_raw_mode().map_err(|error| error.to_string())?;
    let mut stdout = std::io::stdout();
    let _ = crossterm::execute!(stdout, EnterAlternateScreen);

    let sender = connection.sender.clone();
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
                        && sender.send(bytes).is_err()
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
    drop(connection.sender);

    let mut decoder = encoding_rs::BIG5.new_decoder();
    while let Some(bytes) = connection.received.blocking_recv() {
        let mut text = String::with_capacity(bytes.len() * 2);
        let _ = decoder.decode_to_string(&bytes, &mut text, false);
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
            let (bytes, _, _) = encoding_rs::BIG5.encode(c.encode_utf8(&mut buffer));
            return Some(bytes.into_owned());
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
    std::fs::write(output, recording.to_text()).map_err(|error| format!("{output}: {error}"))
}

fn parse_hex(hex: &str) -> Option<Vec<u8>> {
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    decode_hex(&hex).filter(|bytes| !bytes.is_empty())
}
