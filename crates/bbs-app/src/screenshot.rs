use bbs_screen::{ScreenModel, Selection};

use gpui::{App, AppContext, Entity};

use crate::{
    grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
    paint_plan::Visible,
};

#[cfg(windows)]
mod hidden_window;
#[cfg(not(windows))]
mod off_screen;

#[cfg(windows)]
pub use hidden_window::capture;
#[cfg(not(windows))]
pub use off_screen::capture;

pub struct Shot {
    pub model: ScreenModel,
    pub visible: Visible,
    pub selection: Option<Selection>,
    pub scale_factor: f32,
    pub size: (u32, u32),
}

fn still_grid(
    model: ScreenModel,
    visible: Visible,
    selection: Option<Selection>,
    cx: &mut App,
) -> Entity<GridView> {
    let model = cx.new(|_| model);
    cx.new(|cx| {
        let mut grid = GridView::new(model, cx).still(visible);
        if let Some(selection) = selection {
            grid.select(selection, cx);
        }
        grid
    })
}

pub fn first_window_size(scale_factor: f32) -> (u32, u32) {
    let device = |length: f32| (length * scale_factor).round() as u32;
    (device(INITIAL_WIDTH), device(INITIAL_HEIGHT))
}
