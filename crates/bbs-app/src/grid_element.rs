use std::collections::HashMap;

use bbs_screen::{Color, DEFAULT_BACKGROUND, ScreenModel};
use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, Focusable, Font,
    FontFeatures, FontId, GlobalElementId, Hsla, InspectorElementId, LayoutId, PathBuilder, Pixels,
    Point, ShapedGlyph, Style, TextRun as GpuiTextRun, Window, fill, font, point, px, rgb, size,
};

use crate::bundled_font;
use crate::grid_view::GridView;
use crate::paint_plan::{
    CellMetrics, PaintPlan, PaintedShape, PixelRect, PlacedCharacter, RoundedCorner, Shape, TextRun,
};
use crate::palette::pcman_rgb;

const CIRCLE_BEZIER_RATIO: f32 = 0.552_284_8;
const MASK_INSET_THAT_SURVIVES_OUTWARD_ROUNDING: f32 = 0.25;

pub struct GridElement {
    model: Entity<ScreenModel>,
    typed_into: Entity<GridView>,
}

impl GridElement {
    pub fn new(model: Entity<ScreenModel>, typed_into: Entity<GridView>) -> Self {
        Self { model, typed_into }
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
        let metrics = CellMetrics::for_scale_factor(window.scale_factor());
        let to_logical = |device: i32| px(device as f32 / window.scale_factor());
        let style = Style {
            size: size(
                to_logical(metrics.grid_width()).into(),
                to_logical(metrics.grid_height()).into(),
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
        cx: &mut App,
    ) {
        window.handle_input(
            &self.typed_into.focus_handle(cx),
            ElementInputHandler::new(bounds, self.typed_into.clone()),
            cx,
        );
        let painter = GridPainter {
            origin: window.pixel_snap_point(bounds.origin),
            scale_factor: window.scale_factor(),
            font_size: px(metrics.font_size() as f32 / window.scale_factor()),
        };
        window.paint_quad(fill(bounds, hsla(DEFAULT_BACKGROUND)));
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
        let inset = px(MASK_INSET_THAT_SURVIVES_OUTWARD_ROUNDING / self.scale_factor);
        clip.map(|rect| ContentMask {
            bounds: self.bounds(rect).inset(inset),
        })
    }

    fn paint_shape(&self, painted: &PaintedShape, window: &mut Window) {
        let color = hsla(painted.color);
        window.with_content_mask(self.mask(painted.clip), |window| match &painted.shape {
            Shape::Rect(rect) => window.paint_quad(fill(self.bounds(*rect), color)),
            Shape::Shade { rect, quarters } => window.paint_quad(fill(
                self.bounds(*rect),
                color.opacity(f32::from(*quarters) / 4.0),
            )),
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
        let from_corner = |x: f32, y: f32| {
            let x = if corner.is_right() {
                rect.width as f32 - x
            } else {
                x
            };
            let y = if corner.is_bottom() {
                rect.height as f32 - y
            } else {
                y
            };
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
                    tracing::error!("a shaped glyph at byte {} belongs to no cell", glyph.index);
                    continue;
                };
                let glyph_end = glyphs
                    .get(order + 1)
                    .map_or(shaped.width(), |(_, next)| next.position.x);
                let cells = self.mask(Some(placed.cells));
                let centering =
                    (self.length(placed.cells.width) - (glyph_end - glyph.position.x)) / 2.0;
                let origin = self.point(placed.cells.x, run.baseline_y) + point(centering, px(0.0));
                if let Err(error) = window.with_content_mask(cells, |window| {
                    window.paint_glyph(origin, *font_id, glyph.id, self.font_size, color)
                }) {
                    tracing::error!("could not paint a character: {error:#}");
                }
            }
        });
    }
}

fn paint_filled_path(builder: PathBuilder, color: Hsla, window: &mut Window) {
    match builder.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => tracing::error!("could not build a glyph path: {error:#}"),
    }
}

fn grid_font() -> Font {
    Font {
        features: FontFeatures::disable_ligatures(),
        ..font(bundled_font::FAMILY)
    }
}

fn hsla(color: Color) -> Hsla {
    rgb(pcman_rgb(color)).into()
}
