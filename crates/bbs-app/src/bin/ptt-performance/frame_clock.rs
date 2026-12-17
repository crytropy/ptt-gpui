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
    static RESIZING: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    static CLOCK_STARTED: Cell<Option<Instant>> = const { Cell::new(None) };
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
}

pub fn watch(window: HWND) -> Result<()> {
    let is_watched = unsafe { SetWindowSubclass(window, Some(time_message), SUBCLASS, 0) };
    ensure!(is_watched.as_bool(), "the window cannot be timed");
    Ok(())
}

pub fn start() {
    CLOCK_STARTED.set(Some(Instant::now()));
    RESIZING.set(Duration::ZERO);
    A_PAGE_WAS_PLAYED.set(false);
    FRAMES.take();
}

pub fn page_played() {
    A_PAGE_WAS_PLAYED.set(true);
}

pub fn stop() -> Vec<Frame> {
    CLOCK_STARTED.set(None);
    FRAMES.take()
}

unsafe extern "system" fn time_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    let began = Instant::now();
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    let took = began.elapsed();
    match message {
        WM_SIZE => RESIZING.set(RESIZING.get() + took),
        WM_PAINT if A_PAGE_WAS_PLAYED.take() => {
            if let Some(clock_started) = CLOCK_STARTED.get() {
                let frame = Frame {
                    work: RESIZING.take() + took,
                    started: began - clock_started,
                };
                FRAMES.with_borrow_mut(|frames| frames.push(frame));
            }
        }
        _ => {}
    }
    result
}
