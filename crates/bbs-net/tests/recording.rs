use std::net::Ipv4Addr;
use std::time::Duration;

use bbs_codec::Decoder;
use bbs_net::recording::{Chunk, Recording, RecordingError};
use bbs_screen::ScreenEvent;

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
fn a_recording_with_an_empty_packet_parses_back() {
    let recording = Recording {
        chunks: vec![chunk(0, b"a"), chunk(7, b""), chunk(9, b"b")],
    };
    assert_eq!(Recording::parse(&recording.to_text()), Ok(recording));
}

#[test]
fn recording_without_header_is_rejected() {
    assert_eq!(
        Recording::parse("0 41\n"),
        Err(RecordingError::MissingHeader)
    );
}

#[test]
fn a_recording_of_another_format_version_is_rejected() {
    for version in ["2", "10"] {
        assert_eq!(
            Recording::parse(&format!("ptt-gpui-recording {version}\n0 41\n")),
            Err(RecordingError::MissingHeader)
        );
    }
}

#[test]
fn recording_with_bad_hex_is_rejected() {
    for hex in ["4", "zz", "+1", "中a"] {
        assert_eq!(
            Recording::parse(&format!("ptt-gpui-recording 1\n0 {hex}\n")),
            Err(RecordingError::BadLine(2))
        );
    }
}

#[test]
fn a_bad_line_is_named_by_its_number_in_the_file() {
    let error = Recording::parse("ptt-gpui-recording 1\n\n0 41\n0 zz\n").unwrap_err();
    assert_eq!(
        error.to_string(),
        "recording line 4 is not `<millis> <hex>`"
    );
}

