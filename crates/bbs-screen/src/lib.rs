mod color;
mod event;
mod model;
mod snapshot;

pub use color::{Color, DEFAULT_BACKGROUND, Style};
pub use event::{EraseRange, ScreenEvent};
pub use model::{COLUMNS, Cell, Glyph, Position, ROWS, ScreenModel};
