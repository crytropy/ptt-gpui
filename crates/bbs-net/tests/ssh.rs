use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use bbs_net::recording::Recording;
use bbs_net::test_support::{FakeSshServer, HostKey, LogIn, receive_until};
use bbs_net::{ConnectOptions, NetError, SshEndpoint, SshStep, connect};

const TIMEOUT: Duration = Duration::from_secs(10);
const ECDSA_KEY: &str = "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBKI0SkrojgaDgmi/9fdDH8jvcw12VxsCMIsV7gF7GPE8AnOj62/721SWW0ypQCULYAeet+2qn+gsQjp81F9ek+U=";

fn scratch_file(name: &str, extension: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("bbs-net-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}-{}.{extension}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn known_hosts_file(name: &str) -> PathBuf {
    scratch_file(name, "known_hosts")
}

fn trusting_first_key(endpoint: SshEndpoint, name: &str) -> ConnectOptions {
    ConnectOptions::new(endpoint).known_hosts(known_hosts_file(name))
}

fn listen() -> (TcpListener, SshEndpoint) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, SshEndpoint::new("127.0.0.1", port, "bbsu"))
}

fn line_that_breaks_once(
    is_broken: impl Fn(&FakeSshServer) -> bool + Send + 'static,
    server: &Arc<FakeSshServer>,
) -> SshEndpoint {
    let (listener, endpoint) = listen();
    let server = server.clone();
    std::thread::spawn(move || {
        let (mut visitor, _) = listener.accept().unwrap();
        let mut site = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        let mut upstream = (visitor.try_clone().unwrap(), site.try_clone().unwrap());
        std::thread::spawn(move || std::io::copy(&mut upstream.0, &mut upstream.1));
        let mut bytes = [0; 4096];
        while let Ok(length @ 1..) = site.read(&mut bytes) {
            if is_broken(&server) {
                break;
            }
            visitor.write_all(&bytes[..length]).unwrap();
        }
        visitor.shutdown(Shutdown::Both).unwrap();
    });
    endpoint
}

#[test]
fn without_a_known_hosts_file_no_site_is_trusted() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"never");
    let connection = connect(ConnectOptions::new(server.endpoint("bbsu")));

    let outcome = connection.worker.join().unwrap();

    assert!(
        matches!(outcome, Err(NetError::NoKnownHostsFile)),
        "{outcome:?}"
    );
    assert!(server.requests().is_empty(), "{:?}", server.requests());
}

#[test]
fn a_host_key_that_cannot_be_remembered_is_not_trusted() {
    let not_a_folder = scratch_file("not-a-folder", "txt");
    std::fs::write(&not_a_folder, "").unwrap();
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"never");
    let options = ConnectOptions::new(server.endpoint("bbsu"));
    let connection = connect(options.known_hosts(not_a_folder.join("known_hosts")));

    assert!(connection.established.blocking_recv().is_err());
    let outcome = connection.worker.join().unwrap();

    assert!(
        matches!(outcome, Err(NetError::KnownHosts(_))),
        "{outcome:?}"
    );
    assert!(server.requests().is_empty(), "{:?}", server.requests());
}

#[test]
fn ptt_over_ssh_logs_in_as_bbsu_on_port_22() {
    let ptt = SshEndpoint::ptt();
    assert_eq!((ptt.host(), ptt.port(), ptt.user()), ("ptt.cc", 22, "bbsu"));
}

#[test]
fn a_host_name_is_the_same_host_in_any_case() {
    assert_eq!(
        SshEndpoint::new("PTT.cc", 22, "bbsu"),
        SshEndpoint::new("ptt.cc", 22, "bbsu")
    );
}

#[test]
fn asks_for_an_80_by_24_vt100_pty_before_the_shell() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"welcome");
    let mut connection = connect(trusting_first_key(server.endpoint("bbsu"), "pty"));

    let received = receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"welcome",
        TIMEOUT,
    );

    assert_eq!(received, b"welcome");
    assert_eq!(
        server.requests(),
        [
            "log in bbsu with none",
            "open session",
            "pty vt100 80x24",
            "shell"
        ]
    );
}

