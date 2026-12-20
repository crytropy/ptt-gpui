use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use bbs_app::{
    bundled_font,
    grid_view::{GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
    performance::{
        frame_times::{Frame, FrameTimes, ONE_FRAME_AT_60_FPS},
        placement::{Area, WindowSizes, off_every_screen},
        scenario::{Scenario, Stage},
    },
    win32_window::{outer_size, set_client_size, win32_handle},
};
use bbs_screen::ScreenModel;
use gpui::{
    AnyWindowHandle, AppContext, AsyncApp, Bounds, Entity, QuitMode, TitlebarOptions, Window,
    WindowBounds, WindowOptions, point, px, size,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
        UI::WindowsAndMessaging::{
            MONITORINFOF_PRIMARY, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
            SetWindowPos, ShowWindow,
        },
    },
    core::BOOL,
};

use crate::{
    frame_clock,
    machine::{self, ProcessorTimes},
};

const TIME_TO_SETTLE: Duration = Duration::from_millis(500);
const TICK: Duration = Duration::from_millis(50);
const LONGEST_SCENARIO: Duration = Duration::from_secs(120);
const RESIZED_OFF_THE_SCREEN: &str = "  off the screen, Windows sends a resized window no paint message: compare these figures only with other runs off the screen, and judge this scenario with --show";

pub fn measure_everything(is_shown: bool) -> Result<()> {
    let outcome = Rc::new(RefCell::new(None));
    let finished = outcome.clone();
    gpui_kit::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            cx.spawn(async move |cx| {
                let result = measure_scenarios(is_shown, cx).await;
                finished.replace(Some(result));
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    outcome.take().context("GPUI quit before the end")?
}

async fn measure_scenarios(is_shown: bool, cx: &mut AsyncApp) -> Result<()> {
    cx.update(|cx| bundled_font::install(cx))?;
    println!(
        "build: {}",
        if cfg!(debug_assertions) {
            "dev profile"
        } else {
            "release"
        }
    );
    machine::describe_processor();
    let scenarios = Scenario::all();
    let sizes = Scenario::window_sizes(&scenarios);
    for (index, scenario) in scenarios.into_iter().enumerate() {
        let window = MeasuredWindow::open(is_shown, sizes, cx).await?;
        if index == 0 {
            window.describe(is_shown, cx)?;
        }
        let is_resized_off_the_screen = !is_shown && scenario.resizes_the_window();
        window.measure(scenario, cx).await?;
        if is_resized_off_the_screen {
            println!("{RESIZED_OFF_THE_SCREEN}");
        }
        window.close(cx)?;
    }
    Ok(())
}

struct MeasuredWindow {
    gpui: AnyWindowHandle,
    win32: HWND,
    model: Entity<ScreenModel>,
}

struct Player {
    scenario: Scenario,
    stage: Stage,
    model: Entity<ScreenModel>,
    win32: HWND,
    pages_played: usize,
    last_played: Option<Instant>,
}

impl Player {
    fn pages_to_play(&self) -> usize {
        self.scenario.steps.len() * self.scenario.passes
    }

    fn is_finished(&self) -> bool {
        self.pages_played == self.pages_to_play()
    }
}

fn play_from_the_next_frame(player: Rc<RefCell<Player>>, window: &Window) {
    window.on_next_frame(move |window, cx| {
        let mut playing = player.borrow_mut();
        let playing = &mut *playing;
        let refresh = window.refresh_interval(cx).unwrap_or(ONE_FRAME_AT_60_FPS);
        let is_between_refreshes = playing
            .last_played
            .is_some_and(|last_played| last_played.elapsed() < refresh / 2);
        if is_between_refreshes {
            play_from_the_next_frame(player.clone(), window);
            return;
        }
        playing.last_played = Some(Instant::now());
        frame_clock::page_played();
        let steps = &playing.scenario.steps;
        let step = &steps[playing.pages_played % steps.len()];
        playing.pages_played += 1;
        playing.stage.play(step);
        if !step.bytes.is_empty() {
            playing.model.update(cx, |model, cx| {
                model.clone_from(&playing.stage.page);
                cx.notify();
            });
        }
        if let Some((width, height)) = step.window_size {
            let (win32, size) = (
                playing.win32,
                device_size(window.scale_factor(), (width, height)),
            );
            cx.spawn(async move |_| {
                if let Err(error) = set_client_size(win32, size) {
                    tracing::error!("could not resize the window: {error:#}");
                }
            })
            .detach();
        }
        if !playing.is_finished() {
            play_from_the_next_frame(player.clone(), window);
        }
    });
}

impl MeasuredWindow {
    async fn open(is_shown: bool, sizes: WindowSizes<f32>, cx: &mut AsyncApp) -> Result<Self> {
        let model = cx.new(|_| ScreenModel::new());
        let options = WindowOptions {
            show: false,
            focus: false,
            titlebar: Some(TitlebarOptions::default()),
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
            })),
            inactive_frame_interval: None,
            low_power_frame_interval: None,
            ..Default::default()
        };
        let window = cx
            .update(|cx| {
                let model = model.clone();
                cx.open_window(options, |_, cx| cx.new(|cx| GridView::new(model, cx)))
            })
            .await?;
        let gpui = window.into();
        let (win32, scale_on_the_primary) = cx.update_window(gpui, |_, window, _| {
            win32_handle(window).map(|handle| (handle, window.scale_factor()))
        })??;
        if !is_shown {
            let frame = outer_size(win32, (0, 0))?;
            let outer_sizes = sizes.map(|size| {
                let (width, height) = device_size(scale_on_the_primary, size);
                (width + frame.0, height + frame.1)
            });
            move_off_every_screen(win32, outer_sizes)?;
        }
        frame_clock::watch(win32)?;
        let _ = unsafe { ShowWindow(win32, SW_SHOWNOACTIVATE) };
        let scale_where_shown = cx.update_window(gpui, |_, window, _| window.scale_factor())?;
        set_client_size(
            win32,
            device_size(scale_where_shown, (INITIAL_WIDTH, INITIAL_HEIGHT)),
        )?;
        cx.background_executor().timer(TIME_TO_SETTLE).await;
        Ok(Self { gpui, win32, model })
    }

    fn close(self, cx: &mut AsyncApp) -> Result<()> {
        cx.update_window(self.gpui, |_, window, _| window.remove_window())
    }

    fn describe(&self, is_shown: bool, cx: &mut AsyncApp) -> Result<()> {
        cx.update_window(self.gpui, |_, window, cx| {
            machine::describe_graphics(window);
            let refreshes = window
                .refresh_interval(cx)
                .map_or("unknown".to_owned(), |interval| {
                    format!("{:.1} Hz", 1.0 / interval.as_secs_f64())
                });
            println!(
                "window: {} at scale {}, display refresh {refreshes}, {}",
                describe_size(window),
                window.scale_factor(),
                if is_shown {
                    "on the screen"
                } else {
                    "off the screen"
                }
            );
        })
    }

    async fn measure(&self, scenario: Scenario, cx: &mut AsyncApp) -> Result<()> {
        let name = scenario.name;
        let first_pass = scenario.steps.len();
        let player = Rc::new(RefCell::new(Player {
            scenario,
            stage: Stage::default(),
            model: self.model.clone(),
            win32: self.win32,
            pages_played: 0,
            last_played: None,
        }));
        let before = ProcessorTimes::now()?;
        let started = Instant::now();
        frame_clock::start();
        cx.update_window(self.gpui, |_, window, _| {
            play_from_the_next_frame(player.clone(), window);
        })?;
        while !player.borrow().is_finished() {
            ensure!(
                started.elapsed() < LONGEST_SCENARIO,
                "{name}: only {} pages in {LONGEST_SCENARIO:?}",
                player.borrow().pages_played
            );
            cx.background_executor().timer(TICK).await;
        }
        let load = ProcessorTimes::now()?.load_since(&before);
        let frames = frame_clock::stop();
        let times =
            FrameTimes::of(&frames).with_context(|| format!("{name}: Windows drew no frames"))?;
        println!(
            "\n{name}: {:.1} FPS, {} dropped; {} pages played, {} frames shown; processor: {:.0}% this program, {:.0}% other programs",
            times.frames_per_second,
            times.dropped,
            player.borrow().pages_to_play(),
            frames.len(),
            load.this_program,
            load.other_programs,
        );
        let (first, rest) = frames.split_at(first_pass.min(frames.len()));
        print_work("first time", first);
        print_work("after that", rest);
        Ok(())
    }
}

