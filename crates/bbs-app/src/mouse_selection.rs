use bbs_screen::{Position, ROWS, ScreenModel, Selection};
use gpui::{
    App, Entity, Hitbox, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Window,
};

use crate::{
    grid_placement::GridPlacement,
    grid_view::GridView,
    paint_plan::{CellMetrics, PixelRect},
};

pub const KEY_CONTEXT: &str = "Grid";
pub const HIGHLIGHT_RGBA: u32 = 0x3399_ff80;

gpui_kit::actions!(grid, [CopySelection]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(
        ["ctrl-shift-c", "ctrl-insert"]
            .map(|key| KeyBinding::new(key, CopySelection, Some(KEY_CONTEXT))),
    );
}

#[derive(Default)]
pub struct MouseSelection {
    press: Option<Press>,
    selected: Option<Selected>,
}

#[derive(Clone, Copy)]
struct Press {
    point: Point<Pixels>,
    cell: Position,
}

struct Selected {
    selection: Selection,
    text: String,
}

impl MouseSelection {
    pub fn selection(&self) -> Option<Selection> {
        self.selected.as_ref().map(|selected| selected.selection)
    }

    pub fn text(&self) -> Option<&str> {
        let text = self.selected.as_ref()?.text.as_str();
        (!text.is_empty()).then_some(text)
    }

    pub fn select(&mut self, selection: Selection, page: &ScreenModel) {
        self.selected = Some(Selected {
            selection,
            text: selection.text(page),
        });
    }

    pub fn is_still_on(&self, page: &ScreenModel) -> bool {
        self.selected
            .as_ref()
            .is_none_or(|selected| selected.selection.text(page) == selected.text)
    }

    pub fn highlight(&self, page: &ScreenModel, metrics: CellMetrics) -> Vec<PixelRect> {
        let Some(selection) = self.selection() else {
            return vec![];
        };
        (0..ROWS)
            .map(|row| (row, selection.columns(page, row)))
            .filter(|(_, columns)| !columns.is_empty())
            .map(|(row, columns)| {
                let first = Position {
                    row,
                    column: columns.start,
                };
                metrics.cells_rect(first, columns.len() as i32)
            })
            .collect()
    }

    fn press(&mut self, point: Point<Pixels>, placement: GridPlacement) {
        self.selected = None;
        self.press = Some(Press {
            point,
            cell: placement.cell_at(point),
        });
    }

    fn release(&mut self) {
        self.press = None;
    }

    fn dragged_to(&self, point: Point<Pixels>, placement: GridPlacement) -> Option<Selection> {
        let press = self.press?;
        let moved_enough =
            (point - press.point).magnitude() >= f64::from(placement.cell_width() / 2.0);
        (self.selected.is_some() || moved_enough)
            .then(|| Selection::between(press.cell, placement.cell_at(point)))
    }
}

pub fn follow_the_mouse(
    grid: &Entity<GridView>,
    placement: GridPlacement,
    hitbox: Hitbox,
    window: &mut Window,
) {
    window.on_mouse_event({
        let grid = grid.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase.bubble() && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                grid.update(cx, |grid, cx| {
                    grid.mouse_selection.press(event.position, placement);
                    cx.notify();
                });
            }
        }
    });
    window.on_mouse_event({
        let grid = grid.clone();
        move |event: &MouseMoveEvent, phase, _, cx| {
            if !phase.capture() {
                return;
            }
            grid.update(cx, |grid, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    grid.mouse_selection.release();
                    return;
                }
                let dragged = grid.mouse_selection.dragged_to(event.position, placement);
                if let Some(selection) = dragged
                    && grid.selection() != dragged
                {
                    grid.select(selection, cx);
                }
            });
        }
    });
    window.on_mouse_event({
        let grid = grid.clone();
        move |event: &MouseUpEvent, phase, _, cx| {
            if phase.capture() && event.button == MouseButton::Left {
                grid.update(cx, |grid, _| grid.mouse_selection.release());
            }
        }
    });
}
