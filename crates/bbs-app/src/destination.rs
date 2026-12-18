use std::path::PathBuf;

use bbs_net::ConnectOptions;

use crate::site::Site;

#[derive(Clone)]
pub struct Destination {
    pub options: ConnectOptions,
    pub site: Site,
}

impl From<&Site> for Destination {
    fn from(site: &Site) -> Self {
        let options = ConnectOptions::new(site.target());
        Self {
            options: match known_hosts_path() {
                Some(path) => options.known_hosts(path),
                None => options,
            },
            site: site.clone(),
        }
    }
}

pub fn known_hosts_path() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(app_data).join("ptt-gpui").join("known_hosts"))
}
