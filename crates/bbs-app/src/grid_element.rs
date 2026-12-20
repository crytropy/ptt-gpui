use std::collections::HashMap;

use bbs_screen::DEFAULT_BACKGROUND;
use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, Focusable, FontId,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, PathBuilder,
    Pixels, ShapedGlyph, Style, TextRun as GpuiTextRun, Window, fill, point, px, relative, rgba,
    size,
};

use crate::grid_placement::GridPlacement;
use crate::grid_view::GridView;
use crate::look::Look;
use crate::mouse_selection::{HIGHLIGHT_RGBA, follow_the_mouse};
use crate::paint_plan::{
    PaintPlan, PaintedShape, PixelRect, PlacedCharacter, RoundedCorner, Shape, TextRun, Visible,
};

const CIRCLE_BEZIER_RATIO: f32 = 0.552_284_8;
const MASK_INSET_THAT_SURVIVES_OUTWARD_ROUNDING: f32 = 0.25;

pub struct GridElement {
    typed_into: Entity<GridView>,
    visible: Visible,
}

impl GridElement {
    pub fn new(typed_into: Entity<GridView>, visible: Visible) -> Self {
        Self {
            typed_into,
            visible,
        }
    }
}

pub struct PreparedGrid {
    placement: GridPlacement,
    plan: PaintPlan,
    highlight: Vec<PixelRect>,
    hitbox: Hitbox,
}

impl Element for GridElement {
    type RequestLayoutState = ();
    type PrepaintState = PreparedGrid;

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
    ) -> (LayoutId, ()) {
        let style = Style {
            size: size(relative(1.0).into(), relative(1.0).into()),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PreparedGrid {
        let began = std::time::Instant::now();
        let view = self.typed_into.read(cx);
        let look = view.look();
        let placement =
            GridPlacement::with_font_up_to(look.font_size, bounds, window.scale_factor());
        let page = view.shown_page(cx);
        let prepared = PreparedGrid {
            placement,
            plan: PaintPlan::new(look.palette, &page, placement.metrics, self.visible),
            highlight: view.mouse_selection.highlight(&page, placement.metrics),
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
        };
        crate::probe::add("prepaint", began);
        prepared
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        PreparedGrid {
            placement,
            plan,
            highlight,
            hitbox,
        }: &mut PreparedGrid,
        window: &mut Window,
        cx: &mut App,
    ) {
        let began = std::time::Instant::now();
        window.handle_input(
            &self.typed_into.focus_handle(cx),
            ElementInputHandler::new(placement.grid_bounds(), self.typed_into.clone()),
            cx,
        );
        follow_the_mouse(&self.typed_into, *placement, hitbox.clone(), window);
        let look = self.typed_into.read(cx).look().clone();
        let hsla = |color| look.hsla(color);
        let painter = GridPainter {
            look: &look,
            placement: *placement,
            font_size: placement.length(placement.metrics.font_size()),
        };
        window.paint_quad(fill(bounds, hsla(DEFAULT_BACKGROUND)));
        for (rect, color) in &plan.backgrounds {
            window.paint_quad(fill(placement.bounds(*rect), hsla(*color)));
        }
        for shape in &plan.shapes {
            painter.paint_shape(shape, window);
        }
        let text_began = std::time::Instant::now();
        for run in &plan.text_runs {
            painter.paint_text_run(run, window);
        }
        crate::probe::add("text", text_began);
        for rect in highlight {
            window.paint_quad(fill(placement.bounds(*rect), rgba(HIGHLIGHT_RGBA)));
        }
        for (line, color) in &plan.cursor {
            window.paint_quad(fill(placement.bounds(*line), hsla(*color)));
        }
        crate::probe::add("paint", began);
    }
}

struct GridPainter<'a> {
    look: &'a Look,
    placement: GridPlacement,
    font_size: Pixels,
}

impl GridPainter<'_> {
    fn mask(&self, clip: Option<PixelRect>) -> Option<ContentMask<Pixels>> {
        let inset = px(MASK_INSET_THAT_SURVIVES_OUTWARD_ROUNDING / self.placement.scale_factor());
        clip.map(|rect| ContentMask {
            bounds: self.placement.bounds(rect).inset(inset),
        })
    }

    fn paint_shape(&self, painted: &PaintedShape, window: &mut Window) {
        let color = self.look.hsla(painted.color);
        window.with_content_mask(self.mask(painted.clip), |window| match &painted.shape {
            Shape::Rect(rect) => window.paint_quad(fill(self.placement.bounds(*rect), color)),
            Shape::Shade { rect, quarters } => window.paint_quad(fill(
                self.placement.bounds(*rect),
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
            self.placement.point(rect.x, rect.y)
                + point(
                    px(x / self.placement.scale_factor()),
                    px(y / self.placement.scale_factor()),
                )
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
        let corners: Vec<_> = points
            .iter()
            .map(|(x, y)| self.placement.point(*x, *y))
            .collect();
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
        let color = self.look.hsla(run.color);
        let style = GpuiTextRun {
            len: text.len(),
            font: self.look.font(),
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
                let centering = (self.placement.length(placed.cells.width)
                    - (glyph_end - glyph.position.x))
                    / 2.0;
                let origin = self.placement.point(placed.cells.x, run.baseline_y)
                    + point(centering, px(0.0));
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
