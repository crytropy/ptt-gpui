use bbs_app::keys::{self, CharacterKey, TextToSend};
use bbs_app::site::Encoding;
use gpui::{KeyDownEvent, Keystroke};

fn bytes_for(key: &'static str) -> Option<Vec<u8>> {
    keys::bytes_for_key(&Keystroke::parse(key).unwrap())
}

#[test]
fn keys_the_site_knows_by_name() {
    for (key, bytes) in [
        ("up", "\x1b[A"),
        ("down", "\x1b[B"),
        ("right", "\x1b[C"),
        ("left", "\x1b[D"),
        ("home", "\x1b[1~"),
        ("end", "\x1b[4~"),
        ("pageup", "\x1b[5~"),
        ("pagedown", "\x1b[6~"),
        ("enter", "\r"),
        ("shift-enter", "\r"),
        ("escape", "\x1b"),
        ("shift-escape", "\x1b"),
        ("backspace", "\x08"),
        ("shift-backspace", "\x08"),
        ("tab", "\t"),
        ("shift-tab", "\x1b[Z"),
    ] {
        assert_eq!(bytes_for(key).as_deref(), Some(bytes.as_bytes()), "{key}");
    }
}

#[test]
fn ctrl_and_a_letter() {
    for (key, byte) in [
        ("ctrl-a", 0x01),
        ("ctrl-b", 0x02),
        ("ctrl-c", 0x03),
        ("ctrl-d", 0x04),
        ("ctrl-e", 0x05),
        ("ctrl-f", 0x06),
        ("ctrl-g", 0x07),
        ("ctrl-h", 0x08),
        ("ctrl-i", 0x09),
        ("ctrl-j", 0x0a),
        ("ctrl-k", 0x0b),
        ("ctrl-l", 0x0c),
        ("ctrl-m", 0x0d),
        ("ctrl-n", 0x0e),
        ("ctrl-o", 0x0f),
        ("ctrl-p", 0x10),
        ("ctrl-q", 0x11),
        ("ctrl-r", 0x12),
        ("ctrl-s", 0x13),
        ("ctrl-t", 0x14),
        ("ctrl-u", 0x15),
        ("ctrl-v", 0x16),
        ("ctrl-w", 0x17),
        ("ctrl-x", 0x18),
        ("ctrl-y", 0x19),
        ("ctrl-z", 0x1a),
    ] {
        assert_eq!(bytes_for(key), Some(vec![byte]), "{key}");
    }
}

fn pressed(key: &'static str, prefer_character_input: bool) -> Option<CharacterKey> {
    keys::character_key(&KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held: false,
        prefer_character_input,
    })
}

#[test]
fn a_character_is_known_when_its_key_goes_down() {
    for (key, text) in [("a->a", "a"), ("shift-a->A", "A"), ("space-> ", " ")] {
        assert_eq!(bytes_for(key), None, "{key}");
        let typed = CharacterKey::Typed(text.to_owned());
        assert_eq!(pressed(key, false), Some(typed), "{key}");
    }
}

#[test]
fn altgr_and_dead_keys_are_left_to_text_input() {
    for key in ["ctrl-alt-q->@", "ctrl-alt-shift-/->\\", "^->^"] {
        assert_eq!(bytes_for(key), None, "{key}");
        let left = CharacterKey::LeftToTextInput;
        assert_eq!(pressed(key, true), Some(left), "{key}");
    }
}

#[test]
fn alt_with_a_character_is_left_to_windows() {
    for key in ["alt-a->a", "alt-space-> ", "alt-1->1"] {
        assert_eq!(bytes_for(key), None, "{key}");
        assert_eq!(pressed(key, false), None, "{key}");
    }
}

#[test]
fn every_printable_ascii_character_is_sent_as_it_is() {
    let printable = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
    assert_eq!(printable.len(), 95);
    assert_eq!(
        keys::text_to_send(printable, Encoding::Big5Uao),
        all_of(printable.as_bytes())
    );
}

fn all_of(bytes: &[u8]) -> TextToSend {
    TextToSend {
        bytes: bytes.to_vec(),
        without_code: vec![],
    }
}

#[test]
fn chinese_is_sent_as_big5_uao() {
    for (text, bytes) in [
        ("中文", &b"\xa4\xa4\xa4\xe5"[..]),
        ("推 a功能", b"\xb1\xc0 a\xa5\\\xaf\xe0"),
        ("，ㄅ", b"\xa1\x41\xa3\x74"),
    ] {
        assert_eq!(
            keys::text_to_send(text, Encoding::Big5Uao),
            all_of(bytes),
            "{text}"
        );
    }
}

#[test]
fn characters_without_a_code_are_left_out_and_named() {
    assert_eq!(
        keys::text_to_send("好😀的😀👍", Encoding::Big5Uao),
        TextToSend {
            bytes: b"\xa6\x6e\xaa\xba".to_vec(),
            without_code: vec!['😀', '👍'],
        }
    );
}

#[test]
fn control_characters_in_text_are_left_out() {
    assert_eq!(
        keys::text_to_send("a\u{1b}\u{7f}\nb", Encoding::Big5Uao),
        all_of(b"ab")
    );
}

#[test]
fn every_character_is_sent_as_utf8_to_a_utf8_site() {
    let text = "中a😀ŝ";
    assert_eq!(
        keys::text_to_send(text, Encoding::Utf8),
        all_of(text.as_bytes())
    );
    assert_eq!(
        keys::text_to_send("a\u{1b}b", Encoding::Utf8),
        all_of(b"ab")
    );
}
