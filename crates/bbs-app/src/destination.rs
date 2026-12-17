use bbs_net::ConnectOptions;

use crate::site::Site;

#[derive(Clone)]
pub struct Destination {
    pub options: ConnectOptions,
    pub site: Site,
}

impl From<&Site> for Destination {
    fn from(site: &Site) -> Self {
        Self {
            options: ConnectOptions::new(site.endpoint()),
            site: site.clone(),
        }
    }
}
