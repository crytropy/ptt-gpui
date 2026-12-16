use std::fmt;

use crate::big5_uao;

pub fn encode(text: &str) -> Result<Vec<u8>, EncodeError> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut characters = Vec::new();
    for character in text.chars() {
        if character.is_ascii() {
            bytes.push(character as u8);
        } else if let Some(code) = big5_uao::encode(character) {
            bytes.extend(code);
        } else if !characters.contains(&character) {
            characters.push(character);
        }
    }
    if characters.is_empty() {
        Ok(bytes)
    } else {
        Err(EncodeError { characters })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeError {
    characters: Vec<char>,
}

impl EncodeError {
    pub fn characters(&self) -> &[char] {
        &self.characters
    }
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} different characters have no Big5-UAO code",
            self.characters.len()
        )
    }
}

impl std::error::Error for EncodeError {}
