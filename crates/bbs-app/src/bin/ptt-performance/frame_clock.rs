use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};
use bbs_app::performance::frame_times::Frame;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{WM_PAINT, WM_SIZE},
    },
};

const SUBCLASS: usize = 1;

thread_local! {
    static A_PAGE_WAS_PLAYED: Cell<bool> = const { Cell::new(false) };
    static IS_BUSY: Cell<bool> = const { Cell::new(false) };
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static CLOCK_STARTED: Cell<Option<Instant>> = const { Cell::new(None) };
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
    static TRACE: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

pub fn watch(window: HWND) -> Result<()> {
    let is_watched = unsafe { SetWindowSubclass(window, Some(time_message), SUBCLASS, 0) };
    ensure!(is_watched.as_bool(), "the window cannot be timed");
    Ok(())
}

pub fn start(is_traced: bool) {
    CLOCK_STARTED.set(Some(Instant::now()));
    A_PAGE_WAS_PLAYED.set(false);
    FRAMES.take();
    TRACE.replace(is_traced.then(Vec::new));
    bbs_app::probe::take();
}

pub fn page_played() {
    A_PAGE_WAS_PLAYED.set(true);
}

pub fn note(text: impl FnOnce() -> String) {
    let Some(clock_started) = CLOCK_STARTED.get() else {
        return;
    };
    TRACE.with_borrow_mut(|trace| {
        if let Some(trace) = trace {
            let at = clock_started.elapsed().as_micros();
            trace.push(format!("n {at} {}", text()));
        }
    });
}

pub fn stop() -> (Vec<Frame>, Vec<String>) {
    let clock_started = CLOCK_STARTED.take();
    let mut trace = TRACE.take().unwrap_or_default();
    if let Some(clock_started) = clock_started {
        for (name, began, took) in bbs_app::probe::take() {
            let at = began.saturating_duration_since(clock_started).as_micros();
            trace.push(format!("e {at} {} {name}", took.as_micros()));
        }
    }
    (FRAMES.take(), trace)
}

unsafe extern "system" fn time_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    let is_timed = matches!(message, WM_SIZE | WM_PAINT) && !IS_BUSY.replace(true);
    let depth = DEPTH.get();
    DEPTH.set(depth + 1);
    let began = Instant::now();
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    let took = began.elapsed();
    DEPTH.set(depth);
    let mut counted = '-';
    if is_timed {
        counted = add_work(began, took);
        IS_BUSY.set(false);
    }
    if let Some(clock_started) = CLOCK_STARTED.get() {
        TRACE.with_borrow_mut(|trace| {
            if let Some(trace) = trace {
                let at = began.saturating_duration_since(clock_started).as_micros();
                trace.push(format!(
                    "m {at} {} {depth} {message:#06x} {counted} {:#x} {:#x}",
                    took.as_micros(),
                    wparam.0,
                    lparam.0
                ));
            }
        });
    }
    result
}

fn add_work(began: Instant, took: Duration) -> char {
    let Some(clock_started) = CLOCK_STARTED.get() else {
        return '-';
    };
    FRAMES.with_borrow_mut(|frames| {
        if A_PAGE_WAS_PLAYED.take() {
            frames.push(Frame {
                work: took,
                started: began - clock_started,
            });
            'N'
        } else if let Some(frame) = frames.last_mut() {
            frame.work += took;
            'A'
        } else {
            '-'
        }
    })
}
