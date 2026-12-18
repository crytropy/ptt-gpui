use serde::{Deserialize, Deserializer, Serialize};

use crate::{bundled_font, palette::Palette, site::Site};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub cursor_blinks: bool,
    pub palette: Palette,
    pub font: FontSettings,
    #[serde(deserialize_with = "usable_sites")]
    pub sites: Vec<Site>,
}

fn usable_sites<'de, D: Deserializer<'de>>(listed: D) -> Result<Vec<Site>, D::Error> {
    let listed = Vec::<toml::Value>::deserialize(listed)?;
    Ok(listed
        .into_iter()
        .filter_map(|site| site.try_into().ok())
        .collect())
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
            sites: default_sites(),
        }
    }
}

fn default_sites() -> Vec<Site> {
    vec![Site::ptt(), Site::ptt_ssh()]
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

    pub fn listed_sites(&self) -> Vec<Site> {
        if self.sites.is_empty() {
            default_sites()
        } else {
            self.sites.clone()
        }
    }

    pub fn put_site(&mut self, replacing: Option<&Site>, site: Site) {
        self.sites = self.listed_sites();
        let replaced = self
            .sites
            .iter_mut()
            .find(|listed| Some(&**listed) == replacing);
        match replaced {
            Some(listed) => *listed = site,
            None => self.sites.push(site),
        }
    }

    pub fn remove_site(&mut self, site: &Site) {
        self.sites.retain(|listed| listed != site);
        self.sites = self.listed_sites();
    }

    pub fn connect_first_to(&mut self, site: &Site) {
        self.sites = self.listed_sites();
        if let Some(index) = self.sites.iter().position(|listed| listed == site) {
            self.sites[..=index].rotate_right(1);
        }
    }
}
