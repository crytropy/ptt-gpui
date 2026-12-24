use std::time::Duration;

use bbs_app::live_window::{PASTE_NOTICE, STOP_PASTING_BUTTON};
use bbs_app::paste_prompt::{CANCEL_BUTTON, PASTE_THE_REST_BUTTON, PROMPT};
use bbs_app::pasted_text::BYTES_PER_PIECE;
use bbs_app::session::ConnectionStatus;
use bbs_app::upstream::PAUSE_BETWEEN_PIECES;
use bbs_net::ConnectOptions;
use bbs_net::test_support::FakeServer;
use gpui::{ClipboardItem, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, TestAppContext};

use crate::{Client, TIMEOUT, script, site_sending};

const LONG_ENOUGH_FOR_UNWANTED_BYTES: Duration = Duration::from_millis(200);
const LONG_ENOUGH_TO_SEND_EVERYTHING: Duration = Duration::from_secs(60);
const LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE: Duration = Duration::from_secs(1);
const WHILE_A_DIALOG_IS_STILL_LEAVING: Duration = Duration::from_millis(100);

impl Client<'_> {
    fn paste(&mut self, text: &str) {
        self.cx
            .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.cx.simulate_keystrokes("ctrl-shift-v");
        self.let_dialogs_move();
    }

    fn press(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(KeyUpEvent { keystroke });
        self.cx.run_until_parked();
    }

    fn let_dialogs_move(&mut self) {
        self.cx.run_until_parked();
        if self.shows(PROMPT) {
            self.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
        }
    }

    fn pass(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.cx.run_until_parked();
    }

    fn keep_the_cursor_steady(&mut self) {
        let grid = self.live.read_with(self.cx, |live, _| live.grid().clone());
        grid.update(self.cx, |grid, cx| grid.set_cursor_blinks(false, cx));
    }

    fn confirm_in_the_window(&mut self, text: &str) {
        let keystroke = Keystroke {
            modifiers: Modifiers::alt(),
            key: "process".to_owned(),
            key_char: Some(text.to_owned()),
        };
        self.cx
            .update(|window, cx| window.dispatch_keystroke(keystroke, cx));
        self.cx.run_until_parked();
    }

    fn draw(&mut self) {
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn pass_pauses(&mut self, count: usize) {
        for _ in 0..count {
            self.pass(PAUSE_BETWEEN_PIECES);
        }
    }

    fn send_everything(&mut self) {
        self.pass_pauses(
            (LONG_ENOUGH_TO_SEND_EVERYTHING.as_millis() / PAUSE_BETWEEN_PIECES.as_millis())
                as usize,
        );
    }

    fn click_and_wait(&mut self, selector: &'static str) {
        self.click(selector);
        self.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    }
}

fn connected<'a>(site: &FakeServer, cx: &'a mut TestAppContext) -> Client<'a> {
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client
}

fn assert_site_has(site: &FakeServer, expected: &[u8]) {
    site.wait_for_upstream(|bytes| bytes.len() >= expected.len(), TIMEOUT);
    std::thread::sleep(LONG_ENOUGH_FOR_UNWANTED_BYTES);
    assert_eq!(
        site.upstream().escape_ascii().to_string(),
        expected.escape_ascii().to_string()
    );
}

fn letters(count: usize) -> String {
    ('a'..='z').cycle().take(count).collect()
}

#[gpui::test]
fn both_shortcuts_paste_several_lines(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let client = connected(&site, cx);
    client
        .cx
        .write_to_clipboard(ClipboardItem::new_string("中文\r\nb\n\u{1b}".to_owned()));
    client.cx.simulate_keystrokes("ctrl-shift-v");
    assert_site_has(&site, b"\xa4\xa4\xa4\xe5\rb\r");
    client.cx.executor().advance_clock(PAUSE_BETWEEN_PIECES);
    client.cx.run_until_parked();
    client.cx.simulate_keystrokes("shift-insert");
    assert_site_has(&site, &b"\xa4\xa4\xa4\xe5\rb\r".repeat(2));
}

