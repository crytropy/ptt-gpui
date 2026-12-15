use std::collections::HashMap;

use bbs_screen::{COLUMNS, Color, ROWS, ScreenModel};
use gpui::{
    App, Bounds, ContentMask, Element, ElementId, Entity, Font, FontFeatures, FontId,
    GlobalElementId, Hsla, InspectorElementId, LayoutId, PathBuilder, Pixels, Point, ShapedGlyph,
    Style, TextRun as GpuiTextRun, Window, fill, font, point, px, rgb, size,
};

use crate::bundled_font;
use crate::paint_plan::{
    CellMetrics, PaintPlan, PaintedShape, PixelRect, PlacedCharacter, RoundedCorner, Shape, TextRun,
};
use crate::palette::pcman_rgb;

const CIRCLE_BEZIER_RATIO: f32 = 0.552_284_8;

pub struct GridElement {
    model: Entity<ScreenModel>,
}

impl GridElement {
    pub fn new(model: Entity<ScreenModel>) -> Self {
        Self { model }
    }
}

impl Element for GridElement {
    type RequestLayoutState = CellMetrics;
    type PrepaintState = PaintPlan;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, CellMetrics) {
        let metrics = cell_metrics(window);
        let to_logical = |device: i32| px(device as f32 / window.scale_factor());
        let style = Style {
            size: size(
                to_logical(metrics.cell_width * COLUMNS as i32).into(),
                to_logical(metrics.line_height * ROWS as i32).into(),
            ),
            flex_shrink: 0.0,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), metrics)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        metrics: &mut CellMetrics,
        _window: &mut Window,
        cx: &mut App,
    ) -> PaintPlan {
        PaintPlan::new(self.model.read(cx), *metrics)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        metrics: &mut CellMetrics,
        plan: &mut PaintPlan,
        window: &mut Window,
        _cx: &mut App,
    ) {
        let painter = GridPainter {
            origin: window.pixel_snap_point(bounds.origin),
            scale_factor: window.scale_factor(),
            font_size: px(metrics.font_size() as f32 / window.scale_factor()),
        };
        window.paint_quad(fill(bounds, hsla(Color::Black)));
        for (rect, color) in &plan.backgrounds {
            window.paint_quad(fill(painter.bounds(*rect), hsla(*color)));
        }
        for shape in &plan.shapes {
            painter.paint_shape(shape, window);
        }
        for run in &plan.text_runs {
            painter.paint_text_run(run, window);
        }
    }
}

struct GridPainter {
    origin: Point<Pixels>,
    scale_factor: f32,
    font_size: Pixels,
}

impl GridPainter {
    fn length(&self, device: i32) -> Pixels {
        px(device as f32 / self.scale_factor)
    }

    fn point(&self, x: i32, y: i32) -> Point<Pixels> {
        self.origin + point(self.length(x), self.length(y))
    }

    fn bounds(&self, rect: PixelRect) -> Bounds<Pixels> {
        Bounds {
            origin: self.point(rect.x, rect.y),
            size: size(self.length(rect.width), self.length(rect.height)),
        }
    }

    fn mask(&self, clip: Option<PixelRect>) -> Option<ContentMask<Pixels>> {
        clip.map(|rect| ContentMask {
            bounds: self.bounds(rect),
        })
    }

    fn paint_shape(&self, painted: &PaintedShape, window: &mut Window) {
        let color = hsla(painted.color);
        window.with_content_mask(self.mask(painted.clip), |window| match &painted.shape {
            Shape::Rect(rect) => window.paint_quad(fill(self.bounds(*rect), color)),
            Shape::RoundedCorner {
                rect,
                corner,
                stroke,
            } => self.paint_rounded_corner(*rect, *corner, *stroke, color, window),
            Shape::Polygon(points) => self.paint_polygon(points, color, window),
        });
    }

