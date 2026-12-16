use std::cell::Cell;
use std::process::exit;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bbs_app::bundled_font;
use bbs_app::grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH};
use bbs_app::live_window::LiveWindow;
use bbs_app::session::{ConnectionStatus, Session};
use bbs_net::ConnectOptions;
use bbs_net::recording::Recording;
use bbs_net::test_support::{FakeServer, RecordedPage, login_recording};
use bbs_screen::ScreenModel;
use gpui::{
    App, AppContext, AsyncApp, Bounds, Entity, Focusable, Render, Window, WindowBounds,
    WindowOptions, point, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::Ime::ImmGetContext;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MAPVK_VK_TO_VSC, MapVirtualKeyW, SetKeyboardState, VIRTUAL_KEY, VK_A, VK_BACK, VK_CONTROL,
    VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_Q, VK_RETURN,
    VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP, VK_V, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SendMessageW, WM_KEYDOWN, WM_KEYUP, WM_PAINT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

const TICK: Duration = Duration::from_millis(1);
const LONG_ENOUGH_TO_HANDLE_A_KEY: Duration = Duration::from_millis(50);
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
const WHOLE_TEST_TIMEOUT: Duration = Duration::from_secs(120);
const KEYS_PER_MEASUREMENT: usize = 300;
const SLOWEST_ACCEPTED: Duration = Duration::from_millis(16);

pub fn run() {
    std::thread::spawn(|| {
        std::thread::sleep(WHOLE_TEST_TIMEOUT);
        eprintln!("FAILED: still running after {WHOLE_TEST_TIMEOUT:?}");
        exit(1);
    });
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        bundled_font::install(cx).expect("the bundled font loads");
        cx.spawn(async move |cx| {
            keys_reach_the_site(cx).await;
            let is_fast_enough = measure_latency(cx).await;
            exit(if is_fast_enough { 0 } else { 1 });
        })
        .detach();
    });
    eprintln!("FAILED: the event loop ended before the test did");
    exit(1);
}

struct HiddenWindow(HWND);

impl HiddenWindow {
    async fn open<V: Render>(
        cx: &mut AsyncApp,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        let options = WindowOptions {
            show: false,
            focus: false,
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
            })),
            ..Default::default()
        };
        let (gpui, _) = cx
            .update(|cx| gpui_kit::open_window(options, cx, build))
            .await
            .expect("a hidden window opens");
        let win32 = cx
            .update_window(gpui, |_, window, cx| {
                window.draw(cx).clear(cx);
                win32_handle(window)
            })
            .expect("the window is still open");
        Self(win32)
    }

    fn post(&self, key: VIRTUAL_KEY, held: &[VIRTUAL_KEY]) {
        let mut keyboard = [0; 256];
        for held in held {
            keyboard[usize::from(held.0)] = 0x80;
        }
        let with_alt = held.contains(&VK_MENU);
        let (down, up) = if with_alt {
            (WM_SYSKEYDOWN, WM_SYSKEYUP)
        } else {
            (WM_KEYDOWN, WM_KEYUP)
        };
        let is_extended = matches!(
            key,
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT
        );
        unsafe {
            SetKeyboardState(&keyboard).unwrap();
            let scan_code = MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC);
            let pressed =
                1 | scan_code << 16 | u32::from(is_extended) << 24 | u32::from(with_alt) << 29;
            let released = pressed | 0b11 << 30;
            for (message, details) in [(down, pressed), (up, released)] {
                PostMessageW(
                    Some(self.0),
                    message,
                    WPARAM(usize::from(key.0)),
                    LPARAM(details as isize),
                )
                .unwrap();
            }
        }
    }
}

fn win32_handle(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).unwrap().as_raw() {
        RawWindowHandle::Win32(handle) => HWND(handle.hwnd.get() as *mut _),
        other => panic!("not a Win32 window: {other:?}"),
    }
}

async fn wait_until(what: &str, cx: &mut AsyncApp, done: impl Fn(&mut AsyncApp) -> bool) {
    let deadline = Instant::now() + STEP_TIMEOUT;
    while !done(cx) {
        assert!(Instant::now() < deadline, "no {what}");
        cx.background_executor().timer(TICK).await;
    }
}

async fn connected_session(site: &FakeServer, cx: &mut AsyncApp) -> Entity<Session> {
    let session = cx.new(|cx| Session::start(ConnectOptions::new(site.endpoint()), cx));
    wait_until("connection", cx, |cx| {
        session.read_with(cx, |session, _| session.status()) == ConnectionStatus::Connected
    })
    .await;
    session
}

