use std::sync::Arc;

use anyhow::Result;
use gpui::{AnyWindowHandle, AppContext, HeadlessAppContext, px, size};
use image::RgbaImage;

use super::{Shot, install_what_the_title_bar_needs, still_grid};
use crate::{bundled_font, titled_window};

pub fn capture(shot: Shot) -> Result<RgbaImage> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(gpui_kit::assets::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| bundled_font::install(cx))?;
    let Shot {
        model,
        visible,
        scale_factor,
        size: (width, height),
        title_bar,
    } = shot;
    let logical = |device: u32| px(device as f32 / scale_factor);
    let model = cx.new(|_| model);
    let size = size(logical(width), logical(height));
    let window: AnyWindowHandle = if title_bar {
        cx.update(install_what_the_title_bar_needs);
        cx.open_window(size, |window, cx| {
            let grid = still_grid(model, visible, cx);
            titled_window::root(grid, window, cx)
        })?
        .into()
    } else {
        cx.open_window(size, |_, cx| still_grid(model, visible, cx))?
            .into()
    };
    cx.simulate_window_scale_factor_change(window, scale_factor);
    cx.run_until_parked();
    cx.capture_screenshot(window)
}
