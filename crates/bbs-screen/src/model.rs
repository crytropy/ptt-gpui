use crate::Style;

pub const COLUMNS: usize = 80;
pub const ROWS: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub row: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Narrow(char),
    WideLeft(char),
    WideRight(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: Glyph,
    pub style: Style,
}

const BLANK: Glyph = Glyph::Narrow(' ');

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenModel {
    rows: [[Cell; COLUMNS]; ROWS],
    cursor: Position,
}

impl Default for ScreenModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ScreenModel {
    pub fn new() -> Self {
        let blank_cell = Cell {
            glyph: BLANK,
            style: Style::default(),
        };
        Self {
            rows: [[blank_cell; COLUMNS]; ROWS],
            cursor: Position::default(),
        }
    }

    pub fn cell(&self, position: Position) -> Cell {
        self.rows[position.row][position.column]
    }

    pub fn cursor(&self) -> Position {
        self.cursor
    }

    pub fn set_cursor(&mut self, position: Position) {
        assert!(
            position.row < ROWS && position.column < COLUMNS,
            "the cursor is outside the grid"
        );
        self.cursor = position;
    }

    pub fn put_narrow(&mut self, position: Position, character: char, style: Style) {
        self.put(position, Glyph::Narrow(character), style);
    }

    pub fn put_wide(
        &mut self,
        position: Position,
        character: char,
        left_style: Style,
        right_style: Style,
    ) {
        assert!(
            position.column + 1 < COLUMNS,
            "a wide character does not fit in the last column"
        );
        let right = Position {
            column: position.column + 1,
            ..position
        };
        self.put(position, Glyph::WideLeft(character), left_style);
        self.put(right, Glyph::WideRight(character), right_style);
    }

    fn put(&mut self, position: Position, glyph: Glyph, style: Style) {
        let row = &mut self.rows[position.row];
        let column = position.column;
        match row[column].glyph {
            Glyph::Narrow(_) => {}
            Glyph::WideLeft(_) => row[column + 1].glyph = BLANK,
            Glyph::WideRight(_) => row[column - 1].glyph = BLANK,
        }
        row[column] = Cell { glyph, style };
    }
}
