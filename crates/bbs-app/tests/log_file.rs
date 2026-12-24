use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bbs_app::destination::Destination;
use bbs_app::live_window::{LiveWindow, SEND_PASSWORD_BUTTON};
use bbs_app::log_file;
use bbs_app::passwords::{Password, Passwords};
use bbs_app::passwords_in_memory::PasswordsInMemory;
use bbs_app::session::{ConnectionStatus, Session};
use bbs_app::settings::Settings;
use bbs_app::settings_store::SettingsStore;
use bbs_app::site::Site;
use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::{FakeServer, endpoint_at};
use bbs_net::{ConnectOptions, Endpoint};
use gpui::{AppContext, Entity, EntityInputHandler, Modifiers, TestAppContext};

const TIMEOUT: Duration = Duration::from_secs(10);

fn empty_directory() -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("log-file");
    let _ = std::fs::remove_dir_all(&directory);
    directory
}

fn wait_for_status(
    session: &Entity<Session>,
    status: ConnectionStatus,
    cx: &mut TestAppContext,
) -> String {
    let deadline = Instant::now() + TIMEOUT;
    while session.read_with(cx, |session, _| session.status()) != status {
        assert!(Instant::now() < deadline, "never {status:?}");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(2));
    }
    session.read_with(cx, |session, cx| session.model().read(cx).snapshot())
}

fn without_timestamps(log: &str) -> String {
    log.lines()
        .map(|line| line.split_once(' ').expect("a timestamp comes first").1)
        .collect::<Vec<_>>()
        .join("\n")
}

fn site_refusing_with(body: &'static str) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut visitor, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            visitor.read_exact(&mut byte).unwrap();
            request.extend(byte);
        }
        write!(
            visitor,
            "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    address
}

fn to(endpoint: Endpoint) -> Destination {
    Destination {
        options: ConnectOptions::new(endpoint),
        site: Site::ptt(),
    }
}

fn type_password_in_the_window(log: &Path, cx: &mut TestAppContext) {
    let site = FakeServer::start(Recording::default());
    cx.update(gpui_kit::init);
    let session = cx.new(|cx| Session::start(to(site.endpoint()), cx));
    wait_for_status(&session, ConnectionStatus::Connected, cx);
    let shown = session.clone();
    let (live, window) = cx.add_window_view(|window, cx| LiveWindow::new(shown, window, cx));
    window.simulate_input("hunter2");
    window.update(|window, cx| {
        let grid = live.read(cx).grid().clone();
        grid.update(cx, |grid, cx| {
            grid.replace_and_mark_text_in_range(None, "ㄇㄧˋ", None, window, cx);
            grid.replace_text_in_range(None, "祕密🤫", window, cx);
        });
    });
    window.simulate_keystrokes("ctrl-x up enter");
    site.wait_for_upstream(
        |bytes| bytes == b"hunter2\xaf\xa6\xb1\x4b\x18\x1b[A\r",
        TIMEOUT,
    );
    site.hang_up();
    type_before_the_hang_up_shows(&session, log, cx);
    wait_for_status(&session, ConnectionStatus::Disconnected, cx);
}

fn send_a_saved_password(cx: &mut TestAppContext) {
    let server = FakeServer::start(Recording::default());
    let site = Site::ptt();
    let saved = Passwords::kept_in(PasswordsInMemory::default());
    saved
        .save(&site, &Password::new("correcthorse").unwrap())
        .unwrap();
    let session = cx.new(|cx| Session::start(to(server.endpoint()), cx));
    wait_for_status(&session, ConnectionStatus::Connected, cx);
    let store = cx.new(|_| SettingsStore::unsaved(Settings::default()));
    let passwords = cx.new(|_| saved);
    let (_, window) = cx.add_window_view(|window, cx| {
        let mut live = LiveWindow::new(session, window, cx);
        live.give_settings(store, passwords, cx);
        live
    });
    window.run_until_parked();
    let button = window.debug_bounds(SEND_PASSWORD_BUTTON).unwrap();
    window.simulate_click(button.center(), Modifiers::none());
    server.wait_for_upstream(|bytes| bytes == b"correcthorse", TIMEOUT);
}

fn log_in_automatically(cx: &mut TestAppContext) {
    let server = FakeServer::start(Recording {
        chunks: ["請輸入代號: ", "\r\n請輸入您的密碼: ", "\r\n密碼不對喔！"]
            .map(|text| Chunk {
                at: Duration::ZERO,
                bytes: bbs_codec::encode(text).unwrap(),
            })
            .to_vec(),
    });
    let site = Site::ptt().with_login("batterystaple", true).unwrap();
    let saved = Passwords::kept_in(PasswordsInMemory::default());
    saved
        .save(&site, &Password::new("correcthorse").unwrap())
        .unwrap();
    let session = cx.new(|cx| Session::start(to(server.endpoint()), cx));
    let store = cx.new(|_| {
        SettingsStore::unsaved(Settings {
            sites: vec![site],
            ..Settings::default()
        })
    });
    let (settings, passwords) = (store.clone(), cx.new(|_| saved));
    let (_, window) = cx.add_window_view(|window, cx| {
        let mut live = LiveWindow::new(session, window, cx);
        live.give_settings(settings, passwords, cx);
        live.log_in_once(cx);
        live
    });
    let deadline = Instant::now() + TIMEOUT;
    while store.read_with(window, |store, _| store.settings().site().logs_in()) {
        assert!(Instant::now() < deadline, "the refusal is not noticed");
        window.run_until_parked();
        std::thread::sleep(Duration::from_millis(2));
    }
    server.wait_for_upstream(|bytes| bytes == b"batterystaple\rcorrecthorse\r", TIMEOUT);
}