#[test]
fn a_refused_login_pty_or_shell_is_named_and_nothing_more_is_asked() {
    let requests = [
        "log in bbsu with none",
        "open session",
        "pty vt100 80x24",
        "shell",
    ];
    for (step, asked) in [
        (SshStep::LogIn, &requests[..0]),
        (SshStep::Pty, &requests[..3]),
        (SshStep::Shell, &requests[..]),
    ] {
        let server = FakeSshServer::start_refusing(step);
        let connection = connect(trusting_first_key(server.endpoint("bbsu"), "refused"));

        assert!(connection.established.blocking_recv().is_err(), "{step:?}");
        let outcome = connection.worker.join().unwrap();

        assert!(
            matches!(outcome, Err(NetError::SshRefused(refused)) if refused == step),
            "{step:?}: {outcome:?}"
        );
        assert_eq!(server.requests(), asked, "{step:?}");
    }
}

#[test]
fn a_page_sent_before_the_shell_is_confirmed_arrives_once_and_before_the_rest() {
    let server = FakeSshServer::start_greeting_before_the_shell_is_confirmed(b"first ", |_| {
        b"later".to_vec()
    });
    let mut connection = connect(trusting_first_key(server.endpoint("bbsu"), "early-page"));
    connection.outgoing.send(b"x".to_vec()).unwrap();

    let received = receive_until(
        &mut connection.incoming,
        |bytes| bytes.ends_with(b"later"),
        TIMEOUT,
    );

    assert_eq!(received, b"first later");
}

#[test]
fn every_question_in_every_round_gets_an_empty_answer() {
    let server = FakeSshServer::start(HostKey::First, LogIn::AfterRounds(&[2, 1, 0]), b"hi");
    let mut connection = connect(trusting_first_key(server.endpoint("bbs"), "questions"));

    receive_until(&mut connection.incoming, |bytes| bytes == b"hi", TIMEOUT);

    assert_eq!(
        server.requests()[0],
        r#"log in bbs with keyboard-interactive [["", ""], [""], []]"#
    );
}

#[test]
fn up_to_eight_questions_are_answered_before_giving_up_on_the_login() {
    const ONE_QUESTION_EACH: [usize; 9] = [1; 9];
    let outcome_after = |questions: usize| {
        let log_in = LogIn::AfterRounds(&ONE_QUESTION_EACH[..questions]);
        let server = FakeSshServer::start(HostKey::First, log_in, b"");
        let name = format!("{questions}-questions");
        let connection = connect(trusting_first_key(server.endpoint("bbs"), &name));
        let is_established = connection.established.blocking_recv().is_ok();
        drop(connection.outgoing);
        (
            is_established,
            connection.worker.join().unwrap(),
            server.requests(),
        )
    };
    for questions in [1, 7, 8] {
        let (is_established, outcome, requests) = outcome_after(questions);
        assert!(is_established, "{questions}: {outcome:?} {requests:?}");
    }
    let (is_established, outcome, _) = outcome_after(9);
    assert!(!is_established);
    assert!(
        matches!(outcome, Err(NetError::SshRefused(SshStep::LogIn))),
        "{outcome:?}"
    );
}

#[test]
fn typed_bytes_reach_the_site_unchanged() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"ready");
    let mut connection = connect(trusting_first_key(server.endpoint("bbsu"), "typed"));
    receive_until(&mut connection.incoming, |bytes| bytes == b"ready", TIMEOUT);

    let typed = "a中\u{ff}\r"
        .as_bytes()
        .iter()
        .copied()
        .chain([0xFF])
        .collect::<Vec<_>>();
    connection.outgoing.send(typed.clone()).unwrap();

    assert_eq!(
        server.wait_for_upstream(|bytes| bytes.len() >= typed.len(), TIMEOUT),
        typed
    );
}

