use bbs_screen::Color;
use gpui::{Font, FontFeatures, Hsla, SharedString, font, rgb};

use crate::{bundled_font, palette::Palette};

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub font_family: SharedString,
    pub font_size: Option<u16>,
    pub palette: Palette,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            font_family: bundled_font::FAMILY.into(),
            font_size: None,
            palette: Palette::default(),
        }
    }
}

impl Look {
    pub(crate) fn font(&self) -> Font {
        Font {
            features: FontFeatures::disable_ligatures(),
            ..font(self.font_family.clone())
        }
    }

    pub(crate) fn hsla(&self, color: Color) -> Hsla {
        rgb(self.palette.rgb(color)).into()
    }
}
