use std::ops::Range;

use bbs_screen::{COLUMNS, Color, Position, ScreenModel, Style};

#[derive(Debug)]
pub struct Composition {
    text: String,
    utf16_caret: usize,
}

impl Composition {
    pub fn new(text: &str, utf16_caret: Option<usize>) -> Option<Self> {
        (!text.is_empty()).then(|| Self {
            text: text.to_owned(),
            utf16_caret: utf16_caret.unwrap_or_else(|| text.encode_utf16().count()),
        })
    }

    pub fn utf16_range(&self) -> Range<usize> {
        0..self.text.encode_utf16().count()
    }

    pub fn utf16_caret(&self) -> usize {
        self.utf16_caret
    }

    pub fn position_of(&self, utf16_index: usize, cursor: Position) -> Position {
        let column = self.column_if_visible(utf16_index, cursor).unwrap_or(0);
        Position {
            column: column.min(COLUMNS - 1),
            ..cursor
        }
    }

    pub fn shown_on(&self, page: &ScreenModel) -> ScreenModel {
        let style = Style {
            foreground: Color::BrightWhite,
            background: Color::Blue,
            ..Style::default()
        };
        let cursor = page.cursor();
        let mut page = page.clone();
        for (utf16_index, character) in self.characters() {
            let Some(column) = self.column_if_visible(utf16_index, cursor) else {
                continue;
            };
            let position = Position { column, ..cursor };
            match cells_taken_by(character) {
                1 => page.put_narrow(position, character, style),
                _ => page.put_wide(position, character, style, style),
            }
        }
        page.set_cursor(self.position_of(self.utf16_caret, cursor));
        page
    }

    fn column_if_visible(&self, utf16_index: usize, cursor: Position) -> Option<usize> {
        let end = (cursor.column + self.width_from(0)).min(COLUMNS);
        end.checked_sub(self.width_from(utf16_index))
    }

    fn width_from(&self, utf16_index: usize) -> usize {
        self.characters()
            .filter(|(at, _)| *at >= utf16_index)
            .map(|(_, character)| cells_taken_by(character))
            .sum()
    }

    fn characters(&self) -> impl Iterator<Item = (usize, char)> {
        self.text.chars().scan(0, |next, character| {
            let utf16_index = *next;
            *next += character.len_utf16();
            Some((utf16_index, character))
        })
    }
}

pub fn cells_taken_by(character: char) -> usize {
    if character.is_ascii() { 1 } else { 2 }
}
