use crate::{big5_uao, utf8};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoding {
    #[default]
    Big5Uao,
    Utf8,
}

pub(crate) enum Assembled {
    Character(char),
    Broken,
    Waiting,
    NotPart,
}

impl Encoding {
    pub fn character_length(self, first_byte: u8) -> usize {
        match self {
            Self::Big5Uao if big5_uao::is_lead(first_byte) => 2,
            Self::Big5Uao => 1,
            Self::Utf8 => utf8::length_from_lead(first_byte).unwrap_or(1),
        }
    }

    pub(crate) fn is_lead(self, byte: u8) -> bool {
        self.character_length(byte) > 1
    }

    pub(crate) fn assemble(self, held: &mut Vec<u8>, byte: u8) -> Assembled {
        match self {
            Self::Big5Uao => big5_uao::assemble(held[0], byte),
            Self::Utf8 => utf8::assemble(held, byte),
        }
    }

    pub(crate) fn cells(self, character: char) -> Option<usize> {
        match self {
            Self::Big5Uao => Some(2),
            Self::Utf8 => utf8::cells(character),
        }
    }
}
