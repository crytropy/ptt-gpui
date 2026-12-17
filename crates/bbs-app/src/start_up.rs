use gpui::App;
use gpui_kit::component::{Theme, ThemeMode, set_locale};

use crate::bundled_font;

pub fn set_up(cx: &mut App) -> gpui::Result<()> {
    gpui_kit::init(cx);
    set_locale("zh-TW");
    Theme::change(ThemeMode::Dark, None, cx);
    bundled_font::install(cx)
}
