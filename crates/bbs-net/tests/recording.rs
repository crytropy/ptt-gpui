use std::time::Duration;

use bbs_net::recording::{Chunk, Recording};

fn chunk(ms: u64, bytes: &[u8]) -> Chunk {
    Chunk {
        at: Duration::from_millis(ms),
        bytes: bytes.to_vec(),
    }
}

#[test]
fn recording_text_is_a_header_then_one_line_per_chunk() {
    let recording = Recording {
        chunks: vec![chunk(0, b"A\x1b"), chunk(1500, &[0xa4, 0xa4, 0xff])],
    };
    assert_eq!(
        recording.to_text(),
        "ptt-gpui-recording 1\n0 411b\n1500 a4a4ff\n"
    );
}

#[test]
fn recording_text_parses_back() {
    let text = "ptt-gpui-recording 1\n0 411b\n\n1500 A4a4FF\n";
    let recording = Recording::parse(text).unwrap();
    assert_eq!(
        recording.chunks,
        vec![chunk(0, b"A\x1b"), chunk(1500, &[0xa4, 0xa4, 0xff])]
    );
}

#[test]
fn recording_without_header_is_rejected() {
    assert!(Recording::parse("0 41\n").is_err());
}

#[test]
fn recording_with_bad_hex_is_rejected() {
    assert!(Recording::parse("ptt-gpui-recording 1\n0 4\n").is_err());
    assert!(Recording::parse("ptt-gpui-recording 1\n0 zz\n").is_err());
    assert!(Recording::parse("ptt-gpui-recording 1\nsoon 41\n").is_err());
}

#[test]
fn mask_replaces_pattern_with_same_width_fake_bytes_keeping_times() {
    let mut recording = Recording {
        chunks: vec![
            chunk(0, b"id: alice\r\n"),
            chunk(40, b"from 1.2.3.4 by alice"),
        ],
    };
    let masked = recording.mask(b"alice");
    assert_eq!(masked, 2);
    assert_eq!(
        recording.chunks,
        vec![
            chunk(0, b"id: xxxxx\r\n"),
            chunk(40, b"from 1.2.3.4 by xxxxx"),
        ]
    );
}

#[test]
fn mask_finds_pattern_split_across_chunks() {
    let mut recording = Recording {
        chunks: vec![chunk(0, b"user al"), chunk(7, b"ice!"), chunk(9, b"ok")],
    };
    assert_eq!(recording.mask(b"alice"), 1);
    assert_eq!(
        recording.chunks,
        vec![chunk(0, b"user xx"), chunk(7, b"xxx!"), chunk(9, b"ok")]
    );
}

#[test]
fn mask_keeps_big5_width_by_replacing_every_byte() {
    let big5_name = [0xa4, 0xfd, 0xa4, 0x70];
    let mut bytes = b"[".to_vec();
    bytes.extend_from_slice(&big5_name);
    bytes.push(b']');
    let mut recording = Recording {
        chunks: vec![chunk(3, &bytes)],
    };
    assert_eq!(recording.mask(&big5_name), 1);
    assert_eq!(recording.chunks, vec![chunk(3, b"[xxxx]")]);
}

#[test]
fn mask_with_empty_pattern_changes_nothing() {
    let mut recording = Recording {
        chunks: vec![chunk(0, b"abc")],
    };
    assert_eq!(recording.mask(b""), 0);
    assert_eq!(recording.chunks, vec![chunk(0, b"abc")]);
}
