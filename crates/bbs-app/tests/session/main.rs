mod closing;
mod input_method;
mod keyboard;
mod logging_in;
mod over_ssh;
mod pasting;
mod saved_password;
mod scrolling;
mod selecting;
mod typing_trial;

use std::cell::Cell;
use std::io::Read;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bbs_app::destination::Destination;
use bbs_app::grid_view::GridView;
use bbs_app::live_window::{LiveWindow, RECONNECT_BUTTON};
use bbs_app::mouse_selection;
use bbs_app::session::{ConnectionStatus, Session};
use bbs_app::site::Site;
use bbs_codec::Decoder;
use bbs_net::ConnectOptions;
use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::{FakeServer, RecordedPage, endpoint_at, login_recording};
use bbs_screen::ScreenModel;
use gpui::{
    AnyView, AppContext, Context, Entity, EntityInputHandler, IntoElement, KeyDownEvent,
    KeyUpEvent, Keystroke, Modifiers, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div,
};
use gpui_kit::base::Root;

const TIMEOUT: Duration = Duration::from_secs(10);
const LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY: Duration = Duration::from_millis(700);
const LONG_ENOUGH_FOR_LATE_BYTES_TO_SHOW: u64 = 300;
const LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE: Duration = Duration::from_secs(1);
const WHILE_A_DIALOG_IS_STILL_LEAVING: Duration = Duration::from_millis(100);
const IAC: u8 = 255;
const DO: u8 = 253;
const NAWS: u8 = 31;

struct CountsRenders {
    live: Entity<LiveWindow>,
    content: AnyView,
    renders: Rc<Cell<usize>>,
}

impl Render for CountsRenders {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div().size_full().child(self.content.clone())
    }
}

