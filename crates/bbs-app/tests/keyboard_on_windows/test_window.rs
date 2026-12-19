use std::time::{Duration, Instant};

use bbs_app::destination::Destination;
use bbs_app::grid_view::{INITIAL_HEIGHT, INITIAL_WIDTH};
use bbs_app::live_window::LiveWindow;
use bbs_app::session::{ConnectionStatus, Session};
use bbs_app::site::Site;
use bbs_net::ConnectOptions;
use bbs_net::test_support::FakeServer;
use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, Bounds, Entity, Render, Window, WindowBounds,
    WindowOptions, point, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, HIMC, IME_CMODE_ALPHANUMERIC, IME_CMODE_NATIVE, IME_CONVERSION_MODE,
    IME_SENTENCE_MODE, ImmGetCandidateWindow, ImmGetContext, ImmGetConversionStatus,
    ImmGetOpenStatus, ImmReleaseContext, ImmSetConversionStatus,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetFocus, GetKeyboardLayout, HKL, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KLF_NOTELLSHELL,
    KLF_SETFORPROCESS, LoadKeyboardLayoutW, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput,
    SetKeyboardState, UnloadKeyboardLayout, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_END,
    VK_HOME, VK_LCONTROL, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_RMENU, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, PostMessageW, SetForegroundWindow, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};
use windows::core::w;

pub const BURSTS: usize = 40;
const TASKS_QUEUED_PER_BURST: usize = 20;
const ONE_TASK: Duration = Duration::from_millis(3);
const TICK: Duration = Duration::from_millis(1);
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
const LONG_ENOUGH_TO_LOAD_AN_INPUT_METHOD: Duration = Duration::from_millis(1000);
const LONGEST_AN_INPUT_METHOD_TAKES_TO_OPEN: Duration = Duration::from_secs(5);
const IS_DOWN: u8 = 0x80;
const IS_TOGGLED_ON: u8 = 0x01;
pub const ALTGR: [VIRTUAL_KEY; 4] = [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU];

pub struct GermanLayout {
    usual: HKL,
    german: HKL,
}

impl GermanLayout {
    pub fn switch_to() -> Self {
        unsafe {
            let usual = GetKeyboardLayout(0);
            let german = LoadKeyboardLayoutW(w!("00000407"), KLF_NOTELLSHELL).unwrap();
            ActivateKeyboardLayout(german, KLF_SETFORPROCESS).unwrap();
            Self { usual, german }
        }
    }
}

impl Drop for GermanLayout {
    fn drop(&mut self) {
        unsafe {
            ActivateKeyboardLayout(self.usual, KLF_SETFORPROCESS).unwrap();
            UnloadKeyboardLayout(self.german).unwrap();
        }
    }
}

pub struct TestWindow {
    pub win32: HWND,
    pub gpui: AnyWindowHandle,
}

impl TestWindow {
    pub async fn open_hidden<V: Render>(
        cx: &mut AsyncApp,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        Self::open(false, cx, build).await
    }

    pub async fn open_in_front<V: Render>(
        cx: &mut AsyncApp,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        let window = Self::open(true, cx, build).await;
        wait_until("window in front with the keyboard", cx, |_| {
            if !window.is_in_front() {
                let _ = unsafe { SetForegroundWindow(window.win32) };
            }
            window.is_in_front() && unsafe { GetFocus() } == window.win32
        })
        .await;
        window
    }

