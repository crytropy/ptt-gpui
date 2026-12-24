#![cfg(windows)]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SW_MINIMIZE, ShowWindow,
};
use windows::core::BOOL;

use bbs_app::launch::LaunchMode;
use bbs_app::single_instance::names_of;

const LONG_ENOUGH_TO_START: Duration = Duration::from_secs(30);
const LONG_ENOUGH_TO_COME_FORWARD: Duration = Duration::from_secs(10);
const WHERE_THE_PE_HEADER_IS_WRITTEN: usize = 0x3c;
const PE_SIGNATURE: &[u8] = b"PE\0\0";
const FROM_THE_PE_HEADER_TO_THE_SUBSYSTEM: usize = 24 + 68;
const PROGRAM_WITHOUT_A_CONSOLE: u16 = 2;

static THE_FAKE_PAGE_DOOR: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    THE_FAKE_PAGE_DOOR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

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
    let _door = one_at_a_time();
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

fn squat_on_the_fake_page_door() -> Running {
    let names = names_of(LaunchMode::FakePage.instance_name()).unwrap();
    let pipe = names.pipe.strip_prefix(r"\\.\pipe\").unwrap();
    let script = format!(
        "$m = New-Object System.Threading.Mutex($false, '{}')\n\
         $p = New-Object System.IO.Pipes.NamedPipeServerStream('{pipe}', 'InOut', 1)\n\
         'ready'\n\
         $p.WaitForConnection()\n\
         Start-Sleep 60",
        names.mutex
    );
    let mut squatter = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = String::new();
    BufReader::new(squatter.stdout.as_mut().unwrap())
        .read_line(&mut said)
        .unwrap();
    assert_eq!(said.trim(), "ready");
    Running(squatter)
}

#[test]
fn a_door_held_by_another_program_does_not_keep_the_window_from_opening() {
    let _door = one_at_a_time();
    let _squatter = squat_on_the_fake_page_door();

    let started = start();

    wait_until("the window", LONG_ENOUGH_TO_START, || {
        !visible_windows_of(started.0.id()).is_empty()
    });
}

#[test]
fn starting_the_program_opens_no_console_window_beside_it() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_bbs-app")).unwrap();
    let position = program[WHERE_THE_PE_HEADER_IS_WRITTEN..]
        .first_chunk()
        .unwrap();
    let header = &program[u32::from_le_bytes(*position) as usize..];
    assert!(header.starts_with(PE_SIGNATURE));
    let subsystem = header[FROM_THE_PE_HEADER_TO_THE_SUBSYSTEM..]
        .first_chunk()
        .unwrap();
    assert_eq!(u16::from_le_bytes(*subsystem), PROGRAM_WITHOUT_A_CONSOLE);
}
