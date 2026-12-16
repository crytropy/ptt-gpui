use std::cell::Cell;
use std::rc::Rc;

use bbs_app::live_window::RECONNECT_BUTTON;
use bbs_app::session::ConnectionStatus;
use bbs_net::ConnectOptions;
use bbs_net::test_support::FakeServer;
use gpui::{
    KeyBinding, KeyDownEvent, Keystroke, Modifiers, MouseButton, PlatformInput, TestAppContext,
    point, px,
};

use crate::{Client, LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY, TIMEOUT, script, site_sending};

gpui_kit::actions!(keyboard_tests, [TakesTheKey]);

const KEYS_OF_THE_SITE: &str = "up down right left home end pageup pagedown enter escape backspace tab shift-tab ctrl-a ctrl-b ctrl-c ctrl-d ctrl-e ctrl-f ctrl-g ctrl-h ctrl-i ctrl-j ctrl-k ctrl-l ctrl-m ctrl-n ctrl-o ctrl-p ctrl-q ctrl-r ctrl-s ctrl-t ctrl-u ctrl-v ctrl-w ctrl-x ctrl-y ctrl-z";
const BYTES_OF_THOSE_KEYS: &[u8] = b"\x1b[A\x1b[B\x1b[C\x1b[D\x1b[1~\x1b[4~\x1b[5~\x1b[6~\r\x1b\x08\t\x1b[Z\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a";

fn connected<'a>(site: &FakeServer, cx: &'a mut TestAppContext) -> Client<'a> {
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client
}

fn assert_site_gets(site: &FakeServer, expected: &[u8]) {
    let upstream = site.wait_for_upstream(|bytes| bytes.len() >= expected.len(), TIMEOUT);
    assert_eq!(
        upstream.escape_ascii().to_string(),
        expected.escape_ascii().to_string()
    );
}

#[gpui::test]
fn typing_needs_no_click_first(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let client = connected(&site, cx);
    client.cx.simulate_input("guest, Q 1~");
    client.cx.simulate_keystrokes("enter");
    assert_site_gets(&site, b"guest, Q 1~\r");
}

#[gpui::test]
fn no_shortcut_takes_a_key_of_the_site(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let client = connected(&site, cx);
    client.cx.simulate_keystrokes(KEYS_OF_THE_SITE);
    client.cx.update(|_, cx| {
        cx.bind_keys(
            KEYS_OF_THE_SITE
                .split(' ')
                .map(|key| KeyBinding::new(key, TakesTheKey, None)),
        );
        cx.on_action(|_: &TakesTheKey, _| panic!("a shortcut took the key"));
    });
    client.cx.simulate_keystrokes(KEYS_OF_THE_SITE);
    assert_site_gets(&site, &BYTES_OF_THOSE_KEYS.repeat(2));
}

#[gpui::test]
fn a_key_the_site_does_not_get_still_reaches_a_shortcut(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let client = connected(&site, cx);
    let taken = Rc::new(Cell::new(0));
    client.cx.update(|_, cx| {
        cx.bind_keys([KeyBinding::new("ctrl-shift-c", TakesTheKey, None)]);
        let taken = taken.clone();
        cx.on_action(move |_: &TakesTheKey, _| taken.set(taken.get() + 1));
    });
    client.cx.simulate_keystrokes("ctrl-shift-c x");
    assert_site_gets(&site, b"x");
    assert_eq!(taken.get(), 1);
}

