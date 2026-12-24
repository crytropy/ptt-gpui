use bbs_app::destination::Destination;
use bbs_app::live_window::{PASSWORD_NOTICE, SEND_PASSWORD_BUTTON, STOP_PASTING_BUTTON};
use bbs_app::passwords::{Password, PasswordStore, Passwords};
use bbs_app::passwords_in_memory::PasswordsInMemory;
use bbs_app::pasted_text::BYTES_PER_PIECE;
use bbs_app::settings::Settings;
use bbs_app::settings_page::SITES_BUTTON;
use bbs_app::settings_store::SettingsStore;
use bbs_app::site_changes::{PasswordChoice, put_site, remove_site};
use bbs_app::upstream::PAUSE_BETWEEN_PIECES;
use gpui::Focusable;
use gpui_kit::test::TestWindowExt;

use super::*;

const PASSWORD: &str = "hunter2";
const SITE: &str = "wss://site.invalid/bbs";

fn site(address: &str) -> Site {
    Site::websocket(address).unwrap()
}

fn at(server: &FakeServer, address: &str) -> Destination {
    Destination {
        options: ConnectOptions::new(server.endpoint()),
        site: site(address),
    }
}

fn saved_for(address: &str) -> PasswordsInMemory {
    let kept = PasswordsInMemory::default();
    let password = Password::new(PASSWORD).unwrap();
    kept.write(&site(address).password_name(), &password)
        .unwrap();
    kept
}

impl<'a> Client<'a> {
    fn open_with_passwords(
        destination: Destination,
        kept: &PasswordsInMemory,
        sites: &[&str],
        cx: &'a mut TestAppContext,
    ) -> (Self, Entity<SettingsStore>) {
        let passwords = cx.new(|_| Passwords::kept_in(kept.clone()));
        Self::open_with_settings(destination, passwords, sites, cx)
    }

    fn open_with_settings(
        destination: Destination,
        passwords: Entity<Passwords>,
        sites: &[&str],
        cx: &'a mut TestAppContext,
    ) -> (Self, Entity<SettingsStore>) {
        let client = Self::open_at(destination, cx);
        let store = client.cx.new(|_| {
            SettingsStore::unsaved(Settings {
                sites: sites.iter().copied().map(site).collect(),
                ..Settings::default()
            })
        });
        client.live.update(client.cx, |live, cx| {
            live.give_settings(store.clone(), passwords, cx);
            cx.notify();
        });
        (client, store)
    }

    fn grid_has_the_keyboard(&mut self) -> bool {
        self.cx.run_until_parked();
        let grid = self
            .live
            .read_with(self.cx, |live, cx| live.grid().read(cx).focus_handle(cx));
        self.cx.update(|window, _| grid.is_focused(window))
    }
}

#[gpui::test]
fn a_saved_password_is_sent_only_when_the_button_is_pressed(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"password: ")]);
    let kept = saved_for(SITE);
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("password:");
    client.keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    assert_eq!(server.upstream(), b"");

    client.click(SEND_PASSWORD_BUTTON);
    server.wait_for_upstream(|bytes| bytes == PASSWORD.as_bytes(), TIMEOUT);
    client.cx.simulate_keystrokes("enter");
    server.wait_for_upstream(|bytes| bytes == b"hunter2\r", TIMEOUT);
    assert!(!client.page().contains(PASSWORD));
}

#[gpui::test]
fn the_password_is_sent_once_per_connection(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"password: ")]);
    let kept = saved_for(SITE);
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("password:");
    client.cx.run_until_parked();
    let button = client.cx.debug_bounds(SEND_PASSWORD_BUTTON).unwrap();
    for _ in 0..3 {
        client.cx.simulate_click(button.center(), Modifiers::none());
    }
    assert!(!client.shows(SEND_PASSWORD_BUTTON));
    client.cx.simulate_keystrokes("enter");
    server.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(server.upstream(), b"hunter2\r");

    client.click_reconnect();
    client.wait_for_page_with("password:");
    assert!(client.shows(SEND_PASSWORD_BUTTON));
    client.click(SEND_PASSWORD_BUTTON);
    server.wait_for_upstream(|bytes| bytes == b"hunter2\rhunter2", TIMEOUT);
}

