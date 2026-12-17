use bbs_net::ConnectOptions;
use gpui::{App, Entity};

use crate::{
    font_choices, grid_view::GridView, look::Look, session::Session, settings::Settings,
    settings_store::SettingsStore,
};

pub fn grid_follows(
    grid: &Entity<GridView>,
    store: &Entity<SettingsStore>,
    may_blink: bool,
    cx: &mut App,
) {
    let apply =
        move |grid: &mut GridView, settings: &Settings, cx: &mut gpui::Context<GridView>| {
            let look = Look {
                font_family: font_choices::installed_or_bundled(
                    &settings.font.family,
                    cx.text_system(),
                )
                .into(),
                font_size: settings.font.size,
                palette: settings.palette,
            };
            grid.set_look(look, cx);
            grid.set_cursor_blinks(settings.cursor_blinks && may_blink, cx);
        };
    let settings = store.read(cx).settings().clone();
    grid.update(cx, |grid, cx| {
        apply(grid, &settings, cx);
        cx.observe(store, move |grid, store, cx| {
            let settings = store.read(cx).settings().clone();
            apply(grid, &settings, cx);
        })
        .detach();
    });
}

pub fn next_connection_follows(
    session: &Entity<Session>,
    store: &Entity<SettingsStore>,
    cx: &mut App,
) {
    let mut site = store.read(cx).settings().site();
    session.update(cx, |_, cx| {
        cx.observe(store, move |session, store, cx| {
            let chosen = store.read(cx).settings().site();
            if site != chosen {
                session.connect_next_with(ConnectOptions::new(chosen.endpoint()));
                site = chosen;
            }
        })
        .detach();
    });
}
