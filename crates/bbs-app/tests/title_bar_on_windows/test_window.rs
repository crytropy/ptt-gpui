use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bbs_app::close_prompt::ask_to_close;
use bbs_app::destination::Destination;
use bbs_app::fake_page::fake_page;
use bbs_app::grid_view::GridView;
use bbs_app::live_window::LiveWindow;
use bbs_app::paint_plan::Visible;
use bbs_app::passwords::Passwords;
use bbs_app::paste_prompt::ask_to_leave_out;
use bbs_app::session::{ConnectionStatus, Session};
use bbs_app::settings::Settings;
use bbs_app::settings_page::{FirstShown, SettingsAccess};
use bbs_app::settings_store::SettingsStore;
use bbs_app::site::Site;
use bbs_app::win32_window::win32_handle;
use bbs_app::{site_form, site_removal, titled_window};
use bbs_net::ConnectOptions;
use bbs_net::test_support::FakeServer;
use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, Entity, Focusable, Render, Window, WindowOptions,
};
use gpui_kit::component::WindowExt;
use image::RgbaImage;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetForegroundWindow, GetWindowRect, HTCAPTION, IsIconic, IsZoomed,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowPos,
    USER_DEFAULT_SCREEN_DPI, WM_NCHITTEST, WM_NCMOUSEMOVE,
};

use crate::real_input::count_as_the_program_with_the_last_input;

const TICK: Duration = Duration::from_millis(5);
const LONG_ENOUGH_FOR_A_DIALOG_TO_OPEN: Duration = Duration::from_millis(500);
const STEP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug)]
pub enum Dialog {
    Settings,
    SiteForm,
    SiteRemoval,
    PastePrompt,
    ClosePrompt,
}

impl Dialog {
    pub const ALL: [Self; 5] = [
        Self::Settings,
        Self::SiteForm,
        Self::SiteRemoval,
        Self::PastePrompt,
        Self::ClosePrompt,
    ];

