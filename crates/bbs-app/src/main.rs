use std::{path::PathBuf, process::ExitCode};

use bbs_app::{
    bundled_font,
    fake_page::fake_page,
    following_settings::{grid_follows, next_connection_follows},
    grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
    launch::{self, Launch, LaunchMode},
    live_window::LiveWindow,
    log_file,
    passwords::Passwords,
    session::Session,
    settings_store::SettingsStore,
    typing_trial::TypingTrial,
};
use gpui::{
    App, AppContext, Bounds, Entity, Render, TitlebarOptions, Window, WindowBounds, WindowOptions,
    px, size,
};
use gpui_kit::component::{Theme, ThemeMode, set_locale};

const APP_TITLE: &str = "ptt-gpui";

fn main_window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(APP_TITLE.into()),
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
            cx,
        ))),
        ..Default::default()
    }
}

fn quit_when_last_window_closes(cx: &mut App) {
    cx.on_window_closed(|cx, _window_id| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

fn open_window<V: Render>(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    let opening = gpui_kit::open_window(main_window_options(cx), cx, build);
    cx.spawn(async move |_| {
        if let Err(error) = opening.await {
            tracing::error!("could not open the window: {error:#}");
        }
    })
    .detach();
}

fn main() -> ExitCode {
    let launch = match launch::parse(std::env::args_os().skip(1)) {
        Ok(launch) => launch,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::FAILURE;
        }
    };
    log_file::start();
    run(launch);
    ExitCode::SUCCESS
}

fn settings_path() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty())?;
    Some(
        PathBuf::from(app_data)
            .join("ptt-gpui")
            .join("settings.toml"),
    )
}

fn run(launch: Launch) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            set_locale("zh-TW");
            Theme::change(ThemeMode::Dark, None, cx);
            bundled_font::install(cx).expect("the bundled font loads");
            quit_when_last_window_closes(cx);
            let settings = cx.new(|_| SettingsStore::open(settings_path()));
            let passwords = cx.new(|_| Passwords::of_this_computer());
            match launch.mode {
                LaunchMode::FakePage => open_window(cx, move |_, cx| {
                    let model = cx.new(|_| fake_page());
                    let grid = cx.new(|cx| GridView::new(model, cx));
                    grid_follows(&grid, &settings, launch.cursor_blinks, cx);
                    grid
                }),
                LaunchMode::TypingTrial => open_window(cx, move |window, cx| {
                    let trial = cx.new(|cx| {
                        TypingTrial::new(window, cx)
                            .with_settings(settings.clone(), passwords.clone())
                    });
                    let grid = trial.read(cx).grid().clone();
                    grid_follows(&grid, &settings, launch.cursor_blinks, cx);
                    trial
                }),
                LaunchMode::Connected => open_window(cx, move |window, cx| {
                    let site = settings.read(cx).settings().site();
                    let session = cx.new(|cx| Session::start(&site, cx));
                    next_connection_follows(&session, &settings, cx);
                    let live = cx.new(|cx| {
                        let mut live = LiveWindow::new(session, window, cx);
                        live.give_settings(settings.clone(), passwords, cx);
                        live
                    });
                    let grid = live.read(cx).grid().clone();
                    grid_follows(&grid, &settings, launch.cursor_blinks, cx);
                    live
                }),
            }
        });
}

#[cfg(test)]
mod action_macros_resolve_with_both_gpui_and_gpui_kit {
    use gpui::Action;

    gpui_kit::actions!(bbs_app, [ThroughActionsMacro]);

    #[derive(Clone, Default, PartialEq, gpui::Action)]
    #[action(namespace = bbs_app)]
    struct DerivedThroughGpui;

    #[derive(Clone, Default, PartialEq, gpui_kit::Action)]
    #[action(namespace = bbs_app)]
    struct DerivedThroughGpuiKit;

    #[test]
    fn gpui_derive_uses_the_given_namespace() {
        assert_eq!(
            DerivedThroughGpui::name_for_type(),
            "bbs_app::DerivedThroughGpui"
        );
    }

    #[test]
    fn gpui_kit_derive_uses_the_given_namespace() {
        assert_eq!(
            DerivedThroughGpuiKit::name_for_type(),
            "bbs_app::DerivedThroughGpuiKit"
        );
    }

    #[test]
    fn gpui_kit_actions_macro_uses_the_given_namespace() {
        assert_eq!(
            ThroughActionsMacro::name_for_type(),
            "bbs_app::ThroughActionsMacro"
        );
    }

    #[test]
    fn actions_from_both_macros_are_the_same_gpui_action_trait() {
        let actions: [Box<dyn Action>; 3] = [
            Box::new(DerivedThroughGpui),
            Box::new(DerivedThroughGpuiKit),
            Box::new(ThroughActionsMacro),
        ];
        let names: Vec<_> = actions.iter().map(|action| action.name()).collect();
        assert_eq!(
            names,
            [
                DerivedThroughGpui::name_for_type(),
                DerivedThroughGpuiKit::name_for_type(),
                ThroughActionsMacro::name_for_type(),
            ]
        );
    }
}