struct Client<'a> {
    live: Entity<LiveWindow>,
    session: Entity<Session>,
    renders: Rc<Cell<usize>>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Client<'a> {
    fn open(options: ConnectOptions, cx: &'a mut TestAppContext) -> Self {
        Self::open_at(to(options), cx)
    }

    fn open_at(destination: Destination, cx: &'a mut TestAppContext) -> Self {
        Self::open_prepared(destination, |_, _| {}, cx)
    }

    fn open_prepared(
        destination: Destination,
        prepare: impl FnOnce(&mut LiveWindow, &mut Context<LiveWindow>),
        cx: &'a mut TestAppContext,
    ) -> Self {
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        cx.update(mouse_selection::bind_keys);
        let session = cx.new(|cx| Session::start(destination, cx));
        let renders = Rc::new(Cell::new(0));
        let (window, cx) = cx.add_window_view({
            let (session, renders) = (session.clone(), renders.clone());
            move |window, cx| {
                let live = cx.new(|cx| {
                    let mut live = LiveWindow::new(session, window, cx);
                    prepare(&mut live, cx);
                    live
                });
                CountsRenders {
                    live: live.clone(),
                    content: cx.new(|cx| Root::new(live, window, cx)).into(),
                    renders,
                }
            }
        });
        Self {
            live: window.read_with(cx, |window, _| window.live.clone()),
            session,
            renders,
            cx,
        }
    }

    fn status(&self) -> ConnectionStatus {
        self.session
            .read_with(self.cx, |session, _| session.status())
    }

    fn page(&self) -> String {
        self.session
            .read_with(self.cx, |session, cx| session.model().read(cx).snapshot())
    }

    fn wait_until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            self.cx.run_until_parked();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "no {what}; the connection is {:?} and the page is\n{}",
                self.status(),
                self.page()
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn wait_for_status(&mut self, status: ConnectionStatus) {
        self.wait_until(&format!("{status:?}"), |client| client.status() == status);
    }

    fn wait_for_page_with(&mut self, text: &str) {
        self.wait_until(text, |client| client.page().contains(text));
    }

    fn page_gets(&mut self, bytes: &[u8]) {
        let model = self
            .session
            .read_with(self.cx, |session, _| session.model().clone());
        model.update(self.cx, |model, cx| {
            for event in Decoder::new().decode(bytes) {
                model.apply(event);
            }
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn keep_running_for(&mut self, duration: Duration) {
        let end = Instant::now() + duration;
        while Instant::now() < end {
            self.cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(5));
        }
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

    fn click(&mut self, button: &'static str) {
        self.cx.run_until_parked();
        let place = self.cx.debug_bounds(button).expect(button);
        self.cx.simulate_click(place.center(), Modifiers::none());
        self.cx.run_until_parked();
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

    fn pass(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.cx.run_until_parked();
    }

    fn shows(&mut self, selector: &'static str) -> bool {
        self.cx.run_until_parked();
        self.cx.debug_bounds(selector).is_some()
    }

    fn click_reconnect(&mut self) {
        self.click(RECONNECT_BUTTON);
    }

    fn offers_to_reconnect(&mut self) -> bool {
        self.shows(RECONNECT_BUTTON)
    }
}

fn to(options: ConnectOptions) -> Destination {
    Destination {
        options,
        site: Site::ptt(),
    }
}

fn script(chunks: &[(u64, &[u8])]) -> Recording {
    Recording {
        chunks: chunks
            .iter()
            .map(|(milliseconds, bytes)| Chunk {
                at: Duration::from_millis(*milliseconds),
                bytes: bytes.to_vec(),
            })
            .collect(),
    }
}

fn site_sending(chunks: &[(u64, &[u8])]) -> FakeServer {
    FakeServer::start(script(chunks))
}

fn login_page_at_once() -> Recording {
    Recording {
        chunks: login_recording()
            .chunks_until(RecordedPage::LOGIN.at)
            .map(|chunk| Chunk {
                at: Duration::ZERO,
                bytes: chunk.bytes.clone(),
            })
            .collect(),
    }
}

#[gpui::test]
fn the_grid_shows_each_page_as_it_is_replayed(cx: &mut TestAppContext) {
    let (login, main_menu) = (RecordedPage::LOGIN, RecordedPage::MAIN_MENU);
    let after_the_login_page: Vec<u8> = login_recording()
        .chunks_until(main_menu.at)
        .filter(|chunk| chunk.at > login.at)
        .flat_map(|chunk| chunk.bytes.clone())
        .collect();
    let site = FakeServer::start_answering(login_page_at_once(), move |upstream| match upstream {
        b"x" => after_the_login_page.clone(),
        _ => Vec::new(),
    });
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    let shows = |page: RecordedPage| {
        let expected = page.snapshot();
        move |client: &Client| client.page() == expected
    };
    client.wait_until(login.name, shows(login));
    client.cx.simulate_input("x");
    client.wait_until(main_menu.name, shows(main_menu));
    assert_eq!(client.status(), ConnectionStatus::Connected);
}

#[gpui::test]
fn a_page_that_arrives_later_redraws_the_window(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"first"), (300, b"second")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("first");
    client.keep_running_for(Duration::from_millis(50));
    let before = client.renders.get();
    client.wait_for_page_with("second");
    assert!(client.renders.get() > before);
}

#[gpui::test]
fn a_character_split_between_two_packets_is_put_together(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"\xa4"), (50, b"\xa4")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("中");
}

#[gpui::test]
fn a_hang_up_is_shown_and_leaves_the_last_page_in_place(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"last page")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("last page");
    assert!(client.shows("ws.ptt.cc"));
    assert!(client.shows("已連線"));
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    assert!(client.shows("已斷線"));
    assert!(!client.shows("已連線"));
    assert!(client.offers_to_reconnect());
    assert!(client.page().contains("last page"));
}

#[gpui::test]
fn an_unreachable_site_is_shown(cx: &mut TestAppContext) {
    let nobody_listens_here = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut client = Client::open(ConnectOptions::new(endpoint_at(nobody_listens_here)), cx);
    client.wait_for_status(ConnectionStatus::Unreachable);
    assert!(client.shows("連不上站台"));
    assert!(client.offers_to_reconnect());
}

#[gpui::test]
fn a_site_that_never_answers_is_given_up(cx: &mut TestAppContext) {
    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let options = ConnectOptions::new(endpoint_at(silent_site.local_addr().unwrap()))
        .connect_timeout(Duration::from_millis(500));
    let mut client = Client::open(options, cx);
    assert_eq!(client.status(), ConnectionStatus::Connecting);
    assert!(client.shows("連線中…"));
    assert!(!client.offers_to_reconnect());
    client.wait_for_status(ConnectionStatus::Unreachable);
    assert!(client.offers_to_reconnect());
}

const PAGE_LEAVING_MORE_THAN_TEXT_BEHIND: &[u8] =
    b"old page\x1b[?7l\x1b[5;10r\x1b[31m\x1b[24;70Hold \xa4";

#[gpui::test]
fn clicking_reconnect_starts_over_on_an_empty_grid(cx: &mut TestAppContext) {
    let site = FakeServer::start_with_one_script_per_visit([
        script(&[(0, PAGE_LEAVING_MORE_THAN_TEXT_BEHIND)]),
        login_page_at_once(),
    ]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("old page");
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);

    client.click_reconnect();
    let login_page = RecordedPage::LOGIN.snapshot();
    client.wait_until("login page", |client| client.page() == login_page);
    assert_eq!(client.status(), ConnectionStatus::Connected);
    assert_eq!(site.connection_count(), 2);
}

