use std::time::Duration;

use bbs_app::destination::Destination;
use bbs_app::site::{ConnectionKind, Encoding, Site};
use bbs_net::test_support::{FakeSshServer, HostKey, LogIn, receive_until};

const TIMEOUT: Duration = Duration::from_secs(10);

#[test]
fn an_ssh_site_remembers_its_host_key_next_to_the_settings() {
    let app_data = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("APPDATA", app_data.path()) };
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"welcome");
    let address = format!("ssh://bbsu@127.0.0.1:{}", server.port());
    let site = Site::new(ConnectionKind::Ssh, Encoding::Utf8, &address).unwrap();

    let mut connection = bbs_net::connect(Destination::from(&site).options);

    receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"welcome",
        TIMEOUT,
    );
    let known_hosts = app_data.path().join("ptt-gpui").join("known_hosts");
    let remembered = std::fs::read_to_string(known_hosts).unwrap();
    let host = format!("[127.0.0.1]:{} ", server.port());
    assert!(remembered.contains(&host), "{remembered}");
}
