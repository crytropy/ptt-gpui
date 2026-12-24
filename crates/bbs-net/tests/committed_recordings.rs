//! Guards the recordings committed under `recordings/`: each must be masked.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use bbs_codec::Decoder;
use bbs_net::recording::{Chunk, PTT_ADDRESS, Recording};
use bbs_net::telnet::TelnetFilter;
use bbs_screen::ScreenModel;

fn recording(packets: &[&[u8]]) -> Recording {
    Recording {
        chunks: packets
            .iter()
            .map(|bytes| Chunk {
                at: Duration::ZERO,
                bytes: bytes.to_vec(),
            })
            .collect(),
    }
}

#[test]
fn an_address_other_than_ptt_is_reported() {
    let found = recording(&[b"\x1b[1;33mfrom 1.2.3.4 (TW)"]).foreign_ipv4();
    assert_eq!(found, vec![Ipv4Addr::new(1, 2, 3, 4)]);
}

#[test]
fn ptt_own_address_is_not_reported() {
    let found = recording(&[b"140.112.172.11 and 140.112.172.11"]).ipv4();
    assert_eq!(found, vec![PTT_ADDRESS]);
    assert!(recording(&[b"140.112.172.11"]).foreign_ipv4().is_empty());
}

#[test]
fn an_address_split_across_packets_and_telnet_commands_is_found() {
    // IAC NOP (255 241) sits in the middle of the address on the wire.
    let found = recording(&[b"from 203.0", &[255], &[241], b".113.7 ok"]).foreign_ipv4();
    assert_eq!(found, vec![Ipv4Addr::new(203, 0, 113, 7)]);
}

#[test]
fn an_address_with_a_color_change_inside_is_found() {
    let found = recording(&[b"from 203.0.\x1b[1;31m113.7 ok"]).foreign_ipv4();
    assert_eq!(found, vec![Ipv4Addr::new(203, 0, 113, 7)]);
}

#[test]
fn an_address_next_to_digits_in_another_color_is_found() {
    for page in [&b"203.0.113.7\x1b[m12/15"[..], b"0:31\x1b[33m203.0.113.7"] {
        let found = recording(&[page]).foreign_ipv4();
        assert_eq!(found, vec![Ipv4Addr::new(203, 0, 113, 7)]);
    }
}

#[test]
fn an_address_that_was_erased_again_is_found() {
    let erased = b"\x08 \x08".repeat(11);
    let found = recording(&[b"203.0.113.7", &erased]).foreign_ipv4();
    assert_eq!(found, vec![Ipv4Addr::new(203, 0, 113, 7)]);
}

#[test]
fn an_address_next_to_full_stops_is_found() {
    for page in [&b"from 203.0.113.7."[..], b"from...203.0.113.7 ok"] {
        let found = recording(&[page]).foreign_ipv4();
        assert_eq!(found, vec![Ipv4Addr::new(203, 0, 113, 7)]);
    }
}

#[test]
fn an_address_ends_where_the_cursor_moves_away() {
    let found = recording(&[b"from 203.0.113.7\x1b[24;1H12/15"]).foreign_ipv4();
    assert_eq!(found, vec![Ipv4Addr::new(203, 0, 113, 7)]);
}

#[test]
fn things_that_only_look_like_addresses_are_not_reported() {
    let found = recording(&[b"v1.2.3 300.1.1.1 1.2.3.4.5 12/15 0:31 xxxxxxxxxxxx"]).ipv4();
    assert!(found.is_empty(), "{found:?}");
}

fn foreign_ipv4_on_any_page(replayed: &Recording) -> Vec<Ipv4Addr> {
    let mut filter = TelnetFilter::new();
    let mut decoder = Decoder::new();
    let mut model = ScreenModel::new();
    let mut page_after = |packet: &Chunk| {
        for event in decoder.decode(&filter.feed(&packet.bytes).downstream_data) {
            model.apply(event);
        }
        model.snapshot()
    };
    let pages: Vec<String> = replayed.chunks.iter().map(&mut page_after).collect();
    let pages: Vec<&[u8]> = pages.iter().map(String::as_bytes).collect();
    recording(&pages).foreign_ipv4()
}

#[test]
fn an_address_put_together_by_cursor_movements_is_found_on_its_page() {
    let in_pieces = recording(&[
        b"\x1b[5;12H113.7\x1b[5;1Hfrom 203.0.\x1b[2;1H",
        b"\x1b[2Jbye",
    ]);
    assert!(in_pieces.foreign_ipv4().is_empty());
    assert_eq!(
        foreign_ipv4_on_any_page(&in_pieces),
        vec![Ipv4Addr::new(203, 0, 113, 7)]
    );
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Recordings tracked by git. Untracked raw recordings in a local checkout are skipped.
fn tracked_recordings() -> Vec<PathBuf> {
    let root = workspace_root();
    let output = Command::new("git")
        .args(["ls-files", "-z", "--", "recordings/*.rec"])
        .current_dir(&root)
        .output()
        .expect("git must be on PATH to list committed recordings");
    assert!(output.status.success(), "git ls-files failed");
    output
        .stdout
        .split(|&byte| byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| root.join(String::from_utf8_lossy(name).as_ref()))
        .collect()
}

#[test]
fn committed_recordings_are_masked() {
    let files = tracked_recordings();
    assert!(!files.is_empty(), "no recordings found; is the path right?");
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy();
        assert!(
            name.ends_with(".masked.rec"),
            "{name}: committed recordings must be named *.masked.rec"
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let recording = Recording::parse(&text).unwrap();
        for foreign in [
            recording.foreign_ipv4(),
            foreign_ipv4_on_any_page(&recording),
        ] {
            assert!(
                foreign.is_empty(),
                "{name} still shows IP addresses {foreign:?}; mask them with `ptt-record mask`"
            );
        }
    }
}