#[test]
fn bytes_typed_while_connecting_are_sent_once_the_shell_is_open() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"");
    let connection = connect(trusting_first_key(server.endpoint("bbsu"), "early"));
    connection.outgoing.send(b"early".to_vec()).unwrap();

    assert_eq!(
        server.wait_for_upstream(|bytes| bytes.len() >= 5, TIMEOUT),
        b"early"
    );
}

#[test]
fn the_connection_ends_when_the_site_hangs_up() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"bye");
    let mut connection = connect(trusting_first_key(server.endpoint("bbsu"), "site-hangs-up"));
    receive_until(&mut connection.incoming, |bytes| bytes == b"bye", TIMEOUT);

    server.hang_up();

    assert!(connection.worker.join().unwrap().is_ok());
}

#[test]
fn a_line_that_breaks_without_a_goodbye_is_an_error() {
    let server = Arc::new(FakeSshServer::start_answering(
        HostKey::First,
        LogIn::WithNone,
        b"x",
        |_| b"never arrives".to_vec(),
    ));
    let was_typed_at =
        |server: &FakeSshServer| !server.wait_for_upstream(|_| true, TIMEOUT).is_empty();
    let endpoint = line_that_breaks_once(was_typed_at, &server);
    let mut connection = connect(trusting_first_key(endpoint, "broken-line"));
    receive_until(&mut connection.incoming, |bytes| bytes == b"x", TIMEOUT);

    connection.outgoing.send(b"q".to_vec()).unwrap();

    let outcome = connection.worker.join().unwrap();
    assert!(matches!(outcome, Err(NetError::Ssh(_))), "{outcome:?}");
}

#[test]
fn a_line_that_breaks_while_opening_the_shell_is_not_a_refusal() {
    for step in [
        "log in bbsu with none",
        "open session",
        "pty vt100 80x24",
        "shell",
    ] {
        let server = Arc::new(FakeSshServer::start(
            HostKey::First,
            LogIn::WithNone,
            b"never arrives",
        ));
        let has_asked_for_step =
            move |server: &FakeSshServer| server.requests().iter().any(|seen| seen == step);
        let endpoint = line_that_breaks_once(has_asked_for_step, &server);
        let connection = connect(trusting_first_key(endpoint, "broken-opening"));

        let outcome = connection.worker.join().unwrap();

        assert!(
            matches!(outcome, Err(NetError::Ssh(_))),
            "{step}: {outcome:?}"
        );
    }
}

#[test]
fn connecting_gives_up_on_an_ssh_site_that_never_answers() {
    let (silent_site, endpoint) = listen();
    let options = trusting_first_key(endpoint, "never-answers");
    let connection = connect(options.connect_timeout(Duration::from_millis(100)));
    let (mut visitor, _) = silent_site.accept().unwrap();
    visitor.set_read_timeout(Some(TIMEOUT)).unwrap();

    visitor
        .read_to_end(&mut Vec::new())
        .expect("the visitor gives up");

    let outcome = connection.worker.join().unwrap();
    assert!(
        matches!(outcome, Err(NetError::ConnectTimedOut)),
        "{outcome:?}"
    );
}

#[test]
fn hanging_up_while_an_ssh_site_has_not_answered_closes_the_socket_at_once() {
    let (silent_site, endpoint) = listen();
    let connection = connect(trusting_first_key(endpoint, "hang-up-early"));
    let (mut visitor, _) = silent_site.accept().unwrap();
    visitor.set_read_timeout(Some(TIMEOUT)).unwrap();

    drop(connection.outgoing);

    visitor
        .read_to_end(&mut Vec::new())
        .expect("the visitor leaves");
    assert!(connection.worker.join().unwrap().is_ok());
}

