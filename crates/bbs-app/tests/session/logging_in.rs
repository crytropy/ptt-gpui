use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

use bbs_app::live_window::{
    LOGIN_NOTICE, LOGIN_STAYS_ON_NOTICE, PASSWORD_NOTICE, SEND_PASSWORD_BUTTON,
};
use bbs_app::palette::Palette;
use bbs_app::passwords::{Password, PasswordStore, Passwords};
use bbs_app::passwords_in_memory::PasswordsInMemory;
use bbs_app::paste_prompt::PROMPT;
use bbs_app::settings_store::SettingsStore;
use bbs_app::upstream::PAUSE_BETWEEN_PIECES;
use bbs_net::telnet::TelnetFilter;
use bbs_net::test_support::{FakeSshServer, HostKey, LogIn};
use gpui::ClipboardItem;
use tempfile::TempDir;

use super::*;

const SITE: &str = "wss://site.invalid/bbs";
const OTHER: &str = "wss://other.invalid/bbs";
const ACCOUNT_LINE: &[u8] = b"Noir3068\r";
const PASSWORD_LINE: &[u8] = b"hunter2\r";
const BOTH_LINES: &[u8] = b"Noir3068\rhunter2\r";
const ACCOUNT_PROMPT: &str = "\x1b[21;1H\x1b[K請輸入代號，或以 guest 參觀，或以 new 註冊: ";
const PASSWORD_PROMPT: &str = "\x1b[22;1H\x1b[K請輸入您的密碼: ";
const DUPLICATE_LOGIN: &str = "\x1b[23;1H您想刪除其他重複登入的連線嗎？[Y/n] ";
const REFUSED: &str = "\x1b[23;1H密碼不對喔！請檢查帳號及密碼大小寫有無輸入錯誤。";

fn big5(text: &str) -> Vec<u8> {
    bbs_codec::encode(text).unwrap()
}

fn refused_and_asked_again() -> String {
    format!("{REFUSED}{ACCOUNT_PROMPT}")
}

fn answer_from(answers: Vec<(&'static [u8], Vec<u8>)>) -> impl Fn(&[u8]) -> Vec<u8> {
    move |upstream| {
        answers
            .iter()
            .find(|(line, _)| upstream.ends_with(line))
            .map_or(Vec::new(), |(_, answer)| answer.clone())
    }
}

fn asking_for_both_then(after_the_password: &str) -> FakeServer {
    let answers = vec![
        (ACCOUNT_LINE, big5(PASSWORD_PROMPT)),
        (PASSWORD_LINE, big5(after_the_password)),
    ];
    FakeServer::start_answering(login_page_at_once(), answer_from(answers))
}

fn asking_for_the_password_when_told(prompt: &str) -> (FakeServer, Sender<()>) {
    let (tell, told) = channel();
    let (told, prompt) = (Mutex::new(told), big5(prompt));
    let server = FakeServer::start_answering(login_page_at_once(), move |upstream| {
        if !upstream.ends_with(ACCOUNT_LINE) {
            return Vec::new();
        }
        let _ = told.lock().unwrap().recv_timeout(TIMEOUT);
        prompt.clone()
    });
    (server, tell)
}

fn typed(server: &FakeServer) -> Vec<u8> {
    TelnetFilter::new().feed(&server.upstream()).downstream_data
}

fn logging_in_at(address: &str) -> String {
    format!("[[sites]]\naddress = \"{address}\"\nbbs_account = \"Noir3068\"\nauto_login = true\n")
}

fn saved_for(addresses: &[&str]) -> PasswordsInMemory {
    let kept = PasswordsInMemory::default();
    for address in addresses {
        kept.write(address, &Password::new("hunter2").unwrap())
            .unwrap();
    }
    kept
}

fn at(server: &FakeServer, address: &str) -> Destination {
    Destination {
        options: ConnectOptions::new(server.endpoint()),
        site: Site::websocket(address).unwrap(),
    }
}

struct Started<'a> {
    client: Client<'a>,
    store: Entity<SettingsStore>,
    settings: TempDir,
}

