use bbs_codec::{Decoder, Encoding};
use bbs_screen::{Color, ScreenEvent, ScreenModel, Style};

fn snapshot_of_packets(packets: &[&[u8]]) -> String {
    let mut decoder = Decoder::for_encoding(Encoding::Utf8);
    let mut model = ScreenModel::new();
    for packet in packets {
        for event in decoder.decode(packet) {
            model.apply(event);
        }
    }
    model.snapshot()
}

#[track_caller]
fn assert_snapshot(bytes: &[u8], expected: &[&str]) {
    assert_eq!(snapshot_of_packets(&[bytes]), expected.join("\n") + "\n");
}

#[test]
fn ascii_text_is_the_same_as_in_big5_uao() {
    assert_snapshot(b"Hello, PTT", &["cursor 0,10", "00 text    |Hello, PTT|"]);
}

#[test]
fn a_chinese_character_takes_two_cells() {
    assert_snapshot("a中文b".as_bytes(), &["cursor 0,6", "00 text    |a中文b|"]);
}

#[test]
fn ambiguous_width_symbols_take_two_cells() {
    assert_snapshot("★☆─“±".as_bytes(), &["cursor 0,10", "00 text    |★☆─“±|"]);
}

#[test]
fn ambiguous_width_letters_take_two_cells_as_in_big5_uao() {
    assert_snapshot("αéЖˇ".as_bytes(), &["cursor 0,8", "00 text    |αéЖˇ|"]);
}

#[test]
fn narrow_letters_beyond_ascii_take_one_cell() {
    assert_snapshot("ｱŝ".as_bytes(), &["cursor 0,2", "00 text    |ｱŝ|"]);
}

#[test]
fn a_four_byte_character_takes_two_cells() {
    assert_snapshot("😀x".as_bytes(), &["cursor 0,3", "00 text    |😀x|"]);
}

#[test]
fn bytes_that_cannot_start_or_finish_a_character_show_a_replacement() {
    assert_snapshot(
        b"\xff\x80a\xe4\xb8b\xc0\xafc\xf5\x80\x80\x80d",
        &[
            "cursor 0,13",
            "00 text    |\u{fffd}\u{fffd}a\u{fffd}b\u{fffd}\u{fffd}c\u{fffd}\u{fffd}\u{fffd}\u{fffd}d|",
        ],
    );
}

#[test]
fn bytes_that_add_up_to_no_character_show_one_replacement_in_the_color_of_the_first() {
    assert_snapshot(
        b"\xe0\x80\x80a\xed\xa0\x80b\xf4\x90\x80\x80c",
        &["cursor 0,6", "00 text    |\u{fffd}a\u{fffd}b\u{fffd}c|"],
    );
    assert_snapshot(
        b"\x1b[31m\xed\xa0\x1b[32m\x80a",
        &["cursor 0,2", "00 text    |\u{fffd}a|", "00 fg      |rg|"],
    );
}

#[test]
fn a_cursor_move_inside_a_character_breaks_it() {
    assert_snapshot(
        b"\xe4\x1b[1;3Hx",
        &["cursor 0,3", "00 text    |\u{fffd} x|"],
    );
}

#[test]
fn a_color_change_inside_a_character_colors_each_half_on_its_own() {
    assert_snapshot(
        b"\xe4\x1b[31m\xb8\x1b[32m\xad",
        &["cursor 0,2", "00 text    |中|", "00 fg      |wg|"],
    );
}

#[test]
fn a_narrow_character_keeps_the_color_of_its_first_byte() {
    assert_snapshot(
        b"\x1b[31m\xc5\x1b[32m\x9dx",
        &["cursor 0,2", "00 text    |ŝx|", "00 fg      |rg|"],
    );
}

#[test]
fn colors_apply_to_both_halves_of_a_wide_character() {
    assert_snapshot(
        "\x1b[31m中".as_bytes(),
        &["cursor 0,2", "00 text    |中|", "00 fg      |rr|"],
    );
}

#[test]
fn splitting_the_bytes_into_packets_anywhere_changes_nothing() {
    let page = "\x1b[1;33m【看板】\x1b[m 中文 ★😀ŝ─\r\n\x1b[2;5H測試".as_bytes();
    let whole = snapshot_of_packets(&[page]);

    for split in 0..=page.len() {
        let (first, second) = page.split_at(split);
        assert_eq!(
            snapshot_of_packets(&[first, second]),
            whole,
            "split after {split} bytes"
        );
    }
    let single_bytes: Vec<&[u8]> = page.chunks(1).collect();
    assert_eq!(snapshot_of_packets(&single_bytes), whole);
}

#[test]
fn a_whole_page_matches_its_snapshot() {
    assert_snapshot(
        "\x1b[1;33m【看板】\x1b[m 中文 ★😀ŝ─\r\n\x1b[2;5H測試".as_bytes(),
        &[
            "cursor 1,8",
            "00 text    |【看板】 中文 ★😀ŝ─|",
            "00 fg      |yyyyyyyywwwwwwwwwwwww|",
            "00 bold    |xxxxxxxx.............|",
            "01 text    |    測試|",
        ],
    );
}

#[test]
fn a_character_without_width_leaves_no_trace() {
    assert_snapshot(
        "e\u{301}x\u{200b}y".as_bytes(),
        &["cursor 0,3", "00 text    |exy|"],
    );
}

#[test]
fn every_character_decodes_to_itself_in_its_own_color_and_the_expected_number_of_cells() {
    let red = Style {
        foreground: Color::Red,
        ..Style::default()
    };
    let (mut without_width, mut narrow, mut wide) = (0, 0, 0);
    for character in '\u{80}'..=char::MAX {
        let in_one_cell = ScreenEvent::PrintNarrow {
            character,
            style: red,
        };
        let in_two_cells = ScreenEvent::PrintWide {
            character,
            left_style: red,
            right_style: red,
        };
        let bytes = format!("\x1b[31m{character}").into_bytes();
        match Decoder::for_encoding(Encoding::Utf8)
            .decode(&bytes)
            .as_slice()
        {
            [ScreenEvent::Unsupported(_)] => without_width += 1,
            [event] if *event == in_one_cell => narrow += 1,
            [event] if *event == in_two_cells => wide += 1,
            events => panic!("{character:?} decodes to {events:?}"),
        }
    }

    assert_eq!((without_width, narrow, wide), (6_362, 783_294, 322_280));
}

#[test]
fn the_ambiguous_width_table_was_compared_with_the_unicode_version_of_unicode_width() {
    assert_eq!(
        unicode_width::UNICODE_VERSION,
        (18, 0, 0),
        "docs/adr/0008-ambiguous-width-characters-take-two-cells.md says what to do"
    );
}
