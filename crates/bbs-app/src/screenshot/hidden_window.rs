use std::{cell::RefCell, rc::Rc};

use anyhow::{Context, Result, anyhow, ensure};
use bbs_screen::ScreenModel;
use gpui::{
    AppContext, AsyncApp, Bounds, QuitMode, TitlebarOptions, Window, WindowBounds, WindowOptions,
    point, px, size,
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

use crate::{
    bundled_font,
    main_window::{INITIAL_HEIGHT, INITIAL_WIDTH, MainWindow},
};

pub fn capture(model: ScreenModel, scale_factor: f32) -> Result<RgbaImage> {
    let outcome = Rc::new(RefCell::new(None));
    let finished = outcome.clone();
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            cx.spawn(async move |cx| {
                let image = capture_hidden_window(model, scale_factor, cx).await;
                finished.replace(Some(image));
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    outcome.take().context("GPUI quit before the capture")?
}

async fn capture_hidden_window(
    model: ScreenModel,
    scale_factor: f32,
    cx: &mut AsyncApp,
) -> Result<RgbaImage> {
    cx.update(|cx| bundled_font::install(cx))?;
    let options = WindowOptions {
        show: false,
        focus: false,
        titlebar: Some(TitlebarOptions::default()),
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
        })),
        ..Default::default()
    };
    let window = cx
        .update(|cx| {
            cx.open_window(options, |_, cx| {
                let model = cx.new(|_| model);
                cx.new(|_| MainWindow::new(model))
            })
        })
        .await?;
    let handle = window.update(cx, |_, window, _| win32_handle(window))??;
    let wanted = (
        (INITIAL_WIDTH * scale_factor).round() as i32,
        std::env::var("PROBE_HEIGHT")
            .map_or((INITIAL_HEIGHT * scale_factor).round() as i32, |height| {
                height.parse().unwrap()
            }),
    );
    set_scale_factor(handle, scale_factor)?;
    set_client_size(handle, wanted)?;
    let image = cx.update_window(window.into(), |_, window, cx| {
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