impl<'a> Started<'a> {
    fn with(
        options: ConnectOptions,
        settings: &str,
        kept: &PasswordsInMemory,
        cx: &'a mut TestAppContext,
    ) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.toml");
        std::fs::write(&path, settings).unwrap();
        let store = cx.new(|_| SettingsStore::open(Some(path)));
        let site = store.read_with(cx, |store, _| store.settings().site());
        let passwords = cx.new(|_| Passwords::kept_in(kept.clone()));
        let given = store.clone();
        let prepare = |live: &mut LiveWindow, cx: &mut Context<LiveWindow>| {
            live.give_settings(given, passwords, cx);
            live.log_in_once(cx);
        };
        let client = Client::open_prepared(Destination { options, site }, prepare, cx);
        Self {
            client,
            store,
            settings: folder,
        }
    }

    fn at(server: &FakeServer, cx: &'a mut TestAppContext) -> Self {
        let options = ConnectOptions::new(server.endpoint());
        Self::with(options, &logging_in_at(SITE), &saved_for(&[SITE]), cx)
    }

    fn settings_file(&self) -> String {
        std::fs::read_to_string(self.settings.path().join("settings.toml")).unwrap()
    }

    fn choose(&mut self, palette: Palette) {
        self.store.update(self.client.cx, |store, cx| {
            store.change(|settings| settings.palette = palette, cx);
        });
    }

    fn wait_until_typed(&mut self, server: &FakeServer, expected: &[u8]) {
        let what = format!("{:?} at the site", String::from_utf8_lossy(expected));
        self.client.wait_until(&what, |_| typed(server) == expected);
    }

    fn sends_nothing_after(&mut self, server: &FakeServer, expected: &[u8]) {
        self.client
            .keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
        assert_eq!(
            String::from_utf8_lossy(&typed(server)),
            String::from_utf8_lossy(expected)
        );
    }

    fn paste_what_has_to_be_asked_about(&mut self) {
        let text = ClipboardItem::new_string("x🤫".to_owned());
        self.client.cx.write_to_clipboard(text);
        self.client.cx.simulate_keystrokes("ctrl-shift-v");
        assert!(self.client.shows(PROMPT));
    }
}

#[gpui::test]
fn the_account_and_the_password_are_sent_and_the_rest_is_left_to_the_person(
    cx: &mut TestAppContext,
) {
    let server = asking_for_both_then(DUPLICATE_LOGIN);
    let mut started = Started::at(&server, cx);
    started.client.wait_for_page_with("重複登入");
    started.sends_nothing_after(&server, BOTH_LINES);
    assert!(!started.client.shows(SEND_PASSWORD_BUTTON));
    assert!(!started.client.shows(LOGIN_NOTICE));
    assert_eq!(started.settings_file(), logging_in_at(SITE));
}

#[gpui::test]
fn a_utf8_site_over_ssh_is_logged_in_to(cx: &mut TestAppContext) {
    let answers = vec![
        (ACCOUNT_LINE, PASSWORD_PROMPT.as_bytes().to_vec()),
        (PASSWORD_LINE, DUPLICATE_LOGIN.as_bytes().to_vec()),
    ];
    let server = FakeSshServer::start_answering(
        HostKey::First,
        LogIn::WithNone,
        ACCOUNT_PROMPT.as_bytes(),
        answer_from(answers),
    );
    let known_hosts = tempfile::tempdir().unwrap();
    let options = ConnectOptions::new(server.endpoint("bbsu"))
        .known_hosts(known_hosts.path().join("known_hosts"));
    let address = format!("ssh://bbsu@127.0.0.1:{}", server.port());
    let settings = format!(
        "{}connection = \"ssh\"\nencoding = \"utf-8\"\n",
        logging_in_at(&address)
    );
    let mut started = Started::with(options, &settings, &saved_for(&[&address]), cx);
    started.client.wait_for_page_with("重複登入");
    started
        .client
        .keep_running_for(LONG_ENOUGH_TO_NOTICE_UNWANTED_ACTIVITY);
    let upstream = server.wait_for_upstream(|bytes| bytes.len() >= BOTH_LINES.len(), TIMEOUT);
    assert_eq!(upstream, BOTH_LINES);
}

#[gpui::test]
fn prompts_that_arrive_byte_by_byte_are_answered_once(cx: &mut TestAppContext) {
    let page = big5(&format!("{ACCOUNT_PROMPT}{PASSWORD_PROMPT}"));
    let chunks: Vec<_> = page.chunks(1).map(|byte| (0, byte)).collect();
    let server = site_sending(&chunks);
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, BOTH_LINES);
    started.sends_nothing_after(&server, BOTH_LINES);
}

