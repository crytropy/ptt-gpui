use unicode_width::UnicodeWidthChar;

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
    character.width_cjk().filter(|width| *width > 0)
}
