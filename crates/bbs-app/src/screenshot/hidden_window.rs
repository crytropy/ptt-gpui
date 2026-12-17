use std::{cell::RefCell, rc::Rc};

use anyhow::{Context, Result, ensure};
use gpui::{
    AppContext, AsyncApp, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, point,
    px, size,
};
use image::RgbaImage;
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::WindowsAndMessaging::{
        GetWindowRect, SendMessageW, USER_DEFAULT_SCREEN_DPI, WM_DPICHANGED,
    },
};

use super::{Shot, TIME_TO_LIST_FONTS, prepare, window_content};
use crate::{
    grid_view::{INITIAL_HEIGHT, INITIAL_WIDTH},
    win32_window::{set_client_size, win32_handle},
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
    let scale_factor = shot.scale_factor;
    let (width, height) = shot.size;
    let with_settings_page = shot.with_settings_page;
    cx.update(prepare)?;
    let options = WindowOptions {
        show: false,
        focus: false,
        titlebar: Some(TitlebarOptions {
            appears_transparent: shot.title_bar,
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
        })),
        ..Default::default()
    };
    let window = cx
        .update(|cx| cx.open_window(options, move |window, cx| window_content(shot, window, cx)))
        .await?;
    let handle = window.update(cx, |_, window, _| win32_handle(window))??;
    let wanted = (width as i32, height as i32);
    set_scale_factor(handle, scale_factor)?;
    set_client_size(handle, wanted)?;
    if with_settings_page {
        cx.background_executor().timer(TIME_TO_LIST_FONTS).await;
    }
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
