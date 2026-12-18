use unicode_width::UnicodeWidthChar;

use crate::east_asian_ambiguous::AMBIGUOUS;

pub(crate) fn length_from_lead(byte: u8) -> Option<usize> {
    match byte {
        0xC2..=0xDF => Some(2),
        0xE0..=0xEF => Some(3),
        0xF0..=0xF4 => Some(4),
        _ => None,
    }
}

pub(crate) fn is_continuation(byte: u8) -> bool {
    matches!(byte, 0x80..=0xBF)
}

pub(crate) fn decode(bytes: &[u8]) -> Option<char> {
    std::str::from_utf8(bytes).ok()?.chars().next()
}

pub(crate) fn cells(character: char) -> Option<usize> {
    match character.width_cjk()? {
        0 => None,
        1 if is_ambiguous(character) => Some(2),
        width => Some(width),
    }
}

fn is_ambiguous(character: char) -> bool {
    let code = u32::from(character);
    let after_earlier_ranges = AMBIGUOUS.partition_point(|&(_, last)| last < code);
    AMBIGUOUS
        .get(after_earlier_ranges)
        .is_some_and(|&(first, _)| first <= code)
}
