use crate::{Position, Style};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenEvent {
    PrintNarrow {
        character: char,
        style: Style,
    },
    PrintWide {
        character: char,
        left_style: Style,
        right_style: Style,
    },
    MoveTo(Position),
    MoveUp(usize),
    MoveDown(usize),
    MoveRight(usize),
    MoveLeft(usize),
    CarriageReturn,
    LineFeed,
    ReverseLineFeed,
    SetScrollRegion {
        top: usize,
        bottom: usize,
    },
    Tab,
    SetWrapping(bool),
    EraseInLine(EraseRange),
    EraseInScreen(EraseRange),
    Unsupported(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraseRange {
    CursorToEnd,
    StartToCursor,
    Everything,
}
