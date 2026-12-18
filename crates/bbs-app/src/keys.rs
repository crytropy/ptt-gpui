use bbs_codec::encode_in;
use gpui::{KeyDownEvent, Keystroke, Modifiers};

use crate::site::Encoding;

#[derive(Debug, PartialEq, Eq)]
pub enum CharacterKey {
    Typed(String),
    LeftToTextInput,
    Reserved,
}

pub fn bytes_for_key(keystroke: &Keystroke) -> Option<Vec<u8>> {
    let Modifiers {
        control,
        alt,
        shift,
        platform,
        function: _,
    } = keystroke.modifiers;
    match (control, shift, alt || platform) {
        (_, _, true) | (true, true, _) => None,
        (true, false, false) => ctrl_letter(&keystroke.key).map(|byte| vec![byte]),
        (false, shift, false) => named_key(&keystroke.key, shift).map(|bytes| bytes.to_vec()),
    }
}

pub fn character_key(event: &KeyDownEvent) -> Option<CharacterKey> {
    let text = event.keystroke.key_char.as_deref()?;
    let Modifiers {
        control,
        alt,
        platform,
        shift: _,
        function: _,
    } = event.keystroke.modifiers;
    match (control, alt, platform) {
        (_, _, true) | (true, false, _) => Some(CharacterKey::Reserved),
        (false, true, false) => None,
        _ if event.prefer_character_input => Some(CharacterKey::LeftToTextInput),
        (true, true, false) => Some(CharacterKey::Reserved),
        (false, false, false) => Some(CharacterKey::Typed(text.to_owned())),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct TextToSend {
    pub bytes: Vec<u8>,
    pub without_code: Vec<char>,
}

impl TextToSend {
    pub fn all(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            without_code: vec![],
        }
    }
}

pub fn text_to_send(text: &str, encoding: Encoding) -> TextToSend {
    let printable: String = text.chars().filter(|c| !c.is_control()).collect();
    encode_what_has_a_code(&printable, encoding)
}

pub(crate) fn encode_what_has_a_code(text: &str, encoding: Encoding) -> TextToSend {
    let encode = |text: &str| encode_in(encoding.into(), text);
    match encode(text) {
        Ok(bytes) => TextToSend::all(bytes),
        Err(error) => {
            let without_code = error.characters().to_vec();
            let rest = text.replace(&without_code[..], "");
            TextToSend {
                bytes: encode(&rest).expect("every character without a code was taken out"),
                without_code,
            }
        }
    }
}

fn ctrl_letter(key: &str) -> Option<u8> {
    match key.as_bytes() {
        [letter @ b'a'..=b'z'] => Some(letter - b'a' + 1),
        _ => None,
    }
}

fn named_key(key: &str, shift: bool) -> Option<&'static [u8]> {
    match (key, shift) {
        ("enter", _) => Some(b"\r"),
        ("escape", _) => Some(b"\x1b"),
        ("backspace", _) => Some(b"\x08"),
        ("tab", false) => Some(b"\t"),
        ("tab", true) => Some(b"\x1b[Z"),
        ("up", false) => Some(b"\x1b[A"),
        ("down", false) => Some(b"\x1b[B"),
        ("right", false) => Some(b"\x1b[C"),
        ("left", false) => Some(b"\x1b[D"),
        ("home", false) => Some(b"\x1b[1~"),
        ("end", false) => Some(b"\x1b[4~"),
        ("pageup", false) => Some(b"\x1b[5~"),
        ("pagedown", false) => Some(b"\x1b[6~"),
        _ => None,
    }
}