async fn keys_reach_the_site(cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let session = connected_session(&site, cx).await;
    let window = HiddenWindow::open(cx, |window, cx| {
        cx.new(|cx| LiveWindow::new(session, window, cx))
    })
    .await;

    let mut keys: Vec<(VIRTUAL_KEY, Vec<VIRTUAL_KEY>, Vec<u8>)> = vec![
        (VK_UP, vec![], b"\x1b[A".to_vec()),
        (VK_DOWN, vec![], b"\x1b[B".to_vec()),
        (VK_RIGHT, vec![], b"\x1b[C".to_vec()),
        (VK_LEFT, vec![], b"\x1b[D".to_vec()),
        (VK_HOME, vec![], b"\x1b[1~".to_vec()),
        (VK_END, vec![], b"\x1b[4~".to_vec()),
        (VK_PRIOR, vec![], b"\x1b[5~".to_vec()),
        (VK_NEXT, vec![], b"\x1b[6~".to_vec()),
        (VK_RETURN, vec![], b"\r".to_vec()),
        (VK_ESCAPE, vec![], b"\x1b".to_vec()),
        (VK_BACK, vec![], b"\x08".to_vec()),
        (VK_TAB, vec![], b"\t".to_vec()),
        (VK_TAB, vec![VK_SHIFT], b"\x1b[Z".to_vec()),
        (VK_SPACE, vec![], b" ".to_vec()),
    ];
    for (offset, letter) in (VK_A.0..=VK_Z.0).zip(b'a'..) {
        let key = VIRTUAL_KEY(offset);
        keys.push((key, vec![], vec![letter]));
        keys.push((key, vec![VK_SHIFT], vec![letter.to_ascii_uppercase()]));
        keys.push((key, vec![VK_CONTROL], vec![letter - b'a' + 1]));
    }

    let mut expected = Vec::new();
    for (key, held, bytes) in &keys {
        window.post(*key, held);
        expected.extend(bytes);
        wait_until(&format!("{bytes:?}"), cx, |_| {
            site.upstream().len() >= expected.len()
        })
        .await;
        assert_eq!(site.upstream(), expected, "after {key:?} with {held:?}");
    }

    for (key, held) in [
        (VK_A, vec![VK_MENU]),
        (VK_A, vec![VK_CONTROL, VK_MENU]),
        (VK_V, vec![VK_CONTROL, VK_SHIFT]),
        (VK_RETURN, vec![VK_CONTROL]),
        (VK_BACK, vec![VK_CONTROL]),
    ] {
        window.post(key, &held);
        cx.background_executor()
            .timer(LONG_ENOUGH_TO_HANDLE_A_KEY)
            .await;
        window.post(VK_Q, &[]);
        expected.push(b'q');
        wait_until("q", cx, |_| site.upstream().len() >= expected.len()).await;
        assert_eq!(site.upstream(), expected, "{key:?} with {held:?} was sent");
    }

    unsafe { SendMessageW(window.0, WM_PAINT, None, None) };
    let input_method = unsafe { ImmGetContext(window.0) };
    assert!(input_method.is_invalid(), "the input method is still on");

    println!("{} keys sent the right bytes", keys.len());
}

fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    sorted[(sorted.len() - 1) * percent / 100]
}

fn two_pages() -> [ScreenModel; 2] {
    let recording = login_recording();
    [RecordedPage::MAIN_MENU, RecordedPage::BOARD_LIST].map(|page| {
        let mut filter = bbs_net::telnet::TelnetFilter::new();
        let mut decoder = bbs_codec::Decoder::new();
        let mut model = ScreenModel::new();
        for chunk in recording.chunks_until(page.at) {
            for event in decoder.decode(&filter.feed(&chunk.bytes).downstream_data) {
                model.apply(event);
            }
        }
        model
    })
}

async fn measure_latency(cx: &mut AsyncApp) -> bool {
    let site = FakeServer::start(Recording::default());
    let session = connected_session(&site, cx).await;
    let pages = two_pages();
    let model = cx.new(|_| pages[0].clone());
    let handed_over = Rc::new(Cell::new(None));
    let window = {
        let (model, handed_over) = (model.clone(), handed_over.clone());
        HiddenWindow::open(cx, move |window, cx| {
            let grid = cx.new(|cx| {
                GridView::new(model, cx).on_typed(move |bytes, cx| {
                    session.update(cx, |session, _| session.send(bytes));
                    handed_over.set(Some(Instant::now()));
                })
            });
            window.focus(&grid.focus_handle(cx), cx);
            grid
        })
        .await
    };

    let mut is_fast_enough = true;
    for (key, key_name) in [(VK_A, "a character"), (VK_DOWN, "an arrow key")] {
        for (redraws, situation) in [(false, "nothing to draw"), (true, "a new page to draw")] {
            let mut latencies = Vec::new();
            for round in 0..KEYS_PER_MEASUREMENT {
                if redraws {
                    model.update(cx, |model, cx| {
                        *model = pages[round % 2].clone();
                        cx.notify();
                    });
                }
                let pressed = Instant::now();
                window.post(key, &[]);
                wait_until(key_name, cx, |_| handed_over.get().is_some()).await;
                latencies.push(handed_over.take().unwrap() - pressed);
            }
            let (slowest_round, slowest) = latencies
                .iter()
                .copied()
                .enumerate()
                .max_by_key(|(_, latency)| *latency)
                .unwrap();
            latencies.sort();
            println!(
                "key message to bytes handed to the connection, {key_name}, {situation}: median {:?}, 99% {:?}, slowest {slowest:?} (key {} of {KEYS_PER_MEASUREMENT})",
                percentile(&latencies, 50),
                percentile(&latencies, 99),
                slowest_round + 1,
            );
            if percentile(&latencies, 99) > SLOWEST_ACCEPTED {
                eprintln!("FAILED: slower than {SLOWEST_ACCEPTED:?}");
                is_fast_enough = false;
            }
        }
    }
    is_fast_enough
}
