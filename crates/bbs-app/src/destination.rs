use bbs_net::ConnectOptions;

use crate::site::Site;

#[derive(Clone)]
pub struct Destination {
    pub options: ConnectOptions,
    pub site: Option<Site>,
}

impl From<ConnectOptions> for Destination {
    fn from(options: ConnectOptions) -> Self {
        Self {
            options,
            site: None,
        }
    }
}

impl From<&Site> for Destination {
    fn from(site: &Site) -> Self {
        Self {
            options: ConnectOptions::new(site.endpoint()),
            site: Some(site.clone()),
        }
    }
}
