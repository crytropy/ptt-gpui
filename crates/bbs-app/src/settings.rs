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

    pub fn listed_as(&self, site: &Site) -> Option<Site> {
        let sites = self.listed_sites();
        let same = sites
            .iter()
            .find(|listed| listed.is_the_same_connection_as(site));
        let mut at_its_address = sites
            .iter()
            .filter(|listed| listed.password_name() == site.password_name());
        let only = at_its_address
            .next()
            .filter(|_| at_its_address.next().is_none());
        same.or(only).cloned()
    }

    pub fn has_another_site_at_the_address_of(&self, site: &Site) -> bool {
        let one = self.listed_as(site);
        let one = one.as_ref().unwrap_or(site);
        self.listed_sites().iter().any(|listed| {
            listed.password_name() == site.password_name() && !listed.is_the_same_connection_as(one)
        })
    }

    pub fn put_site(&mut self, replacing: Option<&Site>, site: Site) {
        let replaced = replacing.and_then(|old| self.listed_as(old));
        self.sites = self.listed_sites();
        let is_replaced = |listed: &Site| {
            listed.password_name() == site.password_name()
                || replaced
                    .as_ref()
                    .is_some_and(|old| listed.is_the_same_connection_as(old))
        };
        let place = self.sites.iter().position(is_replaced);
        self.sites.retain(|listed| !is_replaced(listed));
        self.sites.insert(place.unwrap_or(self.sites.len()), site);
    }

    pub fn remove_site(&mut self, site: &Site) {
        if let Some(removed) = self.listed_as(site) {
            self.sites = self.listed_sites();
            self.sites
                .retain(|listed| !listed.is_the_same_connection_as(&removed));
            self.sites = self.listed_sites();
        }
    }

    pub fn connect_first_to(&mut self, site: &Site) {
        self.sites = self.listed_sites();
        let is_chosen = |listed: &Site| listed.is_the_same_connection_as(site);
        if let Some(index) = self.sites.iter().position(is_chosen) {
            self.sites[..=index].rotate_right(1);
        }
    }

    pub fn site_logging_in_at(&self, password_name: &str) -> Option<&Site> {
        self.sites
            .iter()
            .find(|listed| listed.password_name() == password_name)
            .filter(|listed| listed.logs_in())
    }

    pub fn stop_logging_in_at(&mut self, password_name: &str) {
        self.sites
            .iter_mut()
            .filter(|listed| listed.password_name() == password_name)
            .for_each(Site::stop_logging_in);
    }
}