fn describe_size(window: &Window) -> String {
    let device = |length: gpui::Pixels| (f32::from(length) * window.scale_factor()).round();
    let size = window.viewport_size();
    format!("{}x{} pixels", device(size.width), device(size.height))
}

fn device_size(scale: f32, (width, height): (f32, f32)) -> (i32, i32) {
    let device = |length: f32| (length * scale).round() as i32;
    (device(width), device(height))
}

fn move_off_every_screen(window: HWND, sizes: WindowSizes<i32>) -> Result<()> {
    let (primary, others) = screens()?;
    let (left, top) = off_every_screen(primary, &others, sizes).context(
        "no place off the screens is nearer the primary screen than the others; measure with --show",
    )?;
    unsafe {
        SetWindowPos(
            window,
            None,
            left,
            top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

fn screens() -> Result<(Area, Vec<Area>)> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
        let found = unsafe { &mut *(found.0 as *mut Vec<MONITORINFO>) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            found.push(info);
        }
        BOOL::from(true)
    }
    let mut found: Vec<MONITORINFO> = Vec::new();
    let enumerated =
        unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut found as isize)) };
    ensure!(enumerated.as_bool(), "could not list the screens");
    let area = |info: &MONITORINFO| Area {
        left: info.rcMonitor.left,
        top: info.rcMonitor.top,
        right: info.rcMonitor.right,
        bottom: info.rcMonitor.bottom,
    };
    let is_primary = |info: &&MONITORINFO| info.dwFlags & MONITORINFOF_PRIMARY != 0;
    let primary = found.iter().find(is_primary).context("no primary screen")?;
    let others = found.iter().filter(|info| !is_primary(info)).map(area);
    Ok((area(primary), others.collect()))
}

fn print_work(which: &str, frames: &[Frame]) {
    let Some(times) = FrameTimes::of(frames) else {
        return;
    };
    let millis = |time: Duration| time.as_secs_f64() * 1000.0;
    println!(
        "  {which}, {} frames: one takes median {:.1} ms, 99% {:.1} ms, slowest {:.1} ms; {} over {:.1} ms",
        frames.len(),
        millis(times.median),
        millis(times.percentile_99),
        millis(times.slowest),
        times.over_one_frame,
        millis(ONE_FRAME_AT_60_FPS),
    );
}