#[gpui::test]
fn an_account_that_is_refused_is_not_sent_again(cx: &mut TestAppContext) {
    let answers = vec![(ACCOUNT_LINE, big5(ACCOUNT_PROMPT))];
    let server = FakeServer::start_answering(login_page_at_once(), answer_from(answers));
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, ACCOUNT_LINE);
    started.sends_nothing_after(&server, ACCOUNT_LINE);
    assert!(started.client.shows(SEND_PASSWORD_BUTTON));
}

fn nothing_is_sent_with(settings: &str, kept: &PasswordsInMemory, cx: &mut TestAppContext) {
    let server = asking_for_both_then("");
    let options = ConnectOptions::new(server.endpoint());
    let mut started = Started::with(options, settings, kept, cx);
    started.client.wait_for_page_with("請輸入代號");
    started.sends_nothing_after(&server, b"");
}

#[gpui::test]
fn nothing_is_sent_when_the_automatic_login_is_off(cx: &mut TestAppContext) {
    let settings = logging_in_at(SITE).replace("true", "false");
    nothing_is_sent_with(&settings, &saved_for(&[SITE]), cx);
}

#[gpui::test]
fn nothing_is_sent_without_an_account(cx: &mut TestAppContext) {
    let settings = logging_in_at(SITE).replace("Noir3068", "");
    nothing_is_sent_with(&settings, &saved_for(&[SITE]), cx);
}

#[gpui::test]
fn nothing_is_sent_without_a_saved_password(cx: &mut TestAppContext) {
    nothing_is_sent_with(&logging_in_at(SITE), &saved_for(&[OTHER]), cx);
}

#[gpui::test]
fn nothing_is_sent_when_the_password_cannot_be_read(cx: &mut TestAppContext) {
    let server = asking_for_both_then("");
    let kept = saved_for(&[SITE]);
    kept.refuse_to_read(true);
    let options = ConnectOptions::new(server.endpoint());
    let mut started = Started::with(options, &logging_in_at(SITE), &kept, cx);
    started.client.wait_for_page_with("請輸入代號");
    started.sends_nothing_after(&server, b"");
    assert!(started.client.shows(PASSWORD_NOTICE));
}