#[test]
fn hanging_up_closes_the_shell() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"x");
    let mut connection = connect(trusting_first_key(server.endpoint("bbsu"), "we-hang-up"));
    receive_until(&mut connection.incoming, |bytes| bytes == b"x", TIMEOUT);

    drop(connection.outgoing);

    assert!(connection.worker.join().unwrap().is_ok());
    server.wait_for_request("close", TIMEOUT);
}

#[test]
fn bytes_typed_just_before_hanging_up_still_reach_the_site() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"x");
    let mut connection = connect(trusting_first_key(server.endpoint("bbsu"), "last-words"));
    receive_until(&mut connection.incoming, |bytes| bytes == b"x", TIMEOUT);

    connection.outgoing.send(b"last words".to_vec()).unwrap();
    drop(connection.outgoing);

    assert!(connection.worker.join().unwrap().is_ok());
    server.wait_for_upstream(|bytes| bytes == b"last words", TIMEOUT);
}

#[test]
fn recording_an_ssh_session_holds_what_the_site_sent_and_not_what_was_typed() {
    let server =
        FakeSshServer::start_answering(HostKey::First, LogIn::WithNone, b"password: ", |_| {
            b"welcome back".to_vec()
        });
    let recording_file = scratch_file("over-ssh", "rec");
    let options = trusting_first_key(server.endpoint("bbsu"), "recording");
    let mut connection = connect(options.record_to(&recording_file));
    receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"password: ",
        TIMEOUT,
    );
    connection.outgoing.send(b"hunter2".to_vec()).unwrap();
    receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"welcome back",
        TIMEOUT,
    );
    drop(connection.outgoing);
    connection.worker.join().unwrap().unwrap();

    let recording = Recording::parse(&std::fs::read_to_string(&recording_file).unwrap()).unwrap();
    let recorded: Vec<u8> = recording
        .chunks
        .into_iter()
        .flat_map(|chunk| chunk.bytes)
        .collect();
    assert_eq!(recorded, b"password: welcome back");
}

#[test]
fn an_ssh_connection_ends_when_its_recording_cannot_be_created() {
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"never recorded");
    let options = trusting_first_key(server.endpoint("bbsu"), "no-recording");
    let connection = connect(options.record_to(std::env::temp_dir()));
    assert_eq!(connection.established.blocking_recv(), Ok(()));
    drop(connection.outgoing);

    let outcome = connection.worker.join().unwrap();

    assert!(matches!(outcome, Err(NetError::Io(_))), "{outcome:?}");
}

#[test]
fn each_host_key_is_remembered_for_its_own_host_and_port() {
    let known_hosts = known_hosts_file("two-sites");
    for key in [HostKey::First, HostKey::Second] {
        let server = FakeSshServer::start(key, LogIn::WithNone, b"welcome");
        let mut connection =
            connect(ConnectOptions::new(server.endpoint("bbsu")).known_hosts(&known_hosts));

        receive_until(
            &mut connection.incoming,
            |bytes| bytes == b"welcome",
            TIMEOUT,
        );

        let learned = std::fs::read_to_string(&known_hosts).unwrap();
        let site = format!("[127.0.0.1]:{} ssh-ed25519 ", server.port());
        assert!(
            learned.lines().any(|line| line.starts_with(&site)),
            "{site}: {learned}"
        );
    }
}

#[test]
fn the_first_host_key_is_remembered_and_a_changed_one_is_refused() {
    let known_hosts = known_hosts_file("changed-key");
    let first = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"one");
    let mut connection =
        connect(ConnectOptions::new(first.endpoint("bbsu")).known_hosts(&known_hosts));
    receive_until(&mut connection.incoming, |bytes| bytes == b"one", TIMEOUT);
    drop(connection.outgoing);
    connection.worker.join().unwrap().unwrap();

    let second = FakeSshServer::start(HostKey::Second, LogIn::WithNone, b"two");
    let learned = std::fs::read_to_string(&known_hosts).unwrap();
    let moved_to_second = learned.replace(
        &format!("]:{} ", first.port()),
        &format!("]:{} ", second.port()),
    );
    assert_ne!(moved_to_second, learned);
    std::fs::write(&known_hosts, moved_to_second).unwrap();

    let refused = connect(ConnectOptions::new(second.endpoint("bbsu")).known_hosts(&known_hosts));
    drop(refused.incoming);
    let outcome = refused.worker.join().unwrap();

    match outcome {
        Err(error @ NetError::HostKeyChanged { .. }) => {
            assert!(error.to_string().contains("SHA256:"), "{error}");
        }
        outcome => panic!("{outcome:?}"),
    }
    assert!(!second.requests().iter().any(|request| request == "shell"));
}

