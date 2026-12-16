use std::sync::Arc;

use anyhow::Result;
use gpui::{AppContext, HeadlessAppContext, px, size};
use image::RgbaImage;

use super::Shot;
use crate::{bundled_font, grid_view::GridView};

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
    } = shot;
    let logical = |device: u32| px(device as f32 / scale_factor);
    let window = cx.open_window(size(logical(width), logical(height)), |_, cx| {
        let model = cx.new(|_| model);
        cx.new(|cx| GridView::new(model, cx).still(visible))
    })?;
    cx.simulate_window_scale_factor_change(window.into(), scale_factor);
    cx.run_until_parked();
    cx.capture_screenshot(window.into())
}