#[gpui::test]
fn a_password_that_becomes_unreadable_after_the_account_is_mentioned(cx: &mut TestAppContext) {
    let (server, ask_for_the_password) = asking_for_the_password_when_told(PASSWORD_PROMPT);
    let kept = saved_for(&[SITE]);
    let options = ConnectOptions::new(server.endpoint());
    let mut started = Started::with(options, &logging_in_at(SITE), &kept, cx);
    started.wait_until_typed(&server, ACCOUNT_LINE);
    kept.refuse_to_read(true);
    ask_for_the_password.send(()).unwrap();
    started.client.wait_for_page_with("請輸入您的密碼");
    started.sends_nothing_after(&server, ACCOUNT_LINE);
    assert!(started.client.shows(PASSWORD_NOTICE));
    assert!(started.client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn a_site_reached_only_by_reconnecting_is_logged_in_to(cx: &mut TestAppContext) {
    let nobody_listens_here = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let options = ConnectOptions::new(endpoint_at(nobody_listens_here));
    let mut started = Started::with(options, &logging_in_at(SITE), &saved_for(&[SITE]), cx);
    started
        .client
        .wait_for_status(ConnectionStatus::Unreachable);

    let server = asking_for_both_then("");
    started
        .client
        .session
        .update(started.client.cx, |session, _| {
            session.connect_next_with(at(&server, SITE));
        });
    started.client.click_reconnect();
    started.wait_until_typed(&server, BOTH_LINES);
}

#[gpui::test]
fn reconnecting_after_a_login_does_not_log_in_again(cx: &mut TestAppContext) {
    let server = asking_for_both_then("");
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, BOTH_LINES);
    started.client.click_reconnect();
    started.client.wait_for_page_with("請輸入代號");
    assert_eq!(server.connection_count(), 2);
    started.sends_nothing_after(&server, BOTH_LINES);
    assert!(started.client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn a_connection_lost_before_the_account_prompt_uses_the_login_up(cx: &mut TestAppContext) {
    let server = FakeServer::start_with_one_script_per_visit([
        script(&[(0, b"hello")]),
        login_page_at_once(),
    ]);
    let mut started = Started::at(&server, cx);
    started.client.wait_for_page_with("hello");
    server.hang_up();
    started
        .client
        .wait_for_status(ConnectionStatus::Disconnected);
    started.client.click_reconnect();
    started.client.wait_for_page_with("請輸入代號");
    started.sends_nothing_after(&server, b"");
    assert!(started.client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn choosing_another_site_first_gives_up_the_login(cx: &mut TestAppContext) {
    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let options = ConnectOptions::new(endpoint_at(silent_site.local_addr().unwrap()));
    let settings = format!("{}{}", logging_in_at(SITE), logging_in_at(OTHER));
    let kept = saved_for(&[SITE, OTHER]);
    let mut started = Started::with(options, &settings, &kept, cx);
    let server = asking_for_both_then("");
    for (address, visits) in [(OTHER, 1), (SITE, 2)] {
        started
            .client
            .session
            .update(started.client.cx, |session, cx| {
                session.connect_to(at(&server, address), cx);
            });
        started.client.wait_for_page_with("請輸入代號");
        assert_eq!(server.connection_count(), visits);
        started.sends_nothing_after(&server, b"");
        assert!(started.client.shows(SEND_PASSWORD_BUTTON));
    }
}

fn typing_first_stops_the_login(type_x: impl Fn(&mut Client), cx: &mut TestAppContext) {
    let answers = vec![(&b"x"[..], big5(ACCOUNT_PROMPT))];
    let server = FakeServer::start_answering(script(&[(0, b"hello")]), answer_from(answers));
    let mut started = Started::at(&server, cx);
    started.client.wait_for_page_with("hello");
    type_x(&mut started.client);
    started.client.wait_for_page_with("請輸入代號");
    started.sends_nothing_after(&server, b"x");
    assert!(started.client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn a_key_before_the_account_stops_the_login(cx: &mut TestAppContext) {
    typing_first_stops_the_login(|client| client.cx.simulate_keystrokes("x"), cx);
}

#[gpui::test]
fn a_paste_before_the_account_stops_the_login(cx: &mut TestAppContext) {
    let paste = |client: &mut Client| {
        let text = ClipboardItem::new_string("x".to_owned());
        client.cx.write_to_clipboard(text);
        client.cx.simulate_keystrokes("ctrl-shift-v");
        client.pass(PAUSE_BETWEEN_PIECES);
    };
    typing_first_stops_the_login(paste, cx);
}

#[gpui::test]
fn the_password_button_before_the_account_stops_the_login(cx: &mut TestAppContext) {
    let answers = vec![(&b"hunter2"[..], big5(ACCOUNT_PROMPT))];
    let server = FakeServer::start_answering(script(&[(0, b"hello")]), answer_from(answers));
    let mut started = Started::at(&server, cx);
    started.client.wait_for_page_with("hello");
    started.client.click(SEND_PASSWORD_BUTTON);
    started.client.wait_for_page_with("請輸入代號");
    started.sends_nothing_after(&server, b"hunter2");
}

#[gpui::test]
fn turning_the_automatic_login_off_after_the_account_stops_the_login(cx: &mut TestAppContext) {
    let (server, ask_for_the_password) = asking_for_the_password_when_told(PASSWORD_PROMPT);
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, ACCOUNT_LINE);
    started.store.update(started.client.cx, |store, cx| {
        store.change(|settings| settings.stop_logging_in_at(SITE), cx);
    });
    ask_for_the_password.send(()).unwrap();
    started.client.wait_for_page_with("請輸入您的密碼");
    started.sends_nothing_after(&server, ACCOUNT_LINE);
    assert!(started.client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn typing_before_the_password_stops_the_login(cx: &mut TestAppContext) {
    let (server, ask_for_the_password) = asking_for_the_password_when_told(PASSWORD_PROMPT);
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, ACCOUNT_LINE);
    started.client.cx.simulate_keystrokes("x");
    ask_for_the_password.send(()).unwrap();
    started.client.wait_for_page_with("請輸入您的密碼");
    started.sends_nothing_after(&server, b"Noir3068\rx");
    assert!(started.client.shows(SEND_PASSWORD_BUTTON));
}

#[gpui::test]
fn composing_before_the_account_stops_the_login(cx: &mut TestAppContext) {
    let server = site_sending(&[(0, b"hello")]);
    let mut started = Started::at(&server, cx);
    started.client.wait_for_page_with("hello");
    started.client.compose("ㄇ");
    started.client.page_gets(&big5(ACCOUNT_PROMPT));
    assert!(started.client.page().contains("請輸入代號"));
    started.sends_nothing_after(&server, b"");
}

#[gpui::test]
fn composing_before_the_password_stops_the_login(cx: &mut TestAppContext) {
    let (server, ask_for_the_password) = asking_for_the_password_when_told(PASSWORD_PROMPT);
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, ACCOUNT_LINE);
    started.client.compose("ㄇ");
    ask_for_the_password.send(()).unwrap();
    started.client.wait_for_page_with("請輸入您的密碼");
    started.sends_nothing_after(&server, ACCOUNT_LINE);
}

#[gpui::test]
fn a_prompt_away_from_the_cursor_is_not_answered(cx: &mut TestAppContext) {
    let pages = [
        "\x1b[5;1H請輸入代號: \x1b[10;1H",
        "\x1b[2J\x1b[5;1H請輸入代號: \x1b[10;20H",
        "\x1b[2J\x1b[5;1H請輸入代號: \x1b[5;1H",
        "\x1b[2J\x1b[5;1H請輸入代號: \x1b[5;10H",
        "\x1b[2J\x1b[5;1H 請輸入代號: ",
        "\x1b[2J\x1b[5;1H請輸入您的密碼: last",
    ]
    .map(big5);
    let chunks: Vec<_> = pages.iter().map(|page| (0, &page[..])).collect();
    let server = site_sending(&chunks);
    let mut started = Started::at(&server, cx);
    started.client.wait_for_page_with("last");
    started.sends_nothing_after(&server, b"");
}

fn only_the_account_is_sent_when_the_site_then_shows(prompt: &str, cx: &mut TestAppContext) {
    let (server, ask_for_the_password) = asking_for_the_password_when_told(prompt);
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, ACCOUNT_LINE);
    ask_for_the_password.send(()).unwrap();
    started.client.wait_for_page_with("請輸入您的密碼");
    started.sends_nothing_after(&server, ACCOUNT_LINE);
}

#[gpui::test]
fn a_password_prompt_away_from_the_cursor_is_not_answered(cx: &mut TestAppContext) {
    let away = format!("{PASSWORD_PROMPT}\x1b[10;1H");
    only_the_account_is_sent_when_the_site_then_shows(&away, cx);
}

#[gpui::test]
fn a_password_prompt_after_other_text_on_its_line_is_not_answered(cx: &mut TestAppContext) {
    let quoted = PASSWORD_PROMPT.replace("請", "> 請");
    only_the_account_is_sent_when_the_site_then_shows(&quoted, cx);
}

#[gpui::test]
fn a_paste_still_being_asked_about_stops_the_login(cx: &mut TestAppContext) {
    let (server, ask_for_the_password) = asking_for_the_password_when_told(PASSWORD_PROMPT);
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, ACCOUNT_LINE);
    started.paste_what_has_to_be_asked_about();
    ask_for_the_password.send(()).unwrap();
    started.client.wait_for_page_with("請輸入您的密碼");
    started.sends_nothing_after(&server, ACCOUNT_LINE);
}

#[gpui::test]
fn a_refused_password_turns_the_automatic_login_off(cx: &mut TestAppContext) {
    let server = asking_for_both_then(&refused_and_asked_again());
    let kept = saved_for(&[SITE]);
    let options = ConnectOptions::new(server.endpoint());
    let mut started = Started::with(options, &logging_in_at(SITE), &kept, cx);
    started.client.wait_for_page_with("密碼不對");
    assert!(started.client.shows(LOGIN_NOTICE));
    assert!(!started.client.shows(LOGIN_STAYS_ON_NOTICE));
    started.sends_nothing_after(&server, BOTH_LINES);
    let file = started.settings_file();
    assert!(!file.contains("auto_login"), "{file}");
    assert!(file.contains("bbs_account = \"Noir3068\""), "{file}");
    assert_eq!(kept.password(SITE).as_deref(), Some("hunter2"));

    server.hang_up();
    started
        .client
        .wait_for_status(ConnectionStatus::Disconnected);
    assert!(started.client.shows(LOGIN_NOTICE));
    started.client.click_reconnect();
    assert!(!started.client.shows(LOGIN_NOTICE));
}

fn a_refusal_is_noticed_after(start: impl Fn(&mut Started), cx: &mut TestAppContext) {
    let server = asking_for_both_then("");
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, BOTH_LINES);
    start(&mut started);
    started.client.page_gets(&big5(REFUSED));
    assert!(started.client.shows(LOGIN_NOTICE));
    let file = started.settings_file();
    assert!(!file.contains("auto_login"), "{file}");
}

#[gpui::test]
fn a_refusal_is_noticed_while_text_is_being_composed(cx: &mut TestAppContext) {
    a_refusal_is_noticed_after(|started| started.client.compose("ㄇ"), cx);
}

#[gpui::test]
fn a_refusal_is_noticed_while_a_paste_is_being_asked_about(cx: &mut TestAppContext) {
    a_refusal_is_noticed_after(|started| started.paste_what_has_to_be_asked_about(), cx);
}

#[gpui::test]
fn the_refusal_notice_goes_away_with_another_site(cx: &mut TestAppContext) {
    let server = asking_for_both_then(&refused_and_asked_again());
    let mut started = Started::at(&server, cx);
    started.client.wait_for_page_with("密碼不對");
    assert!(started.client.shows(LOGIN_NOTICE));

    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("wss://{}/bbs", silent_site.local_addr().unwrap());
    let other = Site::websocket(&address).unwrap();
    let live = started.client.live.clone();
    started.client.cx.update(|window, cx| {
        live.update(cx, |live, cx| live.connect_to(&other, window, cx));
    });
    assert!(!started.client.shows(LOGIN_NOTICE));
}

#[gpui::test]
fn an_automatic_login_that_could_not_be_turned_off_in_the_file_is_not_reported_as_off(
    cx: &mut TestAppContext,
) {
    let server = asking_for_both_then("");
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, BOTH_LINES);
    let in_the_way = started.settings.path().join("settings.toml.new");
    std::fs::create_dir(&in_the_way).unwrap();
    started.client.page_gets(&big5(&refused_and_asked_again()));
    started.sends_nothing_after(&server, BOTH_LINES);
    for palette in [Palette::Vga, Palette::Campbell] {
        assert_eq!(started.settings_file(), logging_in_at(SITE));
        assert!(!started.client.shows(LOGIN_NOTICE));
        assert!(started.client.shows(LOGIN_STAYS_ON_NOTICE));
        started.choose(palette);
    }

    std::fs::remove_dir(&in_the_way).unwrap();
    started.choose(Palette::Vga);
    let file = started.settings_file();
    assert!(!file.contains("auto_login"), "{file}");
    assert!(started.client.shows(LOGIN_NOTICE));
    assert!(!started.client.shows(LOGIN_STAYS_ON_NOTICE));

    started.client.click_reconnect();
    assert!(!started.client.shows(LOGIN_NOTICE));
}

#[gpui::test]
fn a_file_changed_elsewhere_that_still_logs_in_is_not_reported_as_off(cx: &mut TestAppContext) {
    let server = asking_for_both_then("");
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, BOTH_LINES);
    let in_the_way = started.settings.path().join("settings.toml.new");
    std::fs::create_dir(&in_the_way).unwrap();
    started.client.page_gets(&big5(REFUSED));
    assert!(started.client.shows(LOGIN_STAYS_ON_NOTICE));

    std::fs::remove_dir(&in_the_way).unwrap();
    let changed_elsewhere = format!("cursor_blinks = false\n{}", logging_in_at(SITE));
    std::fs::write(
        started.settings.path().join("settings.toml"),
        changed_elsewhere,
    )
    .unwrap();
    started.choose(Palette::Vga);
    let file = started.settings_file();
    assert!(file.contains("auto_login = true"), "{file}");
    assert!(!started.client.shows(LOGIN_NOTICE));
    assert!(started.client.shows(LOGIN_STAYS_ON_NOTICE));

    started.client.click_reconnect();
    assert!(!started.client.shows(LOGIN_STAYS_ON_NOTICE));
}

#[gpui::test]
fn a_password_the_person_typed_wrong_leaves_the_automatic_login_on(cx: &mut TestAppContext) {
    let answers = vec![
        (ACCOUNT_LINE, big5(PASSWORD_PROMPT)),
        (b"x", big5(&refused_and_asked_again())),
    ];
    let server = FakeServer::start_answering(login_page_at_once(), answer_from(answers));
    let mut started = Started::at(&server, cx);
    started.wait_until_typed(&server, BOTH_LINES);
    started.client.cx.simulate_keystrokes("x");
    started.client.wait_for_page_with("密碼不對");
    started.sends_nothing_after(&server, b"Noir3068\rhunter2\rx");
    assert!(!started.client.shows(LOGIN_NOTICE));
    assert_eq!(started.settings_file(), logging_in_at(SITE));
}
