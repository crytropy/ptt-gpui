use anyhow::{Result, anyhow};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOSENDCHANGING, SWP_NOZORDER,
        SetWindowPos,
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

pub fn set_client_size(handle: HWND, (width, height): (i32, i32)) -> Result<()> {
    let (mut outer, mut client) = (RECT::default(), RECT::default());
    unsafe {
        GetWindowRect(handle, &mut outer)?;
        GetClientRect(handle, &mut client)?;
        SetWindowPos(
            handle,
            None,
            outer.left,
            outer.top,
            width + (outer.right - outer.left) - client.right,
            height + (outer.bottom - outer.top) - client.bottom,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
        )?;
    }
    Ok(())
}
