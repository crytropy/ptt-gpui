use std::{rc::Rc, time::Duration};

use bbs_screen::{ScreenModel, Selection};
use gpui::{App, AppContext, Entity, Window};
use gpui_kit::base::{ReduceMotionPreference, Root, set_reduce_motion_preference};

use crate::{
    following_settings::grid_follows,
    grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
    paint_plan::Visible,
    passwords::{Password, Passwords},
    passwords_in_memory::PasswordsInMemory,
    settings::Settings,
    settings_page::{FirstShown, SettingsAccess},
    settings_store::SettingsStore,
    site_form, site_removal, start_up,
    titled_window::{self, TITLE_BAR_HEIGHT},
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
    pub site_dialog: Option<SiteDialog>,
    pub title_bar: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteDialog {
    List,
    Form,
    Removal,
}

fn prepare(cx: &mut App) -> gpui::Result<()> {
    start_up::set_up(cx)?;
    set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
    Ok(())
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
            open_dialogs(&store, shot.site_dialog, window, cx);
        });
    }
    if shot.title_bar {
        titled_window::root(grid, window, cx)
    } else {
        cx.new(|cx| Root::new(grid, window, cx))
    }
}

fn open_dialogs(
    store: &Entity<SettingsStore>,
    site_dialog: Option<SiteDialog>,
    window: &mut Window,
    cx: &mut App,
) {
    let site = store.read(cx).settings().site();
    let passwords = Passwords::kept_in(PasswordsInMemory::default());
    if let Ok(password) = Password::new("made up") {
        let _ = passwords.save(&site, &password);
    }
    let access = SettingsAccess {
        store: store.clone(),
        passwords: cx.new(|_| passwords),
        connect_to: Some(Rc::new(|_, _, _| {})),
    };
    let first_shown = match site_dialog {
        Some(_) => FirstShown::Sites,
        None => FirstShown::Appearance,
    };
    access.open(first_shown, window, cx);
    match site_dialog {
        Some(SiteDialog::Form) => {
            site_form::open(Some(site), store, &access.passwords, window, cx);
        }
        Some(SiteDialog::Removal) => {
            site_removal::ask(site, store, &access.passwords, window, cx);
        }
        Some(SiteDialog::List) | None => {}
    }
}

pub fn first_window_size(scale_factor: f32, title_bar: bool) -> (u32, u32) {
    let device = |length: f32| (length * scale_factor).round() as u32;
    let above_the_grid = if title_bar { TITLE_BAR_HEIGHT } else { 0.0 };
    (
        device(INITIAL_WIDTH),
        device(INITIAL_HEIGHT + above_the_grid),
    )
}
