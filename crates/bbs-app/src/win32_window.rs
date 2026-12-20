use anyhow::{Result, anyhow};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOREDRAW, SWP_NOSENDCHANGING,
        SWP_NOZORDER, SendMessageW, SetWindowPos, USER_DEFAULT_SCREEN_DPI, WM_DPICHANGED,
    },
};

pub fn win32_handle(window: &Window) -> Result<HWND> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow!("no window handle: {error}"))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
        other => Err(anyhow!("not a Win32 window: {other:?}")),
    }
}

pub fn outer_size(handle: HWND, (width, height): (i32, i32)) -> Result<(i32, i32)> {
    let (mut outer, mut client) = (RECT::default(), RECT::default());
    unsafe {
        GetWindowRect(handle, &mut outer)?;
        GetClientRect(handle, &mut client)?;
    }
    Ok((
        width + (outer.right - outer.left) - client.right,
        height + (outer.bottom - outer.top) - client.bottom,
    ))
}

pub fn set_client_size(handle: HWND, client: (i32, i32)) -> Result<()> {
    set_client_size_with(handle, client, SWP_NOZORDER)
}

pub fn set_client_size_without_redrawing(handle: HWND, client: (i32, i32)) -> Result<()> {
    set_client_size_with(handle, client, SWP_NOREDRAW)
}

fn set_client_size_with(
    handle: HWND,
    client: (i32, i32),
    more: windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS,
) -> Result<()> {
    let (width, height) = outer_size(handle, client)?;
    let mut outer = RECT::default();
    unsafe {
        GetWindowRect(handle, &mut outer)?;
        SetWindowPos(
            handle,
            None,
            outer.left,
            outer.top,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING | more,
        )?;
    }
    Ok(())
}

pub fn change_scale(handle: HWND, scale: f32, suggested: RECT) {
    let dpi = (USER_DEFAULT_SCREEN_DPI as f32 * scale).round() as usize;
    unsafe {
        SendMessageW(
            handle,
            WM_DPICHANGED,
            Some(WPARAM(dpi << 16 | dpi)),
            Some(LPARAM(&raw const suggested as isize)),
        );
    }
}
