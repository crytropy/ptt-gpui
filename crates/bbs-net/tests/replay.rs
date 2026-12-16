use std::path::{Path, PathBuf};
use std::time::Duration;

use bbs_net::recording::{Chunk, Recording};
use bbs_net::replay::{replay, replay_until};

fn recording(chunks: &[(u64, &[u8])]) -> Recording {
    Recording {
        chunks: chunks
            .iter()
            .map(|(millis, bytes)| Chunk {
                at: Duration::from_millis(*millis),
                bytes: bytes.to_vec(),
            })
            .collect(),
    }
}

#[test]
fn replaying_leaves_telnet_commands_out_of_the_screen_model() {
    let replayed = replay(&recording(&[
        (0, b"a\xff\xfb\x01\xa4\xff"),
        (5, b"\xfd\x18\xa4b"),
    ]));
    assert_eq!(replayed.model.snapshot(), "cursor 0,4\n00 text    |a中b|\n");
}

#[test]
fn replaying_until_a_time_includes_every_packet_of_that_millisecond() {
    let recording = recording(&[(0, b"a"), (7, b"b"), (7, b"c"), (8, b"d")]);
    let text_at = |millis| {
        replay_until(&recording, Duration::from_millis(millis))
            .model
            .snapshot()
    };
    assert_eq!(text_at(6), "cursor 0,1\n00 text    |a|\n");
    assert_eq!(text_at(7), "cursor 0,3\n00 text    |abc|\n");
}

#[test]
fn replaying_reports_each_control_sequence_that_has_no_effect_once() {
    let replayed = replay(&recording(&[(
        0,
        b"\x1b[31;66;1;66ma\x07\x00\x7f\x1b[6n\x1b[?25l\x1b[?25l\x1b(M\x1b=\x1b[1 q\x1b[3J\x1b[5S\
        \x1b[K\x1b[2J\x1b[r\x1bM\x1b[?7l\x1b[m\x1b[1;5;7;22;25;27;39;49;97;107m\x08\t\r\n",
    )]));
    assert_eq!(
        Vec::from_iter(replayed.unsupported),
        [
            "ESC(M", "ESC=", "ESC[1 q", "ESC[3J", "ESC[5S", "ESC[66m", "ESC[6n", "ESC[?25l", "^?",
            "^@", "^G",
        ]
    );
}

fn login_recording() -> Recording {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../recordings/ptt-login.masked.rec");
    Recording::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_login_recording_has_no_unsupported_sequences_besides_the_ones_ignored_on_purpose() {
    let bell = "^G";
    let padding = "^@";
    let cursor_position_query = "ESC[6n";
    let unknown_color_code_in_the_login_art = "ESC[66m";
    let mouse_reporting_off = ["ESC[?1000l", "ESC[?1002l", "ESC[?1003l", "ESC[?1006l"];
    let synchronized_output = ["ESC[?2026h", "ESC[?2026l"];

    let mut ignored_on_purpose = vec![
        bell,
        padding,
        cursor_position_query,
        unknown_color_code_in_the_login_art,
    ];
    ignored_on_purpose.extend(mouse_reporting_off);
    ignored_on_purpose.extend(synchronized_output);
    ignored_on_purpose.sort_unstable();

    assert_eq!(
        Vec::from_iter(replay(&login_recording()).unsupported),
        ignored_on_purpose
    );
}

#[track_caller]
fn assert_page(name: &str, millis: u64) {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "tests",
        "snapshots",
        "ptt-login",
        &format!("{name}.txt"),
    ]
    .iter()
    .collect();
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let snapshot = replay_until(&login_recording(), Duration::from_millis(millis))
        .model
        .snapshot();
    assert!(
        snapshot == expected,
        "{name} at {millis} ms is not what {} says:\n{snapshot}",
        path.display()
    );
}

#[test]
fn the_login_page_matches_its_snapshot() {
    assert_page("login", 5316);
}

#[test]
fn the_press_any_key_page_matches_its_snapshot() {
    assert_page("press-any-key", 12618);
}

#[test]
fn the_main_menu_page_matches_its_snapshot() {
    assert_page("main-menu", 13260);
}

#[test]
fn the_board_list_page_matches_its_snapshot() {
    assert_page("board-list", 14493);
}

#[test]
fn the_gossiping_entry_art_page_matches_its_snapshot() {
    assert_page("gossiping-entry-art", 15336);
}

#[test]
fn the_gossiping_article_list_page_matches_its_snapshot() {
    assert_page("gossiping-article-list", 16200);
}

#[test]
fn the_gossiping_article_page_matches_its_snapshot() {
    assert_page("gossiping-article", 21369);
}

#[test]
fn the_c_chat_entry_art_page_matches_its_snapshot() {
    assert_page("c-chat-entry-art", 25788);
}

#[test]
fn the_c_chat_article_page_matches_its_snapshot() {
    assert_page("c-chat-article", 28861);
}

#[test]
fn the_last_page_of_the_birthday_article_matches_its_snapshot() {
    assert_page("birthday-article-last-page", 42192);
}
