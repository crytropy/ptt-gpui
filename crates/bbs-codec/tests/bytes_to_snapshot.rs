use bbs_codec::Decoder;
use bbs_screen::ScreenModel;

fn snapshot_of_packets(packets: &[&[u8]]) -> String {
    let mut decoder = Decoder::new();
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
fn ascii_text_appears_at_the_cursor_and_moves_it() {
    assert_snapshot(b"Hello, PTT", &["cursor 0,10", "00 text    |Hello, PTT|"]);
}

#[test]
fn a_two_byte_character_takes_two_cells() {
    assert_snapshot(
        b"a\xa4\xa4\xa4\xe5b",
        &["cursor 0,6", "00 text    |a中文b|"],
    );
}

#[test]
fn characters_outside_plain_big5_decode_through_the_uao_table() {
    assert_snapshot(
        b"\xa4\xa4\x83\xf6\xc7\x55\x9d\xde\x84\xf2",
        &["cursor 0,10", "00 text    |中国の♥测|"],
    );
}

#[test]
fn ambiguous_width_characters_take_two_cells() {
    assert_snapshot(
        b"\xa1\xb9\xa1\xb8\xa2\x77",
        &["cursor 0,6", "00 text    |★☆─|"],
    );
}

#[test]
fn a_byte_that_cannot_be_decoded_shows_a_replacement_in_one_cell() {
    assert_snapshot(
        b"\xa4 x\xff\x80\xa4\x80y\xa4\xa4",
        &[
            "cursor 0,10",
            "00 text    |\u{fffd} x\u{fffd}\u{fffd}\u{fffd}\u{fffd}y中|",
        ],
    );
}

#[test]
fn cursor_addressing_counts_from_one_and_defaults_to_the_top_left() {
    assert_snapshot(
        b"\x1b[3;5Ha\x1b[2;3fb\x1b[4Hc\x1b[;7Hd\x1b[He\x1b[0;0H",
        &[
            "cursor 0,0",
            "00 text    |e     d|",
            "01 text    |  b|",
            "02 text    |    a|",
            "03 text    |c|",
        ],
    );
}

#[test]
fn cursor_addressing_past_the_edge_stops_at_the_edge() {
    assert_snapshot(b"\x1b[99;999H", &["cursor 23,79"]);
    assert_snapshot(b"\x1b[99999999999999999999;2H", &["cursor 23,1"]);
}

#[test]
fn the_cursor_moves_relative_to_where_it_is() {
    assert_snapshot(b"\x1b[10;10H\x1b[A", &["cursor 8,9"]);
    assert_snapshot(b"\x1b[10;10H\x1b[3A", &["cursor 6,9"]);
    assert_snapshot(b"\x1b[10;10H\x1b[B", &["cursor 10,9"]);
    assert_snapshot(b"\x1b[10;10H\x1b[4B", &["cursor 13,9"]);
    assert_snapshot(b"\x1b[10;10H\x1b[C", &["cursor 9,10"]);
    assert_snapshot(b"\x1b[10;10H\x1b[5C", &["cursor 9,14"]);
    assert_snapshot(b"\x1b[10;10H\x1b[D", &["cursor 9,8"]);
    assert_snapshot(b"\x1b[10;10H\x1b[0D", &["cursor 9,8"]);
    assert_snapshot(b"\x1b[10;10H\x1b[6D", &["cursor 9,3"]);
}

#[test]
fn relative_moves_stop_at_the_edges() {
    assert_snapshot(b"\x1b[5;5H\x1b[99A\x1b[99D", &["cursor 0,0"]);
    assert_snapshot(b"\x1b[5;5H\x1b[99B\x1b[99C", &["cursor 23,79"]);
    assert_snapshot(b"\x1b[5;5H\x1b[99999999999999999999B", &["cursor 23,4"]);
    assert_snapshot(b"\x1b[5;5H\x1b[99999999999999999999C", &["cursor 4,79"]);
    assert_snapshot(b"\x1b[5;5H\x1b[18446744073709551620B", &["cursor 23,4"]);
}

#[test]
fn backspace_and_tab_move_without_erasing() {
    assert_snapshot(b"\x08abc\x08\x08X", &["cursor 0,2", "00 text    |aXc|"]);
    assert_snapshot(b"a\tb\t", &["cursor 0,16", "00 text    |a       b|"]);
    assert_snapshot(b"\x1b[1;79H\t\t", &["cursor 0,79"]);
}

#[test]
fn a_tab_from_a_tab_stop_goes_on_to_the_next_one() {
    assert_snapshot(b"\ta", &["cursor 0,9", "00 text    |        a|"]);
    assert_snapshot(b"\t\ta", &["cursor 0,17", "00 text    |                a|"]);
}

#[test]
fn carriage_return_and_line_feed_each_move_one_way() {
    assert_snapshot(
        b"ab\ncd\rX\r\nY",
        &[
            "cursor 2,1",
            "00 text    |ab|",
            "01 text    |X cd|",
            "02 text    |Y|",
        ],
    );
}

#[test]
fn a_line_feed_on_the_last_row_scrolls_every_row_up() {
    assert_snapshot(
        b"gone\r\nkept\x1b[24;1Hlast\r\nnew",
        &[
            "cursor 23,3",
            "00 text    |kept|",
            "22 text    |last|",
            "23 text    |new|",
        ],
    );
}

#[test]
fn a_full_line_wraps_only_when_the_next_character_arrives() {
    let line = "x".repeat(80);
    let row = format!("00 text    |{line}|");

    assert_snapshot(line.as_bytes(), &["cursor 0,79", &row]);
    assert_snapshot(
        format!("{line}y").as_bytes(),
        &["cursor 1,1", &row, "01 text    |y|"],
    );
    assert_snapshot(
        format!("{line}\r\ny").as_bytes(),
        &["cursor 1,1", &row, "01 text    |y|"],
    );
    assert_snapshot(
        format!("{line}\x1b[1;80Hy").as_bytes(),
        &["cursor 0,79", &format!("00 text    |{}y|", "x".repeat(79))],
    );
}

#[test]
fn a_carriage_return_or_a_line_feed_either_way_cancels_the_waiting_wrap() {
    let line = "x".repeat(80);
    let blanks = " ".repeat(79);

    assert_snapshot(
        format!("{line}\ry").as_bytes(),
        &["cursor 0,1", &format!("00 text    |y{}|", "x".repeat(79))],
    );
    assert_snapshot(
        format!("\x1b[24;1H{line}\ny").as_bytes(),
        &[
            "cursor 23,79",
            &format!("22 text    |{line}|"),
            &format!("23 text    |{blanks}y|"),
        ],
    );
    assert_snapshot(
        format!("{line}\x1bMy").as_bytes(),
        &[
            "cursor 0,79",
            &format!("00 text    |{blanks}y|"),
            &format!("01 text    |{line}|"),
        ],
    );
}

#[test]
fn a_wide_character_that_does_not_fit_moves_to_the_next_row() {
    assert_snapshot(
        b"\x1b[1;79Ha\xa4\xa4",
        &[
            "cursor 1,2",
            &format!("00 text    |{}a|", " ".repeat(78)),
            "01 text    |中|",
        ],
    );
    assert_snapshot(
        b"\x1b[1;79H\xa4\xa4b",
        &[
            "cursor 1,1",
            &format!("00 text    |{}中|", " ".repeat(78)),
            "01 text    |b|",
        ],
    );
}

#[test]
fn with_wrapping_off_text_past_the_edge_overwrites_the_end_of_the_row() {
    let line = "x".repeat(79);

    assert_snapshot(
        format!("\x1b[?7l{line}abc").as_bytes(),
        &["cursor 0,79", &format!("00 text    |{line}c|")],
    );
    assert_snapshot(
        &[b"\x1b[?7l", line.as_bytes(), b"a\xa4\xa4"].concat(),
        &["cursor 0,79", &format!("00 text    |{}中|", "x".repeat(78))],
    );
    assert_snapshot(
        format!("\x1b[?7l{line}ab\x1b[?7hcd").as_bytes(),
        &[
            "cursor 1,1",
            &format!("00 text    |{line}c|"),
            "01 text    |d|",
        ],
    );
}

#[test]
fn turning_wrapping_off_cancels_the_waiting_wrap() {
    let line = "x".repeat(79);

    assert_snapshot(
        format!("{line}x\x1b[?7l\x1b[?7hy").as_bytes(),
        &["cursor 0,79", &format!("00 text    |{line}y|")],
    );
}

#[test]
fn turning_wrapping_on_again_keeps_the_wrap_waiting_at_the_edge() {
    let line = "x".repeat(80);

    assert_snapshot(
        format!("{line}\x1b[?7hy").as_bytes(),
        &[
            "cursor 1,1",
            &format!("00 text    |{line}|"),
            "01 text    |y|",
        ],
    );
}

#[test]
fn wrapping_on_the_last_row_scrolls_every_row_up() {
    assert_snapshot(
        b"\x1b[24;80Hab",
        &[
            "cursor 23,1",
            &format!("22 text    |{}a|", " ".repeat(79)),
            "23 text    |b|",
        ],
    );
}

const ROWS_A_TO_F: &[u8] = b"a\r\nb\r\nc\r\nd\r\ne\r\nf";

#[track_caller]
fn assert_rows_after(sequence: &[u8], cursor: &str, rows: &[&str]) {
    let mut expected = format!("cursor {cursor}\n");
    for (row, text) in rows.iter().enumerate() {
        if !text.is_empty() {
            expected.push_str(&format!("{row:02} text    |{text}|\n"));
        }
    }
    assert_eq!(snapshot_of_packets(&[ROWS_A_TO_F, sequence]), expected);
}

#[test]
fn a_line_feed_on_the_last_row_of_the_scroll_region_scrolls_only_the_region_up() {
    assert_rows_after(
        b"\x1b[2;4r\x1b[4;1H\nX",
        "3,1",
        &["a", "c", "d", "X", "e", "f"],
    );
    assert_rows_after(
        b"\x1b[2;4r\x1b[4;1H\n\n\n\n",
        "3,0",
        &["a", "", "", "", "e", "f"],
    );
}

#[test]
fn a_line_feed_elsewhere_only_moves_the_cursor_while_a_scroll_region_is_set() {
    assert_rows_after(
        b"\x1b[2;4r\x1b[2;1H\n",
        "2,0",
        &["a", "b", "c", "d", "e", "f"],
    );
    assert_rows_after(
        b"\x1b[2;4r\x1b[24;1H\n",
        "23,0",
        &["a", "b", "c", "d", "e", "f"],
    );
}

#[test]
fn wrapping_on_the_last_row_of_the_scroll_region_scrolls_only_the_region_up() {
    assert_rows_after(
        b"\x1b[2;4r\x1b[4;80HXY",
        "3,1",
        &["a", "c", &format!("d{}X", " ".repeat(78)), "Y", "e", "f"],
    );
}

#[test]
fn a_reverse_line_feed_on_the_first_row_of_the_scroll_region_scrolls_only_the_region_down() {
    assert_rows_after(
        b"\x1b[2;4r\x1b[2;3H\x1bM",
        "1,2",
        &["a", "", "b", "c", "e", "f"],
    );
    assert_rows_after(b"\x1b[H\x1bM", "0,0", &["", "a", "b", "c", "d", "e", "f"]);
}

#[test]
fn a_reverse_line_feed_elsewhere_only_moves_the_cursor_up() {
    assert_rows_after(
        b"\x1b[2;4r\x1b[4;3H\x1bM",
        "2,2",
        &["a", "b", "c", "d", "e", "f"],
    );
    assert_rows_after(
        b"\x1b[2;4r\x1b[1;3H\x1bM",
        "0,2",
        &["a", "b", "c", "d", "e", "f"],
    );
}

#[test]
fn setting_the_scroll_region_moves_the_cursor_to_the_top_left() {
    let untouched = &["a", "b", "c", "d", "e", "f"];
    assert_rows_after(b"\x1b[2;4r", "0,0", untouched);
    assert_rows_after(b"\x1b[r", "0,0", untouched);
}

#[test]
fn a_scroll_region_without_numbers_is_the_whole_grid_again() {
    let scrolled = &["b", "c", "d", "e", "f"];
    assert_rows_after(b"\x1b[2;4r\x1b[r\x1b[24;1H\n", "23,0", scrolled);
    assert_rows_after(b"\x1b[2;4r\x1b[1;99r\x1b[24;1H\n", "23,0", scrolled);
}

#[test]
fn a_scroll_region_with_a_zero_or_empty_bottom_reaches_the_last_row() {
    let scrolled = &["a", "c", "d", "e", "f"];
    assert_rows_after(b"\x1b[2;0r\x1b[24;1H\n", "23,0", scrolled);
    assert_rows_after(b"\x1b[2;r\x1b[24;1H\n", "23,0", scrolled);
}

#[test]
fn a_scroll_region_of_less_than_two_rows_is_ignored() {
    let scrolled = &["b", "c", "d", "e", "f"];
    assert_rows_after(b"\x1b[3;3r", "5,1", &["a", "b", "c", "d", "e", "f"]);
    assert_rows_after(b"\x1b[4;2r\x1b[24;1H\n", "23,0", scrolled);
    assert_rows_after(b"\x1b[99;99r\x1b[24;1H\n", "23,0", scrolled);
}

#[test]
fn moving_up_or_down_inside_the_scroll_region_stops_at_its_edges() {
    let untouched = &["a", "b", "c", "d", "e", "f"];
    assert_rows_after(b"\x1b[2;4r\x1b[3;1H\x1b[9A", "1,0", untouched);
    assert_rows_after(b"\x1b[2;4r\x1b[3;1H\x1b[9B", "3,0", untouched);
    assert_rows_after(b"\x1b[2;4r\x1b[1;1H\x1b[9A", "0,0", untouched);
    assert_rows_after(b"\x1b[2;4r\x1b[6;1H\x1b[99B", "23,0", untouched);
}

#[test]
fn moving_up_or_down_into_the_scroll_region_stops_at_its_far_edge() {
    let untouched = &["a", "b", "c", "d", "e", "f"];
    assert_rows_after(b"\x1b[2;4r\x1b[10;1H\x1b[99A", "1,0", untouched);
    assert_rows_after(b"\x1b[2;4r\x1b[1;1H\x1b[99B", "3,0", untouched);
}

#[test]
fn an_escape_sequence_with_an_intermediate_byte_is_not_a_reverse_line_feed() {
    assert_rows_after(b"\x1b[H\x1b(M", "0,0", &["a", "b", "c", "d", "e", "f"]);
}

#[test]
fn unsupported_sequences_leave_no_trace() {
    assert_snapshot(
        b"a\x1b[6n\x1b[?1006l\x1b(Bb\x1b=c\x07\x00\x7fd\x1b[1 qe",
        &["cursor 0,5", "00 text    |abcde|"],
    );
}

#[test]
fn the_text_inside_a_string_sequence_leaves_no_trace() {
    assert_snapshot(
        b"a\x1b]0;title\x07b\x1b]2;title\x1b\\c\x1bPq#0\x1b\\d\
        \x1bXnote\x1b\\e\x1b^note\x1b\\f\x1b_note\x1b\\g",
        &["cursor 0,7", "00 text    |abcdefg|"],
    );
}

#[test]
fn chinese_text_inside_a_string_sequence_leaves_no_trace() {
    assert_snapshot(
        b"\x1b]0;\xa4\xa4\x9c\xa4\x07a\xa4\xa4",
        &["cursor 0,3", "00 text    |a中|"],
    );
}

#[test]
fn a_string_sequence_inside_a_character_breaks_it() {
    assert_snapshot(
        b"\xa4\x1b]0;title\x07\xa4\xa4",
        &["cursor 0,3", "00 text    |\u{fffd}中|"],
    );
}

#[test]
fn a_string_sequence_without_an_end_stops_at_the_next_control_character() {
    assert_snapshot(
        b"a\x1b]0;title\r\nb\x1bPq#0\x1b[3;2Hc\x1b_x\x18d",
        &[
            "cursor 2,3",
            "00 text    |a|",
            "01 text    |b|",
            "02 text    | cd|",
        ],
    );
}

#[test]
fn a_broken_sequence_does_not_swallow_what_follows() {
    assert_snapshot(
        b"\x1b[12\x1b[2;2Ha\x1b[3\x18b\x1b[4\xa4\xa4\x1b\xa4\xa4",
        &["cursor 1,7", "01 text    | ab中中|"],
    );
    assert_snapshot(b"\x1b[3\x1ab", &["cursor 0,1", "00 text    |b|"]);
    assert_snapshot(b"abc\x1b(\x1b[HX", &["cursor 0,1", "00 text    |Xbc|"]);
}

#[test]
fn a_sequence_too_long_to_keep_still_ends_at_its_final_byte() {
    let resets_then_red = |count: usize| format!("\x1b[{}31ma", "0;".repeat(count));
    assert_snapshot(
        resets_then_red(127).as_bytes(),
        &["cursor 0,1", "00 text    |a|", "00 fg      |r|"],
    );
    assert_snapshot(
        resets_then_red(200).as_bytes(),
        &["cursor 0,1", "00 text    |a|"],
    );
}

#[test]
fn a_control_character_inside_a_sequence_still_acts() {
    assert_snapshot(b"ab\x1b[\r3Cc", &["cursor 0,4", "00 text    |ab c|"]);
}

#[test]
fn a_delete_inside_a_sequence_does_not_end_it() {
    assert_snapshot(
        b"\x1b[3\x7f1mc",
        &["cursor 0,1", "00 text    |c|", "00 fg      |r|"],
    );
}

#[test]
fn erasing_in_a_line_covers_the_cursor_cell_and_leaves_the_cursor_alone() {
    assert_snapshot(b"abcde\x1b[1;3H\x1b[K", &["cursor 0,2", "00 text    |ab|"]);
    assert_snapshot(b"abcde\x1b[1;3H\x1b[0K", &["cursor 0,2", "00 text    |ab|"]);
    assert_snapshot(
        b"abcde\x1b[1;3H\x1b[1K",
        &["cursor 0,2", "00 text    |   de|"],
    );
    assert_snapshot(
        b"abcde\r\nnext\x1b[1;3H\x1b[2K",
        &["cursor 0,2", "01 text    |next|"],
    );
}

#[test]
fn an_unsupported_erase_leaves_the_line_alone() {
    assert_snapshot(b"abc\x1b[H\x1b[3K", &["cursor 0,0", "00 text    |abc|"]);
}

#[test]
fn erasing_in_the_screen_model_covers_the_cursor_cell_and_leaves_the_cursor_alone() {
    let three_rows = b"abc\r\ndef\r\nghi\x1b[2;2H";
    let erased_by = |sequence: &[u8]| snapshot_of_packets(&[three_rows, sequence]);

    let below = "cursor 1,1\n00 text    |abc|\n01 text    |d|\n";
    assert_eq!(erased_by(b"\x1b[J"), below);
    assert_eq!(erased_by(b"\x1b[0J"), below);
    assert_eq!(
        erased_by(b"\x1b[1J"),
        "cursor 1,1\n01 text    |  f|\n02 text    |ghi|\n"
    );
    assert_eq!(erased_by(b"\x1b[2J"), "cursor 1,1\n");
}

#[test]
fn erasing_half_of_a_wide_character_removes_all_of_it() {
    assert_snapshot(
        b"\xa4\xa4\xa4\xe5\x1b[1;4H\x1b[K",
        &["cursor 0,3", "00 text    |中|"],
    );
    assert_snapshot(
        b"\xa4\xa4\xa4\xe5\x1b[1;1H\x1b[1K",
        &["cursor 0,0", "00 text    |  文|"],
    );
}

#[test]
fn the_leftover_half_of_a_wide_character_keeps_its_color() {
    assert_snapshot(
        b"\x1b[31;44m\xa4\xa4\xa4\xe5\x1b[m\x1b[1;2Hx\x1b[1;3Hy",
        &[
            "cursor 0,3",
            "00 text    | xy |",
            "00 fg      |rwwr|",
            "00 bg      |bkkb|",
        ],
    );
}

#[test]
fn erased_cells_go_back_to_the_default_style() {
    assert_snapshot(
        b"\x1b[1;5;7;31;44mabc\x1b[1;2H\x1b[K\x1b[2;1H\x1b[J",
        &[
            "cursor 1,0",
            "00 text    |a|",
            "00 fg      |r|",
            "00 bg      |b|",
            "00 bold    |x|",
            "00 reverse |x|",
            "00 blink   |x|",
        ],
    );
}

#[test]
fn sixteen_foreground_and_background_colors() {
    let mut bytes = Vec::new();
    for code in (30..38).chain(90..98) {
        bytes.extend(format!("\x1b[{code}mf").bytes());
    }
    bytes.extend(b"\x1b[m");
    for code in (40..48).chain(100..108) {
        bytes.extend(format!("\x1b[{code}mb").bytes());
    }
    assert_snapshot(
        &bytes,
        &[
            "cursor 0,32",
            "00 text    |ffffffffffffffffbbbbbbbbbbbbbbbb|",
            "00 fg      |krgybmcwKRGYBMCWwwwwwwwwwwwwwwww|",
            "00 bg      |kkkkkkkkkkkkkkkkkrgybmcwKRGYBMCW|",
        ],
    );
}

#[test]
fn a_wide_character_carries_its_color_in_both_halves() {
    assert_snapshot(
        b"\x1b[31;42m\xa4\xa4\x1b[0m\xa4\xe5",
        &[
            "cursor 0,4",
            "00 text    |中文|",
            "00 fg      |rrww|",
            "00 bg      |ggkk|",
        ],
    );
}

#[test]
fn a_color_change_between_the_two_bytes_colors_each_half_on_its_own() {
    assert_snapshot(
        b"\x1b[31;42m\xa4\x1b[1;34;43m\xa4b",
        &[
            "cursor 0,3",
            "00 text    |中b|",
            "00 fg      |rbb|",
            "00 bg      |gyy|",
            "00 bold    |.xx|",
        ],
    );
}

#[test]
fn several_color_changes_between_the_two_bytes_all_apply_to_the_right_half() {
    assert_snapshot(
        b"\x1b[31m\xa4\x1b[m\x1b[32m\x1b[44m\xa4",
        &[
            "cursor 0,2",
            "00 text    |中|",
            "00 fg      |rg|",
            "00 bg      |kb|",
        ],
    );
}

#[test]
fn a_first_byte_whose_second_byte_never_comes_shows_a_replacement_in_its_own_color() {
    assert_snapshot(
        b"\x1b[31m\xa4\x1b[32m x\x1b[33m\xa4\x1b[2;1Hy\xa4\x1b(B\xa4\x1b\x18\xa4\x1b[34\xa4\xa4",
        &[
            "cursor 1,6",
            "00 text    |\u{fffd} x\u{fffd}|",
            "00 fg      |rggy|",
            "01 text    |y\u{fffd}\u{fffd}\u{fffd}中|",
            "01 fg      |yyyyyy|",
        ],
    );
}

#[test]
fn a_first_byte_is_given_up_when_its_color_sequence_is_interrupted() {
    assert_snapshot(
        b"\xa4\x1b\x1b[31m\xa4\xa4",
        &["cursor 0,3", "00 text    |\u{fffd}中|", "00 fg      |wrr|"],
    );
    assert_snapshot(
        b"ab\xa4\x1b[\r31m\xa4\xa4",
        &["cursor 0,2", "00 text    |中\u{fffd}|", "00 fg      |rrw|"],
    );
}

#[test]
fn attributes_add_up_until_they_are_turned_off_or_reset() {
    assert_snapshot(
        b"\x1b[1ma\x1b[5mb\x1b[7mc\x1b[22md\x1b[25me\x1b[27mf\x1b[1;5;7mg\x1b[mh\x1b[1mi\x1b[0mj",
        &[
            "cursor 0,10",
            "00 text    |abcdefghij|",
            "00 bold    |xxx...x.x.|",
            "00 reverse |..xxx.x...|",
            "00 blink   |.xxx..x...|",
        ],
    );
}

#[test]
fn a_reset_in_the_middle_of_a_color_sequence_clears_what_came_before() {
    assert_snapshot(
        b"\x1b[1;31;44ma\x1b[;32mb\x1b[33;45;39mc\x1b[33;49md\x1b[66me",
        &[
            "cursor 0,5",
            "00 text    |abcde|",
            "00 fg      |rgwyy|",
            "00 bg      |bkmkk|",
            "00 bold    |x....|",
        ],
    );
}

#[test]
fn unsupported_style_codes_leave_the_style_alone() {
    assert_snapshot(
        b"\x1b[2;6;10;21ma\x1b[1;31;44mb\x1b[10mc\x1b[21md",
        &[
            "cursor 0,4",
            "00 text    |abcd|",
            "00 fg      |wrrr|",
            "00 bg      |kbbb|",
            "00 bold    |.xxx|",
        ],
    );
}

#[test]
fn an_extended_color_changes_nothing_and_the_codes_around_it_still_apply() {
    assert_snapshot(
        b"\x1b[1;32m\x1b[38;5;196ma\x1b[48;5;0mb\x1b[38;2;255;0;7mc\x1b[31;48;2;5;7;0;44md",
        &[
            "cursor 0,4",
            "00 text    |abcd|",
            "00 fg      |gggr|",
            "00 bg      |kkkb|",
            "00 bold    |xxxx|",
        ],
    );
}

#[test]
fn an_extended_color_cut_short_changes_nothing() {
    assert_snapshot(
        b"\x1b[32m\x1b[38;5ma\x1b[48;2;1;7mb\x1b[38mc",
        &["cursor 0,3", "00 text    |abc|", "00 fg      |ggg|"],
    );
}

#[test]
fn an_extended_color_without_its_numbers_leaves_the_codes_after_it_alone() {
    assert_snapshot(
        b"\x1b[38;1;31ma\x1b[48;22;44mb",
        &[
            "cursor 0,2",
            "00 text    |ab|",
            "00 fg      |rr|",
            "00 bg      |kb|",
            "00 bold    |x.|",
        ],
    );
}

#[test]
fn an_underline_color_changes_nothing() {
    assert_snapshot(
        b"\x1b[32m\x1b[58;5;1ma\x1b[58;2;1;5;7mb",
        &["cursor 0,2", "00 text    |ab|", "00 fg      |gg|"],
    );
}

#[test]
fn splitting_the_bytes_into_packets_anywhere_changes_nothing() {
    let page: &[u8] = b"\x1b[H\x1b[2J\x1b[1;37;44m\xa1\xb9 \xac\xdd\xaaO \x1b[0;5;7mPTT\x1b[m\r\n\
        \x1b[3;10H\x1b[32m\x83\xf6\xc7\x55\x1b[K\x1b[2A\x1b[4D\x9d\xde\ttab\x08X\
        \x1b[31m\xa4\x1b[1;32;44m\xa4\xa4\x1b[m\x1b[33m\xe5\x1b[m\
        \x1b[?25l\x1b(B\x1b[6n\xa4\x1b[m\xff\xa4 \x1b[12\x18z\
        \x1b]0;\xa4\xa4\x07\x1bPq#0\x1b\\\
        \x1b[5;9r\x1b[9;1H\n\xa4\xa4\x1b[5;1H\x1bM\xa4\xe5\x1b[r\
        \x1b[24;79H\xa4\xa4\xa4\xe5\n\x1b[1K\x1b[91;107mend";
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
