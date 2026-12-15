use bbs_screen::{COLUMNS, Position, ROWS};

use super::PixelRect;
use crate::bundled_font::{ASCENT_PER_EM, DESCENT_PER_EM};

const CELL_WIDTH_AT_SCALE_ONE: f32 = 10.0;
const CELL_WIDTHS_PER_STROKE: i32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellMetrics {
    pub cell_width: i32,
    pub line_height: i32,
    pub baseline: i32,
    pub stroke: i32,
}

impl CellMetrics {
    pub fn for_scale_factor(scale_factor: f32) -> Self {
        let cell_width = (CELL_WIDTH_AT_SCALE_ONE * scale_factor).round().max(1.0) as i32;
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

    pub(super) fn cells_rect(self, position: Position, cells: i32) -> PixelRect {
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