fn type_before_the_hang_up_shows(session: &Entity<Session>, log: &Path, cx: &mut TestAppContext) {
    let deadline = Instant::now() + TIMEOUT;
    while !std::fs::read_to_string(log)
        .unwrap()
        .contains("could not send")
    {
        assert!(Instant::now() < deadline, "a failed send is not logged");
        std::thread::sleep(Duration::from_millis(5));
        session.update(cx, |session, _| session.send(b"swordfish".to_vec()));
    }
}

#[derive(Default)]
struct UsualPanicOutput {
    message: String,
    location: String,
}

fn replace_the_usual_panic_hook() -> Arc<Mutex<UsualPanicOutput>> {
    let output = Arc::new(Mutex::new(UsualPanicOutput::default()));
    let written = output.clone();
    let print_to_the_test_output = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        *written.lock().unwrap() = UsualPanicOutput {
            message: panic.payload_as_str().unwrap().to_owned(),
            location: panic.location().unwrap().to_string(),
        };
        print_to_the_test_output(panic);
    }));
    output
}

fn panic_quoting_the_screen() {
    std::thread::Builder::new()
        .name("draws-the-page".to_owned())
        .spawn(|| panic!("cannot draw {}", "private-mail"))
        .unwrap()
        .join()
        .unwrap_err();
}

#[gpui::test]
fn the_log_holds_errors_but_no_password_and_no_screen_content(cx: &mut TestAppContext) {
    let directory = empty_directory();
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("bbs-app.log"),
        "2026-01-01T00:00:00Z from the last start\n",
    )
    .unwrap();
    let usual_panic_output = replace_the_usual_panic_hook();
    let path = log_file::install(&directory).unwrap();
    assert_eq!(path.parent(), Some(directory.as_path()));
    cx.executor().allow_parking();

    let site = FakeServer::start(Recording {
        chunks: vec![Chunk {
            at: Duration::ZERO,
            bytes: b"private-mail\x1b[?7777h\x1b[8888z".to_vec(),
        }],
    });
    let session = cx.new(|cx| Session::start(to(site.endpoint()), cx));
    wait_for_status(&session, ConnectionStatus::Connected, cx);
    site.hang_up();
    let page = wait_for_status(&session, ConnectionStatus::Disconnected, cx);
    assert!(page.contains("private-mail"));

    let refusing = endpoint_at(site_refusing_with("private-mail"));
    let session = cx.new(|cx| Session::start(to(refusing), cx));
    wait_for_status(&session, ConnectionStatus::Unreachable, cx);

    type_password_in_the_window(&path, cx);
    send_a_saved_password(cx);
    log_in_automatically(cx);
    panic_quoting_the_screen();
    let usual_panic_output = std::mem::take(&mut *usual_panic_output.lock().unwrap());
    assert_eq!(usual_panic_output.message, "cannot draw private-mail");
    assert!(usual_panic_output.location.contains("log_file.rs:"));
    tracing::error!(target: "gpui_renderer_d3d11::directx_renderer", "device lost");
    tracing::warn!(target: "bbs_net::ssh", "remembered its SSH host key");
    tracing::warn!(target: "gpui::window", "chatty");
    tracing::error!(target: "tungstenite::protocol", "unvetted");

    let log = std::fs::read_to_string(&path).unwrap();
    for expected in [
        "from the last start",
        "Connected",
        "Disconnected",
        "403 Forbidden",
        "device lost",
        "remembered its SSH host key",
        "draws-the-page",
        &usual_panic_output.location,
    ] {
        assert!(log.contains(expected), "no {expected:?} in\n{log}");
    }
    assert!(!log.contains('\u{1b}'), "colour codes in {log:?}");
    let messages = without_timestamps(&log);
    for leaked in [
        "hunter2",
        "swordfish",
        "correcthorse",
        "batterystaple",
        "[98, 97",
        "[99, 111",
        "[104]",
        "[115",
        "keystroke",
        "Keystroke",
        "ctrl-x",
        "ㄇ",
        "祕",
        "密",
        "🤫",
        "1f92b",
        "private-mail",
        "7777",
        "8888",
        "chatty",
        "unvetted",
    ] {
        assert!(!messages.contains(leaked), "{leaked:?} is in\n{log}");
    }
}
