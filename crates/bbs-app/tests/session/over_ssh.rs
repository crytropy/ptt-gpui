use bbs_app::pasted_text::BYTES_PER_PIECE;
use bbs_app::site::{ConnectionKind, Encoding};
use bbs_net::test_support::{FakeSshServer, HostKey, LogIn};
use gpui::ClipboardItem;

use super::*;

fn connected_over_ssh<'a>(
    server: &FakeSshServer,
    known_hosts: &tempfile::TempDir,
    cx: &'a mut TestAppContext,
) -> Client<'a> {
    let address = format!("ssh://bbsu@127.0.0.1:{}", server.port());
    let destination = Destination {
        options: ConnectOptions::new(server.endpoint("bbsu"))
            .known_hosts(known_hosts.path().join("known_hosts")),
        site: Site::new(ConnectionKind::Ssh, Encoding::Utf8, &address).unwrap(),
    };
    let mut client = Client::open_at(destination, cx);
    client.wait_for_status(ConnectionStatus::Connected);
    client
}

#[gpui::test]
fn a_utf8_site_over_ssh_shows_its_page(cx: &mut TestAppContext) {
    let server = FakeSshServer::start(
        HostKey::First,
        LogIn::WithNone,
        "\x1b[1;1H【看板】 ★ 中文".as_bytes(),
    );
    let known_hosts = tempfile::tempdir().unwrap();
    let mut client = connected_over_ssh(&server, &known_hosts, cx);
    client.wait_for_page_with("【看板】 ★ 中文");
    assert!(
        client.page().starts_with("cursor 0,16\n"),
        "{}",
        client.page()
    );
}

#[gpui::test]
fn typing_and_pasting_on_a_utf8_site_sends_utf8(cx: &mut TestAppContext) {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"");
    let known_hosts = tempfile::tempdir().unwrap();
    let client = connected_over_ssh(&server, &known_hosts, cx);
    client.cx.simulate_input("中a");
    client
        .cx
        .write_to_clipboard(ClipboardItem::new_string("😀é".to_owned()));
    client.cx.simulate_keystrokes("ctrl-shift-v");
    client.cx.run_until_parked();
    let expected = "中a😀é".as_bytes();
    let upstream = server.wait_for_upstream(|bytes| bytes.len() >= expected.len(), TIMEOUT);
    assert_eq!(upstream, expected);
}

#[gpui::test]
fn a_long_paste_on_a_utf8_site_never_cuts_a_character(cx: &mut TestAppContext) {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"");
    let known_hosts = tempfile::tempdir().unwrap();
    let client = connected_over_ssh(&server, &known_hosts, cx);
    let next_site_in_big5 = to(ConnectOptions::new(server.endpoint("bbsu")));
    client.session.update(client.cx, |session, cx| {
        session.connect_next_with(next_site_in_big5);
        session.paste("中".repeat(BYTES_PER_PIECE).as_bytes(), cx);
    });
    let first_piece = server.wait_for_upstream(|bytes| !bytes.is_empty(), TIMEOUT);
    assert_eq!(
        String::from_utf8_lossy(&first_piece),
        "中".repeat(BYTES_PER_PIECE / "中".len())
    );
}