#[gpui::test]
fn a_long_paste_is_sent_one_piece_per_pause(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    let text = letters(BYTES_PER_PIECE * 3 + 5);
    client.paste(&text);
    for sent in [1, 2, 3] {
        assert_site_has(&site, &text.as_bytes()[..BYTES_PER_PIECE * sent]);
        assert!(client.shows(PASTE_NOTICE));
        client.pass(PAUSE_BETWEEN_PIECES);
    }
    assert_site_has(&site, text.as_bytes());
    assert!(!client.shows(PASTE_NOTICE));
    assert!(!client.shows(STOP_PASTING_BUTTON));
}

#[gpui::test]
fn thousands_of_chinese_lines_arrive_whole_and_in_order(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    let (mut text, mut expected) = (String::new(), Vec::new());
    for line in 0..2000 {
        text.push_str(&format!("{line} 中文\r\n"));
        expected.extend(format!("{line} ").bytes());
        expected.extend(b"\xa4\xa4\xa4\xe5\r");
    }
    client.paste(&text);
    client.send_everything();
    assert_site_has(&site, &expected);
}

#[gpui::test]
fn keys_and_pastes_made_during_a_paste_wait_for_their_turn(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    let first = letters(BYTES_PER_PIECE * 2);
    client.paste(&first);
    client.cx.simulate_input("xy");
    client.cx.simulate_keystrokes("enter ctrl-x");
    client.paste("second");
    client.cx.simulate_input("z");
    assert_site_has(&site, &first.as_bytes()[..BYTES_PER_PIECE]);
    client.send_everything();
    let expected = [first.as_bytes(), b"xy\r\x18secondz"].concat();
    assert_site_has(&site, &expected);
    client.cx.simulate_input("!");
    assert_site_has(&site, &[&expected[..], b"!"].concat());
}

#[gpui::test]
fn stopping_drops_everything_still_waiting(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    let text = letters(BYTES_PER_PIECE * 3);
    client.paste(&text);
    client.cx.simulate_input("waiting");
    client.click_and_wait(STOP_PASTING_BUTTON);
    assert!(!client.shows(PASTE_NOTICE));
    client.send_everything();
    let first_piece = &text.as_bytes()[..BYTES_PER_PIECE];
    assert_site_has(&site, first_piece);
    client.cx.simulate_input("x");
    assert_site_has(&site, &[first_piece, b"x"].concat());
}

fn reconnect_in_the_middle_of_a_paste(hangs_up_first: bool, cx: &mut TestAppContext) {
    let site = FakeServer::start_with_one_script_per_visit([
        script(&[(0, b"first visit")]),
        script(&[(0, b"second visit")]),
    ]);
    let mut client = connected(&site, cx);
    client.wait_for_page_with("first visit");
    let text = letters(BYTES_PER_PIECE * 3);
    client.paste(&text);
    client.cx.simulate_input("waiting");
    let first_piece = &text.as_bytes()[..BYTES_PER_PIECE];
    assert_site_has(&site, first_piece);
    if hangs_up_first {
        site.hang_up();
        client.wait_for_status(ConnectionStatus::Disconnected);
        assert!(!client.shows(PASTE_NOTICE));
        client.send_everything();
    }
    client.click_reconnect();
    client.wait_for_page_with("second visit");
    assert!(!client.shows(PASTE_NOTICE));
    client.send_everything();
    client.cx.simulate_input("x");
    assert_site_has(&site, &[first_piece, b"x"].concat());
}

#[gpui::test]
fn a_paste_cut_off_by_a_hang_up_never_goes_on(cx: &mut TestAppContext) {
    reconnect_in_the_middle_of_a_paste(true, cx);
}

#[gpui::test]
fn a_paste_cut_off_by_a_reconnect_never_goes_on(cx: &mut TestAppContext) {
    reconnect_in_the_middle_of_a_paste(false, cx);
}

#[gpui::test]
fn nothing_is_pasted_or_asked_without_a_connection(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = connected(&site, cx);
    client.wait_for_page_with("hello");
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    client.paste("late");
    client.paste("😀");
    assert!(!client.shows(PROMPT));
    client.click_reconnect();
    client.wait_for_status(ConnectionStatus::Connected);
    client.send_everything();
    client.cx.simulate_input("x");
    assert_site_has(&site, b"x");
}

