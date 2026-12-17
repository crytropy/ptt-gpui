use std::{cell::RefCell, rc::Rc};

use anyhow::{Context, Result, anyhow, ensure};
use gpui::{
    AnyWindowHandle, AppContext, AsyncApp, Bounds, QuitMode, TitlebarOptions, Window, WindowBounds,
    WindowOptions, point, px, size,
};
use image::RgbaImage;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOSENDCHANGING, SWP_NOZORDER,
        SendMessageW, SetWindowPos, USER_DEFAULT_SCREEN_DPI, WM_DPICHANGED,
    },
};

use super::{Shot, install_what_the_title_bar_needs, still_grid};
use crate::{
    bundled_font,
    grid_view::{INITIAL_HEIGHT, INITIAL_WIDTH},
    titled_window,
};

pub fn capture(shot: Shot) -> Result<RgbaImage> {
    let outcome = Rc::new(RefCell::new(None));
    let finished = outcome.clone();
    gpui_platform::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            cx.spawn(async move |cx| {
                let image = capture_hidden_window(shot, cx).await;
                finished.replace(Some(image));
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    outcome.take().context("GPUI quit before the capture")?
}

async fn capture_hidden_window(shot: Shot, cx: &mut AsyncApp) -> Result<RgbaImage> {
    let Shot {
        model,
        visible,
        scale_factor,
        size: (width, height),
        title_bar,
    } = shot;
    let model = cx.new(|_| model);
    cx.update(|cx| bundled_font::install(cx))?;
    if title_bar {
        cx.update(install_what_the_title_bar_needs);
    }
    let options = WindowOptions {
        show: false,
        focus: false,
        titlebar: Some(TitlebarOptions {
            appears_transparent: title_bar,
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
        })),
        ..Default::default()
    };
    let window: AnyWindowHandle = if title_bar {
        cx.update(|cx| {
            titled_window::open(options, cx, move |_, cx| still_grid(model, visible, cx))
        })
        .await?
    } else {
        cx.update(|cx| cx.open_window(options, move |_, cx| still_grid(model, visible, cx)))
            .await?
            .into()
    };
    let handle = cx.update_window(window, |_, window, _| win32_handle(window))??;
    let wanted = (width as i32, height as i32);
    set_scale_factor(handle, scale_factor)?;
    set_client_size(handle, wanted)?;
    let image = cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        window.render_to_image()
    })??;
    let captured = (image.width() as i32, image.height() as i32);
    ensure!(
        captured == wanted,
        "the window is {captured:?} pixels, not {wanted:?}"
    );
    Ok(image)
}

fn win32_handle(window: &Window) -> Result<HWND> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow!("no window handle: {error}"))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
        other => Err(anyhow!("not a Win32 window: {other:?}")),
    }
}

fn set_scale_factor(handle: HWND, scale_factor: f32) -> Result<()> {
    let dpi = (USER_DEFAULT_SCREEN_DPI as f32 * scale_factor).round() as usize;
    let mut bounds = RECT::default();
    unsafe {
        GetWindowRect(handle, &mut bounds)?;
        SendMessageW(
            handle,
            WM_DPICHANGED,
            Some(WPARAM(dpi << 16 | dpi)),
            Some(LPARAM(&raw const bounds as isize)),
        );
    }
    Ok(())
}

fn set_client_size(handle: HWND, (width, height): (i32, i32)) -> Result<()> {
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