#[test]
fn a_changed_host_key_of_another_kind_is_refused_and_not_remembered() {
    let known_hosts = known_hosts_file("changed-kind-of-key");
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"in the middle");
    let remembered = format!("[127.0.0.1]:{} {ECDSA_KEY}\n", server.port());
    std::fs::write(&known_hosts, &remembered).unwrap();

    let connection =
        connect(ConnectOptions::new(server.endpoint("bbsu")).known_hosts(&known_hosts));
    connection.outgoing.send(b"password".to_vec()).unwrap();
    drop(connection.incoming);
    let outcome = connection.worker.join().unwrap();

    assert!(
        matches!(outcome, Err(NetError::HostKeyChanged { .. })),
        "{outcome:?}, the site saw {:?}, known_hosts is now {}",
        server.requests(),
        std::fs::read_to_string(&known_hosts).unwrap()
    );
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    assert_eq!(std::fs::read_to_string(&known_hosts).unwrap(), remembered);
}

#[test]
fn a_remembered_host_key_lets_the_site_in_again() {
    let known_hosts = known_hosts_file("same-key");
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"again");
    for _ in 0..2 {
        let mut connection =
            connect(ConnectOptions::new(server.endpoint("bbsu")).known_hosts(&known_hosts));
        receive_until(&mut connection.incoming, |bytes| bytes == b"again", TIMEOUT);
    }
    let learned = std::fs::read_to_string(&known_hosts).unwrap();
    assert_eq!(learned.lines().filter(|line| !line.is_empty()).count(), 1);
}

#[test]
fn a_site_with_several_remembered_host_keys_may_show_any_of_them() {
    let known_hosts = known_hosts_file("several-keys");
    let server = FakeSshServer::start(HostKey::First, LogIn::WithNone, b"welcome");
    let options = ConnectOptions::new(server.endpoint("bbsu")).known_hosts(&known_hosts);
    let mut first_visit = connect(options.clone());
    receive_until(
        &mut first_visit.incoming,
        |bytes| bytes == b"welcome",
        TIMEOUT,
    );
    let learned = std::fs::read_to_string(&known_hosts).unwrap();
    let remembered = format!(
        "[127.0.0.1]:{} {ECDSA_KEY}\n{}\n",
        server.port(),
        learned.trim()
    );
    std::fs::write(&known_hosts, &remembered).unwrap();

    let mut second_visit = connect(options);

    receive_until(
        &mut second_visit.incoming,
        |bytes| bytes == b"welcome",
        TIMEOUT,
    );
    assert_eq!(std::fs::read_to_string(&known_hosts).unwrap(), remembered);
}

#[test]
fn an_agent_cannot_connect_to_a_real_site_over_ssh() {
    if std::env::var_os("CLAUDECODE").is_none() {
        let as_an_agent = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "an_agent_cannot_connect_to_a_real_site_over_ssh"])
            .env("CLAUDECODE", "1")
            .status()
            .unwrap();
        assert!(as_an_agent.success());
        return;
    }
    let reserved_for_documentation = SshEndpoint::new("192.0.2.1", 22, "bbsu");
    let connection = connect(ConnectOptions::new(reserved_for_documentation));
    let outcome = connection.worker.join().unwrap();
    assert!(
        matches!(outcome, Err(NetError::OnlyAPersonMayConnect)),
        "{outcome:?}"
    );
}