#[gpui::test]
fn clicking_reconnect_while_connected_leaves_the_old_connection_for_a_new_one(
    cx: &mut TestAppContext,
) {
    let site = FakeServer::start_with_one_script_per_visit([
        script(&[(0, PAGE_LEAVING_MORE_THAN_TEXT_BEHIND)]),
        login_page_at_once(),
    ]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("old page");
    assert_eq!(client.status(), ConnectionStatus::Connected);

    client.click_reconnect();
    let login_page = RecordedPage::LOGIN.snapshot();
    client.wait_until("login page", |client| client.page() == login_page);
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    assert_eq!(client.page(), login_page);
    assert_eq!(client.status(), ConnectionStatus::Connected);
    assert_eq!(site.connection_count(), 2);
}

#[gpui::test]
fn bytes_of_the_old_connection_still_waiting_at_a_reconnect_are_never_shown(
    cx: &mut TestAppContext,
) {
    let site = FakeServer::start_with_one_script_per_visit([
        script(&[(0, b"old page"), (300, b"late")]),
        script(&[(LONG_ENOUGH_FOR_LATE_BYTES_TO_SHOW, b"new page")]),
    ]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("old page");
    std::thread::sleep(Duration::from_millis(600));
    assert!(!client.page().contains("late"));

    client
        .session
        .update(client.cx, |session, cx| session.reconnect(cx));
    let empty_page = ScreenModel::new().snapshot();
    assert_eq!(client.page(), empty_page);
    client.wait_until("new page", |client| {
        let page = client.page();
        assert!(page == empty_page || page.contains("|new page|"), "{page}");
        page != empty_page
    });
}

#[gpui::test]
fn reconnecting_is_ignored_while_already_connecting(cx: &mut TestAppContext) {
    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = endpoint_at(silent_site.local_addr().unwrap());
    let mut client = Client::open(ConnectOptions::new(endpoint), cx);
    client
        .session
        .update(client.cx, |session, cx| session.reconnect(cx));
    let _first_visitor = silent_site.accept().unwrap();
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    assert_eq!(client.status(), ConnectionStatus::Connecting);
    silent_site.set_nonblocking(true).unwrap();
    let nobody_else = silent_site.accept().unwrap_err();
    assert_eq!(nobody_else.kind(), std::io::ErrorKind::WouldBlock);
}

#[gpui::test]
fn nothing_reconnects_by_itself(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("hello");
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    client.cx.executor().advance_clock(Duration::from_secs(600));
    client.cx.run_until_parked();
    assert_eq!(client.status(), ConnectionStatus::Disconnected);
    assert_eq!(site.connection_count(), 1);
}

#[gpui::test]
fn only_telnet_answers_are_sent_without_a_person(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, &[IAC, DO, NAWS]), (10, b"your ID, or guest: ")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("guest");
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    client.cx.executor().advance_clock(Duration::from_secs(600));
    client.keep_running_for(Duration::from_millis(50));
    let will_naws_80_by_24 = [255, 251, 31, 255, 250, 31, 0, 80, 0, 24, 255, 240];
    assert_eq!(site.upstream(), will_naws_80_by_24);
}

#[gpui::test]
fn closing_the_session_hangs_up(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    cx.executor().allow_parking();
    let session = cx.new(|cx| Session::start(to(ConnectOptions::new(site.endpoint())), cx));
    let deadline = Instant::now() + TIMEOUT;
    while session.read_with(cx, |session, _| session.status()) != ConnectionStatus::Connected {
        assert!(Instant::now() < deadline, "never connected");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(session);
    cx.update(|_| {});
    cx.run_until_parked();

    let mut next_visitor = bbs_net::connect(ConnectOptions::new(site.endpoint()));
    bbs_net::test_support::receive_until(
        &mut next_visitor.incoming,
        |bytes| bytes == b"hello",
        TIMEOUT,
    );
}

#[gpui::test]
fn closing_the_session_while_connecting_leaves_at_once(cx: &mut TestAppContext) {
    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = endpoint_at(silent_site.local_addr().unwrap());
    cx.executor().allow_parking();
    let session = cx.new(|cx| Session::start(to(ConnectOptions::new(endpoint)), cx));
    let (mut visitor, _) = silent_site.accept().unwrap();
    drop(session);
    cx.update(|_| {});
    cx.run_until_parked();
    visitor.set_read_timeout(Some(TIMEOUT)).unwrap();
    visitor
        .read_to_end(&mut Vec::new())
        .expect("the visitor leaves");
}