    fn open(self, window: &mut Window, cx: &mut App) {
        let access = SettingsAccess {
            store: cx.new(|_| SettingsStore::unsaved(Settings::default())),
            passwords: cx.new(|_| Passwords::default()),
            connect_to: None,
        };
        match self {
            Self::Settings => access.open(FirstShown::Sites, window, cx),
            Self::SiteForm => {
                access.open(FirstShown::Sites, window, cx);
                site_form::open(
                    Some(Site::ptt()),
                    &access.store,
                    &access.passwords,
                    window,
                    cx,
                );
            }
            Self::SiteRemoval => {
                access.open(FirstShown::Sites, window, cx);
                site_removal::ask(Site::ptt(), &access.store, &access.passwords, window, cx);
            }
            Self::PastePrompt => {
                let focus = window.focused(cx).expect("the grid has the keyboard");
                ask_to_leave_out(&['한'], focus, |_| {}, window, cx);
            }
            Self::ClosePrompt => {
                ask_to_close(|_, _| {}, window, cx);
            }
        }
    }
}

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

    pub async fn open_in_front(options: WindowOptions, cx: &mut AsyncApp) -> Self {
        let window = Self::open(options, cx).await;
        window.bring_to_front(cx).await;
        window
    }

    pub async fn open_connected_in_front(site: &FakeServer, cx: &mut AsyncApp) -> Self {
        let destination = Destination {
            options: ConnectOptions::new(site.endpoint()),
            site: Site::ptt(),
        };
        let session = cx.new(|cx| Session::start(destination, cx));
        let connecting = (session.clone(), cx.clone());
        wait_until("connection", cx, || {
            let (session, cx) = &connecting;
            session.read_with(cx, |session, _| session.status()) == ConnectionStatus::Connected
        })
        .await;
        let options = cx.update(|cx| titled_window::options(cx));
        let window = Self::open_showing(options, Rc::default(), cx, |window, cx| {
            cx.new(|cx| LiveWindow::new(session, window, cx))
        })
        .await;
        window.bring_to_front(cx).await;
        window
    }

    pub fn is_in_front(&self) -> bool {
        unsafe { GetForegroundWindow() == self.win32 }
    }

    pub async fn bring_to_front(&self, cx: &mut AsyncApp) {
        wait_until("window in front", cx, || {
            if !self.is_in_front() {
                count_as_the_program_with_the_last_input();
                let _ = unsafe { SetForegroundWindow(self.win32) };
            }
            self.is_in_front()
        })
        .await;
    }

    pub fn close(self, cx: &mut AsyncApp) {
        cx.update_window(self.gpui, |_, window, _| window.remove_window())
            .expect("the window is still open");
    }

    async fn open(options: WindowOptions, cx: &mut AsyncApp) -> Self {
        let typed = Rc::new(RefCell::new(Vec::new()));
        let typing = typed.clone();
        Self::open_showing(options, typed, cx, move |window, cx| {
            let model = cx.new(|_| fake_page());
            let grid = cx.new(|cx| {
                GridView::new(model, cx)
                    .still(Visible::EVERYTHING)
                    .on_typed(move |bytes, _| typing.borrow_mut().extend(bytes))
            });
            window.focus(&grid.focus_handle(cx), cx);
            grid
        })
        .await
    }

    async fn open_showing<V: Render>(
        options: WindowOptions,
        typed: Rc<RefCell<Vec<u8>>>,
        cx: &mut AsyncApp,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        let gpui = cx
            .update(|cx| titled_window::open(options, cx, build))
            .await
            .expect("a window opens");
        let win32 = cx
            .update_window(gpui, |_, window, cx| {
                window.draw(cx).clear(cx);
                win32_handle(window).expect("a Win32 window")
            })
            .expect("the window is still open");
        Self { win32, gpui, typed }
    }

    pub async fn open_dialog(&self, dialog: Dialog, cx: &mut AsyncApp) {
        cx.update_window(self.gpui, |_, window, cx| dialog.open(window, cx))
            .expect("the window is still open");
        cx.background_executor()
            .timer(LONG_ENOUGH_FOR_A_DIALOG_TO_OPEN)
            .await;
        cx.update_window(self.gpui, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.has_active_dialog(cx), "no {dialog:?}");
        })
        .expect("the window is still open");
    }

    pub fn has_a_dialog(&self, cx: &AsyncApp) -> bool {
        cx.clone()
            .update_window(self.gpui, |_, window, cx| window.has_active_dialog(cx))
            .unwrap_or(false)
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

    pub fn work_area(&self) -> RECT {
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let nearest = MonitorFromWindow(self.win32, MONITOR_DEFAULTTONEAREST);
            assert!(GetMonitorInfoW(nearest, &mut monitor).as_bool());
        }
        monitor.rcWork
    }

    pub fn placement(&self) -> String {
        let mut frame = RECT::default();
        unsafe {
            if IsIconic(self.win32).as_bool() {
                return "minimized".to_owned();
            }
            DwmGetWindowAttribute(
                self.win32,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut frame).cast(),
                size_of::<RECT>() as u32,
            )
            .unwrap();
        }
        let maximized = if unsafe { IsZoomed(self.win32) }.as_bool() {
            "maximized "
        } else {
            ""
        };
        format!(
            "{maximized}{},{} to {},{}",
            frame.left, frame.top, frame.right, frame.bottom
        )
    }

    pub fn picture(&self, cx: &mut AsyncApp) -> RgbaImage {
        cx.update_window(self.gpui, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.render_to_image()
        })
        .expect("the window is still open")
        .expect("GPUI draws a picture")
    }

    pub fn place_at(&self, (x, y): (i32, i32), (width, height): (i32, i32)) {
        let keep_order = SWP_NOZORDER | SWP_NOACTIVATE;
        unsafe { SetWindowPos(self.win32, None, x, y, width, height, keep_order) }.unwrap();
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

pub async fn wait_until(what: &str, cx: &mut AsyncApp, done: impl Fn() -> bool) {
    let deadline = Instant::now() + STEP_TIMEOUT;
    while !done() {
        assert!(Instant::now() < deadline, "no {what}");
        cx.background_executor().timer(TICK).await;
    }
}
