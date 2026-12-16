use std::process::ExitCode;

use bbs_app::{
    bundled_font,
    fake_page::fake_page,
    launch::{self, LaunchMode},
    live_window::LiveWindow,
    log_file,
    main_window::{INITIAL_HEIGHT, INITIAL_WIDTH, MainWindow},
    session::Session,
};
use bbs_net::{ConnectOptions, Endpoint};
use gpui::{
    App, AppContext, Bounds, Entity, KeyBinding, Render, TitlebarOptions, Window, WindowBounds,
    WindowOptions, px, size,
};
use gpui_kit::component::{Theme, ThemeMode};

gpui_kit::actions!(bbs_app, [Quit]);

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
    let mode = match launch::parse(std::env::args_os().skip(1)) {
        Ok(mode) => mode,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::FAILURE;
        }
    };
    log_file::start();
    run(mode);
    ExitCode::SUCCESS
}

fn run(mode: LaunchMode) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            bundled_font::install(cx).expect("the bundled font loads");
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
            quit_when_last_window_closes(cx);
            match mode {
                LaunchMode::FakePage => open_window(cx, |_, cx| {
                    let model = cx.new(|_| fake_page());
                    cx.new(|_| MainWindow::new(model))
                }),
                LaunchMode::Connected => open_window(cx, |_, cx| {
                    let options = ConnectOptions::new(Endpoint::ptt());
                    let session = cx.new(|cx| Session::start(options, cx));
                    cx.new(|cx| LiveWindow::new(session, cx))
                }),
            }
        });
}

#[cfg(test)]
mod action_macros_resolve_with_both_gpui_and_gpui_kit {
    use gpui::Action;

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
        assert_eq!(super::Quit::name_for_type(), "bbs_app::Quit");
    }

    #[test]
    fn actions_from_both_macros_are_the_same_gpui_action_trait() {
        let actions: [Box<dyn Action>; 3] = [
            Box::new(DerivedThroughGpui),
            Box::new(DerivedThroughGpuiKit),
            Box::new(super::Quit),
        ];
        let names: Vec<_> = actions.iter().map(|action| action.name()).collect();
        assert_eq!(
            names,
            [
                DerivedThroughGpui::name_for_type(),
                DerivedThroughGpuiKit::name_for_type(),
                super::Quit::name_for_type(),
            ]
        );
    }
}
