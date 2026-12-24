mod connected_glyphs;
mod metrics;

use bbs_screen::{
    COLUMNS, Cell, Color, DEFAULT_BACKGROUND, Glyph, Position, ROWS, ScreenModel, Style,
};

use connected_glyphs::shapes_for;
pub use metrics::CellMetrics;

use crate::palette::Palette;

const LINE_HEIGHTS_PER_CURSOR: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl PixelRect {
    fn contains(self, other: Self) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && self.x + self.width >= other.x + other.width
            && self.y + self.height >= other.y + other.height
    }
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
    pub cells: PixelRect,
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
    pub cursor: Vec<(PixelRect, Color)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visible {
    pub cursor: bool,
    pub blinking_text: bool,
}

impl Visible {
    pub const EVERYTHING: Self = Self {
        cursor: true,
        blinking_text: true,
    };

    fn shows(self, style: Style) -> bool {
        self.blinking_text || !style.blink
    }
}

pub fn has_blinking_text(model: &ScreenModel) -> bool {
    (0..ROWS)
        .flat_map(|row| (0..COLUMNS).map(move |column| Position { row, column }))
        .map(|position| model.cell(position))
        .any(|cell| cell.style.blink && !is_blank(cell.glyph))
}

fn is_blank(glyph: Glyph) -> bool {
    matches!(
        glyph,
        Glyph::Narrow(' ') | Glyph::WideLeft('\u{3000}') | Glyph::WideRight('\u{3000}')
    )
}

fn base_on(line: PixelRect, corners: &[(i32, i32)]) -> Option<PixelRect> {
    let bottom = line.y + line.height;
    let on_the_bottom = || {
        corners
            .iter()
            .filter(|(_, y)| *y == bottom)
            .map(|(x, _)| *x)
    };
    let (left, right) = (on_the_bottom().min()?, on_the_bottom().max()?);
    Some(PixelRect {
        x: left,
        width: right - left,
        ..line
    })
}

struct Ink {
    character: char,
    rect: PixelRect,
    baseline_y: i32,
    color: Color,
    clip: Option<PixelRect>,
}

impl PaintPlan {
    pub fn new(
        palette: Palette,
        model: &ScreenModel,
        metrics: CellMetrics,
        visible: Visible,
    ) -> Self {
        let mut plan = Self::default();
        for row in 0..ROWS {
            plan.add_backgrounds(model, metrics, row);
            plan.add_glyphs(model, metrics, visible, row);
        }
        if visible.cursor {
            plan.add_cursor(palette, model, metrics);
        }
        plan
    }

    fn add_cursor(&mut self, palette: Palette, model: &ScreenModel, metrics: CellMetrics) {
        let Position { row, column } = model.cursor();
        let columns = match model.cell(model.cursor()).glyph {
            Glyph::Narrow(_) => column..=column,
            Glyph::WideLeft(_) => column..=column + 1,
            Glyph::WideRight(_) => column - 1..=column,
        };
        let height = (metrics.line_height / LINE_HEIGHTS_PER_CURSOR).max(1);
        for column in columns {
            let position = Position { row, column };
            let cell = metrics.cells_rect(position, 1);
            let line = PixelRect {
                y: cell.y + cell.height - height,
                height,
                ..cell
            };
            let behind = self
                .color_filling(line)
                .unwrap_or(model.cell(position).style.visible_background());
            self.cursor
                .push((line, palette.black_or_white_against(behind)));
        }
    }

    fn color_filling(&self, line: PixelRect) -> Option<Color> {
        self.shapes
            .iter()
            .find(|painted| {
                let filled = match painted.shape {
                    Shape::Rect(rect) => Some(rect),
                    Shape::Shade { rect, quarters } if quarters > 1 => Some(rect),
                    Shape::Polygon(ref corners) => base_on(line, corners),
                    _ => None,
                };
                filled.is_some_and(|rect| rect.contains(line))
                    && painted.clip.is_none_or(|clip| clip.contains(line))
            })
            .map(|painted| painted.color)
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

    fn add_glyphs(
        &mut self,
        model: &ScreenModel,
        metrics: CellMetrics,
        visible: Visible,
        row: usize,
    ) {
        let first_run_of_row = self.text_runs.len();
        for column in 0..COLUMNS {
            let position = Position { row, column };
            let Cell { glyph, style } = model.cell(position);
            let (character, cells) = match glyph {
                glyph if is_blank(glyph) => continue,
                Glyph::WideRight(_) => continue,
                Glyph::Narrow(character) => (character, 1),
                Glyph::WideLeft(character) => (character, 2),
            };
            let rect = metrics.cells_rect(position, cells);
            let ink_of = |style: Style, clip| {
                visible.shows(style).then(|| Ink {
                    character,
                    rect,
                    baseline_y: rect.y + metrics.baseline,
                    color: style.visible_foreground(),
                    clip,
                })
            };
            let right_style = match glyph {
                Glyph::WideLeft(_) => {
                    let right = Position {
                        row,
                        column: column + 1,
                    };
                    model.cell(right).style
                }
                _ => style,
            };
            let looks = |style: Style| (style.visible_foreground(), visible.shows(style));
            let inks = if looks(style) == looks(right_style) {
                [ink_of(style, None), None]
            } else {
                let left_half = metrics.cells_rect(position, 1);
                let right_half = PixelRect {
                    x: left_half.x + left_half.width,
                    ..left_half
                };
                [
                    ink_of(style, Some(left_half)),
                    ink_of(right_style, Some(right_half)),
                ]
            };
            for ink in inks.into_iter().flatten() {
                self.add_ink(ink, metrics, first_run_of_row);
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
            cells: ink.rect,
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
