use bbs_screen::{COLUMNS, Position, ROWS};

use super::PixelRect;
use crate::bundled_font::{ASCENT_PER_EM, DESCENT_PER_EM};

const SMALLEST_CELL_WIDTH: i32 = 1;
const CELL_WIDTHS_PER_STROKE: i32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellMetrics {
    pub cell_width: i32,
    pub line_height: i32,
    pub baseline: i32,
    pub stroke: i32,
}

impl CellMetrics {
    pub fn fitting(width: i32, height: i32) -> Self {
        (SMALLEST_CELL_WIDTH + 1..=width / COLUMNS as i32)
            .rev()
            .map(Self::with_cell_width)
            .find(|metrics| metrics.grid_height() <= height)
            .unwrap_or(Self::with_cell_width(SMALLEST_CELL_WIDTH))
    }

    fn with_cell_width(cell_width: i32) -> Self {
        let font_size = font_size_for(cell_width) as f32;
        let baseline = (ASCENT_PER_EM * font_size).ceil() as i32;
        let descent = (DESCENT_PER_EM * font_size).ceil() as i32;
        Self {
            cell_width,
            line_height: baseline + descent,
            baseline,
            stroke: (cell_width / CELL_WIDTHS_PER_STROKE).max(1),
        }
    }

    pub fn font_size(self) -> i32 {
        font_size_for(self.cell_width)
    }

    pub fn grid_width(self) -> i32 {
        self.cell_width * COLUMNS as i32
    }

    pub fn grid_height(self) -> i32 {
        self.line_height * ROWS as i32
    }

    pub fn cells_rect(self, position: Position, cells: i32) -> PixelRect {
        PixelRect {
            x: position.column as i32 * self.cell_width,
            y: position.row as i32 * self.line_height,
            width: cells * self.cell_width,
            height: self.line_height,
        }
    }
}

fn font_size_for(cell_width: i32) -> i32 {
    cell_width * 2
}
