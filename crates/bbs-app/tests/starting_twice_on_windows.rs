#![cfg(windows)]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    PostMessageW, SW_MINIMIZE, ShowWindow, WM_CLOSE,
};
use windows::core::{BOOL, HSTRING};

use bbs_app::launch::LaunchMode;
use bbs_app::settings::Settings;
use bbs_app::settings_store::SettingsFile;
use bbs_app::single_instance::names_of;
use bbs_app::site::Site;
use tempfile::TempDir;

const LONG_ENOUGH_TO_START: Duration = Duration::from_secs(30);
const LONG_ENOUGH_TO_COME_FORWARD: Duration = Duration::from_secs(10);
const NOBODY_LISTENS_HERE: &str = "wss://127.0.0.1:1/bbs";
const WHERE_THE_PE_HEADER_IS_WRITTEN: usize = 0x3c;
const PE_SIGNATURE: &[u8] = b"PE\0\0";
const FROM_THE_PE_HEADER_TO_THE_SUBSYSTEM: usize = 24 + 68;
const PROGRAM_WITHOUT_A_CONSOLE: u16 = 2;

static THE_DESKTOP: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    THE_DESKTOP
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

fn start_the_fake_page() -> Running {
    Running(
        Command::new(env!("CARGO_BIN_EXE_bbs-app"))
            .args(["--fake-page", "--steady-cursor"])
            .spawn()
            .unwrap(),
    )
}

fn folder_listing_only_an_unreachable_site() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let settings = Settings {
        sites: vec![Site::websocket(NOBODY_LISTENS_HERE).unwrap()],
        ..Default::default()
    };
    SettingsFile::at(folder.path().join("ptt-gpui").join("settings.toml"))
        .save(&settings)
        .unwrap();
    folder
}

fn start_connecting(app_data: &TempDir) -> Running {
    Running(
        Command::new(env!("CARGO_BIN_EXE_bbs-app"))
            .arg("--steady-cursor")
            .env("APPDATA", app_data.path())
            .env("LOCALAPPDATA", app_data.path())
            .env("CI", "1")
            .spawn()
            .unwrap(),
    )
}

fn assert_nobody_is_using_the_connected_program() {
    let mutex = HSTRING::from(
        names_of(LaunchMode::Connected.instance_name())
            .unwrap()
            .mutex,
    );
    let claimed = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &mutex) };
    assert!(
        claimed.is_err(),
        "close the connected bbs-app on this computer first: this test would ring it"
    );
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

fn window_of(program: &Running) -> HWND {
    let mut window = None;
    wait_until("the window", LONG_ENOUGH_TO_START, || {
        window = visible_windows_of(program.0.id()).first().copied();
        window.is_some()
    });
    window.unwrap()
}

fn assert_ends_without_a_window(mut program: Running) {
    let mut windows = 0;
    let mut exit = None;
    wait_until("the later start ending", LONG_ENOUGH_TO_START, || {
        windows += visible_windows_of(program.0.id()).len();
        exit = program.0.try_wait().unwrap();
        exit.is_some()
    });
    assert!(exit.unwrap().success());
    assert_eq!(windows, 0);
}

fn assert_starting_again_brings_forward(
    window: HWND,
    first: &Running,
    start_again: impl Fn() -> Running,
) {
    let _ = unsafe { ShowWindow(window, SW_MINIMIZE) };
    wait_until("minimizing", LONG_ENOUGH_TO_COME_FORWARD, || unsafe {
        IsIconic(window).as_bool()
    });

    assert_ends_without_a_window(start_again());

    wait_until(
        "the first window coming forward",
        LONG_ENOUGH_TO_COME_FORWARD,
        || unsafe { !IsIconic(window).as_bool() && GetForegroundWindow() == window },
    );
    assert_eq!(visible_windows_of(first.0.id()), [window]);
}

#[test]
fn starting_again_and_again_brings_the_first_window_forward_instead_of_opening_another() {
    let _desktop = one_at_a_time();
    let first = start_the_fake_page();
    let window = window_of(&first);

    for _ in 0..3 {
        assert_starting_again_brings_forward(window, &first, start_the_fake_page);
    }
}

#[test]
fn closing_the_window_ends_the_program_and_the_next_start_opens_a_new_one() {
    let _desktop = one_at_a_time();
    let mut first = start_the_fake_page();
    unsafe { PostMessageW(Some(window_of(&first)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
    wait_until("the window closing", LONG_ENOUGH_TO_START, || {
        visible_windows_of(first.0.id()).is_empty()
    });
    let second = start_the_fake_page();

    let mut exit = None;
    wait_until("the closed program ending", LONG_ENOUGH_TO_START, || {
        exit = first.0.try_wait().unwrap();
        exit.is_some()
    });
    assert!(exit.unwrap().success());
    let window = window_of(&second);
    assert_starting_again_brings_forward(window, &second, start_the_fake_page);
}

#[test]
fn starting_the_connected_program_again_opens_no_second_window() {
    let _desktop = one_at_a_time();
    assert_nobody_is_using_the_connected_program();
    let app_data = folder_listing_only_an_unreachable_site();
    let first = start_connecting(&app_data);
    let window = window_of(&first);

    assert_starting_again_brings_forward(window, &first, || start_connecting(&app_data));
}

#[test]
fn a_fake_page_opens_beside_the_connected_window() {
    let _desktop = one_at_a_time();
    assert_nobody_is_using_the_connected_program();
    let app_data = folder_listing_only_an_unreachable_site();
    let connected = start_connecting(&app_data);
    let window = window_of(&connected);

    let fake_page = start_the_fake_page();

    window_of(&fake_page);
    assert_eq!(visible_windows_of(connected.0.id()), [window]);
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
    let _desktop = one_at_a_time();
    let _squatter = squat_on_the_fake_page_door();

    let started = start_the_fake_page();

    window_of(&started);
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
