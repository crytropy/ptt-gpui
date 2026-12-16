use std::sync::Arc;

use anyhow::Result;
use bbs_screen::ScreenModel;
use gpui::{AppContext, HeadlessAppContext, px, size};
use image::RgbaImage;

use crate::{
    bundled_font,
    grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
};

pub fn capture(model: ScreenModel, scale_factor: f32) -> Result<RgbaImage> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| bundled_font::install(cx))?;
    let window = cx.open_window(size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)), |_, cx| {
        let model = cx.new(|_| model);
        cx.new(|cx| GridView::new(model, cx))
    })?;
    cx.simulate_window_scale_factor_change(window.into(), scale_factor);
    cx.run_until_parked();
    cx.capture_screenshot(window.into())
}