#[gpui::test]
fn nothing_is_sent_until_the_person_agrees_to_leave_characters_out(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    client.paste("好😀\r\n한的");
    assert!(client.shows(PROMPT));
    assert!(client.shows("😀、한"));
    client.cx.simulate_input("abc");
    client.send_everything();
    assert_site_has(&site, b"");
    client.click_and_wait(PASTE_THE_REST_BUTTON);
    assert!(!client.shows(PROMPT));
    client.cx.simulate_input("x");
    client.send_everything();
    assert_site_has(&site, b"\xa6\x6e\r\xaa\xbax");
}

#[gpui::test]
fn cancelling_sends_nothing_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    client.paste("好😀");
    client.click_and_wait(CANCEL_BUTTON);
    for key in ["escape", "enter"] {
        assert!(!client.shows(PROMPT));
        client.paste("好😀");
        assert!(client.shows(PROMPT));
        client.press(key);
        client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    }
    assert!(!client.shows(PROMPT));
    client.cx.simulate_input("x");
    client.send_everything();
    assert_site_has(&site, b"x");
}

fn reconnect_while_the_question_is_open(hangs_up: bool, cx: &mut TestAppContext) {
    let site = FakeServer::start_with_one_script_per_visit([
        script(&[(0, b"first visit")]),
        script(&[(0, b"second visit")]),
    ]);
    let mut client = connected(&site, cx);
    client.wait_for_page_with("first visit");
    client.paste("好😀");
    assert!(client.shows(PROMPT));
    if hangs_up {
        site.hang_up();
        client.wait_for_status(ConnectionStatus::Disconnected);
    }
    let live = client.live.clone();
    client
        .cx
        .update(|window, cx| live.update(cx, |live, cx| live.reconnect(window, cx)));
    client.wait_for_page_with("second visit");
    client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    assert!(!client.shows(PROMPT));
    client.cx.simulate_input("x");
    client.send_everything();
    assert_site_has(&site, b"x");
}

#[gpui::test]
fn the_keyboard_can_agree_only_after_moving_to_that_button(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    client
        .cx
        .write_to_clipboard(ClipboardItem::new_string("好😀".to_owned()));
    for key in ["ctrl-shift-v", "enter"] {
        client.press(key);
    }
    client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    client.send_everything();
    assert_site_has(&site, b"");
    assert!(!client.shows(PROMPT));
    client.paste("好😀");
    for key in ["tab", "enter"] {
        client.press(key);
    }
    client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    assert!(!client.shows(PROMPT));
    assert_site_has(&site, b"\xa6\x6e");
}

#[gpui::test]
fn the_question_goes_away_with_a_hang_up(cx: &mut TestAppContext) {
    reconnect_while_the_question_is_open(true, cx);
}

#[gpui::test]
fn the_question_goes_away_with_a_reconnect(cx: &mut TestAppContext) {
    reconnect_while_the_question_is_open(false, cx);
}

#[gpui::test]
fn an_empty_clipboard_pastes_nothing(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    client.cx.simulate_keystrokes("ctrl-shift-v shift-insert");
    client.paste("\u{1b}");
    client.cx.simulate_input("x");
    assert_site_has(&site, b"x");
}

#[gpui::test]
fn double_clicking_cancel_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    client.paste("好😀");
    client.draw();
    let cancel = client.cx.debug_bounds(CANCEL_BUTTON).unwrap().center();

    client.cx.simulate_click(cancel, Modifiers::none());
    client.pass(WHILE_A_DIALOG_IS_STILL_LEAVING);
    client.draw();
    client.cx.simulate_click(cancel, Modifiers::none());
    client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    client.draw();

    assert!(!client.shows(PROMPT));
    client.cx.simulate_input("x");
    client.send_everything();
    assert_site_has(&site, b"x");
}

#[gpui::test]
fn the_input_method_works_as_soon_as_the_keyboard_is_back(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    client.keep_the_cursor_steady();
    client.cx.simulate_input("x");
    client.cx.update(|window, cx| window.blur(cx));
    client.cx.run_until_parked();

    client.confirm_in_the_window("中");
    assert_site_has(&site, b"x\xa4\xa4");
}
