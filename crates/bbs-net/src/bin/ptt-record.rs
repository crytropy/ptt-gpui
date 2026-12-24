//! `ptt-record`: a debug tool for humans to record a session and mask it.
//!
//! Screen text and typed keys go through `encoding_rs` WHATWG Big5. That is a
//! rough debug viewer only, not the client's text path: the real Big5-UAO
//! conversion lives in `bbs-codec` (#12), per ADR-0001. Typed characters with
//! no WHATWG Big5 code are skipped.

use std::cmp::Reverse;
use std::io::Write;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bbs_net::recording::{PTT_ADDRESS, Recording, decode_hex};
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
  ptt-record scan FILE
      Lists the IP addresses and your user ID shown in the recording FILE, then prints
      the mask command that hides them. PTT's own address 140.112.172.11 is left alone.
  ptt-record mask IN OUT [--text TEXT [--ignore-case]]... [--hex HEX]...
      Copies the recording IN to OUT with every TEXT (ASCII) or HEX (raw bytes, e.g. Big5)
      replaced by the same number of 'x' bytes. Times and other bytes are kept.
      --ignore-case after a --text also matches it in other ASCII case (noir3068, Noir3068).
      Only whole Big5 characters outside telnet commands are matched; give Chinese as --hex,
      without the color codes between its bytes.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("connect") => run_connect(&args[1..]),
        Some("mask") => run_mask(&args[1..]),
        Some("scan") => run_scan(&args[1..]),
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

#[derive(Debug, PartialEq, Eq)]
struct Pattern {
    label: String,
    bytes: Vec<u8>,
    ignore_case: bool,
}

/// Reads `--text TEXT [--ignore-case]` and `--hex HEX` options.
fn parse_patterns(args: &[String]) -> Result<Vec<Pattern>, String> {
    let mut patterns: Vec<Pattern> = Vec::new();
    let mut last_was_text = false;
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        if flag == "--ignore-case" {
            match patterns.last_mut() {
                Some(pattern) if last_was_text => pattern.ignore_case = true,
                _ => return Err(format!("--ignore-case must follow --text TEXT\n{USAGE}")),
            }
            last_was_text = false;
            continue;
        }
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
        last_was_text = flag == "--text";
        patterns.push(Pattern {
            label: value.clone(),
            bytes,
            ignore_case: false,
        });
    }
    Ok(patterns)
}

fn run_mask(args: &[String]) -> Result<(), String> {
    let (Some(input), Some(output)) = (args.first(), args.get(1)) else {
        return Err(USAGE.to_owned());
    };
    let patterns = parse_patterns(&args[2..])?;
    if patterns.is_empty() {
        return Err(format!("nothing to mask\n{USAGE}"));
    }
    let mut recording = read_recording(input)?;
    mask_all(&mut recording, patterns);
    create_parent_dir(Path::new(output))?;
    std::fs::write(output, recording.to_text()).map_err(|error| format!("{output}: {error}"))
}

fn mask_all(recording: &mut Recording, mut patterns: Vec<Pattern>) {
    patterns.sort_by_key(|pattern| Reverse(pattern.bytes.len()));
    for pattern in patterns {
        let count = if pattern.ignore_case {
            recording.mask_ignore_ascii_case(&pattern.bytes)
        } else {
            recording.mask(&pattern.bytes)
        };
        eprintln!("{}: {count} masked", pattern.label);
    }
}

fn read_recording(path: &str) -> Result<Recording, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    Recording::parse(&text).map_err(|error| format!("{path}: {error}"))
}

fn run_scan(args: &[String]) -> Result<(), String> {
    let [input] = args else {
        return Err(USAGE.to_owned());
    };
    let recording = read_recording(input)?;
    let screen = screen_text(&recording);

    println!("IP addresses:");
    let foreign = recording.foreign_ipv4();
    for address in recording.ipv4() {
        if address == PTT_ADDRESS {
            println!("  {address}  (PTT's own, not masked)");
        } else {
            println!("  {address}");
        }
    }

    let mut ids: Vec<String> = Vec::new();
    for (place, found) in [
        ("main-menu status line", status_line_ids(&screen)),
        ("login prompt echo", login_echo_ids(&screen)),
    ] {
        println!("User ID from the {place}:");
        if found.is_empty() {
            println!("  (none found)");
        }
        for id in found {
            let note = if is_masked(&id) {
                "  (already masked)"
            } else {
                ""
            };
            println!("  {id}{note}");
            if !ids.iter().any(|seen| seen.eq_ignore_ascii_case(&id)) {
                ids.push(id);
            }
        }
    }

    println!();
    match mask_command(Path::new(input), &ids, &foreign) {
        Some(command) => {
            println!("Mask with:");
            println!("{command}");
            println!("Chinese text (nicknames) still needs --hex with its Big5 bytes.");
        }
        None => println!("Nothing left to mask."),
    }
    Ok(())
}

