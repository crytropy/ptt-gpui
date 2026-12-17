use serde::{Deserialize, Serialize};

use crate::{bundled_font, palette::Palette, site::Site};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub cursor_blinks: bool,
    pub palette: Palette,
    pub font: FontSettings,
    pub sites: Vec<Site>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontSettings {
    pub family: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u16>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            cursor_blinks: true,
            palette: Palette::default(),
            font: FontSettings::default(),
            sites: vec![Site::ptt()],
        }
    }
}

impl Default for FontSettings {
    fn default() -> Self {
        Self {
            family: bundled_font::FAMILY.to_owned(),
            size: None,
        }
    }
}

impl Settings {
    pub fn site(&self) -> Site {
        self.sites.first().cloned().unwrap_or_else(Site::ptt)
    }

    pub fn set_site(&mut self, site: Site) {
        match self.sites.first_mut() {
            Some(first) => *first = site,
            None => self.sites.push(site),
        }
    }
}
