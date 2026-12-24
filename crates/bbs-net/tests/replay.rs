use std::time::Duration;

use bbs_net::recording::{Chunk, Recording};
use bbs_net::replay::{replay, replay_until};
use bbs_net::test_support::{RecordedPage, login_recording};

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
fn replaying_reports_each_unsupported_control_sequence_once() {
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

#[test]
fn replaying_reports_an_extended_color_by_its_code_alone() {
    let replayed = replay(&recording(&[(0, b"\x1b[38;5;196ma\x1b[48;2;255;0;100mb")]));
    assert_eq!(Vec::from_iter(replayed.unsupported), ["ESC[38m", "ESC[48m"]);
}

#[test]
fn replaying_reports_a_string_sequence_without_its_text() {
    let replayed = replay(&recording(&[(0, b"\x1b]0;title\x07a\x1bPq#0\x1b\\b")]));
    assert_eq!(
        Vec::from_iter(replayed.unsupported),
        ["ESCP", "ESC\\", "ESC]"]
    );
}

#[test]
fn the_login_recording_has_only_the_sequences_left_unsupported_on_purpose() {
    let bell = "^G";
    let padding = "^@";
    let cursor_position_query = "ESC[6n";
    let unknown_color_code_in_the_login_art = "ESC[66m";
    let mouse_reporting_off = ["ESC[?1000l", "ESC[?1002l", "ESC[?1003l", "ESC[?1006l"];
    let synchronized_output = ["ESC[?2026h", "ESC[?2026l"];

    let mut unsupported_on_purpose = vec![
        bell,
        padding,
        cursor_position_query,
        unknown_color_code_in_the_login_art,
    ];
    unsupported_on_purpose.extend(mouse_reporting_off);
    unsupported_on_purpose.extend(synchronized_output);
    unsupported_on_purpose.sort_unstable();

    assert_eq!(
        Vec::from_iter(replay(&login_recording()).unsupported),
        unsupported_on_purpose
    );
}

#[track_caller]
fn assert_page(page: RecordedPage) {
    let snapshot = replay_until(&login_recording(), page.at).model.snapshot();
    assert!(
        snapshot == page.snapshot(),
        "{page:?} is not what {} says:\n{snapshot}",
        page.snapshot_path().display()
    );
}

#[test]
fn the_login_page_matches_its_snapshot() {
    assert_page(RecordedPage::LOGIN);
}

#[test]
fn the_press_any_key_page_matches_its_snapshot() {
    assert_page(RecordedPage::PRESS_ANY_KEY);
}

#[test]
fn the_main_menu_page_matches_its_snapshot() {
    assert_page(RecordedPage::MAIN_MENU);
}

#[test]
fn the_board_list_page_matches_its_snapshot() {
    assert_page(RecordedPage::BOARD_LIST);
}

#[test]
fn the_gossiping_entry_art_page_matches_its_snapshot() {
    assert_page(RecordedPage::GOSSIPING_ENTRY_ART);
}

#[test]
fn the_gossiping_article_list_page_matches_its_snapshot() {
    assert_page(RecordedPage::GOSSIPING_ARTICLE_LIST);
}

#[test]
fn the_gossiping_article_page_matches_its_snapshot() {
    assert_page(RecordedPage::GOSSIPING_ARTICLE);
}

#[test]
fn the_c_chat_entry_art_page_matches_its_snapshot() {
    assert_page(RecordedPage::C_CHAT_ENTRY_ART);
}

#[test]
fn the_c_chat_article_page_matches_its_snapshot() {
    assert_page(RecordedPage::C_CHAT_ARTICLE);
}

#[test]
fn the_last_page_of_the_birthday_article_matches_its_snapshot() {
    assert_page(RecordedPage::BIRTHDAY_ARTICLE_LAST_PAGE);
}
