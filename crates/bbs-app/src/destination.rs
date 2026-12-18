use bbs_net::ConnectOptions;

use crate::{app_data, site::Site};

#[derive(Clone)]
pub struct Destination {
    pub options: ConnectOptions,
    pub site: Site,
}

impl From<&Site> for Destination {
    fn from(site: &Site) -> Self {
        let options = ConnectOptions::new(site.target());
        Self {
            options: match app_data::file("known_hosts") {
                Some(path) => options.known_hosts(path),
                None => options,
            },
            site: site.clone(),
        }
    }
}
