use std::ops::Range;

use crate::{COLUMNS, Glyph, Position, ScreenModel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    first: Position,
    last: Position,
}

impl Selection {
    pub fn between(one: Position, other: Position) -> Self {
        let (first, last) = if (one.row, one.column) <= (other.row, other.column) {
            (one, other)
        } else {
            (other, one)
        };
        Self { first, last }
    }

    pub fn columns(&self, model: &ScreenModel, row: usize) -> Range<usize> {
        if !(self.first.row..=self.last.row).contains(&row) {
            return 0..0;
        }
        let glyph = |column| model.cell(Position { row, column }).glyph;
        let start = if row == self.first.row {
            self.first.column
        } else {
            0
        };
        let last = if row == self.last.row {
            self.last.column
        } else {
            COLUMNS - 1
        };
        let start = match glyph(start) {
            Glyph::WideRight(_) => start - 1,
            _ => start,
        };
        let last = match glyph(last) {
            Glyph::WideLeft(_) => last + 1,
            _ => last,
        };
        start..last + 1
    }

    pub fn text(&self, model: &ScreenModel) -> String {
        (self.first.row..=self.last.row)
            .map(|row| {
                let line: String = self
                    .columns(model, row)
                    .filter_map(|column| match model.cell(Position { row, column }).glyph {
                        Glyph::Narrow(character) | Glyph::WideLeft(character) => Some(character),
                        Glyph::WideRight(_) => None,
                    })
                    .collect();
                line.trim_end().to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
