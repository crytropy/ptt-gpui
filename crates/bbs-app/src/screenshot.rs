use bbs_screen::ScreenModel;
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};

use crate::{
    grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
    paint_plan::Visible,
    titled_window::TITLE_BAR_HEIGHT,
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
    pub scale_factor: f32,
    pub size: (u32, u32),
    pub below_title_bar: bool,
}

struct GridInPlace {
    grid: Entity<GridView>,
    below_title_bar: bool,
}

impl GridInPlace {
    fn build(
        model: ScreenModel,
        visible: Visible,
        below_title_bar: bool,
        cx: &mut App,
    ) -> Entity<Self> {
        let model = cx.new(|_| model);
        let grid = cx.new(|cx| GridView::new(model, cx).still(visible));
        cx.new(|_| Self {
            grid,
            below_title_bar,
        })
    }
}

impl Render for GridInPlace {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let space_above = if self.below_title_bar {
            TITLE_BAR_HEIGHT
        } else {
            0.0
        };
        div()
            .size_full()
            .pt(px(space_above))
            .child(self.grid.clone())
    }
}

pub fn first_window_size(scale_factor: f32) -> (u32, u32) {
    let device = |length: f32| (length * scale_factor).round() as u32;
    (device(INITIAL_WIDTH), device(INITIAL_HEIGHT))
}
