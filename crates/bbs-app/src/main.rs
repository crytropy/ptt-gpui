#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::{io, ops::ControlFlow, process::ExitCode, sync::mpsc};

use bbs_app::{
    app_data,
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
use gpui::{AnyWindowHandle, App, AppContext, AsyncApp, Entity, Render, Task, Window};

fn quit_when_last_window_closes(cx: &mut App) {
    cx.on_window_closed(|cx, _window_id| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

type Opening = Task<gpui::Result<AnyWindowHandle>>;

fn open_window<V: Render>(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Opening {
    titled_window::open(titled_window::options(cx), cx, build)
}

fn answer_the_doorbell_once_open(opening: Opening, doorbell: Option<Doorbell>, cx: &mut App) {
    cx.spawn(async move |cx| match opening.await {
        Ok(window) => {
            if let Some(doorbell) = doorbell {
                come_forward_at_each_ring(window, doorbell, cx).await;
            }
        }
        Err(error) => {
            tracing::error!("could not open the window: {error:#}");
            std::process::exit(1);
        }
    })
    .detach();
}

async fn come_forward_at_each_ring(window: AnyWindowHandle, doorbell: Doorbell, cx: &mut AsyncApp) {
    let (rang, rings) = async_channel::bounded(1);
    let listening = std::thread::Builder::new()
        .name("doorbell".to_owned())
        .spawn(move || answer_each_ring(&doorbell, &rang));
    if let Err(error) = listening {
        tracing::error!("could not listen for another start: {error}");
        return;
    }
    while let Ok(answer) = rings.recv().await {
        let came_forward = window
            .update(cx, |_, window, _| window.activate_window())
            .is_ok();
        let _ = answer.send(came_forward);
        if !came_forward {
            return;
        }
        tracing::info!("started again, so this window came forward");
    }
}

fn answer_each_ring(doorbell: &Doorbell, rang: &async_channel::Sender<mpsc::Sender<bool>>) {
    loop {
        let heard = doorbell.wait_for_ring(|| {
            let (answer, answered) = mpsc::channel();
            rang.send_blocking(answer).is_ok() && answered.recv().unwrap_or(false)
        });
        match heard {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::Unsupported => return,
            Err(error) => {
                tracing::error!("stopped listening for another start: {error}");
                return;
            }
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

#[cfg(windows)]
fn reach_the_terminal_it_was_started_from() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(not(windows))]
fn reach_the_terminal_it_was_started_from() {}

fn main() -> ExitCode {
    let launch = match launch::parse(std::env::args_os().skip(1)) {
        Ok(launch) => launch,
        Err(usage) => {
            reach_the_terminal_it_was_started_from();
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

fn run(launch: Launch, doorbell: Option<Doorbell>) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            start_up::set_up(cx).expect("the bundled font loads");
            mouse_selection::bind_keys(cx);
            quit_when_last_window_closes(cx);
            let settings = cx.new(|_| SettingsStore::open(app_data::file("settings.toml")));
            let passwords = cx.new(|_| Passwords::of_this_computer());
            let opening = match launch.mode {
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
                        live.log_in_once(cx);
                        live
                    });
                    let grid = live.read(cx).grid().clone();
                    grid_follows(&grid, &settings, launch.cursor_blinks, cx);
                    live
                }),
            };
            answer_the_doorbell_once_open(opening, doorbell, cx);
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
