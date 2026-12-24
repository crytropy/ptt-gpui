use bbs_app::{grid_placement::GridPlacement, grid_view::GRID, live_window::RECONNECT_BUTTON};
use bbs_net::ConnectOptions;
use bbs_net::test_support::FakeServer;
use bbs_screen::{Position, Selection};
use gpui::{
    ClipboardItem, EntityInputHandler, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    point, px,
};

use crate::{Client, LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY, TIMEOUT, site_sending};

const HELLO_ABOVE_CHINESE: &[u8] = b"hello  \r\n a\xa4\xa4\xa4\xe5b";
const ALREADY_ON_THE_CLIPBOARD: &str = "already there";

fn at(row: usize, column: usize) -> Position {
    Position { row, column }
}

impl Client<'_> {
    fn middle_of(&mut self, position: Position) -> Point<Pixels> {
        self.cx.run_until_parked();
        let grid = self.cx.debug_bounds(GRID).unwrap();
        let scale_factor = self.cx.update(|window, _| window.scale_factor());
        GridPlacement::within(grid, scale_factor)
            .cell_bounds(position)
            .center()
    }

    fn mouse_down(&mut self, point: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(point, MouseButton::Left, Modifiers::none());
    }

    fn mouse_move(&mut self, point: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(point, MouseButton::Left, Modifiers::none());
    }

    fn mouse_up(&mut self, point: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(point, MouseButton::Left, Modifiers::none());
    }

    fn drag(&mut self, from: Position, to: Position) {
        let (from, to) = (self.middle_of(from), self.middle_of(to));
        self.mouse_down(from);
        self.mouse_move(to);
        self.mouse_up(to);
    }

    fn selection(&self) -> Option<Selection> {
        self.live
            .read_with(self.cx, |live, cx| live.grid().read(cx).selection())
    }

    fn copied_with(&mut self, key: &str) -> Option<String> {
        self.cx.write_to_clipboard(ClipboardItem::new_string(
            ALREADY_ON_THE_CLIPBOARD.to_owned(),
        ));
        self.cx.simulate_keystrokes(key);
        let copied = self
            .cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .expect("the clipboard still has text");
        (copied != ALREADY_ON_THE_CLIPBOARD).then_some(copied)
    }

    fn copied(&mut self) -> Option<String> {
        self.copied_with("ctrl-shift-c")
    }
}

fn showing_the_page<'a>(site: &FakeServer, cx: &'a mut TestAppContext) -> Client<'a> {
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("中文b");
    client
}

#[gpui::test]
fn dragging_selects_whole_characters_and_both_shortcuts_copy_them(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    client.drag(at(0, 1), at(1, 2));
    assert_eq!(client.copied().as_deref(), Some("ello\n a中"));
    client.drag(at(1, 4), at(1, 3));
    for key in ["ctrl-shift-c", "ctrl-insert"] {
        assert_eq!(client.copied_with(key).as_deref(), Some("中文"), "{key}");
    }
}

#[gpui::test]
fn a_drag_goes_on_outside_the_grid_until_the_button_is_released(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    let start = client.middle_of(at(1, 4));
    client.mouse_down(start);
    client.mouse_move(point(px(-50.0), px(-50.0)));
    assert_eq!(client.copied().as_deref(), Some("hello\n a中文"));
    client.mouse_up(point(px(-50.0), px(-50.0)));
    let elsewhere = client.middle_of(at(10, 10));
    client.mouse_move(elsewhere);
    assert_eq!(client.copied().as_deref(), Some("hello\n a中文"));
}

#[gpui::test]
fn a_release_that_was_never_seen_ends_the_drag(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    let [start, end, later] = [at(0, 0), at(0, 1), at(0, 4)].map(|cell| client.middle_of(cell));
    client.mouse_down(start);
    client.mouse_move(end);
    client
        .cx
        .simulate_mouse_move(later, None, Modifiers::none());
    client.mouse_move(later);
    assert_eq!(client.copied().as_deref(), Some("he"));
}