    fn paint_rounded_corner(
        &self,
        rect: PixelRect,
        corner: RoundedCorner,
        stroke: i32,
        color: Hsla,
        window: &mut Window,
    ) {
        let on_right = matches!(corner, RoundedCorner::TopRight | RoundedCorner::BottomRight);
        let on_bottom = matches!(
            corner,
            RoundedCorner::BottomLeft | RoundedCorner::BottomRight
        );
        let from_corner = |x: f32, y: f32| {
            let x = if on_right { rect.width as f32 - x } else { x };
            let y = if on_bottom { rect.height as f32 - y } else { y };
            self.point(rect.x, rect.y) + point(px(x / self.scale_factor), px(y / self.scale_factor))
        };
        let (width, height, stroke) = (rect.width as f32, rect.height as f32, stroke as f32);
        let radius = width.min(height);
        let outer_control = radius * (1.0 - CIRCLE_BEZIER_RATIO);
        let inner_control = radius - (radius - stroke) * CIRCLE_BEZIER_RATIO;

        let mut builder = PathBuilder::fill();
        builder.move_to(from_corner(0.0, height));
        builder.line_to(from_corner(0.0, radius));
        builder.cubic_bezier_to(
            from_corner(radius, 0.0),
            from_corner(0.0, outer_control),
            from_corner(outer_control, 0.0),
        );
        builder.line_to(from_corner(width, 0.0));
        builder.line_to(from_corner(width, stroke));
        builder.line_to(from_corner(radius, stroke));
        builder.cubic_bezier_to(
            from_corner(stroke, radius),
            from_corner(inner_control, stroke),
            from_corner(stroke, inner_control),
        );
        builder.line_to(from_corner(stroke, height));
        builder.close();
        paint_filled_path(builder, color, window);
    }

    fn paint_polygon(&self, points: &[(i32, i32)], color: Hsla, window: &mut Window) {
        let corners: Vec<_> = points.iter().map(|(x, y)| self.point(*x, *y)).collect();
        let mut builder = PathBuilder::fill();
        builder.add_polygon(&corners, true);
        paint_filled_path(builder, color, window);
    }

    fn paint_text_run(&self, run: &TextRun, window: &mut Window) {
        let text: String = run
            .characters
            .iter()
            .map(|placed| placed.character)
            .collect();
        let color = hsla(run.color);
        let style = GpuiTextRun {
            len: text.len(),
            font: grid_font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped =
            window
                .text_system()
                .shape_line(text.clone().into(), self.font_size, &[style], None);
        let placed_by_index: HashMap<usize, &PlacedCharacter> = text
            .char_indices()
            .map(|(index, _)| index)
            .zip(&run.characters)
            .collect();
        let glyphs: Vec<(FontId, &ShapedGlyph)> = shaped
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(|glyph| (run.font_id, glyph)))
            .collect();
        window.with_content_mask(self.mask(run.clip), |window| {
            for (order, (font_id, glyph)) in glyphs.iter().enumerate() {
                let Some(placed) = placed_by_index.get(&glyph.index) else {
                    continue;
                };
                let glyph_end = glyphs
                    .get(order + 1)
                    .map_or(shaped.width(), |(_, next)| next.position.x);
                let centering = (self.length(placed.width) - (glyph_end - glyph.position.x)) / 2.0;
                let origin = self.point(placed.x, run.baseline_y) + point(centering, px(0.0));
                if let Err(error) =
                    window.paint_glyph(origin, *font_id, glyph.id, self.font_size, color)
                {
                    log::error!("could not paint {:?}: {error:#}", placed.character);
                }
            }
        });
    }
}

fn paint_filled_path(builder: PathBuilder, color: Hsla, window: &mut Window) {
    match builder.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => log::error!("could not build a glyph path: {error:#}"),
    }
}

fn grid_font() -> Font {
    Font {
        features: FontFeatures::disable_ligatures(),
        ..font(bundled_font::FAMILY)
    }
}

fn grid_font_id(window: &Window) -> FontId {
    window.text_system().resolve_font(&grid_font())
}

fn cell_metrics(window: &Window) -> CellMetrics {
    let font_id = grid_font_id(window);
    let one_em = px(1.0);
    let text_system = window.text_system();
    CellMetrics::for_scale_factor(
        window.scale_factor(),
        f32::from(text_system.ascent(font_id, one_em)).abs(),
        f32::from(text_system.descent(font_id, one_em)).abs(),
    )
}

fn hsla(color: Color) -> Hsla {
    rgb(pcman_rgb(color)).into()
}
