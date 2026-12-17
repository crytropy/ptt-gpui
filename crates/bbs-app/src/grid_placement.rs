use bbs_screen::Position;
use gpui::{Bounds, Pixels, Point, point, px, size};

use crate::paint_plan::{CellMetrics, PixelRect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridPlacement {
    pub metrics: CellMetrics,
    origin: (i32, i32),
    scale_factor: f32,
}

impl GridPlacement {
    pub fn within(available: Bounds<Pixels>, scale_factor: f32) -> Self {
        Self::with_font_up_to(None, available, scale_factor)
    }

    pub fn with_font_up_to(
        font_size: Option<u16>,
        available: Bounds<Pixels>,
        scale_factor: f32,
    ) -> Self {
        let device = |length: Pixels| (f32::from(length) * scale_factor).round() as i32;
        let (width, height) = (device(available.size.width), device(available.size.height));
        let metrics = CellMetrics::fitting_up_to(
            font_size.map(|size| f32::from(size) * scale_factor),
            width,
            height,
        );
        Self {
            metrics,
            origin: (
                device(available.origin.x) + (width - metrics.grid_width()).max(0) / 2,
                device(available.origin.y) + (height - metrics.grid_height()).max(0) / 2,
            ),
            scale_factor,
        }
    }

    pub fn grid_bounds(&self) -> Bounds<Pixels> {
        self.bounds(PixelRect {
            x: 0,
            y: 0,
            width: self.metrics.grid_width(),
            height: self.metrics.grid_height(),
        })
    }

    pub fn cell_bounds(&self, position: Position) -> Bounds<Pixels> {
        self.bounds(self.metrics.cells_rect(position, 1))
    }

    pub(crate) fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    pub(crate) fn length(&self, device: i32) -> Pixels {
        px(device as f32 / self.scale_factor)
    }

    pub(crate) fn point(&self, x: i32, y: i32) -> Point<Pixels> {
        point(
            self.length(self.origin.0 + x),
            self.length(self.origin.1 + y),
        )
    }

    pub(crate) fn bounds(&self, rect: PixelRect) -> Bounds<Pixels> {
        Bounds {
            origin: self.point(rect.x, rect.y),
            size: size(self.length(rect.width), self.length(rect.height)),
        }
    }
}
