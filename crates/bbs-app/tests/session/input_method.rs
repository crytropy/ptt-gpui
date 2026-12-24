use std::ops::Range;

use bbs_app::grid_view::GridView;
use bbs_app::live_window::NOT_SENT_NOTICE;
use bbs_app::session::ConnectionStatus;
use bbs_net::ConnectOptions;
use bbs_net::test_support::FakeServer;
use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, Focusable, Pixels, TestAppContext, Window,
    bounds, point, px, size,
};

use crate::{Client, TIMEOUT, site_sending};

const LONG_ENOUGH_TO_COMPOSE: u64 = 300;
const CURSOR_AT_ROW_4_COLUMN_10: &[u8] = b"\x1b[5;11H";

impl<'a> Client<'a> {
    fn on_a_page(site: &FakeServer, cx: &'a mut TestAppContext) -> Self {
        let mut client = Self::open(ConnectOptions::new(site.endpoint()), cx);
        client.wait_for_status(ConnectionStatus::Connected);
        client.wait_until("page", |client| client.page().starts_with("cursor 4,10"));
        client
    }

    fn with_grid<T>(
        &mut self,
        act: impl FnOnce(&mut GridView, &mut Window, &mut Context<GridView>) -> T,
    ) -> T {
        let grid = self.live.read_with(self.cx, |live, _| live.grid().clone());
        let result = self
            .cx
            .update(|window, cx| grid.update(cx, |grid, cx| act(grid, window, cx)));
        self.cx.run_until_parked();
        result
    }

    fn compose(&mut self, text: &str) {
        let end = text.encode_utf16().count();
        self.compose_with_caret(text, end);
    }

    fn compose_with_caret(&mut self, text: &str, caret: usize) {
        self.with_grid(|grid, window, cx| {
            grid.replace_and_mark_text_in_range(None, text, Some(caret..caret), window, cx);
        });
    }

    fn confirm(&mut self, text: &str) {
        self.with_grid(|grid, window, cx| grid.replace_text_in_range(None, text, window, cx));
    }

    fn accepts_text_input(&mut self) -> bool {
        self.with_grid(|grid, window, cx| grid.accepts_text_input(window, cx))
    }

    fn next_frame(&mut self) {
        self.cx.update(|window, cx| window.simulate_next_frame(cx));
        self.cx.run_until_parked();
    }

    fn shown(&mut self) -> String {
        self.with_grid(|grid, _, cx| grid.shown_page(cx).snapshot())
    }

    fn bounds_of(&mut self, range: Range<usize>, grid_bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        self.with_grid(|grid, window, cx| grid.bounds_for_range(range, grid_bounds, window, cx))
            .expect("the input method is told where the text is")
    }
}

fn site_with_a_page() -> FakeServer {
    site_sending(&[(0, CURSOR_AT_ROW_4_COLUMN_10)])
}

fn rectangle(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    bounds(point(px(x), px(y)), size(px(width), px(height)))
}

#[gpui::test]
fn confirmed_text_reaches_the_site_as_big5_uao(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    client.compose("ㄓㄨㄥ");
    client.compose("中文");
    client.confirm("中文");
    client.cx.simulate_keystrokes("enter");
    let upstream = site.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(upstream, b"\xa4\xa4\xa4\xe5\r");
}

#[gpui::test]
fn the_grid_turns_the_input_method_on(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    assert!(client.accepts_text_input());
}

#[gpui::test]
fn text_being_composed_is_shown_at_the_cursor_and_not_sent(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    let page = client.shown();

    client.compose("ㄋㄧ");
    assert_eq!(
        client.shown(),
        "cursor 4,14\n\
         04 text    |          ㄋㄧ|\n\
         04 fg      |wwwwwwwwwwWWWW|\n\
         04 bg      |kkkkkkkkkkbbbb|\n"
    );
    assert!(client.with_grid(|grid, window, cx| grid.marked_text_range(window, cx)) == Some(0..2));
    client.compose("你a");
    assert!(client.shown().contains("04 text    |          你a|"));
    client.compose("");
    assert_eq!(client.shown(), page);
    assert_eq!(
        client.with_grid(|grid, window, cx| grid.marked_text_range(window, cx)),
        None
    );

    client.compose("你");
    client.confirm("你");
    assert_eq!(client.shown(), page);
    assert_eq!(client.page(), page);
    let upstream = site.wait_for_upstream(|bytes| bytes.len() >= 2, TIMEOUT);
    assert_eq!(upstream, b"\xa7\x41");
}

#[gpui::test]
fn the_input_method_is_told_the_length_of_the_composition_in_utf_16(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    client.compose("𠮷a");
    assert_eq!(
        client.with_grid(|grid, window, cx| grid.marked_text_range(window, cx)),
        Some(0..3)
    );
}

#[gpui::test]
fn a_composition_that_would_pass_the_right_edge_moves_left(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"\x1b[5;11H"), (50, b"\x1b[24;78H")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_until("last row", |client| {
        client.page().starts_with("cursor 23,77")
    });

    client.compose("中文字");
    let shown = client.shown();
    let text = shown
        .lines()
        .find(|line| line.starts_with("23 text"))
        .unwrap();
    assert_eq!(text, format!("23 text    |{}中文字|", " ".repeat(74)));
    let last_column = rectangle(770.5, 495.0, 9.5, 21.0);
    assert_eq!(client.bounds_of(3..3, PAINTED_GRID), last_column);

    client.compose(&format!("{}尾", "長".repeat(45)));
    assert!(client.shown().contains(&format!("|{}尾|", "長".repeat(39))));
}

const PAINTED_GRID: Bounds<Pixels> = Bounds {
    origin: point(px(20.0), px(12.0)),
    size: size(px(760.0), px(504.0)),
};

