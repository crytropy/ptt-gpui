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
        scenario::{Scenario, Stage},
    },
    win32_window::{set_client_size, win32_handle},
};
use bbs_screen::ScreenModel;
use gpui::{
    AnyWindowHandle, AppContext, AsyncApp, Bounds, Entity, FrameEvent, FrameTimingCollector,
    QuitMode, TitlebarOptions, Window, WindowBounds, WindowOptions, point, px, set_trace_enabled,
    size,
};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
        UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow},
    },
    core::BOOL,
};

use crate::machine::{self, ProcessorTimes};

const TIME_TO_SETTLE: Duration = Duration::from_millis(500);
const TICK: Duration = Duration::from_millis(50);
const LONGEST_SCENARIO: Duration = Duration::from_secs(120);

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
    set_trace_enabled(true);
    println!(
        "build: {}",
        if cfg!(debug_assertions) {
            "dev profile"
        } else {
            "release"
        }
    );
    machine::describe_processor();
    for (index, scenario) in Scenario::all().into_iter().enumerate() {
        let window = MeasuredWindow::open(is_shown, cx).await?;
        if index == 0 {
            window.describe(is_shown, cx)?;
        }
        window.measure(scenario, cx).await?;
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
    frames_started: Vec<Instant>,
}

impl Player {
    fn frames_to_play(&self) -> usize {
        self.scenario.steps.len() * self.scenario.passes
    }

    fn is_finished(&self) -> bool {
        self.frames_started.len() == self.frames_to_play()
    }
}

fn play_from_the_next_frame(player: Rc<RefCell<Player>>, window: &Window) {
    window.on_next_frame(move |window, cx| {
        let mut playing = player.borrow_mut();
        let playing = &mut *playing;
        playing.frames_started.push(Instant::now());
        let steps = &playing.scenario.steps;
        let step = &steps[(playing.frames_started.len() - 1) % steps.len()];
        playing.stage.play(step);
        playing.model.update(cx, |model, cx| {
            model.clone_from(&playing.stage.page);
            cx.notify();
        });
        if let Some((width, height)) = step.window_size {
            let device = |length: f32| (length * window.scale_factor()).round() as i32;
            let (win32, size) = (playing.win32, (device(width), device(height)));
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
    async fn open(is_shown: bool, cx: &mut AsyncApp) -> Result<Self> {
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
        let (win32, scale_factor) = cx.update_window(gpui, |_, window, _| {
            win32_handle(window).map(|handle| (handle, window.scale_factor()))
        })??;
        if !is_shown {
            cloak(win32)?;
        }
        let _ = unsafe { ShowWindow(win32, SW_SHOWNOACTIVATE) };
        let device = |length: f32| (length * scale_factor).round() as i32;
        set_client_size(win32, (device(INITIAL_WIDTH), device(INITIAL_HEIGHT)))?;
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
                if is_shown { "on the screen" } else { "cloaked" }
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
            frames_started: Vec::new(),
        }));
        let mut collector = FrameTimingCollector::new();
        let before = ProcessorTimes::now()?;
        let started = Instant::now();
        cx.update_window(self.gpui, |_, window, _| {
            play_from_the_next_frame(player.clone(), window);
        })?;
        while !player.borrow().is_finished() {
            ensure!(
                started.elapsed() < LONGEST_SCENARIO,
                "{name}: only {} frames in {LONGEST_SCENARIO:?}",
                player.borrow().frames_started.len()
            );
            cx.background_executor().timer(TICK).await;
        }
        let load = ProcessorTimes::now()?.load_since(&before);
        cx.background_executor().timer(TIME_TO_SETTLE).await;

        let frames = frames_shown(
            &player.borrow().frames_started,
            &collector.collect_unseen(),
            started,
        );
        println!(
            "\n{name}: {} pages played, {} frames shown; processor: {:.0}% this program, {:.0}% other programs",
            player.borrow().frames_to_play(),
            frames.len(),
            load.this_program,
            load.other_programs,
        );
        let (first, rest) = frames.split_at(first_pass.min(frames.len()));
        report("first time", first);
        report("after that", rest);
        Ok(())
    }
}

fn describe_size(window: &Window) -> String {
    let device = |length: gpui::Pixels| (f32::from(length) * window.scale_factor()).round();
    let size = window.viewport_size();
    format!("{}x{} pixels", device(size.width), device(size.height))
}

fn cloak(window: HWND) -> Result<()> {
    let yes = BOOL::from(true);
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_CLOAK,
            (&raw const yes).cast(),
            size_of::<BOOL>() as u32,
        )?;
    }
    Ok(())
}

fn frames_shown(started: &[Instant], events: &[FrameEvent], origin: Instant) -> Vec<Frame> {
    let mut starts = started.iter().copied().peekable();
    let mut drawn_from = None;
    let mut frames = Vec::new();
    for event in events {
        match event {
            FrameEvent::Draw(draw) => {
                let mut start = None;
                while let Some(step) = starts.next_if(|step| *step <= draw.draw_start) {
                    start = Some(step);
                }
                drawn_from = start;
            }
            FrameEvent::Present(present) => {
                if let Some(start) = drawn_from.take() {
                    frames.push(Frame {
                        work: present.present_end - start,
                        submitted: present.present_end - origin,
                    });
                }
            }
        }
    }
    frames
}

fn report(which: &str, frames: &[Frame]) {
    let Some(times) = FrameTimes::of(frames) else {
        return;
    };
    let millis = |time: Duration| time.as_secs_f64() * 1000.0;
    println!(
        "  {which}, {} frames: {:.1} FPS, {} dropped; one frame takes median {:.1} ms, 99% {:.1} ms, slowest {:.1} ms; {} over {:.1} ms",
        frames.len(),
        times.frames_per_second,
        times.dropped,
        millis(times.median),
        millis(times.percentile_99),
        millis(times.slowest),
        times.over_one_frame,
        millis(ONE_FRAME_AT_60_FPS),
    );
}
