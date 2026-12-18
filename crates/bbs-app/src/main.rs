use std::{io, ops::ControlFlow, path::PathBuf, process::ExitCode, sync::Arc};

use bbs_app::{
    fake_page::fake_page,
    following_settings::{grid_follows, next_connection_follows},
    grid_view::GridView,
    launch::{self, Launch, LaunchMode},
    live_window::LiveWindow,
    log_file, mouse_selection,
    passwords::Passwords,
    session::Session,
    settings_store::SettingsStore,
    single_instance::{self, Claim, Doorbell},
    start_up, titled_window,
    typing_trial::TypingTrial,
};
use gpui::{AnyWindowHandle, App, AppContext, AsyncApp, Entity, Render, Window};

fn quit_when_last_window_closes(cx: &mut App) {
    cx.on_window_closed(|cx, _window_id| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

fn open_window<V: Render>(
    doorbell: Option<Doorbell>,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    let opening = titled_window::open(titled_window::options(cx), cx, build);
    cx.spawn(async move |cx| match opening.await {
        Ok(window) => {
            if let Some(doorbell) = doorbell {
                come_forward_at_each_ring(window, doorbell, cx).await;
            }
        }
        Err(error) => tracing::error!("could not open the window: {error:#}"),
    })
    .detach();
}

async fn come_forward_at_each_ring(window: AnyWindowHandle, doorbell: Doorbell, cx: &mut AsyncApp) {
    let doorbell = Arc::new(doorbell);
    loop {
        let waiting = doorbell.clone();
        match cx
            .background_spawn(async move { waiting.wait_for_ring() })
            .await
        {
            Ok(()) => tracing::info!("started again, so this window comes forward"),
            Err(error) if error.kind() == io::ErrorKind::Unsupported => return,
            Err(error) => {
                tracing::error!("stopped listening for another start: {error}");
                return;
            }
        }
        if window
            .update(cx, |_, window, _| window.activate_window())
            .is_err()
        {
            return;
        }
    }
}

fn claim_the_only_window(launch: Launch) -> ControlFlow<(), Option<Doorbell>> {
    match single_instance::claim(launch.mode.instance_name()) {
        Ok(Claim::First(doorbell)) => ControlFlow::Continue(Some(doorbell)),
        Ok(Claim::AlreadyRunning) => {
            tracing::info!("already running, so its window was brought forward instead");
            ControlFlow::Break(())
        }
        Err(error) => {
            tracing::error!(
                "could not tell whether it is already running, so it opens anyway: {error}"
            );
            ControlFlow::Continue(None)
        }
    }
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
    if let ControlFlow::Continue(doorbell) = claim_the_only_window(launch) {
        run(launch, doorbell);
    }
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

fn run(launch: Launch, doorbell: Option<Doorbell>) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            start_up::set_up(cx).expect("the bundled font loads");
            mouse_selection::bind_keys(cx);
            quit_when_last_window_closes(cx);
            let settings = cx.new(|_| SettingsStore::open(settings_path()));
            let passwords = cx.new(|_| Passwords::of_this_computer());
            match launch.mode {
                LaunchMode::FakePage => open_window(doorbell, cx, move |_, cx| {
                    let model = cx.new(|_| fake_page());
                    let grid = cx.new(|cx| GridView::new(model, cx));
                    grid_follows(&grid, &settings, launch.cursor_blinks, cx);
                    grid
                }),
                LaunchMode::TypingTrial => open_window(doorbell, cx, move |window, cx| {
                    let trial = cx.new(|cx| {
                        TypingTrial::new(window, cx)
                            .with_settings(settings.clone(), passwords.clone())
                    });
                    let grid = trial.read(cx).grid().clone();
                    grid_follows(&grid, &settings, launch.cursor_blinks, cx);
                    trial
                }),
                LaunchMode::Connected => open_window(doorbell, cx, move |window, cx| {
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
