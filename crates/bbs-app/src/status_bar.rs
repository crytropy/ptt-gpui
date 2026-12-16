use gpui::{IntoElement, Styled};
use gpui_kit::component::status_bar::StatusBar;

use crate::bundled_font;

pub fn status_bar(text: impl IntoElement) -> StatusBar {
    StatusBar::new()
        .h_8()
        .flex_shrink_0()
        .font_family(bundled_font::FAMILY)
        .left(text)
}
