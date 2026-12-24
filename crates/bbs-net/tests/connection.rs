use std::io::Read;
use std::process::Command;
use std::time::{Duration, Instant};

use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::{FakeServer, endpoint_at, receive_until};
use bbs_net::{ConnectOptions, Connection, Endpoint, NetError, connect};
use tokio::sync::mpsc::unbounded_channel;

const IAC: u8 = 255;
const DO: u8 = 253;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const NAWS: u8 = 31;
const TIMEOUT: Duration = Duration::from_secs(5);

fn script(chunks: &[(u64, &[u8])]) -> Recording {
    Recording {
        chunks: chunks
            .iter()
            .map(|(ms, bytes)| Chunk {
                at: Duration::from_millis(*ms),
                bytes: bytes.to_vec(),
            })
            .collect(),
    }
}

fn scratch_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("bbs-net-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}-{}.rec", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn an_agent_cannot_connect_to_a_real_site() {
    if std::env::var_os("CLAUDECODE").is_none() {
        let as_an_agent = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "an_agent_cannot_connect_to_a_real_site"])
            .env("CLAUDECODE", "1")
            .status()
            .unwrap();
        assert!(as_an_agent.success());
        return;
    }
    let reserved_for_documentation = Endpoint::secure("wss://192.0.2.1/bbs", "").unwrap();
    let connection = connect(ConnectOptions::new(reserved_for_documentation));
    let outcome = connection.worker.join().unwrap();
    assert!(
        matches!(outcome, Err(NetError::OnlyAPersonMayConnect)),
        "{outcome:?}"
    );
}

#[test]
fn connects_to_local_server_with_origin_header() {
    let server = FakeServer::start(script(&[(0, b"welcome")]));
    let mut connection = connect(ConnectOptions::new(server.endpoint()));
    let received = receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"welcome",
        TIMEOUT,
    );
    assert_eq!(received, b"welcome");
    assert_eq!(
        server.request_header("origin").as_deref(),
        Some(Endpoint::ptt().origin())
    );
}

#[test]
fn negotiation_is_answered_and_iac_never_reaches_received_data() {
    let mut downstream = b"a".to_vec();
    downstream.extend_from_slice(&[IAC, DO, NAWS]);
    downstream.extend_from_slice(b"b");
    let server = FakeServer::start(script(&[(0, &downstream), (10, b"c")]));
    let mut connection = connect(ConnectOptions::new(server.endpoint()));

    let received = receive_until(
        &mut connection.incoming,
        |bytes| bytes.ends_with(b"c"),
        TIMEOUT,
    );
    assert_eq!(received, b"abc");

    let expected_reply = [IAC, WILL, NAWS, IAC, SB, NAWS, 0, 80, 0, 24, IAC, SE];
    let upstream = server.wait_for_upstream(|bytes| bytes.ends_with(&expected_reply), TIMEOUT);
    assert_eq!(upstream, expected_reply);
}

#[test]
fn sent_bytes_reach_the_server() {
    let server = FakeServer::start(script(&[]));
    let connection = connect(ConnectOptions::new(server.endpoint()));
    connection.outgoing.send(b"guest\r".to_vec()).unwrap();
    let upstream = server.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    assert_eq!(upstream, b"guest\r");
}

#[test]
fn recording_holds_raw_downstream_bytes_with_times() {
    let mut first = b"login: ".to_vec();
    first.extend_from_slice(&[IAC, DO, NAWS]);
    let server = FakeServer::start_answering(script(&[(0, &first)]), |upstream| {
        let is_enter = upstream == b"\r";
        if is_enter { b"done".to_vec() } else { vec![] }
    });
    let path = scratch_file("downstream");
    let mut connection = connect(ConnectOptions::new(server.endpoint()).record_to(&path));

    receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"login: ",
        TIMEOUT,
    );
    std::thread::sleep(Duration::from_millis(150));
    connection.outgoing.send(b"\r".to_vec()).unwrap();
    receive_until(&mut connection.incoming, |bytes| bytes == b"done", TIMEOUT);
    drop(connection.outgoing);
    connection.worker.join().unwrap().unwrap();

    let recording = Recording::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let packets: Vec<&[u8]> = recording.chunks.iter().map(|c| &c.bytes[..]).collect();
    assert_eq!(packets, [&first[..], b"done"]);
    let gap = recording.chunks[1].at - recording.chunks[0].at;
    assert!(gap >= Duration::from_millis(100), "gap {gap:?}");
}

#[test]
fn every_packet_is_in_the_recording_while_the_connection_is_still_open() {
    let server = FakeServer::start(script(&[(0, b"wel"), (0, b"come")]));
    let path = scratch_file("still-open");
    let mut connection = connect(ConnectOptions::new(server.endpoint()).record_to(&path));

    receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"welcome",
        TIMEOUT,
    );
    let recording = Recording::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let packets: Vec<&[u8]> = recording.chunks.iter().map(|c| &c.bytes[..]).collect();
    assert_eq!(packets, [&b"wel"[..], b"come"]);
}

