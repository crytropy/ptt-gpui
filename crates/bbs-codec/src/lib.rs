mod big5_uao;
mod decoder;
mod east_asian_ambiguous;
mod encoder;
mod style;
mod utf8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoding {
    #[default]
    Big5Uao,
    Utf8,
}

pub use decoder::Decoder;
pub use encoder::{EncodeError, encode, encode_in};