    async fn open<V: Render>(
        is_shown: bool,
        cx: &mut AsyncApp,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        let options = WindowOptions {
            show: is_shown,
            focus: is_shown,
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
            })),
            ..Default::default()
        };
        let (gpui, _) = cx
            .update(|cx| gpui_kit::open_window(options, cx, build))
            .await
            .expect("a window opens");
        let win32 = cx
            .update_window(gpui, |_, window, cx| {
                window.draw(cx).clear(cx);
                win32_handle(window)
            })
            .expect("the window is still open");
        Self { win32, gpui }
    }

    fn is_in_front(&self) -> bool {
        unsafe { GetForegroundWindow() == self.win32 }
    }

    fn with_input_method<T>(&self, act: impl FnOnce(HIMC) -> T) -> T {
        unsafe {
            let context = ImmGetContext(self.win32);
            assert!(!context.is_invalid(), "the input method is off");
            let result = act(context);
            ImmReleaseContext(self.win32, context).unwrap();
            result
        }
    }

    fn writes_with_an_input_method(&self) -> bool {
        self.with_input_method(|context| unsafe { ImmGetOpenStatus(context).as_bool() })
    }

    pub async fn opens_its_input_method(&self, cx: &mut AsyncApp) -> bool {
        let deadline = Instant::now() + LONGEST_AN_INPUT_METHOD_TAKES_TO_OPEN;
        while !self.writes_with_an_input_method() && Instant::now() < deadline {
            cx.background_executor().timer(TICK).await;
        }
        self.writes_with_an_input_method()
    }

    pub async fn write_chinese(&self, cx: &mut AsyncApp) {
        wait_until("input method", cx, |_| self.writes_with_an_input_method()).await;
        self.switch_input_method_to(IME_CMODE_NATIVE, cx).await;
    }

    pub async fn write_english(&self, cx: &mut AsyncApp) {
        cx.background_executor()
            .timer(LONG_ENOUGH_TO_LOAD_AN_INPUT_METHOD)
            .await;
        if self.writes_with_an_input_method() {
            self.switch_input_method_to(IME_CMODE_ALPHANUMERIC, cx)
                .await;
        }
    }

    async fn switch_input_method_to(&self, wanted: IME_CONVERSION_MODE, cx: &mut AsyncApp) {
        self.with_input_method(|context| unsafe {
            ImmSetConversionStatus(context, wanted, IME_SENTENCE_MODE::default()).unwrap();
        });
        wait_until("switch of the input method", cx, |_| {
            self.with_input_method(|context| unsafe {
                let mut mode = IME_CONVERSION_MODE::default();
                ImmGetConversionStatus(context, Some(&mut mode), None).unwrap();
                mode == wanted
            })
        })
        .await;
    }

    pub fn candidate_position(&self) -> POINT {
        self.with_input_method(|context| unsafe {
            let mut form = CANDIDATEFORM::default();
            ImmGetCandidateWindow(context, 0, &mut form).unwrap();
            form.ptCurrentPos
        })
    }

    pub fn post(&self, key: VIRTUAL_KEY, held: &[VIRTUAL_KEY]) {
        let mut keyboard = [0; 256];
        for held in held {
            keyboard[usize::from(held.0)] = if *held == VK_CAPITAL {
                IS_TOGGLED_ON
            } else {
                IS_DOWN
            };
        }
        let with_alt = held.contains(&VK_MENU) && !held.contains(&VK_CONTROL);
        let (down, up) = if with_alt {
            (WM_SYSKEYDOWN, WM_SYSKEYUP)
        } else {
            (WM_KEYDOWN, WM_KEYUP)
        };
        unsafe {
            SetKeyboardState(&keyboard).unwrap();
            let pressed = 1
                | scan_code(key) << 16
                | u32::from(is_extended(key)) << 24
                | u32::from(with_alt) << 29;
            let released = pressed | 0b11 << 30;
            for (message, details) in [(down, pressed), (up, released)] {
                PostMessageW(
                    Some(self.win32),
                    message,
                    WPARAM(usize::from(key.0)),
                    LPARAM(details as isize),
                )
                .unwrap();
            }
        }
    }

    pub fn type_at_once(&self, keys: &[KeyWithHeld]) {
        assert!(self.is_in_front(), "another window would get the keys");
        let mut events = Vec::new();
        for (key, held) in keys {
            events.extend(held.map(|held| key_event(held, KEYBD_EVENT_FLAGS(0))));
            events.push(key_event(*key, KEYBD_EVENT_FLAGS(0)));
            events.push(key_event(*key, KEYEVENTF_KEYUP));
            events.extend(held.map(|held| key_event(held, KEYEVENTF_KEYUP)));
        }
        let accepted = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
        assert_eq!(accepted as usize, events.len(), "Windows refused the keys");
    }
}

pub type KeyWithHeld = (VIRTUAL_KEY, Option<VIRTUAL_KEY>);

pub async fn assert_bursts_keep_their_order(
    window: &TestWindow,
    site: &FakeServer,
    typed: &[KeyWithHeld],
    expected: &[u8],
    cx: &mut AsyncApp,
) {
    let mut out_of_order = Vec::new();
    for burst in 1..=BURSTS {
        let already_sent = site.upstream().len();
        for _ in 0..TASKS_QUEUED_PER_BURST {
            cx.spawn(async |_| std::thread::sleep(ONE_TASK)).detach();
        }
        window.type_at_once(typed);
        wait_until("end of a burst", cx, |_| {
            site.upstream().len() >= already_sent + expected.len()
        })
        .await;
        let sent = site.upstream()[already_sent..].to_vec();
        if sent != expected {
            out_of_order.push(format!("burst {burst}: {}", sent.escape_ascii()));
        }
    }
    assert!(
        out_of_order.is_empty(),
        "{} of {BURSTS} bursts were not sent as {}:\n{}",
        out_of_order.len(),
        expected.escape_ascii(),
        out_of_order.join("\n")
    );
}

fn key_event(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let flags = if is_extended(key) {
        flags | KEYEVENTF_EXTENDEDKEY
    } else {
        flags
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan_code(key) as u16,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn scan_code(key: VIRTUAL_KEY) -> u32 {
    unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) }
}

fn is_extended(key: VIRTUAL_KEY) -> bool {
    matches!(
        key,
        VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT
    )
}

fn win32_handle(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).unwrap().as_raw() {
        RawWindowHandle::Win32(handle) => HWND(handle.hwnd.get() as *mut _),
        other => panic!("not a Win32 window: {other:?}"),
    }
}

pub async fn wait_until(what: &str, cx: &mut AsyncApp, done: impl Fn(&mut AsyncApp) -> bool) {
    let deadline = Instant::now() + STEP_TIMEOUT;
    while !done(cx) {
        assert!(Instant::now() < deadline, "no {what}");
        cx.background_executor().timer(TICK).await;
    }
}

pub async fn window_typing_into(site: &FakeServer, cx: &mut AsyncApp) -> TestWindow {
    let session = connected_session(site, cx).await;
    TestWindow::open_hidden(cx, |window, cx| {
        cx.new(|cx| LiveWindow::new(session, window, cx))
    })
    .await
}

pub async fn connected_session(site: &FakeServer, cx: &mut AsyncApp) -> Entity<Session> {
    let destination = Destination {
        options: ConnectOptions::new(site.endpoint()),
        site: Site::ptt(),
    };
    let session = cx.new(|cx| Session::start(destination, cx));
    wait_until("connection", cx, |cx| {
        session.read_with(cx, |session, _| session.status()) == ConnectionStatus::Connected
    })
    .await;
    session
}