#[test]
fn typed_password_never_reaches_the_recording() {
    let server = FakeServer::start(script(&[(0, b"password: "), (300, b"welcome back")]));
    let path = scratch_file("password");
    let mut connection = connect(ConnectOptions::new(server.endpoint()).record_to(&path));

    receive_until(
        &mut connection.incoming,
        |bytes| bytes.ends_with(b": "),
        TIMEOUT,
    );
    connection
        .outgoing
        .send(b"hunter2-secret\r".to_vec())
        .unwrap();
    server.wait_for_upstream(|bytes| bytes.ends_with(b"\r"), TIMEOUT);
    receive_until(
        &mut connection.incoming,
        |bytes| bytes.ends_with(b"back"),
        TIMEOUT,
    );
    drop(connection.outgoing);
    connection.worker.join().unwrap().unwrap();

    let file = std::fs::read(&path).unwrap();
    let hex_password: String = b"hunter2-secret"
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let text = String::from_utf8(file.clone()).unwrap();
    assert!(!text.contains(&hex_password));
    assert!(!file.windows(7).any(|window| window == b"hunter2"));
    assert!(
        text.contains(
            &b"welcome back"
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        )
    );
}

#[test]
fn fake_server_replays_recording_by_its_times() {
    let server = FakeServer::start(script(&[(0, b"one"), (300, b"two"), (600, b"three")]));
    let mut connection = connect(ConnectOptions::new(server.endpoint()));
    receive_until(&mut connection.incoming, |bytes| bytes == b"one", TIMEOUT);
    let after_first = Instant::now();
    receive_until(&mut connection.incoming, |bytes| bytes == b"two", TIMEOUT);
    let second_gap = after_first.elapsed();
    receive_until(&mut connection.incoming, |bytes| bytes == b"three", TIMEOUT);
    let third_gap = after_first.elapsed();
    assert!(
        second_gap >= Duration::from_millis(250),
        "second after {second_gap:?}"
    );
    assert!(
        third_gap >= Duration::from_millis(550),
        "third after {third_gap:?}"
    );
    assert!(
        third_gap < Duration::from_millis(2000),
        "third after {third_gap:?}"
    );
}

#[test]
fn established_is_signalled_before_the_site_sends_anything() {
    let server = FakeServer::start(script(&[]));
    let connection = connect(ConnectOptions::new(server.endpoint()));
    assert_eq!(connection.established.blocking_recv(), Ok(()));
}

#[test]
fn established_is_never_signalled_when_the_site_is_unreachable() {
    let nobody_listens_here = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let connection = connect(ConnectOptions::new(endpoint_at(nobody_listens_here)));
    assert!(connection.established.blocking_recv().is_err());
    assert!(matches!(
        connection.worker.join().unwrap(),
        Err(NetError::WebSocket(_))
    ));
}

#[test]
fn connecting_gives_up_on_a_site_that_never_answers() {
    let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = endpoint_at(silent_site.local_addr().unwrap());
    let connection =
        connect(ConnectOptions::new(endpoint).connect_timeout(Duration::from_millis(100)));
    assert!(connection.established.blocking_recv().is_err());
    assert!(matches!(
        connection.worker.join().unwrap(),
        Err(NetError::ConnectTimedOut)
    ));
}

#[test]
fn hanging_up_during_the_handshake_closes_the_socket_at_once() {
    let hang_ups: [fn(Connection) -> Option<Connection>; 2] = [
        |connection| {
            drop(connection);
            None
        },
        |mut connection| {
            connection.outgoing.send(b"typed early".to_vec()).unwrap();
            connection.outgoing = unbounded_channel().0;
            Some(connection)
        },
    ];
    for hang_up in hang_ups {
        let silent_site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = endpoint_at(silent_site.local_addr().unwrap());
        let connection = connect(ConnectOptions::new(endpoint));
        let (mut visitor, _) = silent_site.accept().unwrap();
        let _still_listening = hang_up(connection);
        visitor.set_read_timeout(Some(TIMEOUT)).unwrap();
        visitor
            .read_to_end(&mut Vec::new())
            .expect("the visitor leaves");
    }
}

#[test]
fn bytes_sent_during_the_handshake_arrive_in_order() {
    let server = FakeServer::start(script(&[]));
    let connection = connect(ConnectOptions::new(server.endpoint()));
    for bytes in [b"one ", b"two ", b"end."] {
        connection.outgoing.send(bytes.to_vec()).unwrap();
    }
    let upstream = server.wait_for_upstream(|bytes| bytes.ends_with(b"."), TIMEOUT);
    assert_eq!(upstream, b"one two end.");
}

#[test]
fn fake_server_replays_again_for_every_new_connection() {
    let server = FakeServer::start(script(&[(0, b"welcome")]));
    for round in 1..=3 {
        let mut connection = connect(ConnectOptions::new(server.endpoint()));
        receive_until(
            &mut connection.incoming,
            |bytes| bytes == b"welcome",
            TIMEOUT,
        );
        assert_eq!(server.connection_count(), round);
        server.hang_up();
        connection.worker.join().unwrap().unwrap();
    }
}

#[test]
fn fake_server_sends_its_whole_script_before_it_hangs_up() {
    let server = FakeServer::start(script(&[(0, b"first "), (50, b"last")]));
    server.hang_up();
    let mut connection = connect(ConnectOptions::new(server.endpoint()));
    receive_until(
        &mut connection.incoming,
        |bytes| bytes == b"first last",
        TIMEOUT,
    );
    connection.worker.join().unwrap().unwrap();
}

#[test]
fn incoming_channel_closes_when_server_hangs_up() {
    let server = FakeServer::start(script(&[(0, b"bye")]));
    let mut connection = connect(ConnectOptions::new(server.endpoint()));
    receive_until(&mut connection.incoming, |bytes| bytes == b"bye", TIMEOUT);
    server.hang_up();
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match connection.incoming.try_recv() {
            Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => break,
            _ if Instant::now() > deadline => panic!("incoming channel stayed open"),
            _ => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}
