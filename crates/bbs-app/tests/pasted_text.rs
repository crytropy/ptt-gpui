use bbs_app::keys::TextToSend;
use bbs_app::pasted_text::{BYTES_PER_PIECE, names_of, pieces, text_to_paste};
use bbs_app::site::Encoding;

fn sends(text: &str, bytes: &[u8]) {
    let expected = TextToSend {
        bytes: bytes.to_vec(),
        without_code: vec![],
    };
    assert_eq!(text_to_paste(text, Encoding::Big5Uao), expected, "{text:?}");
}

#[test]
fn every_kind_of_line_break_becomes_one_enter() {
    sends("a\r\nb", b"a\rb");
    sends("a\nb", b"a\rb");
    sends("a\rb", b"a\rb");
    sends("a\r\n\r\nb\n\nc\n", b"a\r\rb\r\rc\r");
    sends("a\u{2028}b\u{2029}c", b"a\rb\rc");
    sends("中文\r\n測試", b"\xa4\xa4\xa4\xe5\r\xb4\xfa\xb8\xd5");
}

#[test]
fn control_characters_never_become_commands() {
    let every_control: String = (0..=0x9f)
        .filter_map(char::from_u32)
        .filter(|c| c.is_control() && !"\t\r\n".contains(*c))
        .collect();
    assert_eq!(every_control.chars().count(), 62);
    sends(&format!("a{every_control}b"), b"ab");
    sends("\u{1b}[31mred\u{1b}[m", b"[31mred[m");
}

#[test]
fn a_tab_becomes_spaces() {
    sends("a\tb", b"a    b");
}

#[test]
fn characters_without_a_code_are_left_out_and_reported_once_each() {
    assert_eq!(
        text_to_paste("好😀\r\n的👍😀\u{200b}", Encoding::Big5Uao),
        TextToSend {
            bytes: b"\xa6\x6e\r\xaa\xba".to_vec(),
            without_code: vec!['😀', '👍', '\u{200b}'],
        }
    );
}

#[test]
fn characters_that_cannot_be_seen_are_named_by_their_number() {
    assert_eq!(
        names_of(&['😀', '한', '\u{200b}', '\u{a0}', '\u{202e}', '\u{fe0f}']),
        "😀、한、U+200B、U+00A0、U+202E、U+FE0F"
    );
}

#[test]
fn pieces_lose_nothing_and_never_cut_a_character() {
    for padding in ["", "a"] {
        let text = format!("{padding}{}\rend", "功".repeat(100));
        let bytes = text_to_paste(&text, Encoding::Big5Uao).bytes;
        let pieces = pieces(&bytes, Encoding::Big5Uao);
        assert!(pieces.len() > 1);
        for piece in &pieces {
            assert!(piece.len() <= BYTES_PER_PIECE);
            let without_whole_characters = piece
                .escape_ascii()
                .to_string()
                .replace(r"\xa5\\", "")
                .replace("\\r", "");
            assert!(
                ["", "a", "end"].contains(&&*without_whole_characters),
                "{without_whole_characters}"
            );
        }
        assert_eq!(pieces.concat(), bytes);
    }
}

#[test]
fn nothing_to_paste_makes_no_pieces() {
    assert!(
        pieces(
            &text_to_paste("\u{1b}", Encoding::Big5Uao).bytes,
            Encoding::Big5Uao
        )
        .is_empty()
    );
}

#[test]
fn everything_is_pasted_to_a_utf8_site() {
    let text = "好😀\r\n的👍\u{200b}";
    let expected = "好😀\r的👍\u{200b}";
    assert_eq!(
        text_to_paste(text, Encoding::Utf8),
        TextToSend {
            bytes: expected.as_bytes().to_vec(),
            without_code: vec![],
        }
    );
}

#[test]
fn utf8_pieces_lose_nothing_and_never_cut_a_character() {
    for padding in ["", "a", "ab", "abc"] {
        let text = format!("{padding}{}é中end", "😀".repeat(40));
        let bytes = text_to_paste(&text, Encoding::Utf8).bytes;
        let pieces = pieces(&bytes, Encoding::Utf8);
        assert!(pieces.len() > 1);
        for piece in &pieces {
            assert!(piece.len() <= BYTES_PER_PIECE);
            assert!(std::str::from_utf8(piece).is_ok(), "{piece:?}");
        }
        assert_eq!(pieces.concat(), bytes);
    }
}
