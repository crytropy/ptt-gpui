use bbs_screen::ScreenModel;
use gpui::{App, AppContext, Entity};
use gpui_kit::component::{Theme, ThemeMode};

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
    pub scale_factor: f32,
    pub size: (u32, u32),
    pub title_bar: bool,
}

fn install_what_the_title_bar_needs(cx: &mut App) {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Dark, None, cx);
}

fn still_grid(model: ScreenModel, visible: Visible, cx: &mut App) -> Entity<GridView> {
    let model = cx.new(|_| model);
    cx.new(|cx| GridView::new(model, cx).still(visible))
}

pub fn first_window_size(scale_factor: f32) -> (u32, u32) {
    let device = |length: f32| (length * scale_factor).round() as u32;
    (device(INITIAL_WIDTH), device(INITIAL_HEIGHT))
}
