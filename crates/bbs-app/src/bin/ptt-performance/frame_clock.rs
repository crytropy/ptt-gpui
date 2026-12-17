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
    let is_timed = matches!(message, WM_SIZE | WM_PAINT) && !IS_BUSY.replace(true);
    let began = Instant::now();
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if is_timed {
        add_work(began, began.elapsed());
        IS_BUSY.set(false);
    }
    result
}

fn add_work(began: Instant, took: Duration) {
    let Some(clock_started) = CLOCK_STARTED.get() else {
        return;
    };
    FRAMES.with_borrow_mut(|frames| {
        if A_PAGE_WAS_PLAYED.take() {
            frames.push(Frame {
                work: took,
                started: began - clock_started,
            });
        } else if let Some(frame) = frames.last_mut() {
            frame.work += took;
        }
    });
}
