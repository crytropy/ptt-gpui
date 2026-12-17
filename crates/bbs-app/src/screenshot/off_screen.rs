use std::sync::Arc;

use anyhow::Result;
use gpui::{HeadlessAppContext, px, size};
use image::RgbaImage;

use super::{GridInPlace, Shot};
use crate::bundled_font;

pub fn capture(shot: Shot) -> Result<RgbaImage> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| bundled_font::install(cx))?;
    let Shot {
        model,
        visible,
        scale_factor,
        size: (width, height),
        below_title_bar,
    } = shot;
    let logical = |device: u32| px(device as f32 / scale_factor);
    let window = cx.open_window(size(logical(width), logical(height)), |_, cx| {
        GridInPlace::build(model, visible, below_title_bar, cx)
    })?;
    cx.simulate_window_scale_factor_change(window.into(), scale_factor);
    cx.run_until_parked();
    cx.capture_screenshot(window.into())
}
