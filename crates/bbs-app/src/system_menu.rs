use gpui::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnableMenuItem, GetMessagePos, GetSystemMenu, IsZoomed, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED,
    PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_SYSCOMMAND,
};

pub fn show_where_the_mouse_was_released(window: &Window, cx: &mut App) {
    let Some(handle) = win32_handle(window) else {
        return;
    };
    let released_at = where_the_last_message_happened();
    cx.spawn(async move |_| show(handle, released_at)).detach();
}

fn where_the_last_message_happened() -> POINT {
    let packed = unsafe { GetMessagePos() };
    POINT {
        x: i32::from(packed as u16 as i16),
        y: i32::from((packed >> 16) as u16 as i16),
    }
}

fn win32_handle(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
        _ => None,
    }
}

fn show(handle: HWND, at: POINT) {
    unsafe {
        let menu = GetSystemMenu(handle, false);
        let maximized = IsZoomed(handle).as_bool();
        for (item, enabled) in [
            (SC_RESTORE, maximized),
            (SC_MOVE, !maximized),
            (SC_SIZE, !maximized),
            (SC_MINIMIZE, true),
            (SC_MAXIMIZE, !maximized),
            (SC_CLOSE, true),
        ] {
            let state = if enabled { MF_ENABLED } else { MF_GRAYED };
            let _ = EnableMenuItem(menu, item, MF_BYCOMMAND | state);
        }
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            None,
            handle,
            None,
        );
        if chosen.0 != 0 {
            let _ = PostMessageW(
                Some(handle),
                WM_SYSCOMMAND,
                WPARAM(chosen.0 as usize),
                LPARAM(0),
            );
        }
    }
}