fn screen_text(recording: &Recording) -> String {
    let mut decoder = encoding_rs::BIG5.new_decoder();
    decode_screen(&mut decoder, &recording.shown_text())
}

/// A PTT user ID: a letter, then letters or digits, 2 to 12 long.
fn is_user_id(word: &str) -> bool {
    (2..=12).contains(&word.len())
        && word.starts_with(|c: char| c.is_ascii_alphabetic())
        && word.chars().all(|c| c.is_ascii_alphanumeric())
}

fn is_masked(id: &str) -> bool {
    id.bytes().all(|byte| byte == b'x')
}

/// IDs from PTT's bottom status line, `... 0:31 | Noir3068 | 線上22276人 ...`.
fn status_line_ids(screen: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for (index, _) in screen.match_indices('|') {
        let rest = &screen[index + 1..];
        let Some((field, after)) = rest.split_once('|') else {
            continue;
        };
        let field = field.replace(char::is_control, "");
        let id = field.trim();
        if is_user_id(id) && after.trim_start().starts_with("線上") && !ids.contains(&id.to_owned())
        {
            ids.push(id.to_owned());
        }
    }
    ids
}

fn login_echo_ids(screen: &str) -> Vec<String> {
    const PROMPT: &str = "請輸入代號";
    const PASSWORD: &str = "請輸入您的密碼";
    let mut ids: Vec<String> = Vec::new();
    for (index, _) in screen.match_indices(PROMPT) {
        let after = &screen[index + PROMPT.len()..];
        let typed = after.split(PASSWORD).next().unwrap_or(after);
        let line = typed.replace(char::is_control, "");
        let id = line
            .trim_end()
            .rsplit(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default();
        if is_user_id(id) && !ids.contains(&id.to_owned()) {
            ids.push(id.to_owned());
        }
    }
    ids
}

/// The `ptt-record mask` command that masks `ids` (any case) and `addresses`
/// in `input`, writing `<stem>.masked.rec` beside it. `None` if nothing is left.
fn mask_command(input: &Path, ids: &[String], addresses: &[Ipv4Addr]) -> Option<String> {
    let mut options: Vec<String> = Vec::new();
    for id in ids.iter().filter(|id| !is_masked(id)) {
        options.push(format!("--text {} --ignore-case", quote(id)));
    }
    for address in addresses {
        options.push(format!("--text {address}"));
    }
    if options.is_empty() {
        return None;
    }
    // Built as text so the folder keeps the separator the user typed.
    let input_text = input.to_string_lossy();
    let name = input.file_name().unwrap_or_default().to_string_lossy();
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let folder = input_text.strip_suffix(name.as_ref()).unwrap_or_default();
    let output = format!("{folder}{stem}.masked.rec");
    Some(format!(
        "cargo run -p bbs-net --features cli --bin ptt-record -- mask {} {} {}",
        quote(&input_text),
        quote(&output),
        options.join(" ")
    ))
}

fn quote(value: &str) -> String {
    if value.contains(' ') {
        format!("\"{value}\"")
    } else {
        value.to_owned()
    }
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
    use std::time::Duration;

    use bbs_net::recording::Chunk;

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

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn ignore_case_applies_to_the_text_before_it() {
        let patterns = parse_patterns(&strings(&[
            "--text",
            "noir3068",
            "--ignore-case",
            "--hex",
            "a4 fd",
        ]))
        .unwrap();
        assert_eq!(
            patterns,
            vec![
                Pattern {
                    label: "noir3068".into(),
                    bytes: b"noir3068".to_vec(),
                    ignore_case: true
                },
                Pattern {
                    label: "a4 fd".into(),
                    bytes: vec![0xa4, 0xfd],
                    ignore_case: false
                },
            ]
        );
    }

    #[test]
    fn ignore_case_needs_a_text_before_it() {
        assert!(parse_patterns(&strings(&["--ignore-case"])).is_err());
        assert!(parse_patterns(&strings(&["--hex", "a4fd", "--ignore-case"])).is_err());
    }

    fn recording_of(screen: &str) -> Recording {
        let (bytes, _, unmappable) = encoding_rs::BIG5.encode(screen);
        assert!(!unmappable);
        Recording {
            chunks: vec![Chunk {
                at: Duration::ZERO,
                bytes: bytes.into_owned(),
            }],
        }
    }

    #[test]
    fn user_id_is_read_from_the_main_menu_status_line() {
        let screen = screen_text(&recording_of(
            "主選單 \x1b[1;33;45m [ 牡羊時 ]   \x1b[0;30;47m 12/15 週二 0:31 | \
             \x1b[1;31mNoir3068\x1b[0;30;47m | 線上\x1b[1;31m22276\x1b[0;30;47m人",
        ));
        assert_eq!(status_line_ids(&screen), vec!["Noir3068"]);
    }

    #[test]
    fn user_id_is_read_from_a_status_line_field_the_cursor_moves_into() {
        let screen = screen_text(&recording_of(
            "0:31 |\x1b[24;40HNoir3068\x1b[24;50H| 線上22276人",
        ));
        assert_eq!(status_line_ids(&screen), vec!["Noir3068"]);
    }

    #[test]
    fn user_id_is_read_from_a_status_line_with_a_window_title_inside() {
        let mut recording = recording_of("0:31 | Noir\x1b]0;PTT\x073068 | 線上22276人");
        let ids_in = |recording: &Recording| status_line_ids(&screen_text(recording));
        assert_eq!(ids_in(&recording), vec!["Noir3068"]);
        assert_eq!(recording.mask_ignore_ascii_case(b"noir3068"), 1);
        assert_eq!(ids_in(&recording), vec!["xxxxxxxx"]);
    }

    #[test]
    fn art_between_bars_is_not_a_user_id() {
        assert!(status_line_ids("| th |   |  o  │  | 看板 |").is_empty());
    }

    #[test]
    fn user_id_is_read_from_the_login_echo_after_backspaces() {
        let screen = screen_text(&recording_of(
            "請輸入代號，或以 guest 參觀，或以 new 註冊: \x1b[7m   \x08\x08\x08\
             Nx\x08 \x08oir3068\x1b[m\x1b[22;1H\x1b[K\x1b[m請輸入您的密碼: ",
        ));
        assert_eq!(login_echo_ids(&screen), vec!["Noir3068"]);
    }

    #[test]
    fn a_user_id_shorter_than_its_field_is_read_from_the_login_echo() {
        let field = " ".repeat(14) + &"\x08".repeat(14);
        let screen = screen_text(&recording_of(&format!(
            "請輸入代號，或以 new 註冊: \x1b[7m{field}bob\x1b[m\x1b[22;1H\x1b[K請輸入您的密碼: "
        )));
        assert_eq!(login_echo_ids(&screen), vec!["bob"]);
    }

    #[test]
    fn a_user_id_with_a_corrected_typo_is_masked_in_the_login_echo() {
        for typed in [
            "Nx\x08 \x08oir3068",
            "Noi\x07r3068",
            "Nor\x08ir3068",
            "Noir30689\x08\x1b[K",
        ] {
            let mut recording = recording_of(&format!(
                "請輸入代號，或以 guest 參觀: {typed}\r\n請輸入您的密碼: "
            ));
            let ids_in = |recording: &Recording| login_echo_ids(&screen_text(recording));
            assert_eq!(ids_in(&recording), vec!["Noir3068"]);
            assert_eq!(recording.mask_ignore_ascii_case(b"noir3068"), 1);
            assert_eq!(ids_in(&recording), vec!["xxxxxxxx"]);
        }
    }

    #[test]
    fn a_text_that_starts_with_another_masked_text_is_masked_whole() {
        for (shorter, longer, hidden) in [
            ("bob", "bobby", "xxx xxxxx"),
            ("1.2.3.4", "1.2.3.45", "xxxxxxx xxxxxxxx"),
        ] {
            let mut recording = recording_of(&format!("{shorter} {longer}"));
            let patterns = parse_patterns(&strings(&["--text", shorter, "--text", longer]));
            mask_all(&mut recording, patterns.unwrap());
            assert_eq!(screen_text(&recording), hidden);
        }
    }

    #[test]
    fn mask_command_masks_each_value_into_a_sibling_file() {
        let command = mask_command(
            Path::new("recordings/my login.rec"),
            &strings(&["Noir3068"]),
            &[Ipv4Addr::new(203, 0, 113, 7)],
        );
        assert_eq!(
            command.as_deref(),
            Some(
                "cargo run -p bbs-net --features cli --bin ptt-record -- mask \
                 \"recordings/my login.rec\" \"recordings/my login.masked.rec\" \
                 --text Noir3068 --ignore-case --text 203.0.113.7"
            )
        );
    }

    #[test]
    fn already_masked_ids_need_no_mask_command() {
        assert_eq!(
            mask_command(Path::new("a.masked.rec"), &strings(&["xxxxxxxx"]), &[]),
            None
        );
    }
}
