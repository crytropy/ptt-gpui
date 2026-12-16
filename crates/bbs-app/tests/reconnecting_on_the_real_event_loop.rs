use std::cell::Cell;
use std::net::{SocketAddr, TcpListener};
use std::process::exit;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bbs_app::bundled_font;
use bbs_app::live_window::LiveWindow;
use bbs_app::session::{ConnectionStatus, Session};
use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::FakeServer;
use bbs_net::{ConnectOptions, Endpoint};
use gpui::{
    AnyWindowHandle, AppContext, Application, AsyncApp, Bounds, Entity, WindowBounds,
    WindowOptions, point, px, size,
};

const ROUNDS: usize = 50;
const TICK: Duration = Duration::from_millis(5);
const LONGEST_ACCEPTABLE_FREEZE: Duration = Duration::from_millis(500);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const STEP_TIMEOUT: Duration = Duration::from_secs(20);
const WHOLE_TEST_TIMEOUT: Duration = Duration::from_secs(240);
const LOGIN: Duration = Duration::from_millis(5316);
const LOGIN_PAGE: &str = include_str!("../../bbs-net/tests/snapshots/ptt-login/login.txt");

#[cfg(windows)]
fn application() -> Application {
    gpui_kit::application()
}

#[cfg(not(windows))]
fn application() -> Application {
    gpui_kit::platform::headless()
}

fn login_page() -> Recording {
    let recording =
        Recording::parse(include_str!("../../../recordings/ptt-login.masked.rec")).unwrap();
    Recording {
        chunks: recording
            .chunks
            .into_iter()
            .take_while(|chunk| chunk.at <= LOGIN)
            .map(|chunk| Chunk {
                at: Duration::ZERO,
                ..chunk
            })
            .collect(),
    }
}

fn site_at(address: SocketAddr) -> ConnectOptions {
    let endpoint =
        Endpoint::insecure_for_tests(&format!("ws://{address}/bbs"), Endpoint::ptt().origin());
    ConnectOptions::new(endpoint).connect_timeout(CONNECT_TIMEOUT)
}

fn watch_for_freezes(cx: &AsyncApp) -> Rc<Cell<Duration>> {
    let longest = Rc::new(Cell::new(Duration::ZERO));
    let seen = longest.clone();
    cx.spawn(async move |cx| {
        let mut last = Instant::now();
        loop {
            cx.background_executor().timer(TICK).await;
            seen.set(seen.get().max(last.elapsed()));
            last = Instant::now();
        }
    })
    .detach();
    longest
}

fn fail_if_the_event_loop_hangs() {
    std::thread::spawn(|| {
        std::thread::sleep(WHOLE_TEST_TIMEOUT);
        eprintln!("FAILED: still running after {WHOLE_TEST_TIMEOUT:?}");
        exit(1);
    });
}

async fn open_hidden_window(
    options: ConnectOptions,
    cx: &mut AsyncApp,
) -> (Entity<Session>, AnyWindowHandle) {
    let session = cx.new(|cx| Session::start(options, cx));
    let window_options = WindowOptions {
        show: false,
        focus: false,
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(960.0), px(720.0)),
        })),
        ..Default::default()
    };
    let shown = session.clone();
    let (window, _) = cx
        .update(|cx| {
            gpui_kit::open_window(window_options, cx, |_, cx| {
                cx.new(|cx| LiveWindow::new(shown, cx))
            })
        })
        .await
        .expect("a hidden window opens");
    (session, window)
}

async fn draw_until(
    what: &str,
    session: &Entity<Session>,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
    done: impl Fn(ConnectionStatus, &str) -> bool,
) {
    let deadline = Instant::now() + STEP_TIMEOUT;
    loop {
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .expect("the window is still open");
        let (status, page) = session.read_with(cx, |session, cx| {
            (session.status(), session.model().read(cx).snapshot())
        });
        if done(status, &page) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "no {what}; the connection is {status:?} and the page is\n{page}"
        );
        cx.background_executor().timer(TICK).await;
    }
}

async fn reconnect_again_and_again(cx: &mut AsyncApp) -> Duration {
    let site = FakeServer::start(login_page());
    let (session, window) = open_hidden_window(ConnectOptions::new(site.endpoint()), cx).await;
    let mut longest_freeze_once_open = None;
    for round in 1..=ROUNDS {
        draw_until("login page", &session, window, cx, |status, page| {
            status == ConnectionStatus::Connected && page == LOGIN_PAGE
        })
        .await;
        assert_eq!(site.connection_count(), round);
        longest_freeze_once_open.get_or_insert_with(|| watch_for_freezes(cx));
        site.hang_up();
        draw_until("hang-up", &session, window, cx, |status, _| {
            status == ConnectionStatus::Disconnected
        })
        .await;
        if round < ROUNDS {
            session.update(cx, |session, cx| session.reconnect(cx));
        }
    }
    longest_freeze_once_open.unwrap_or_default().get()
}

async fn give_up_twice_on(options: ConnectOptions, cx: &mut AsyncApp) -> Duration {
    let (session, window) = open_hidden_window(options, cx).await;
    let gave_up = |status, _: &str| status == ConnectionStatus::Unreachable;
    draw_until("first failure", &session, window, cx, gave_up).await;
    let longest_freeze_once_open = watch_for_freezes(cx);
    session.update(cx, |session, cx| session.reconnect(cx));
    assert_eq!(
        session.read_with(cx, |session, _| session.status()),
        ConnectionStatus::Connecting
    );
    draw_until("second failure", &session, window, cx, gave_up).await;
    longest_freeze_once_open.get()
}

fn main() {
    fail_if_the_event_loop_hangs();
    application().run(|cx| {
        gpui_kit::init(cx);
        bundled_font::install(cx).expect("the bundled font loads");
        cx.spawn(async move |cx| {
            let started = Instant::now();
            let silent_site = TcpListener::bind("127.0.0.1:0").unwrap();
            let closed_port = TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap();

            let reconnecting = reconnect_again_and_again(cx).await;
            let silent = give_up_twice_on(site_at(silent_site.local_addr().unwrap()), cx).await;
            let closed = give_up_twice_on(site_at(closed_port), cx).await;

            println!(
                "{ROUNDS} connections, a silent site and a closed port in {:?}; longest event loop pauses: {reconnecting:?}, {silent:?}, {closed:?}",
                started.elapsed()
            );
            if reconnecting.max(silent).max(closed) > LONGEST_ACCEPTABLE_FREEZE {
                eprintln!("FAILED: longer than {LONGEST_ACCEPTABLE_FREEZE:?}");
                exit(1);
            }
            exit(0);
        })
        .detach();
    });
    eprintln!("FAILED: the event loop ended before the test did");
    exit(1);
}