#[gpui::test]
fn the_password_button_never_takes_the_place_of_the_one_that_stops_a_paste(
    cx: &mut TestAppContext,
) {
    let server = site_sending(&[(0, b"hello")]);
    let kept = saved_for(SITE);
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("hello");
    client.cx.run_until_parked();
    let before = client.cx.debug_bounds(SEND_PASSWORD_BUTTON).unwrap();
    client.session.update(client.cx, |session, cx| {
        session.paste(&[b'a'; BYTES_PER_PIECE * 2], cx);
    });
    client.cx.run_until_parked();
    let stop = client.cx.debug_bounds(STOP_PASTING_BUTTON).unwrap();
    assert_eq!(client.cx.debug_bounds(SEND_PASSWORD_BUTTON), Some(before));
    for _ in 0..3 {
        client.cx.executor().advance_clock(PAUSE_BETWEEN_PIECES);
        client.cx.run_until_parked();
    }
    assert!(!client.shows(STOP_PASTING_BUTTON));
    assert_eq!(client.cx.debug_bounds(SEND_PASSWORD_BUTTON), Some(before));
    assert!(before.right() < stop.left());
    client.cx.simulate_click(stop.center(), Modifiers::none());
    client.cx.simulate_keystrokes("enter");
    server.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    let pasted = [b'a'; BYTES_PER_PIECE * 2];
    assert_eq!(server.upstream(), [&pasted[..], b"\r"].concat());
}

#[gpui::test]
fn a_password_that_cannot_be_read_is_mentioned_and_can_be_tried_again(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"password: ")]);
    let kept = saved_for(SITE);
    kept.refuse_to_read(true);
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("password:");
    assert!(client.shows(PASSWORD_NOTICE));
    client.click(SEND_PASSWORD_BUTTON);
    assert!(client.shows(PASSWORD_NOTICE));
    assert_eq!(server.upstream(), b"");

    kept.refuse_to_read(false);
    client.click(SEND_PASSWORD_BUTTON);
    assert!(!client.shows(PASSWORD_NOTICE));
    server.wait_for_upstream(|bytes| bytes == PASSWORD.as_bytes(), TIMEOUT);
}

#[gpui::test]
fn a_password_saved_for_another_site_is_not_offered(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let other = "wss://other.invalid/bbs";
    let kept = saved_for(other);
    let sites = [other, SITE];
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &sites, cx);
    client.wait_for_page_with("hello");
    assert!(!client.shows(SEND_PASSWORD_BUTTON));

    client.session.update(client.cx, |session, cx| {
        session.connect_to(at(&server, other), cx);
    });
    assert!(!client.shows(SEND_PASSWORD_BUTTON));
    client.wait_for_status(ConnectionStatus::Connected);
    assert!(client.shows(SEND_PASSWORD_BUTTON));
    server.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    assert!(!client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn the_password_belongs_to_the_connected_site_and_not_to_the_next_one(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"password: ")]);
    let next = "wss://next.invalid/bbs";
    let kept = saved_for(SITE);
    let another = Password::new("another").unwrap();
    kept.write(&site(next).password_name(), &another).unwrap();
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE, next], cx);
    client.wait_for_page_with("password:");
    client.session.update(client.cx, |session, cx| {
        session.connect_next_with(at(&server, next));
        cx.notify();
    });
    client.click(SEND_PASSWORD_BUTTON);
    client.cx.simulate_keystrokes("enter");
    let upstream = server.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(upstream, b"hunter2\r");
}