const RESERVED_KEYS: &str = "alt-f4, alt-space, alt-tab, alt-enter, alt-left, alt-a, alt-1, alt-shift-a, win-a->a, win-1->1, win-space-> , win-up, win-ctrl-left, win-shift-s->S, ctrl-escape, ctrl-shift-escape, shift-f10, f1, f2, f3, f4, f5, f6, f7, f8, f9, f10, f11, f12, ctrl-f4, insert, delete, shift-delete, ctrl-delete, ctrl-insert, shift-insert, ctrl-shift-a, ctrl-shift-c, ctrl-shift-v, ctrl-shift-z, ctrl-shift-up, ctrl-shift-space-> , ctrl-0, ctrl-9, ctrl-=, ctrl--, ctrl-/, ctrl-[, ctrl-space-> , ctrl-enter, ctrl-backspace, ctrl-tab, ctrl-shift-tab, ctrl-up, ctrl-down, ctrl-left, ctrl-right, ctrl-home, ctrl-end, ctrl-pageup, ctrl-pagedown, ctrl-alt-a, ctrl-alt-space-> , shift-up, shift-down, shift-left, shift-right, shift-home, shift-end, shift-pageup, shift-pagedown";

#[gpui::test]
fn reserved_keys_send_nothing(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let client = connected(&site, cx);
    let mut expected = Vec::new();
    for key in RESERVED_KEYS.split(", ") {
        let pressed = Keystroke::parse(key).unwrap();
        client.cx.update(|window, cx| {
            window.dispatch_keystroke(pressed, cx);
        });
        client.cx.simulate_input("x");
        expected.push(b'x');
        let upstream = site.wait_for_upstream(|bytes| bytes.len() >= expected.len(), TIMEOUT);
        assert_eq!(upstream, expected, "{key} was sent");
    }
}

#[gpui::test]
fn a_key_held_down_is_sent_again_and_again(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let client = connected(&site, cx);
    for is_held in [false, true, true] {
        client.cx.update(|window, cx| {
            let event = KeyDownEvent {
                keystroke: Keystroke::parse("down").unwrap(),
                is_held,
                prefer_character_input: false,
            };
            window.dispatch_event(PlatformInput::KeyDown(event), cx);
        });
    }
    assert_site_gets(&site, b"\x1b[B\x1b[B\x1b[B");
}

#[gpui::test]
fn typing_goes_on_after_a_click_on_reconnect(cx: &mut TestAppContext) {
    let site = FakeServer::start_with_one_script_per_visit([
        script(&[(0, b"first visit")]),
        script(&[(0, b"second visit")]),
    ]);
    let mut client = connected(&site, cx);
    client.wait_for_page_with("first visit");
    client.click_reconnect();
    client.wait_for_page_with("second visit");
    client.cx.simulate_input("x");
    client.cx.simulate_keystrokes("enter");
    assert_site_gets(&site, b"x\r");
}

#[gpui::test]
fn typing_goes_on_after_other_clicks_in_the_window(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    assert!(client.offers_to_reconnect());
    let button = client.cx.debug_bounds(RECONNECT_BUTTON).unwrap().center();
    let grid = point(px(100.0), px(100.0));
    let status_bar = point(px(300.0), button.y);
    client
        .cx
        .simulate_mouse_down(button, MouseButton::Left, Modifiers::none());
    client
        .cx
        .simulate_mouse_up(grid, MouseButton::Left, Modifiers::none());
    client.cx.simulate_input("a");
    client.cx.simulate_click(status_bar, Modifiers::none());
    client.cx.simulate_input("b");
    client.cx.simulate_click(grid, Modifiers::none());
    client.cx.simulate_input("c");
    assert_site_gets(&site, b"abc");
    assert_eq!(site.connection_count(), 1);
}

#[gpui::test]
fn keys_typed_without_a_connection_are_never_sent(cx: &mut TestAppContext) {
    let site = site_sending(&[]);
    let mut client = connected(&site, cx);
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    client.cx.simulate_input("late");
    client.cx.simulate_keystrokes("enter");
    let session = client.session.clone();
    client.cx.update(|window, cx| {
        session.update(cx, |session, cx| session.reconnect(cx));
        window.dispatch_keystroke(Keystroke::parse("e").unwrap(), cx);
        window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
    });
    assert_eq!(client.status(), ConnectionStatus::Connecting);
    client.wait_for_status(ConnectionStatus::Connected);
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    client.cx.simulate_input("now");
    assert_site_gets(&site, b"now");
}
