use bbs_app::keys;
use gpui::Keystroke;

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

#[test]
fn keys_kept_for_the_program_and_the_system() {
    for key in [
        "alt-f4",
        "alt-space",
        "alt-a",
        "alt-enter",
        "alt-left",
        "win-a",
        "win-up",
        "ctrl-win-left",
        "ctrl-shift-c",
        "ctrl-shift-v",
        "ctrl-0",
        "ctrl-=",
        "ctrl--",
        "ctrl-escape",
        "ctrl-tab",
        "ctrl-insert",
        "shift-insert",
        "shift-up",
        "shift-home",
        "f1",
        "f10",
        "insert",
        "delete",
        "shift-f10",
    ] {
        assert_eq!(bytes_for(key), None, "{key}");
    }
}

#[test]
fn altgr_is_not_ctrl() {
    assert_eq!(bytes_for("ctrl-alt-q->@"), None);
}

#[test]
fn characters_are_left_to_text_input() {
    for key in ["a", "shift-a", "1", "space", "/"] {
        assert_eq!(bytes_for(key), None, "{key}");
    }
}

#[test]
fn every_printable_ascii_character_is_sent_as_it_is() {
    let printable = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
    assert_eq!(printable.len(), 95);
    assert_eq!(keys::bytes_for_text(printable), printable.as_bytes());
}

#[test]
fn text_the_site_could_not_read_is_left_out() {
    assert_eq!(keys::bytes_for_text("a中é\u{1b}\u{7f}\nb"), b"ab");
}