#[gpui::test]
fn a_password_saved_or_deleted_during_the_connection_changes_the_button_at_once(
    cx: &mut TestAppContext,
) {
    let server = site_sending(&[(0, b"hello")]);
    let mut client = Client::open_at(at(&server, SITE), cx);
    let store = client
        .cx
        .new(|_| SettingsStore::unsaved(Settings::default()));
    let passwords = client
        .cx
        .new(|_| Passwords::kept_in(PasswordsInMemory::default()));
    client.live.update(client.cx, |live, cx| {
        live.give_settings(store, passwords.clone(), cx);
    });
    client.wait_for_page_with("hello");
    assert!(!client.shows(SEND_PASSWORD_BUTTON));

    passwords.update(client.cx, |passwords, cx| {
        let password = Password::new(PASSWORD).unwrap();
        passwords.save(&site(SITE), &password).unwrap();
        cx.notify();
    });
    assert!(client.shows(SEND_PASSWORD_BUTTON));

    passwords.update(client.cx, |passwords, cx| {
        passwords.delete(&site(SITE)).unwrap();
        cx.notify();
    });
    assert!(!client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn a_password_is_not_sent_into_the_middle_of_a_paste(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let kept = saved_for(SITE);
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("hello");
    client.session.update(client.cx, |session, cx| {
        session.paste(&[b'a'; BYTES_PER_PIECE * 3], cx);
    });
    client.click(SEND_PASSWORD_BUTTON);
    for _ in 0..10 {
        client.cx.executor().advance_clock(PAUSE_BETWEEN_PIECES);
        client.cx.run_until_parked();
    }
    client.cx.simulate_keystrokes("enter");
    server.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    let pasted = [b'a'; BYTES_PER_PIECE * 3];
    assert_eq!(server.upstream(), [&pasted[..], b"\r"].concat());
}

#[gpui::test]
fn a_password_saved_or_removed_while_connected_is_offered_or_not_at_once(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let passwords = cx.new(|_| Passwords::kept_in(PasswordsInMemory::default()));
    let (mut client, store) =
        Client::open_with_settings(at(&server, SITE), passwords.clone(), &[SITE], cx);
    client.wait_for_page_with("hello");
    assert!(!client.shows(SEND_PASSWORD_BUTTON));

    let save = || PasswordChoice::Save(Password::new(PASSWORD).unwrap());
    let edited = site(SITE);
    for (choice, is_offered) in [
        (save(), true),
        (PasswordChoice::DoNotSave, false),
        (save(), true),
    ] {
        let result = client.cx.update(|_, cx| {
            let (old, new) = (Some(&edited), edited.clone());
            put_site(old, new, choice, &store, &passwords, cx)
        });
        assert_eq!(result, Ok(()));
        assert_eq!(client.shows(SEND_PASSWORD_BUTTON), is_offered);
    }

    let result = client
        .cx
        .update(|_, cx| remove_site(&edited, &store, &passwords, cx));
    assert_eq!(result, Ok(()));
    assert!(!client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn a_password_is_not_sent_while_text_is_being_composed(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let kept = saved_for(SITE);
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("hello");
    client.compose("ㄓㄨㄥ");
    client.click(SEND_PASSWORD_BUTTON);
    client.confirm("中");
    client.cx.simulate_keystrokes("enter");
    let upstream = server.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(upstream, b"\xa4\xa4\r");
    assert!(client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn a_password_deleted_behind_the_programs_back_is_mentioned(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let kept = saved_for(SITE);
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("hello");
    assert!(client.shows(SEND_PASSWORD_BUTTON));
    kept.delete(&site(SITE).password_name()).unwrap();
    client.click(SEND_PASSWORD_BUTTON);
    assert!(client.shows(PASSWORD_NOTICE));
    assert!(!client.shows(SEND_PASSWORD_BUTTON));
    assert_eq!(server.upstream(), b"");
}

#[gpui::test]
fn a_password_is_not_in_the_recording(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("session.rec");
    let server = FakeServer::start_answering(script(&[(0, b"hello")]), |_| b"*".to_vec());
    let mut destination = at(&server, SITE);
    destination.options = destination.options.record_to(&path);
    let kept = saved_for(SITE);
    let (mut client, _) = Client::open_with_passwords(destination, &kept, &[SITE], cx);
    client.wait_for_page_with("hello");
    client.click(SEND_PASSWORD_BUTTON);
    client.wait_for_page_with("hello*");
    server.hang_up();
    client.wait_for_status(ConnectionStatus::Disconnected);
    let recording = Recording::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let recorded: Vec<u8> = recording
        .chunks
        .iter()
        .flat_map(|chunk| chunk.bytes.clone())
        .collect();
    assert_eq!(recorded, b"hello*");
}

#[gpui::test]
fn choosing_a_site_in_the_list_leaves_the_old_one_and_connects(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let chosen = format!("wss://{}/bbs", listener.local_addr().unwrap());
    let kept = PasswordsInMemory::default();
    let sites = [SITE, chosen.as_str()];
    let (mut client, store) = Client::open_with_passwords(at(&server, SITE), &kept, &sites, cx);
    client.wait_for_page_with("hello");
    client.click(SITES_BUTTON);
    std::thread::sleep(Duration::from_millis(400));
    client.cx.update(|window, cx| window.render_frame(cx));
    client
        .cx
        .update(|window, cx| window.click(("連線", 1_usize), cx));
    client.wait_until("a visitor", |_| listener.accept().is_ok());

    let connected_to = client
        .session
        .read_with(client.cx, |session, _| session.site().clone());
    assert_eq!(connected_to, site(&chosen));
    let first = store.read_with(client.cx, |store, _| store.settings().site());
    assert_eq!(first, site(&chosen));
    assert!(!client.page().contains("hello"));
    assert!(client.grid_has_the_keyboard());
    client.pass(LONG_ENOUGH_FOR_A_DIALOG_TO_MOVE);
    client.cx.update(|window, cx| window.render_frame(cx));
    let button = client
        .cx
        .update(|window, _| window.try_find(("連線", 1_usize)));
    assert!(button.is_none(), "the site list is still open");
}

#[gpui::test]
fn reconnecting_gives_the_keyboard_to_the_grid(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let kept = PasswordsInMemory::default();
    let (mut client, _) = Client::open_with_passwords(at(&server, SITE), &kept, &[SITE], cx);
    client.wait_for_page_with("hello");
    client.cx.update(|window, cx| window.focus_prev(cx));
    assert!(!client.grid_has_the_keyboard());

    client.click_reconnect();
    assert!(client.grid_has_the_keyboard());
}