#[gpui::test]
fn releasing_another_button_does_not_end_the_drag(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    let [start, middle, end] = [at(0, 0), at(0, 1), at(0, 4)].map(|cell| client.middle_of(cell));
    client.mouse_down(start);
    client.mouse_move(middle);
    client
        .cx
        .simulate_mouse_up(middle, MouseButton::Right, Modifiers::none());
    client.mouse_move(end);
    assert_eq!(client.copied().as_deref(), Some("hello"));
}

#[gpui::test]
fn dragging_back_to_the_start_selects_one_character(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    let [start, end] = [at(0, 0), at(0, 4)].map(|cell| client.middle_of(cell));
    client.mouse_down(start);
    client.mouse_move(end);
    client.mouse_move(start);
    client.mouse_up(start);
    assert_eq!(client.copied().as_deref(), Some("h"));
}

#[gpui::test]
fn only_the_left_button_on_the_grid_clears_the_selection(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    client.drag(at(0, 0), at(0, 4));
    let elsewhere = client.middle_of(at(10, 10));
    client
        .cx
        .simulate_mouse_down(elsewhere, MouseButton::Right, Modifiers::none());
    assert_eq!(client.copied().as_deref(), Some("hello"));

    let status_bar = client.cx.debug_bounds(RECONNECT_BUTTON).unwrap().center();
    let beside_the_buttons = point(px(2.0), status_bar.y);
    client.mouse_down(beside_the_buttons);
    client.mouse_up(beside_the_buttons);
    assert_eq!(client.copied().as_deref(), Some("hello"));
}

#[gpui::test]
fn a_click_that_clears_the_selection_redraws_the_window(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    client.drag(at(0, 0), at(0, 4));
    let clicked = client.middle_of(at(0, 2));
    let before = client.renders.get();
    client.mouse_down(clicked);
    client.cx.run_until_parked();
    assert_eq!(client.selection(), None);
    assert!(client.renders.get() > before);
}

#[gpui::test]
fn a_click_clears_the_selection_and_copying_then_leaves_the_clipboard_alone(
    cx: &mut TestAppContext,
) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    client.drag(at(0, 0), at(0, 4));
    assert!(client.selection().is_some());
    let clicked = client.middle_of(at(0, 2));
    client.mouse_down(clicked);
    client.mouse_move(clicked + point(px(1.0), px(1.0)));
    client.mouse_up(clicked);
    assert_eq!(client.selection(), None);
    assert_eq!(client.copied(), None);
    client.drag(at(5, 0), at(5, 9));
    assert!(client.selection().is_some());
    assert_eq!(client.copied(), None);
}

#[gpui::test]
fn only_a_change_to_the_selected_text_clears_the_selection(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    client.drag(at(0, 0), at(0, 4));
    client.page_gets(b"\x1b[10;1Helsewhere");
    assert_eq!(client.copied().as_deref(), Some("hello"));
    client.page_gets(b"\x1b[1;2HE");
    assert_eq!(client.selection(), None);
    assert_eq!(client.copied(), None);
}

#[gpui::test]
fn selecting_and_copying_send_nothing_and_typing_goes_on(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    client.drag(at(0, 0), at(1, 4));
    assert!(client.copied_with("ctrl-shift-c").is_some());
    assert!(client.copied_with("ctrl-insert").is_some());
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    client.cx.simulate_input("x");
    client.cx.simulate_keystrokes("ctrl-c");
    let upstream = site.wait_for_upstream(|bytes| bytes.len() >= 2, TIMEOUT);
    assert_eq!(upstream, b"x\x03");
}

#[gpui::test]
fn selecting_leaves_the_text_being_composed_alone(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, HELLO_ABOVE_CHINESE)]);
    let mut client = showing_the_page(&site, cx);
    let grid = client
        .live
        .read_with(client.cx, |live, _| live.grid().clone());
    client.cx.update(|window, cx| {
        grid.update(cx, |grid, cx| {
            grid.replace_and_mark_text_in_range(None, "你", None, window, cx);
        });
    });
    client.drag(at(0, 0), at(0, 4));
    assert_eq!(client.copied().as_deref(), Some("hello"));
    let shown = grid.read_with(client.cx, |grid, cx| grid.shown_page(cx).snapshot());
    assert!(shown.contains("b你"), "{shown}");
    assert_eq!(site.upstream(), b"");
}