#[test]
fn recording_with_a_bad_time_is_rejected() {
    for line in ["soon 41", "soon", "+0 41"] {
        assert_eq!(
            Recording::parse(&format!("ptt-gpui-recording 1\n{line}\n")),
            Err(RecordingError::BadLine(2))
        );
    }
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
fn ascii_text_equal_to_a_big5_trail_byte_is_not_masked() {
    // Big5 a4 42 and a5 40 are Chinese characters whose trail bytes are the
    // ASCII codes of 'B' and '@'. Only the real ASCII "B@" at the end may change.
    let mut bytes = vec![0xa4, 0x42, b' ', 0xa5, 0x40];
    bytes.extend_from_slice(b" B@");
    let mut recording = Recording {
        chunks: vec![chunk(0, &bytes[..2]), chunk(5, &bytes[2..])],
    };
    assert_eq!(recording.mask(b"B"), 1);
    assert_eq!(recording.mask(b"@"), 1);
    assert_eq!(recording.mask(b"B "), 0);
    let mut expected = vec![0xa4, 0x42, b' ', 0xa5, 0x40];
    expected.extend_from_slice(b" xx");
    assert_eq!(
        recording.chunks,
        vec![chunk(0, &expected[..2]), chunk(5, &expected[2..])]
    );
}

#[test]
fn a_big5_pattern_that_starts_inside_a_character_is_not_masked() {
    // a4 a4 a4 a4 is 中中; the pattern a4 a4 must match each whole 中, never
    // the trail of one plus the lead of the next.
    let mut recording = Recording {
        chunks: vec![chunk(0, &[b'a', 0xa4, 0xa4, 0xa4, 0xa4])],
    };
    assert_eq!(recording.mask(&[0xa4, 0xa4]), 2);
    assert_eq!(recording.chunks, vec![chunk(0, b"axxxx")]);

    let mut shifted = Recording {
        chunks: vec![chunk(0, &[0xa5, 0xa4, 0xa4, 0x40])],
    };
    assert_eq!(shifted.mask(&[0xa4, 0xa4]), 0);
    assert_eq!(shifted.chunks, vec![chunk(0, &[0xa5, 0xa4, 0xa4, 0x40])]);
}

#[test]
fn pattern_overlapping_telnet_iac_bytes_is_not_masked() {
    const IAC: u8 = 255;
    const DO: u8 = 253;
    // IAC DO 'a' (option 97) sits between "x" and "lice".
    let bytes = [b'x', IAC, DO, b'a', b'l', b'i', b'c', b'e'];
    let mut recording = Recording {
        chunks: vec![chunk(0, &bytes)],
    };
    assert_eq!(recording.mask(b"alice"), 0);
    assert_eq!(recording.mask(&[DO, b'a']), 0);
    assert_eq!(recording.mask(b"lice"), 1);
    assert_eq!(
        recording.chunks,
        vec![chunk(0, &[b'x', IAC, DO, b'a', b'x', b'x', b'x', b'x'])]
    );
}

#[test]
fn pattern_inside_subnegotiation_is_not_masked() {
    const IAC: u8 = 255;
    const SB: u8 = 250;
    const SE: u8 = 240;
    let mut bytes = vec![IAC, SB, 24, 0];
    bytes.extend_from_slice(b"VT100");
    bytes.extend_from_slice(&[IAC, SE]);
    bytes.extend_from_slice(b"VT100");
    let mut recording = Recording {
        chunks: vec![chunk(0, &bytes)],
    };
    assert_eq!(recording.mask(b"VT100"), 1);
    assert!(recording.chunks[0].bytes.starts_with(&[IAC, SB, 24, 0]));
    assert!(recording.chunks[0].bytes.ends_with(b"xxxxx"));
}

#[test]
fn mask_ignoring_ascii_case_covers_every_spelling() {
    let mut recording = Recording {
        chunks: vec![chunk(0, b"| Noir3068 | NOIR"), chunk(9, b"3068 noir3068")],
    };
    assert_eq!(recording.mask_ignore_ascii_case(b"noir3068"), 3);
    assert_eq!(
        recording.chunks,
        vec![chunk(0, b"| xxxxxxxx | xxxx"), chunk(9, b"xxxx xxxxxxxx")]
    );
}

#[test]
fn plain_mask_still_respects_case() {
    let mut recording = Recording {
        chunks: vec![chunk(0, b"Noir3068 noir3068")],
    };
    assert_eq!(recording.mask(b"noir3068"), 1);
    assert_eq!(recording.chunks, vec![chunk(0, b"Noir3068 xxxxxxxx")]);
}

#[test]
fn mask_ignoring_case_still_skips_big5_trail_bytes() {
    // Big5 a4 62 is a Chinese character whose trail byte is the ASCII code of 'b'.
    let mut recording = Recording {
        chunks: vec![chunk(0, &[0xa4, 0x62, b' ', b'b'])],
    };
    assert_eq!(recording.mask_ignore_ascii_case(b"B"), 1);
    assert_eq!(recording.chunks, vec![chunk(0, &[0xa4, 0x62, b' ', b'x'])]);
}

#[test]
fn mask_with_empty_pattern_changes_nothing() {
    let mut recording = Recording {
        chunks: vec![chunk(0, b"abc")],
    };
    assert_eq!(recording.mask(b""), 0);
    assert_eq!(recording.chunks, vec![chunk(0, b"abc")]);
}

fn masked(pattern: &[u8], bytes: &[u8]) -> (usize, Vec<u8>) {
    let mut recording = Recording {
        chunks: vec![chunk(0, bytes)],
    };
    let matches = recording.mask(pattern);
    (matches, recording.chunks.remove(0).bytes)
}

#[test]
fn a_big5_pattern_that_ends_inside_a_character_is_not_masked() {
    let two_characters = b"\xa4\xa4\xa5\xa4";
    assert_eq!(
        masked(b"\xa4\xa4\xa5", two_characters),
        (0, two_characters.to_vec())
    );
}

#[test]
fn every_big5_lead_byte_takes_a_trail_byte_after_it() {
    for lead in 0x81..=0xfe {
        for trail in *b"@~" {
            let character = [lead, trail];
            assert_eq!(masked(&[trail], &character), (0, character.to_vec()));
        }
    }
    assert_eq!(masked(b"@", b"\x80@"), (1, b"\x80x".to_vec()));
}

#[test]
fn a_character_split_by_a_telnet_command_is_still_one_character() {
    assert_eq!(
        masked(b"\xa4\xa4", b"\xa4\xff\xf1\xa4"),
        (1, b"x\xff\xf1x".to_vec())
    );
}

#[test]
fn text_right_after_a_two_color_character_is_masked() {
    let two_color_character = b"\xa4\x1b[1;31m\xa4";
    for text in [&b"alice"[..], b"203.0.113.7"] {
        let hidden = b"x".repeat(text.len());
        assert_eq!(
            masked(text, &[two_color_character, text, b" ok"].concat()),
            (1, [two_color_character, &hidden[..], b" ok"].concat())
        );
    }
}

#[test]
fn both_halves_of_a_two_color_character_are_masked() {
    assert_eq!(
        masked(b"\xa4\xa4", b"\xa4\x1b[1;31m\xa4"),
        (1, b"x\x1b[1;31mx".to_vec())
    );
}

#[test]
fn the_trail_byte_of_a_two_color_character_is_not_masked() {
    let two_color_character_then_text = b"\xa4\x1b[31maLICE";
    assert_eq!(
        masked(b"aLICE", two_color_character_then_text),
        (0, two_color_character_then_text.to_vec())
    );
}

#[test]
fn text_right_after_a_lead_byte_without_its_trail_is_masked() {
    assert_eq!(
        masked(b"203.0.113.7", b"\xa4203.0.113.7"),
        (1, b"\xa4xxxxxxxxxxx".to_vec())
    );
    assert_eq!(
        masked(
            b"alice",
            b"\xa4\x07alice \xa4\x1b[Kalice \xa4\x1b[1\xa4\xa4alice"
        ),
        (
            3,
            b"\xa4\x07xxxxx \xa4\x1b[Kxxxxx \xa4\x1b[1\xa4\xa4xxxxx".to_vec()
        )
    );
}

#[test]
fn a_lead_byte_after_a_lead_byte_without_its_trail_takes_the_next_trail() {
    let bytes = b"\xa4\x81@";
    assert_eq!(masked(b"@", bytes), (0, bytes.to_vec()));
}

#[test]
fn text_right_after_a_cut_off_control_sequence_is_masked() {
    for cut_off in [&b"\x1b[1\x18"[..], b"\x1b[1\x1a", b"\x1b[1\x1b[m"] {
        assert_eq!(
            masked(b"alice", &[cut_off, b"alice"].concat()),
            (1, [cut_off, b"xxxxx"].concat())
        );
    }
}

#[test]
fn control_sequences_are_not_masked() {
    let bytes = b"\x1b[mary \x1b[1;31mary \x1b(Bob \x1b[1\x1b[31m";
    for pattern in [&b"mary"[..], b"31", b"Bob"] {
        assert_eq!(masked(pattern, bytes), (0, bytes.to_vec()));
    }
}

#[test]
fn text_around_an_escape_sequence_with_an_intermediate_byte_is_masked() {
    for sequence in [&b"\x1b(["[..], b"\x1b(]", b"\x1b#P", b"\x1b (M"] {
        assert_eq!(
            masked(b"alice", &[b"al", sequence, b"ice"].concat()),
            (1, [b"xx", sequence, b"xxx"].concat())
        );
    }
}

#[test]
fn text_after_a_lead_byte_and_a_private_control_sequence_is_masked() {
    for sequence in [&b"\x1b[>4m"[..], b"\x1b[4>m", b"\x1b[1 m"] {
        assert_eq!(
            masked(b"alice", &[b"\xa4", sequence, b"alice"].concat()),
            (1, [b"\xa4", sequence, b"xxxxx"].concat())
        );
    }
}

#[test]
fn text_around_a_private_control_sequence_is_masked() {
    for sequence in [&b"\x1b[?5C"[..], b"\x1b[>1H", b"\x1b[1 A"] {
        assert_eq!(
            masked(b"alice", &[b"al", sequence, b"ice"].concat()),
            (1, [b"xx", sequence, b"xxx"].concat())
        );
    }
}

#[test]
fn text_with_a_color_change_a_bell_or_a_telnet_command_inside_is_masked() {
    assert_eq!(
        masked(b"alice", b"al\x1b[1;31mi\x07c\xff\xf1e"),
        (1, b"xx\x1b[1;31mx\x07x\xff\xf1x".to_vec())
    );
}

#[test]
fn text_with_a_string_sequence_inside_is_masked() {
    for start in [&b"\x1b]"[..], b"\x1bP", b"\x1bX", b"\x1b^", b"\x1b_"] {
        for end in [
            &b"\x07"[..],
            b"\x18",
            b"\x1a",
            b"\x00",
            b"\x7f",
            b"\x1b\\",
            b"\x1b[m",
        ] {
            let string = [start, b"0;t", end].concat();
            assert_eq!(
                masked(b"alice", &[b"al", &string[..], b"ice"].concat()),
                (1, [b"xx", &string[..], b"xxx"].concat())
            );
        }
    }
}

#[test]
fn chinese_text_in_a_string_sequence_does_not_end_it() {
    for title in [&b"\xa4\xa4\x9c"[..], b"\x80", b"\xa4\xa4\xa4"] {
        let string = [b"\x1b]0;", title, b"\x07"].concat();
        assert_eq!(
            masked(b"alice", &[b"al", &string[..], b"ice"].concat()),
            (1, [b"xx", &string[..], b"xxx"].concat())
        );
    }
}

#[test]
fn text_inside_a_string_sequence_is_masked() {
    assert_eq!(
        masked(b"alice", b"\x1b]0;alice\x07"),
        (1, b"\x1b]0;xxxxx\x07".to_vec())
    );
    assert_eq!(
        masked(b"alice", b"al\x1b]0;alice\xa4\x1b\\ice alice"),
        (3, b"xx\x1b]0;xxxxx\xa4\x1b\\xxx xxxxx".to_vec())
    );
}

#[test]
fn text_is_masked_in_a_recording_that_ends_inside_a_string_sequence() {
    assert_eq!(
        masked(b"alice", b"alice \x1b]0;alice"),
        (2, b"xxxxx \x1b]0;xxxxx".to_vec())
    );
}

#[test]
fn text_that_goes_on_inside_a_string_sequence_is_not_one_text() {
    for bytes in [&b"al\x1b]ice\x07"[..], b"\x1b]al\x07ice", b"al\x1b]ice"] {
        assert_eq!(masked(b"alice", bytes), (0, bytes.to_vec()));
    }
}

#[test]
fn a_lead_byte_right_before_a_string_sequence_takes_no_trail_byte_from_it() {
    assert_eq!(
        masked(b"alice", b"\xa4\x1b]alice\x07"),
        (1, b"\xa4\x1b]xxxxx\x07".to_vec())
    );
}

#[test]
fn text_with_a_cursor_movement_inside_is_not_one_text() {
    for movement in [
        &b"\r\n"[..],
        b"\t",
        b"\x1b[5;1H",
        b"\x1b[3C",
        b"\x1b[1;24r",
        b"\x1bM",
        b"\x1b[\r1m",
    ] {
        let bytes = [b"al", movement, b"ice"].concat();
        assert_eq!(masked(b"alice", &bytes), (0, bytes));
    }
}

#[test]
fn text_with_a_broken_character_inside_is_not_one_text() {
    for broken in [&b"\x80"[..], b"\xa4\x07"] {
        let bytes = [b"al", broken, b"ice"].concat();
        assert_eq!(masked(b"alice", &bytes), (0, bytes));
    }
}

#[test]
fn text_with_a_corrected_typo_is_masked() {
    assert_eq!(
        masked(b"alice", b"ax\x08 \x08lice ok"),
        (1, b"xx\x08 \x08xxxx ok".to_vec())
    );
    assert_eq!(
        masked(b"alice", b"alce\x08\x08ice ok"),
        (1, b"xxce\x08\x08xxx ok".to_vec())
    );
}

#[test]
fn text_that_was_erased_again_is_masked() {
    let erased = b"\x08 \x08".repeat(5);
    assert_eq!(
        masked(b"alice", &[b"alice", &erased[..], b"bob"].concat()),
        (1, [b"xxxxx", &erased[..], b"bob"].concat())
    );
}

#[test]
fn text_that_loses_its_last_character_is_masked_once() {
    assert_eq!(
        masked(b"alice", b"alices\x08 \x08"),
        (1, b"xxxxxs\x08 \x08".to_vec())
    );
}

#[test]
fn shown_text_has_no_control_sequences_and_a_new_line_after_each_cursor_movement() {
    let recording = Recording {
        chunks: vec![chunk(
            0,
            b"a\x1b[1;31mb\x1b[?2026hc\x1b[Kd\x1b7e\x1b[2;1Hf\r\ng\xa4\x1b[m\xa4x\x08h",
        )],
    };
    assert_eq!(recording.shown_text(), b"abcde\nf\n\ng\xa4\xa4h");
}

#[test]
fn shown_text_leaves_out_the_text_of_a_string_sequence() {
    for (bytes, shown) in [
        (&b"a\x1b]0;title\x07b"[..], &b"ab"[..]),
        (b"a\x1b]0;title\r\nb", b"a\n\nb"),
        (b"a\x1b]0;title", b"a"),
    ] {
        let recording = Recording {
            chunks: vec![chunk(0, bytes)],
        };
        assert_eq!(recording.shown_text(), shown);
    }
}

fn text_the_decoder_prints(bytes: &[u8]) -> Vec<u8> {
    let bytes_of = |event| match event {
        ScreenEvent::Unsupported(_) => vec![],
        ScreenEvent::PrintNarrow { character, .. } | ScreenEvent::PrintWide { character, .. } => {
            bbs_codec::encode(&character.to_string()).unwrap_or(vec![b'\n'])
        }
        _ => vec![b'\n'],
    };
    let events = Decoder::new().decode(bytes).into_iter();
    events.flat_map(bytes_of).collect()
}

#[test]
fn shown_text_is_the_text_the_decoder_prints() {
    const BYTES: &[u8; 12] = b"\x1b][(?MCma\x07\n\xa4";
    const LENGTH: u32 = 4;
    let lines = |text: Vec<u8>| -> Vec<Vec<u8>> {
        let lines = text.split(|&byte| byte == b'\n');
        lines
            .filter(|line| !line.is_empty())
            .map(Vec::from)
            .collect()
    };
    for combination in 0..BYTES.len().pow(LENGTH) {
        let sequence =
            (0..LENGTH).map(|place| BYTES[combination / BYTES.len().pow(place) % BYTES.len()]);
        for before in *b"a\xa4" {
            let mut bytes = vec![before];
            bytes.extend(sequence.clone());
            bytes.push(b'a');
            let recording = Recording {
                chunks: vec![chunk(0, &bytes)],
            };
            assert_eq!(
                lines(recording.shown_text()),
                lines(text_the_decoder_prints(&bytes)),
                "{}",
                bytes.escape_ascii()
            );
        }
    }
}

#[test]
fn an_address_around_or_inside_a_string_sequence_is_found() {
    for bytes in [
        &b"from 203.0.\x1b]0;t\x07113.7 ok"[..],
        b"\x1b]0;alice@203.0.113.7\x07",
        b"203.0.113.7\x1b]0;t",
        b"\x1b]0;203.0.113.7",
    ] {
        let recording = Recording {
            chunks: vec![chunk(0, bytes)],
        };
        assert_eq!(
            recording.foreign_ipv4(),
            vec![Ipv4Addr::new(203, 0, 113, 7)]
        );
    }
}

#[test]
fn masking_an_address_leaves_longer_addresses_alone() {
    assert_eq!(
        masked(
            b"140.112.172.1",
            b"140.112.172.11 from 140.112.172.1, not 2140.112.172.1"
        ),
        (
            1,
            b"140.112.172.11 from xxxxxxxxxxxxx, not 2140.112.172.1".to_vec()
        )
    );
}

#[test]
fn an_address_next_to_digits_in_another_color_is_masked() {
    assert_eq!(
        masked(b"203.0.113.7", b"0:31\x1b[33m203.0.113.7\x1b[m12/15"),
        (1, b"0:31\x1b[33mxxxxxxxxxxx\x1b[m12/15".to_vec())
    );
}
