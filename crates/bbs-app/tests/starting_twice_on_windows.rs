#![cfg(windows)]

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SW_MINIMIZE, ShowWindow,
};
use windows::core::BOOL;

const LONG_ENOUGH_TO_START: Duration = Duration::from_secs(30);
const LONG_ENOUGH_TO_COME_FORWARD: Duration = Duration::from_secs(10);

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start() -> Running {
    Running(
        Command::new(env!("CARGO_BIN_EXE_bbs-app"))
            .args(["--fake-page", "--steady-cursor"])
            .spawn()
            .unwrap(),
    )
}

fn visible_windows_of(process: u32) -> Vec<HWND> {
    struct Search {
        process: u32,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn look_at(window: HWND, search: LPARAM) -> BOOL {
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut owner)) };
        if owner == search.process && unsafe { IsWindowVisible(window) }.as_bool() {
            search.found.push(window);
        }
        true.into()
    }
    let mut search = Search {
        process,
        found: Vec::new(),
    };
    let _ = unsafe { EnumWindows(Some(look_at), LPARAM(&mut search as *mut Search as isize)) };
    search.found
}

fn wait_until(what: &str, within: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + within;
    while !done() {
        assert!(Instant::now() < deadline, "{what} never happened");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn starting_again_brings_the_first_window_forward_instead_of_opening_another() {
    let first = start();
    let mut window = None;
    wait_until("the first window", LONG_ENOUGH_TO_START, || {
        window = visible_windows_of(first.0.id()).first().copied();
        window.is_some()
    });
    let window = window.unwrap();
    let _ = unsafe { ShowWindow(window, SW_MINIMIZE) };
    wait_until("minimizing", LONG_ENOUGH_TO_COME_FORWARD, || unsafe {
        IsIconic(window).as_bool()
    });

    let mut second = start();
    let mut windows_of_the_second = 0;
    let mut exit = None;
    wait_until("the second start ending", LONG_ENOUGH_TO_START, || {
        windows_of_the_second += visible_windows_of(second.0.id()).len();
        exit = second.0.try_wait().unwrap();
        exit.is_some()
    });

    assert!(exit.unwrap().success());
    assert_eq!(windows_of_the_second, 0);
    wait_until(
        "the first window coming forward",
        LONG_ENOUGH_TO_COME_FORWARD,
        || unsafe { !IsIconic(window).as_bool() && GetForegroundWindow() == window },
    );
    assert_eq!(visible_windows_of(first.0.id()), [window]);
}
