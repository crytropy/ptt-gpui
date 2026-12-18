use std::time::Duration;

use bbs_net::test_support::{FakeSshServer, HostKey, LogIn, RecordedPage};

fn main() {
    let login_page = RecordedPage::LOGIN.snapshot().replace('\n', "\r\n");
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, login_page.as_bytes());
    println!("ssh://guest@127.0.0.1:{}", server.port());
    let mut printed = 0;
    loop {
        let requests = server.requests();
        for request in &requests[printed..] {
            println!("{request}");
        }
        printed = requests.len();
        std::thread::sleep(Duration::from_secs(1));
    }
}
