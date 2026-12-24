use std::fs;
use std::path::PathBuf;

use bbs_app::{
    palette::Palette,
    settings::{FontSettings, Settings},
    settings_store::{Problem, SettingsFile},
    site::{ConnectionKind, Encoding, Site, SiteError},
};
use bbs_net::{Endpoint, SshEndpoint, Target};
use tempfile::TempDir;

const EVERYTHING_CHANGED: &str = r#"cursor_blinks = false
palette = "campbell"

[font]
family = "MingLiU"
size = 24

[[sites]]
connection = "websocket"
address = "wss://example.invalid/bbs"
encoding = "big5-uao"
"#;

fn everything_changed() -> Settings {
    Settings {
        cursor_blinks: false,
        palette: Palette::Campbell,
        font: FontSettings {
            family: "MingLiU".to_owned(),
            size: Some(24),
        },
        sites: vec![Site::websocket("wss://example.invalid/bbs").unwrap()],
    }
}

struct Folder {
    folder: TempDir,
    path: PathBuf,
}

impl Folder {
    fn empty() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ptt-gpui").join("settings.toml");
        Self { folder, path }
    }

    fn with(contents: impl AsRef<[u8]>) -> Self {
        let folder = Self::empty();
        fs::create_dir_all(folder.path.parent().unwrap()).unwrap();
        fs::write(&folder.path, contents).unwrap();
        folder
    }

    fn load(&self) -> (Settings, Option<Problem>) {
        SettingsFile::at(self.path.clone()).load()
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[test]
fn without_a_file_the_defaults_are_used_and_nothing_is_written() {
    let folder = Folder::empty();
    let (settings, problem) = folder.load();
    assert_eq!(problem, None);
    assert_eq!(settings.font.family, "Sarasa Mono TC");
    assert_eq!(settings.font.size, None);
    assert_eq!(settings.palette, Palette::Pcman);
    assert!(settings.cursor_blinks);
    assert_eq!(settings.site().address(), "wss://ws.ptt.cc/bbs");
    assert_eq!(fs::read_dir(folder.folder.path()).unwrap().count(), 0);
}

#[test]
fn saved_settings_come_back_and_the_file_is_the_documented_toml() {
    let folder = Folder::empty();
    SettingsFile::at(folder.path.clone())
        .save(&everything_changed())
        .unwrap();
    assert_eq!(
        fs::read_to_string(&folder.path).unwrap(),
        EVERYTHING_CHANGED
    );
    assert_eq!(folder.load(), (everything_changed(), None));
    assert_eq!(folder.files(), ["settings.toml"]);
}

#[test]
fn settings_left_out_of_the_file_keep_their_defaults() {
    let folder = Folder::with("\u{feff}[font]\r\nsize = 18\r\n");
    let (settings, problem) = folder.load();
    assert_eq!(problem, None);
    let expected = Settings {
        font: FontSettings {
            size: Some(18),
            ..FontSettings::default()
        },
        ..Settings::default()
    };
    assert_eq!(settings, expected);
}

#[test]
fn several_sites_fit_in_the_file_and_the_first_one_is_connected_to() {
    let folder = Folder::with(
        r#"
[[sites]]
address = "wss://one.invalid/bbs"
[[sites]]
address = "wss://two.invalid/bbs"
"#,
    );
    let (settings, problem) = folder.load();
    assert_eq!(problem, None);
    let addresses: Vec<_> = settings.sites.iter().map(Site::address).collect();
    assert_eq!(
        addresses,
        ["wss://one.invalid/bbs", "wss://two.invalid/bbs"]
    );
    assert_eq!(settings.site().address(), "wss://one.invalid/bbs");
}

#[test]
fn an_empty_list_of_sites_still_connects_to_ptt() {
    let (settings, problem) = Folder::with("sites = []").load();
    assert_eq!(problem, None);
    assert_eq!(settings.site(), Site::ptt());
}

#[test]
fn a_broken_file_gives_the_defaults_and_says_which_line() {
    let cases: [(&[u8], Option<usize>); 7] = [
        (b"cursor_blinks = ", Some(1)),
        (b"cursor_blinks = true\npalette = \"purple\"", Some(2)),
        (b"\n\ncursor_blinks = \"yes\"", Some(3)),
        (b"[font]\nsize = -3", Some(2)),
        (b"sites = \"wss://example.invalid\"", Some(1)),
        (b"\xff\xfe\x00", None),
        (b"{\"json\": true}", Some(1)),
    ];
    for (contents, line) in cases {
        let (settings, problem) = Folder::with(contents).load();
        assert_eq!(settings, Settings::default());
        assert_eq!(
            problem,
            Some(Problem::Unreadable { line }),
            "{}",
            String::from_utf8_lossy(contents)
        );
    }
}

const TWO_USABLE_SITES_OF_SIX: &str = r#"palette = "vga"

[[sites]]
connection = "ssh"
address = "wss://ssh.invalid/bbs"
note = "kept as it is"

[[sites]]
connection = "websocket"
address = "wss://one.invalid/bbs"
encoding = "big5-uao"

[[sites]]
address = "ssh://bbsu@ptt.cc"
encoding = "utf-8"

[[sites]]
encoding = "utf-7"

[[sites]]
address = "ws://example.invalid"

[[sites]]
address = "wss://two.invalid/bbs"
"#;

#[test]
fn a_site_that_cannot_be_used_leaves_the_other_settings_alone() {
    let (settings, problem) = Folder::with(TWO_USABLE_SITES_OF_SIX).load();
    assert_eq!(
        problem,
        Some(Problem::UnusableSites {
            first_line: 3,
            count: 4
        })
    );
    assert_eq!(settings.palette, Palette::Vga);
    assert_eq!(
        listed(&settings),
        ["wss://one.invalid/bbs", "wss://two.invalid/bbs"]
    );
}

#[test]
fn a_site_that_cannot_be_used_stays_in_the_file() {
    let folder = Folder::with(TWO_USABLE_SITES_OF_SIX);
    let mut file = SettingsFile::at(folder.path.clone());
    file.load();
    let left = Some(Problem::UnusableSites {
        first_line: 13,
        count: 4,
    });
    for _ in 0..2 {
        assert_eq!(file.save(&everything_changed()).unwrap(), left);
    }
    let expected = format!(
        "{EVERYTHING_CHANGED}{}",
        r#"
[[sites]]
address = "wss://ssh.invalid/bbs"
connection = "ssh"
note = "kept as it is"

[[sites]]
address = "ssh://bbsu@ptt.cc"
encoding = "utf-8"

[[sites]]
encoding = "utf-7"

[[sites]]
address = "ws://example.invalid"
"#
    );
    assert_eq!(fs::read_to_string(&folder.path).unwrap(), expected);
    assert_eq!(folder.load(), (everything_changed(), left));
    assert_eq!(folder.files(), ["settings.toml"]);
}

#[test]
fn something_that_is_no_site_at_all_stays_in_the_file_too() {
    let folder = Folder::with("sites = [\"wss://one.invalid\", 3]");
    let mut file = SettingsFile::at(folder.path.clone());
    let (settings, problem) = file.load();
    let left_on = |first_line| {
        Some(Problem::UnusableSites {
            first_line,
            count: 2,
        })
    };
    assert_eq!((settings.site(), problem), (Site::ptt(), left_on(1)));
    file.save(&settings).unwrap();
    let written = fs::read_to_string(&folder.path).unwrap();
    assert!(written.contains("\"wss://one.invalid\", 3"), "{written}");
    assert_eq!(folder.load(), (settings, left_on(3)));
}

#[test]
fn a_folder_in_the_place_of_the_file_gives_the_defaults() {
    let folder = Folder::empty();
    fs::create_dir_all(&folder.path).unwrap();
    let (settings, problem) = folder.load();
    assert_eq!(settings, Settings::default());
    assert_eq!(problem, Some(Problem::Unreadable { line: None }));
}

#[test]
fn saving_over_a_broken_file_keeps_it_next_to_the_new_one() {
    let folder = Folder::with("cursor_blinks = ");
    let mut file = SettingsFile::at(folder.path.clone());
    file.load();
    file.save(&everything_changed()).unwrap();
    assert_eq!(folder.load(), (everything_changed(), None));
    assert_eq!(folder.files(), ["settings.broken.toml", "settings.toml"]);
    let kept = folder.path.with_file_name("settings.broken.toml");
    assert_eq!(fs::read_to_string(&kept).unwrap(), "cursor_blinks = ");

    file.save(&Settings::default()).unwrap();
    assert_eq!(fs::read_to_string(&kept).unwrap(), "cursor_blinks = ");
}

#[test]
fn a_broken_file_that_was_deleted_meanwhile_does_not_stop_the_settings_from_being_saved() {
    let folder = Folder::with("cursor_blinks = ");
    let mut file = SettingsFile::at(folder.path.clone());
    file.load();
    fs::remove_file(&folder.path).unwrap();
    let saved = [(); 2].map(|()| {
        file.save(&everything_changed())
            .map_err(|error| error.kind())
    });
    assert_eq!(saved, [Ok(None), Ok(None)], "{:?}", folder.files());
    assert_eq!(folder.load(), (everything_changed(), None));
    assert_eq!(folder.files(), ["settings.toml"]);
}

#[test]
fn a_password_in_the_file_is_not_carried_into_the_next_one() {
    let folder = Folder::with(
        "password = \"hunter2\"\n[[sites]]\naddress = \"wss://one.invalid\"\npassword = \"hunter2\"",
    );
    let mut file = SettingsFile::at(folder.path.clone());
    let (settings, problem) = file.load();
    assert_eq!(problem, None);
    file.save(&settings).unwrap();
    let written = fs::read_to_string(&folder.path).unwrap();
    assert!(written.contains("wss://one.invalid"));
    assert!(!written.contains("hunter2") && !written.contains("password"));
}

#[test]
fn an_address_is_encrypted_names_a_host_and_has_no_login_in_it() {
    let refused = [
        ("", SiteError::NotEncrypted),
        ("ws://example.invalid/bbs", SiteError::NotEncrypted),
        ("https://example.invalid/bbs", SiteError::NotEncrypted),
        ("wss://", SiteError::NoHost),
        ("wss:///bbs", SiteError::NoHost),
        ("wss://:443/bbs", SiteError::NoHost),
        ("wss://exam ple.invalid/bbs", SiteError::NoHost),
        ("wss://exam\u{7}ple.invalid/bbs", SiteError::NoHost),
        ("wss://me:hunter2@example.invalid/bbs", SiteError::HasLogin),
        ("wss://me@example.invalid", SiteError::HasLogin),
        ("wss://example.invalid:99999/bbs", SiteError::BadPort),
        ("wss://example.invalid:port", SiteError::BadPort),
        ("wss://example.invalid:0", SiteError::BadPort),
        ("wss://example.invalid:+443", SiteError::BadPort),
        ("wss://example.invalid:", SiteError::BadPort),
        ("wss://[::1]:99999/bbs", SiteError::BadPort),
        ("wss://wss://example.invalid/bbs", SiteError::BadPort),
        ("wss://[::1/bbs", SiteError::NoHost),
    ];
    let longest = format!("wss://{}", "x".repeat(506));
    assert!(Site::websocket(&longest).is_ok());
    let too_long = Site::websocket(&format!("{longest}x"));
    assert_eq!(too_long, Err(SiteError::TooLong));
    for (address, error) in refused {
        assert_eq!(Site::websocket(address), Err(error), "{address}");
    }
    let site = Site::websocket(" wss://example.invalid/a@b ").unwrap();
    assert_eq!(site.address(), "wss://example.invalid/a@b");
    for address in ["wss://[::1]/bbs", "wss://[::1]:8443/bbs"] {
        assert_eq!(Site::websocket(address).unwrap().address(), address);
    }
}

#[test]
fn the_origin_is_the_one_ptt_wants_or_the_site_itself() {
    let cases = [
        (
            "wss://ws.ptt.cc/bbs",
            "wss://ws.ptt.cc/bbs",
            "https://term.ptt.cc",
        ),
        (
            "WSS://WS.PTT.CC/bbs",
            "wss://WS.PTT.CC/bbs",
            "https://term.ptt.cc",
        ),
        (
            "wss://example.invalid:8443/bbs?a=b",
            "wss://example.invalid:8443/bbs?a=b",
            "https://example.invalid:8443",
        ),
        (
            "wss://example.invalid?a=b",
            "wss://example.invalid?a=b",
            "https://example.invalid",
        ),
        (
            "wss://example.invalid#a",
            "wss://example.invalid#a",
            "https://example.invalid",
        ),
        (
            "wss://ws.ptt.cc.example.invalid",
            "wss://ws.ptt.cc.example.invalid",
            "https://ws.ptt.cc.example.invalid",
        ),
    ];
    for (address, url, origin) in cases {
        let Target::WebSocket(endpoint) = Site::websocket(address).unwrap().target() else {
            panic!("{address} is not a WebSocket site");
        };
        assert_eq!((endpoint.url(), endpoint.origin()), (url, origin));
    }
    assert_eq!(Site::ptt().target(), Target::WebSocket(Endpoint::ptt()));
}

#[test]
fn every_connection_goes_with_every_encoding() {
    for encoding in Encoding::ALL {
        for (connection, address) in [
            (ConnectionKind::Websocket, "wss://example.invalid/bbs"),
            (ConnectionKind::Ssh, "ssh://bbs@example.invalid"),
        ] {
            let site = Site::new(connection, encoding, address).unwrap();
            assert_eq!((site.connection(), site.encoding()), (connection, encoding));
        }
    }
}

#[test]
fn an_ssh_address_names_the_account_and_the_host() {
    let ssh = |address| Site::new(ConnectionKind::Ssh, Encoding::Utf8, address);
    let refused = [
        ("wss://ptt.cc", SiteError::NotSsh),
        ("ptt.cc", SiteError::NotSsh),
        ("ssh://ptt.cc", SiteError::NoAccount),
        ("ssh://@ptt.cc", SiteError::NoAccount),
        ("ssh://bb su@ptt.cc", SiteError::NoAccount),
        ("ssh://bbsu:hunter2@ptt.cc", SiteError::HasLogin),
        ("ssh://bbsu@", SiteError::NoHost),
        ("ssh://bbsu@pt t.cc", SiteError::NoHost),
        ("ssh://bbsu@me@ptt.cc", SiteError::NoHost),
        ("ssh://bbsu@ptt.cc:", SiteError::BadPort),
        ("ssh://bbsu@ptt.cc:port", SiteError::BadPort),
        ("ssh://bbsu@ptt.cc:99999", SiteError::BadPort),
        ("ssh://bbsu@ptt.cc:0", SiteError::BadPort),
        ("ssh://bbsu@ptt.cc:+22", SiteError::BadPort),
        ("ssh://bbsu@ptt.cc/path", SiteError::NoHost),
    ];
    for (address, error) in refused {
        assert_eq!(ssh(address), Err(error), "{address}");
    }
    assert_eq!(
        Site::new(
            ConnectionKind::Websocket,
            Encoding::Utf8,
            "ssh://bbsu@ptt.cc"
        ),
        Err(SiteError::NotEncrypted)
    );
}

#[test]
fn an_ssh_host_with_a_colon_is_refused_unless_it_is_in_one_pair_of_brackets() {
    for address in [
        "ssh://bbsu@fe80::1",
        "ssh://bbsu@::1",
        "ssh://bbsu@2001:db8::1",
        "ssh://bbsu@ptt.cc:22:22",
        "ssh://bbsu@[::1",
        "ssh://bbsu@[[::1]]",
        "ssh://bbsu@[]",
        "ssh://bbsu@[]:22",
    ] {
        let site = Site::new(ConnectionKind::Ssh, Encoding::Utf8, address);
        let target = site.map(|site| site.target());
        assert_eq!(target, Err(SiteError::NoHost), "{address}");
    }
}

#[test]
fn an_ssh_site_connects_to_its_host_and_port_as_its_account() {
    let target = |address| {
        Site::new(ConnectionKind::Ssh, Encoding::Utf8, address)
            .unwrap()
            .target()
    };
    assert_eq!(
        target(" SSH://bbs@example.invalid:2222 "),
        Target::Ssh(SshEndpoint::new("example.invalid", 2222, "bbs"))
    );
    assert_eq!(target("ssh://bbsu@ptt.cc"), Target::Ssh(SshEndpoint::ptt()));
    assert_eq!(
        target("ssh://bbs@[::1]:2222"),
        Target::Ssh(SshEndpoint::new("::1", 2222, "bbs"))
    );
    assert_eq!(
        target("ssh://bbs@[::1]"),
        Target::Ssh(SshEndpoint::new("::1", SshEndpoint::DEFAULT_PORT, "bbs"))
    );
    assert_eq!(Site::ptt_ssh().target(), Target::Ssh(SshEndpoint::ptt()));
    assert_eq!(
        (Site::ptt_ssh().connection(), Site::ptt_ssh().encoding()),
        (ConnectionKind::Ssh, Encoding::Utf8)
    );
}

#[test]
fn an_ssh_site_shows_the_host_it_connects_to() {
    let host = |address| {
        Site::new(ConnectionKind::Ssh, Encoding::Utf8, address)
            .unwrap()
            .host()
            .to_owned()
    };
    assert_eq!(host("ssh://bbs@[::1]:2222"), "::1");
    assert_eq!(host("ssh://bbsu@PTT.cc"), "ptt.cc");
}

#[test]
fn the_default_sites_are_ptt_over_websocket_and_over_ssh() {
    assert_eq!(Settings::default().sites, [Site::ptt(), Site::ptt_ssh()]);
    let (settings, _) = Folder::with("sites = []").load();
    assert_eq!(settings.listed_sites(), [Site::ptt(), Site::ptt_ssh()]);
}

#[test]
fn a_saved_password_is_named_after_where_it_would_be_sent() {
    let name = |address| Site::websocket(address).unwrap().password_name();
    assert_eq!(name("wss://ws.ptt.cc/bbs"), "wss://ws.ptt.cc/bbs");
    assert_eq!(name("WSS://WS.PTT.CC/bbs"), name("wss://ws.ptt.cc/bbs"));
    for elsewhere in ["wss://ws.ptt.cc.invalid/bbs", "wss://ws.ptt.cc:444/bbs"] {
        assert_ne!(name(elsewhere), name("wss://ws.ptt.cc/bbs"));
    }
}

fn listed(settings: &Settings) -> Vec<&str> {
    settings.sites.iter().map(Site::address).collect()
}

#[test]
fn sites_are_added_changed_removed_and_the_one_connected_to_comes_first() {
    let [one, two, three] = [
        "wss://one.invalid",
        "wss://two.invalid",
        "wss://three.invalid",
    ]
    .map(|address| Site::websocket(address).unwrap());
    let mut settings = Settings::default();
    settings.put_site(None, one.clone());
    settings.put_site(None, two.clone());
    assert_eq!(
        listed(&settings),
        [
            "wss://ws.ptt.cc/bbs",
            "ssh://bbsu@ptt.cc",
            "wss://one.invalid",
            "wss://two.invalid"
        ]
    );
    settings.put_site(Some(&one), three.clone());
    settings.connect_first_to(&two);
    assert_eq!(
        listed(&settings),
        [
            "wss://two.invalid",
            "wss://ws.ptt.cc/bbs",
            "ssh://bbsu@ptt.cc",
            "wss://three.invalid"
        ]
    );
    settings.remove_site(&two);
    settings.remove_site(&Site::ptt());
    settings.remove_site(&Site::ptt_ssh());
    assert_eq!(listed(&settings), ["wss://three.invalid"]);
    settings.remove_site(&three);
    assert_eq!(settings.sites, [Site::ptt(), Site::ptt_ssh()]);
}

#[test]
fn a_site_added_to_an_emptied_list_does_not_push_out_the_default_one() {
    let (mut settings, _) = Folder::with("sites = []").load();
    settings.put_site(None, Site::websocket("wss://one.invalid").unwrap());
    assert_eq!(
        listed(&settings),
        [
            "wss://ws.ptt.cc/bbs",
            "ssh://bbsu@ptt.cc",
            "wss://one.invalid"
        ]
    );
}

#[test]
fn a_default_site_removed_from_an_emptied_list_leaves_only_the_other_one() {
    for contents in [
        "sites = []",
        "[[sites]]\naddress = \"ws://example.invalid\"",
    ] {
        let (mut settings, _) = Folder::with(contents).load();
        settings.remove_site(&Site::ptt_ssh());
        assert_eq!(settings.listed_sites(), [Site::ptt()], "{contents}");
    }
}

#[test]
fn a_default_site_chosen_from_an_emptied_list_comes_first() {
    let (mut settings, _) = Folder::with("sites = []").load();
    settings.connect_first_to(&Site::ptt_ssh());
    assert_eq!(settings.sites, [Site::ptt_ssh(), Site::ptt()]);
}

#[test]
fn of_two_sites_at_one_address_the_chosen_one_comes_first() {
    let [first, second] = Encoding::ALL.map(|encoding| {
        Site::new(ConnectionKind::Websocket, encoding, "wss://one.invalid").unwrap()
    });
    let mut settings = Settings {
        sites: vec![first.clone(), second.clone()],
        ..Settings::default()
    };
    settings.connect_first_to(&second);
    assert_eq!(settings.sites, [second, first]);
}

#[test]
fn a_refused_password_turns_off_only_the_site_it_was_sent_to() {
    let [first, second] = ["one", "two"].map(|account| {
        let site = Site::websocket(&format!("wss://{account}.invalid")).unwrap();
        site.with_login(account, true).unwrap()
    });
    let mut settings = Settings {
        sites: vec![first.clone(), second.clone()],
        ..Settings::default()
    };
    let refused = second.password_name();
    assert_eq!(settings.site_logging_in_at(&refused), Some(&second));
    settings.stop_logging_in_at(&refused);
    let turned_off = second.with_login("two", false).unwrap();
    assert_eq!(settings.sites, [first, turned_off]);
    assert_eq!(settings.site_logging_in_at(&refused), None);
}

const PTT_LOGGING_IN: &str = r#"[[sites]]
connection = "websocket"
address = "wss://ws.ptt.cc/bbs"
encoding = "big5-uao"
bbs_account = "Noir3068"
auto_login = true
"#;

#[test]
fn the_account_and_the_automatic_login_come_back_from_the_file() {
    let folder = Folder::with(PTT_LOGGING_IN);
    let mut file = SettingsFile::at(folder.path.clone());
    let (settings, problem) = file.load();
    assert_eq!(problem, None);
    assert_eq!(settings.site().account(), "Noir3068");
    assert!(settings.site().logs_in());
    file.save(&settings).unwrap();
    let written = fs::read_to_string(&folder.path).unwrap();
    assert!(written.ends_with(PTT_LOGGING_IN), "{written}");
}

#[test]
fn an_automatic_login_without_a_usable_account_is_off() {
    let with = |account: &str| {
        let line = format!("{account}\nauto_login = true");
        let contents =
            PTT_LOGGING_IN.replace("bbs_account = \"Noir3068\"\nauto_login = true", &line);
        Folder::with(contents).load()
    };
    for account in [
        "",
        "bbs_account = \"\"",
        "bbs_account = \"a b\"",
        "bbs_account = \"帳號\"",
    ] {
        let (settings, problem) = with(account);
        assert_eq!((settings.site(), problem), (Site::ptt(), None), "{account}");
    }
}
