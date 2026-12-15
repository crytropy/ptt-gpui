use std::borrow::Cow;

use gpui::App;

pub const FAMILY: &str = "Sarasa Mono TC";

pub const DATA: &[u8] = include_bytes!("../assets/fonts/sarasa-mono-tc/SarasaMonoTC-Regular.ttf");

pub fn install(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(vec![Cow::Borrowed(DATA)])
}
