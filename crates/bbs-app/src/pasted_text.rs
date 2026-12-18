use crate::keys::{TextToSend, encode_what_has_a_code};
use crate::site::Encoding;

pub const BYTES_PER_PIECE: usize = 64;
const SPACES_FOR_A_TAB: &str = "    ";
const FIRST_LEAD_BYTE: u8 = 0x81;

pub fn text_to_paste(text: &str, encoding: Encoding) -> TextToSend {
    let mut typed = String::with_capacity(text.len());
    for character in text.replace("\r\n", "\r").chars() {
        match character {
            '\r' | '\n' | '\u{2028}' | '\u{2029}' => typed.push('\r'),
            '\t' => typed.push_str(SPACES_FOR_A_TAB),
            _ if character.is_control() => {}
            _ => typed.push(character),
        }
    }
    encode_what_has_a_code(&typed, encoding)
}

pub fn pieces(bytes: &[u8], encoding: Encoding) -> Vec<Vec<u8>> {
    let mut pieces = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let (piece, after) = rest.split_at(whole_characters_that_fit(rest, encoding));
        pieces.push(piece.to_vec());
        rest = after;
    }
    pieces
}

fn whole_characters_that_fit(bytes: &[u8], encoding: Encoding) -> usize {
    let mut end = 0;
    while end < bytes.len() {
        let length = character_length(bytes[end], encoding);
        if end + length > BYTES_PER_PIECE {
            break;
        }
        end += length;
    }
    end.min(bytes.len())
}

fn character_length(first_byte: u8, encoding: Encoding) -> usize {
    match (encoding, first_byte) {
        (Encoding::Big5Uao, FIRST_LEAD_BYTE..) => 2,
        (Encoding::Utf8, 0xC0..=0xDF) => 2,
        (Encoding::Utf8, 0xE0..=0xEF) => 3,
        (Encoding::Utf8, 0xF0..) => 4,
        _ => 1,
    }
}

pub fn names_of(characters: &[char]) -> String {
    let names: Vec<_> = characters.iter().copied().map(name_of).collect();
    names.join("、")
}

fn name_of(character: char) -> String {
    let can_be_seen = character.escape_debug().count() == 1;
    if can_be_seen {
        character.to_string()
    } else {
        format!("U+{:04X}", u32::from(character))
    }
}
