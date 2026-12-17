use std::borrow::Cow;

use gpui::App;

pub const FAMILY: &str = "Sarasa Mono TC";

pub const ALL_FAMILY_NAMES: [&str; 2] = [FAMILY, "等距更紗黑體 TC"];

pub const ABOVE_BASELINE_PER_EM: f32 = 0.862;
pub const BELOW_BASELINE_PER_EM: f32 = 0.223;

pub const DATA: &[u8] = include_bytes!("../assets/fonts/sarasa-mono-tc/SarasaMonoTC-Regular.ttf");

pub fn install(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(vec![Cow::Borrowed(DATA)])
}
