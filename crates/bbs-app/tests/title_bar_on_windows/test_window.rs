use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bbs_app::fake_page::fake_page;
use bbs_app::grid_view::GridView;
use bbs_app::paint_plan::Visible;
use bbs_app::titled_window;
use gpui::{AnyWindowHandle, AppContext, AsyncApp, Focusable, Window, WindowOptions};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, HTCAPTION, SendMessageW, USER_DEFAULT_SCREEN_DPI, WM_NCHITTEST,
    WM_NCMOUSEMOVE,
};

const TICK: Duration = Duration::from_millis(5);
const STEP_TIMEOUT: Duration = Duration::from_secs(10);

pub struct TestWindow {
    pub win32: HWND,
    pub gpui: AnyWindowHandle,
    pub typed: Rc<RefCell<Vec<u8>>>,
}

impl TestWindow {
    pub async fn open_hidden(cx: &mut AsyncApp) -> Self {
        let options = cx.update(|cx| WindowOptions {
            show: false,
            focus: false,
            ..titled_window::options(cx)
        });
        Self::open(options, cx).await
    }

    pub async fn open(options: WindowOptions, cx: &mut AsyncApp) -> Self {
        let typed = Rc::new(RefCell::new(Vec::new()));
        let typing = typed.clone();
        let (gpui, _) = cx
            .update(|cx| {
                titled_window::open(options, cx, move |window, cx| {
                    let model = cx.new(|_| fake_page());
                    let grid = cx.new(|cx| {
                        GridView::new(model, cx)
                            .still(Visible::EVERYTHING)
                            .on_typed(move |bytes, _| typing.borrow_mut().extend(bytes))
                    });
                    window.focus(&grid.focus_handle(cx), cx);
                    grid
                })
            })
            .await
            .expect("a window opens");
        let win32 = cx
            .update_window(gpui, |_, window, cx| {
                window.draw(cx).clear(cx);
                win32_handle(window)
            })
            .expect("the window is still open");
        Self { win32, gpui, typed }
    }

    pub fn scaled(&self, length: f32) -> i32 {
        let dpi = unsafe { GetDpiForWindow(self.win32) };
        (length * dpi as f32 / USER_DEFAULT_SCREEN_DPI as f32).round() as i32
    }

    pub fn client_size(&self) -> (i32, i32) {
        let mut client = RECT::default();
        unsafe { GetClientRect(self.win32, &mut client).unwrap() };
        (client.right, client.bottom)
    }

    pub fn outer(&self) -> RECT {
        let mut outer = RECT::default();
        unsafe { GetWindowRect(self.win32, &mut outer).unwrap() };
        outer
    }

    pub fn on_screen(&self, x: i32, y: i32) -> POINT {
        let mut point = POINT { x, y };
        assert!(unsafe { ClientToScreen(self.win32, &mut point) }.as_bool());
        point
    }

    pub fn part_under_the_mouse(&self, screen: POINT) -> u32 {
        let position = LPARAM((screen.y << 16 | screen.x & 0xffff) as isize);
        unsafe {
            SendMessageW(
                self.win32,
                WM_NCMOUSEMOVE,
                Some(WPARAM(HTCAPTION as usize)),
                Some(position),
            );
            SendMessageW(self.win32, WM_NCHITTEST, None, Some(position)).0 as u32
        }
    }
}

fn win32_handle(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).unwrap().as_raw() {
        RawWindowHandle::Win32(handle) => HWND(handle.hwnd.get() as *mut _),
        other => panic!("not a Win32 window: {other:?}"),
    }
}

pub async fn wait_until(what: &str, cx: &mut AsyncApp, done: impl Fn() -> bool) {
    let deadline = Instant::now() + STEP_TIMEOUT;
    while !done() {
        assert!(Instant::now() < deadline, "no {what}");
        cx.background_executor().timer(TICK).await;
    }
}