#[gpui::test]
fn the_input_method_is_told_where_the_cursor_is_on_the_painted_grid(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    let selected = client
        .with_grid(|grid, window, cx| grid.selected_text_range(false, window, cx))
        .unwrap();
    assert_eq!(selected.range, 0..0);
    assert_eq!(
        client.bounds_of(0..0, PAINTED_GRID),
        rectangle(115.0, 96.0, 9.5, 21.0)
    );
    assert_eq!(
        client.bounds_of(0..0, rectangle(80.0, 60.0, 800.0, 528.0)),
        rectangle(180.0, 148.0, 10.0, 22.0)
    );

    client.compose_with_caret("中a文", 2);
    let selected = client
        .with_grid(|grid, window, cx| grid.selected_text_range(false, window, cx))
        .unwrap();
    assert_eq!(selected.range, 2..2);
    assert_eq!(
        client.bounds_of(2..2, PAINTED_GRID),
        rectangle(143.5, 96.0, 9.5, 21.0)
    );
    assert!(client.shown().starts_with("cursor 4,13\n"));
}

#[gpui::test]
fn a_page_arriving_during_composition_takes_the_composition_along(cx: &mut TestAppContext) {
    let site = site_sending(&[
        (0, CURSOR_AT_ROW_4_COLUMN_10),
        (LONG_ENOUGH_TO_COMPOSE, b"\x1b[2J\x1b[9;1Hnew \x1b[8;1H"),
    ]);
    let mut client = Client::on_a_page(&site, cx);
    client.compose("ㄋ");
    client.wait_for_page_with("new");
    let shown = client.shown();
    assert!(
        shown.starts_with("cursor 7,2\n07 text    |ㄋ|\n"),
        "{shown}"
    );
    assert!(shown.contains("08 text    |new|"), "{shown}");
}

#[gpui::test]
fn characters_that_cannot_be_sent_are_named_in_the_window(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    client.confirm("好😀");
    assert!(client.cx.debug_bounds(NOT_SENT_NOTICE).is_some());
    let unsent = client.with_grid(|grid, _, _| grid.not_sent_notice());
    assert_eq!(unsent.as_deref(), Some("Big5-UAO 沒有這些字，沒有送出：😀"));

    client.confirm("的");
    assert!(client.cx.debug_bounds(NOT_SENT_NOTICE).is_none());
    let upstream = site.wait_for_upstream(|bytes| bytes.len() >= 4, TIMEOUT);
    assert_eq!(upstream, b"\xa6\x6e\xaa\xba");
}

#[gpui::test]
fn the_not_sent_notice_goes_away_with_the_next_key_or_a_reconnect(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    for key in ["enter", "up", "ctrl-a", "a"] {
        client.confirm("😀");
        assert!(client.cx.debug_bounds(NOT_SENT_NOTICE).is_some());
        client.cx.simulate_keystrokes(key);
        assert!(
            client.cx.debug_bounds(NOT_SENT_NOTICE).is_none(),
            "after {key}"
        );
    }
    client.confirm("😀");
    client.click_reconnect();
    client.cx.run_until_parked();
    assert!(client.cx.debug_bounds(NOT_SENT_NOTICE).is_none());
}

#[gpui::test]
fn keys_the_input_method_lets_through_while_composing_are_not_sent(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    client
        .cx
        .write_to_clipboard(ClipboardItem::new_string("pasted".to_owned()));
    client.compose("ㄋ");
    client
        .cx
        .simulate_keystrokes("enter up escape backspace tab ctrl-x a 1 ctrl-shift-v");
    assert!(client.shown().contains("ㄋ"));
    client.confirm("你");
    client.cx.simulate_keystrokes("ctrl-x");
    let upstream = site.wait_for_upstream(|bytes| bytes.ends_with(b"\x18"), TIMEOUT);
    assert_eq!(upstream, b"\xa7\x41\x18");
}

#[gpui::test]
fn reconnecting_drops_the_composition(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    client.compose("你好");
    client.click_reconnect();
    assert!(!client.shown().contains("你好"));

    assert!(!client.accepts_text_input());
    client.next_frame();
    assert!(!client.accepts_text_input());
    client.wait_for_status(ConnectionStatus::Connected);
    client.confirm("你好");
    client.next_frame();
    assert!(client.accepts_text_input());

    client.compose("好");
    client.confirm("好");
    client.cx.simulate_keystrokes("enter");
    let upstream = site.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(upstream, b"\xa6\x6e\r");
    assert_eq!(site.connection_count(), 2);
}

#[gpui::test]
fn text_confirmed_without_a_connection_is_never_sent(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    client.compose("你");
    client.confirm("你");
    client.click_reconnect();
    client.wait_for_status(ConnectionStatus::Connected);
    client.cx.simulate_keystrokes("enter");
    let upstream = site.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(upstream, b"\r");
}

#[gpui::test]
fn composition_disappears_when_the_grid_loses_focus(cx: &mut TestAppContext) {
    let site = site_with_a_page();
    let mut client = Client::on_a_page(&site, cx);
    let page = client.shown();
    client.compose("ㄋ");
    client.cx.update(|window, cx| window.blur(cx));
    client.cx.run_until_parked();
    assert_eq!(client.shown(), page);

    assert!(!client.accepts_text_input());
    client.confirm("ㄋ");
    client.next_frame();
    assert!(!client.accepts_text_input());
    client.next_frame();
    assert!(client.accepts_text_input());
    let grid = client
        .live
        .read_with(client.cx, |live, _| live.grid().clone());
    client.cx.update(|window, cx| {
        let focus = grid.focus_handle(cx);
        window.focus(&focus, cx);
    });
    client.cx.simulate_keystrokes("enter");
    let upstream = site.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(upstream, b"\r");
}
