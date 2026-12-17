use std::sync::Arc;

use anyhow::Result;
use gpui::{HeadlessAppContext, px, size};
use image::RgbaImage;

use super::{Shot, TIME_TO_LIST_FONTS, prepare, window_content};

pub fn capture(shot: Shot) -> Result<RgbaImage> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(gpui_kit::assets::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(prepare)?;
    let scale_factor = shot.scale_factor;
    let (width, height) = shot.size;
    let with_settings_page = shot.with_settings_page;
    let logical = |device: u32| px(device as f32 / scale_factor);
    let window = cx.open_window(size(logical(width), logical(height)), |window, cx| {
        window_content(shot, window, cx)
    })?;
    cx.simulate_window_scale_factor_change(window.into(), scale_factor);
    cx.run_until_parked();
    if with_settings_page {
        std::thread::sleep(TIME_TO_LIST_FONTS);
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
    }
    cx.capture_screenshot(window.into())
}
