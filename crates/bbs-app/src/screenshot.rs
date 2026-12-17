use std::time::Duration;

use bbs_screen::{ScreenModel, Selection};
use gpui::{App, AppContext, Entity, Window};
use gpui_kit::{
    base::{ReduceMotionPreference, Root, set_reduce_motion_preference},
    component::{Theme, ThemeMode, set_locale},
};

use crate::{
    bundled_font,
    following_settings::grid_follows,
    grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
    paint_plan::Visible,
    settings::Settings,
    settings_page,
    settings_store::SettingsStore,
    titled_window,
};

const TIME_TO_LIST_FONTS: Duration = Duration::from_secs(2);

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
    pub settings: Settings,
    pub with_settings_page: bool,
    pub title_bar: bool,
}

fn prepare(cx: &mut App) -> gpui::Result<()> {
    gpui_kit::init(cx);
    set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
    set_locale("zh-TW");
    Theme::change(ThemeMode::Dark, None, cx);
    bundled_font::install(cx)
}

fn window_content(shot: Shot, window: &mut Window, cx: &mut App) -> Entity<Root> {
    let model = cx.new(|_| shot.model);
    let grid = cx.new(|cx| GridView::new(model, cx).still(shot.visible));
    if let Some(selection) = shot.selection {
        grid.update(cx, |grid, cx| grid.select(selection, cx));
    }
    let store = cx.new(|_| SettingsStore::unsaved(shot.settings));
    grid_follows(&grid, &store, true, cx);
    if shot.with_settings_page {
        window.defer(cx, move |window, cx| {
            settings_page::open(&store, window, cx);
        });
    }
    if shot.title_bar {
        titled_window::root(grid, window, cx)
    } else {
        cx.new(|cx| Root::new(grid, window, cx))
    }
}

pub fn first_window_size(scale_factor: f32) -> (u32, u32) {
    let device = |length: f32| (length * scale_factor).round() as u32;
    (device(INITIAL_WIDTH), device(INITIAL_HEIGHT))
}
