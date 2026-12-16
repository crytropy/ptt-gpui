use std::cell::Cell;
use std::net::SocketAddr;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bbs_app::live_window::{LiveWindow, RECONNECT_BUTTON};
use bbs_app::session::{ConnectionStatus, Session};
use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::FakeServer;
use bbs_net::{ConnectOptions, Endpoint};
use gpui::{
    AnyView, AppContext, Context, Entity, IntoElement, Modifiers, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div,
};

const TIMEOUT: Duration = Duration::from_secs(10);
const LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY: Duration = Duration::from_millis(700);
const IAC: u8 = 255;
const DO: u8 = 253;
const NAWS: u8 = 31;

const LOGIN: Duration = Duration::from_millis(5316);
const LOGIN_PAGE: &str = include_str!("../../bbs-net/tests/snapshots/ptt-login/login.txt");
const MAIN_MENU: Duration = Duration::from_millis(13260);
const MAIN_MENU_PAGE: &str = include_str!("../../bbs-net/tests/snapshots/ptt-login/main-menu.txt");

struct CountsRenders {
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
    session: Entity<Session>,
    renders: Rc<Cell<usize>>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Client<'a> {
    fn open(options: ConnectOptions, cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        let session = cx.new(|cx| Session::start(options, cx));
        let renders = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let (session, renders) = (session.clone(), renders.clone());
            move |_, cx| CountsRenders {
                content: cx.new(|cx| LiveWindow::new(session, cx)).into(),
                renders,
            }
        });
        Self {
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

    fn keep_running_for(&mut self, duration: Duration) {
        let end = Instant::now() + duration;
        while Instant::now() < end {
            self.cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn click_reconnect(&mut self) {
        self.cx.run_until_parked();
        let button = self
            .cx
            .debug_bounds(RECONNECT_BUTTON)
            .expect("the status bar offers to reconnect");
        self.cx.simulate_click(button.center(), Modifiers::none());
    }

    fn offers_to_reconnect(&mut self) -> bool {
        self.cx.run_until_parked();
        self.cx.debug_bounds(RECONNECT_BUTTON).is_some()
    }
}

fn site_sending(chunks: &[(u64, &[u8])]) -> FakeServer {
    FakeServer::start(Recording {
        chunks: chunks
            .iter()
            .map(|(milliseconds, bytes)| Chunk {
                at: Duration::from_millis(*milliseconds),
                bytes: bytes.to_vec(),
            })
            .collect(),
    })
}

fn site_at(address: SocketAddr) -> Endpoint {
    Endpoint::insecure_for_tests(&format!("ws://{address}/bbs"), Endpoint::ptt().origin())
}

fn recorded_login() -> Recording {
    Recording::parse(include_str!("../../../recordings/ptt-login.masked.rec")).unwrap()
}

#[gpui::test]
fn the_grid_shows_each_page_as_it_is_replayed(cx: &mut TestAppContext) {
    let chunks = recorded_login()
        .chunks
        .into_iter()
        .take_while(|chunk| chunk.at <= MAIN_MENU)
        .map(|chunk| Chunk {
            at: if chunk.at <= LOGIN {
                Duration::ZERO
            } else {
                Duration::from_millis(500)
            },
            ..chunk
        })
        .collect();
    let site = FakeServer::start(Recording { chunks });
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_until("login page", |client| client.page() == LOGIN_PAGE);
    client.wait_until("main menu", |client| client.page() == MAIN_MENU_PAGE);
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
    assert!(!client.offers_to_reconnect());
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    assert!(client.offers_to_reconnect());
    assert!(client.page().contains("last page"));
}

#[gpui::test]
fn an_unreachable_site_is_shown(cx: &mut TestAppContext) {
    let nobody_listens_here = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut client = Client::open(ConnectOptions::new(site_at(nobody_listens_here)), cx);
    client.wait_for_status(ConnectionStatus::Unreachable);
    assert!(client.offers_to_reconnect());
}

#[gpui::test]
fn a_site_that_never_answers_is_given_up(cx: &mut TestAppContext) {
    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let options = ConnectOptions::new(site_at(silent_site.local_addr().unwrap()))
        .connect_timeout(Duration::from_millis(500));
    let mut client = Client::open(options, cx);
    assert_eq!(client.status(), ConnectionStatus::Connecting);
    assert!(!client.offers_to_reconnect());
    client.wait_for_status(ConnectionStatus::Unreachable);
    assert!(client.offers_to_reconnect());
}

#[gpui::test]
fn clicking_reconnect_starts_over_on_an_empty_grid(cx: &mut TestAppContext) {
    let leftovers = b"\x1b[5;10r\x1b[31m\x1b[24;70Hold \xa4";
    let site = site_sending(&[(0, b"hello\x1b[24;70H"), (0, leftovers)]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("old");
    let first_visit = client.page();
    site.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);

    client.click_reconnect();
    client.wait_until("second connection", |_| site.connection_count() == 2);
    client.wait_for_page_with("old");
    assert_eq!(client.page(), first_visit);
    assert_eq!(client.status(), ConnectionStatus::Connected);
    assert!(!client.offers_to_reconnect());
}

#[gpui::test]
fn reconnecting_is_ignored_while_a_connection_is_open(cx: &mut TestAppContext) {
    let site = site_sending(&[(0, b"hello")]);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("hello");
    client
        .session
        .update(client.cx, |session, cx| session.reconnect(cx));
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    assert_eq!(client.status(), ConnectionStatus::Connected);
    assert_eq!(site.connection_count(), 1);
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
    let session = cx.new(|cx| Session::start(ConnectOptions::new(site.endpoint()), cx));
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
