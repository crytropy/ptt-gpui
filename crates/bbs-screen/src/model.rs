use std::ops::RangeInclusive;

use crate::{EraseRange, ScreenEvent, Style, snapshot};

pub const COLUMNS: usize = 80;
pub const ROWS: usize = 24;
const TAB_WIDTH: usize = 8;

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

impl Cell {
    pub(crate) const BLANK: Cell = Cell {
        glyph: Glyph::Narrow(' '),
        style: Style::DEFAULT,
    };
}

const WHOLE_GRID: RangeInclusive<usize> = 0..=ROWS - 1;
const BLANK_ROW: [Cell; COLUMNS] = [Cell::BLANK; COLUMNS];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenModel {
    rows: [[Cell; COLUMNS]; ROWS],
    cursor: Position,
    wraps: bool,
    wrap_pending: bool,
    scroll_region: RangeInclusive<usize>,
}

impl Default for ScreenModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ScreenModel {
    pub fn new() -> Self {
        Self {
            rows: [BLANK_ROW; ROWS],
            cursor: Position::default(),
            wraps: true,
            wrap_pending: false,
            scroll_region: WHOLE_GRID,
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
        self.wrap_pending = false;
    }

    pub fn snapshot(&self) -> String {
        snapshot::snapshot(self)
    }

    pub fn apply(&mut self, event: ScreenEvent) {
        let Position { row, column } = self.cursor;
        match event {
            ScreenEvent::PrintNarrow { character, style } => {
                self.make_room(1);
                self.put_narrow(self.cursor, character, style);
                self.advance(1);
            }
            ScreenEvent::PrintWide {
                character,
                left_style,
                right_style,
            } => {
                self.make_room(2);
                self.put_wide(self.cursor, character, left_style, right_style);
                self.advance(2);
            }
            ScreenEvent::MoveTo(target) => self.move_to(target.row, target.column),
            ScreenEvent::MoveUp(count) => self.move_up(count),
            ScreenEvent::MoveDown(count) => self.move_down(count),
            ScreenEvent::MoveRight(count) => self.move_to(row, column.saturating_add(count)),
            ScreenEvent::MoveLeft(count) => self.move_to(row, column.saturating_sub(count)),
            ScreenEvent::CarriageReturn => self.move_to(row, 0),
            ScreenEvent::LineFeed => self.line_feed(),
            ScreenEvent::ReverseLineFeed => self.reverse_line_feed(),
            ScreenEvent::SetScrollRegion { top, bottom } => self.set_scroll_region(top, bottom),
            ScreenEvent::Tab => self.move_to(row, (column / TAB_WIDTH + 1) * TAB_WIDTH),
            ScreenEvent::SetWrapping(wraps) => {
                self.wraps = wraps;
                self.wrap_pending &= wraps;
            }
            ScreenEvent::EraseInLine(range) => self.erase_in_row(range),
            ScreenEvent::Unsupported(_) => {}
            ScreenEvent::EraseInScreen(range) => {
                match range {
                    EraseRange::CursorToEnd => self.rows[row + 1..].fill(BLANK_ROW),
                    EraseRange::StartToCursor => self.rows[..row].fill(BLANK_ROW),
                    EraseRange::Everything => self.rows.fill(BLANK_ROW),
                }
                self.erase_in_row(range);
            }
        }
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

    fn move_to(&mut self, row: usize, column: usize) {
        self.set_cursor(Position {
            row: row.min(ROWS - 1),
            column: column.min(COLUMNS - 1),
        });
    }

    fn make_room(&mut self, width: usize) {
        let Position { row, column } = self.cursor;
        if !self.wraps {
            self.move_to(row, column.min(COLUMNS - width));
        } else if self.wrap_pending || column + width > COLUMNS {
            self.line_feed();
            self.move_to(self.cursor.row, 0);
        }
    }

    fn advance(&mut self, width: usize) {
        let column = self.cursor.column + width;
        self.move_to(self.cursor.row, column);
        self.wrap_pending = self.wraps && column == COLUMNS;
    }

    fn move_up(&mut self, count: usize) {
        let Position { row, column } = self.cursor;
        let top = *self.scroll_region.start();
        let highest = if row >= top { top } else { 0 };
        self.move_to(row.saturating_sub(count).max(highest), column);
    }

    fn move_down(&mut self, count: usize) {
        let Position { row, column } = self.cursor;
        let bottom = *self.scroll_region.end();
        let lowest = if row <= bottom { bottom } else { ROWS - 1 };
        self.move_to(row.saturating_add(count).min(lowest), column);
    }

    fn line_feed(&mut self) {
        let bottom = *self.scroll_region.end();
        if self.cursor.row == bottom {
            self.rows[self.scroll_region.clone()].rotate_left(1);
            self.rows[bottom] = BLANK_ROW;
        }
        self.move_down(1);
    }

    fn reverse_line_feed(&mut self) {
        let top = *self.scroll_region.start();
        if self.cursor.row == top {
            self.rows[self.scroll_region.clone()].rotate_right(1);
            self.rows[top] = BLANK_ROW;
        }
        self.move_up(1);
    }

    fn set_scroll_region(&mut self, top: usize, bottom: usize) {
        let bottom = bottom.min(ROWS - 1);
        if top < bottom {
            self.scroll_region = top..=bottom;
            self.move_to(0, 0);
        }
    }

    fn erase_in_row(&mut self, range: EraseRange) {
        let Position { row, column } = self.cursor;
        let columns = match range {
            EraseRange::CursorToEnd => column..COLUMNS,
            EraseRange::StartToCursor => 0..column + 1,
            EraseRange::Everything => 0..COLUMNS,
        };
        for column in columns {
            self.put(
                Position { row, column },
                Cell::BLANK.glyph,
                Cell::BLANK.style,
            );
        }
    }

    fn put(&mut self, position: Position, glyph: Glyph, style: Style) {
        let row = &mut self.rows[position.row];
        let column = position.column;
        match row[column].glyph {
            Glyph::Narrow(_) => {}
            Glyph::WideLeft(_) => row[column + 1].glyph = Cell::BLANK.glyph,
            Glyph::WideRight(_) => row[column - 1].glyph = Cell::BLANK.glyph,
        }
        row[column] = Cell { glyph, style };
    }
}
