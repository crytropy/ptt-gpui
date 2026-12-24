use bbs_app::close_prompt::{CLOSE_BUTTON, KEEP_OPEN_BUTTON, PROMPT};

use super::*;

impl Client<'_> {
    fn close_the_window(&mut self) -> bool {
        let closed = self.cx.simulate_close();
        self.cx.run_until_parked();
        closed
    }

    fn window_is_open(&mut self) -> bool {
        self.cx.run_until_parked();
        !self.cx.windows().is_empty()
    }
}

#[gpui::test]
fn closing_while_connected_asks_first(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);

    assert!(!client.close_the_window());
    assert!(client.shows(PROMPT));
    assert!(client.window_is_open());
}

#[gpui::test]
fn closing_while_connecting_asks_first(cx: &mut TestAppContext) {
    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = Client::open(
        ConnectOptions::new(endpoint_at(silent_site.local_addr().unwrap())),
        cx,
    );
    assert_eq!(client.status(), ConnectionStatus::Connecting);

    assert!(!client.close_the_window());
    assert!(client.shows(PROMPT));
}

#[gpui::test]
fn agreeing_to_close_closes_the_window(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client.close_the_window();

    client.click(CLOSE_BUTTON);

    assert!(!client.window_is_open());
}

#[gpui::test]
fn keeping_the_window_open_keeps_the_connection(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client.close_the_window();

    client.click(KEEP_OPEN_BUTTON);

    assert!(!client.shows(PROMPT));
    assert!(client.window_is_open());
    assert_eq!(client.status(), ConnectionStatus::Connected);
}

#[gpui::test]
fn closing_again_after_keeping_the_window_open_asks_again(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client.close_the_window();
    client.click(KEEP_OPEN_BUTTON);

    assert!(!client.close_the_window());

    assert!(client.shows(PROMPT));
}

#[gpui::test]
fn escape_keeps_the_window_open_and_closing_again_asks_again(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client.close_the_window();

    client.press("escape");
    client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);

    assert!(client.window_is_open());
    assert!(!client.shows(PROMPT));
    client.cx.simulate_input("x");
    site.wait_for_upstream(|bytes| bytes == b"x", TIMEOUT);
    assert!(!client.close_the_window());
    assert!(client.shows(PROMPT));
}

#[gpui::test]
fn enter_closes_the_window_only_after_moving_to_that_button(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client.close_the_window();

    client.press("enter");
    client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);

    assert!(client.window_is_open());
    assert!(!client.shows(PROMPT));
    client.cx.simulate_input("x");
    site.wait_for_upstream(|bytes| bytes == b"x", TIMEOUT);

    client.close_the_window();
    for key in ["tab", "enter"] {
        client.press(key);
    }

    assert!(!client.window_is_open());
}

#[gpui::test]
fn closing_twice_asks_once(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client.close_the_window();
    client.close_the_window();

    client.click(KEEP_OPEN_BUTTON);

    assert!(!client.shows(PROMPT));
}

#[gpui::test]
fn closing_after_a_hang_up_does_not_ask(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("hello");
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);

    assert!(client.close_the_window());
    assert!(!client.shows(PROMPT));
}

#[gpui::test]
fn closing_when_the_site_is_unreachable_does_not_ask(cx: &mut TestAppContext) {
    let nobody_listens_here = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut client = Client::open(ConnectOptions::new(endpoint_at(nobody_listens_here)), cx);
    client.wait_for_status(ConnectionStatus::Unreachable);

    assert!(client.close_the_window());
}

#[gpui::test]
fn closing_a_window_behind_others_brings_the_question_to_the_front_each_time(
    cx: &mut TestAppContext,
) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client.cx.update(|window, _| window.activate_window());
    client.cx.run_until_parked();

    for _ in 0..2 {
        client.cx.deactivate_window();
        assert!(!client.cx.update(|window, _| window.is_window_active()));

        assert!(!client.close_the_window());

        assert!(client.shows(PROMPT));
        assert!(client.cx.update(|window, _| window.is_window_active()));
    }
}
