mod connected_glyphs;
mod metrics;

use bbs_screen::{COLUMNS, Cell, Color, DEFAULT_BACKGROUND, Glyph, Position, ROWS, ScreenModel};

use connected_glyphs::shapes_for;
pub use metrics::CellMetrics;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundedCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl RoundedCorner {
    pub fn is_right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }

    pub fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomRight)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Rect(PixelRect),
    Shade {
        rect: PixelRect,
        quarters: u8,
    },
    RoundedCorner {
        rect: PixelRect,
        corner: RoundedCorner,
        stroke: i32,
    },
    Polygon(Vec<(i32, i32)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintedShape {
    pub shape: Shape,
    pub color: Color,
    pub clip: Option<PixelRect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedCharacter {
    pub character: char,
    pub x: i32,
    pub width: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextRun {
    pub characters: Vec<PlacedCharacter>,
    pub baseline_y: i32,
    pub color: Color,
    pub clip: Option<PixelRect>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaintPlan {
    pub backgrounds: Vec<(PixelRect, Color)>,
    pub shapes: Vec<PaintedShape>,
    pub text_runs: Vec<TextRun>,
}

struct Ink {
    character: char,
    rect: PixelRect,
    baseline_y: i32,
    color: Color,
    clip: Option<PixelRect>,
}

impl PaintPlan {
    pub fn new(model: &ScreenModel, metrics: CellMetrics) -> Self {
        let mut plan = Self::default();
        for row in 0..ROWS {
            plan.add_backgrounds(model, metrics, row);
            plan.add_glyphs(model, metrics, row);
        }
        plan
    }

    fn add_backgrounds(&mut self, model: &ScreenModel, metrics: CellMetrics, row: usize) {
        let mut open: Option<(PixelRect, Color)> = None;
        for column in 0..COLUMNS {
            let position = Position { row, column };
            let color = model.cell(position).style.visible_background();
            match &mut open {
                Some((rect, open_color)) if *open_color == color => {
                    rect.width += metrics.cell_width;
                }
                _ => {
                    self.close_background(open.take());
                    open = Some((metrics.cells_rect(position, 1), color));
                }
            }
        }
        self.close_background(open);
    }

    fn close_background(&mut self, background: Option<(PixelRect, Color)>) {
        self.backgrounds
            .extend(background.filter(|(_, color)| *color != DEFAULT_BACKGROUND));
    }

    fn add_glyphs(&mut self, model: &ScreenModel, metrics: CellMetrics, row: usize) {
        let first_run_of_row = self.text_runs.len();
        for column in 0..COLUMNS {
            let position = Position { row, column };
            let Cell { glyph, style } = model.cell(position);
            let color = style.visible_foreground();
            let (character, rect) = match glyph {
                Glyph::Narrow(' ') | Glyph::WideLeft('\u{3000}') | Glyph::WideRight(_) => continue,
                Glyph::Narrow(character) => (character, metrics.cells_rect(position, 1)),
                Glyph::WideLeft(character) => (character, metrics.cells_rect(position, 2)),
            };
            let ink = |color, clip| Ink {
                character,
                rect,
                baseline_y: rect.y + metrics.baseline,
                color,
                clip,
            };
            let right_color = match glyph {
                Glyph::WideLeft(_) => model
                    .cell(Position {
                        row,
                        column: column + 1,
                    })
                    .style
                    .visible_foreground(),
                _ => color,
            };
            if right_color == color {
                self.add_ink(ink(color, None), metrics, first_run_of_row);
            } else {
                let left_half = PixelRect {
                    width: metrics.cell_width,
                    ..rect
                };
                let right_half = PixelRect {
                    x: rect.x + metrics.cell_width,
                    ..left_half
                };
                self.add_ink(ink(color, Some(left_half)), metrics, first_run_of_row);
                self.add_ink(
                    ink(right_color, Some(right_half)),
                    metrics,
                    first_run_of_row,
                );
            }
        }
    }

    fn add_ink(&mut self, ink: Ink, metrics: CellMetrics, first_run_of_row: usize) {
        if let Some(shapes) = shapes_for(ink.character, ink.rect, metrics.stroke) {
            self.shapes
                .extend(shapes.into_iter().map(|shape| PaintedShape {
                    shape,
                    color: ink.color,
                    clip: ink.clip,
                }));
            return;
        }
        let placed = PlacedCharacter {
            character: ink.character,
            x: ink.rect.x,
            width: ink.rect.width,
        };
        match self.text_runs[first_run_of_row..].last_mut() {
            Some(run) if run.color == ink.color && run.clip.is_none() && ink.clip.is_none() => {
                run.characters.push(placed);
            }
            _ => self.text_runs.push(TextRun {
                characters: vec![placed],
                baseline_y: ink.baseline_y,
                color: ink.color,
                clip: ink.clip,
            }),
        }
    }
}
