use std::cell::RefCell;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CWPSTRUCT, CallNextHookEx, GetCursorPos, GetWindowThreadProcessId, HHOOK, MSG, MSLLHOOKSTRUCT,
    PM_REMOVE, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROC, WH_GETMESSAGE, WH_MOUSE_LL,
    WINDOWPOS,
};

thread_local! {
    static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static STARTED: RefCell<Option<Instant>> = const { RefCell::new(None) };
}

pub struct Trace(HHOOK, HHOOK, HHOOK);

fn cursor() -> POINT {
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    at
}

pub fn note(line: String) {
    let after = STARTED.with(|started| started.borrow().map(|started| started.elapsed()));
    let at = cursor();
    LINES.with(|lines| {
        lines
            .borrow_mut()
            .push(format!("{after:?} cursor {},{}: {line}", at.x, at.y))
    });
}

unsafe extern "system" fn taken_from_the_queue(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && wparam.0 == PM_REMOVE.0 as usize {
        let message = unsafe { &*(lparam.0 as *const MSG) };
        let name = match message.message {
            0x100 => "WM_KEYDOWN",
            0x101 => "WM_KEYUP",
            0x104 => "WM_SYSKEYDOWN",
            0x200 => "WM_MOUSEMOVE",
            0xA0 => "WM_NCMOUSEMOVE",
            0x112 => "WM_SYSCOMMAND",
            0x201..=0x209 => "a mouse button",
            _ => "",
        };
        if !name.is_empty() {
            note(format!(
                "queue {name} w {:#x} l {:#x} at {},{}",
                message.wParam.0, message.lParam.0, message.pt.x, message.pt.y
            ));
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn sent_to_the_window(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let message = unsafe { &*(lparam.0 as *const CWPSTRUCT) };
        let detail = match message.message {
            0x231 => "WM_ENTERSIZEMOVE".to_owned(),
            0x232 => "WM_EXITSIZEMOVE".to_owned(),
            0x215 => "WM_CAPTURECHANGED".to_owned(),
            0x112 => format!("WM_SYSCOMMAND {:#x}", message.wParam.0),
            0x216 => {
                let to = unsafe { &*(message.lParam.0 as *const RECT) };
                format!("WM_MOVING to {},{}", to.left, to.top)
            }
            0x46 | 0x47 => {
                let to = unsafe { &*(message.lParam.0 as *const WINDOWPOS) };
                format!(
                    "WM_WINDOWPOSCHANG{} to {},{} flags {:#x}",
                    if message.message == 0x46 { "ING" } else { "ED" },
                    to.x,
                    to.y,
                    to.flags.0
                )
            }
            _ => String::new(),
        };
        if !detail.is_empty() {
            note(format!("sent {detail}"));
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn from_the_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        note(format!(
            "mouse device {:#x} at {},{} flags {:#x} extra {:#x}",
            wparam.0, event.pt.x, event.pt.y, event.flags, event.dwExtraInfo
        ));
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

impl Trace {
    pub fn start(window: HWND) -> Self {
        LINES.with(|lines| lines.borrow_mut().clear());
        STARTED.with(|started| *started.borrow_mut() = Some(Instant::now()));
        let thread = unsafe { GetWindowThreadProcessId(window, None) };
        unsafe {
            Self(
                SetWindowsHookExW(WH_GETMESSAGE, Some(taken_from_the_queue), None, thread).unwrap(),
                SetWindowsHookExW(WH_CALLWNDPROC, Some(sent_to_the_window), None, thread).unwrap(),
                SetWindowsHookExW(WH_MOUSE_LL, Some(from_the_mouse), None, 0).unwrap(),
            )
        }
    }

    pub fn finish(self) -> Vec<String> {
        unsafe {
            UnhookWindowsHookEx(self.0).unwrap();
            UnhookWindowsHookEx(self.1).unwrap();
            UnhookWindowsHookEx(self.2).unwrap();
        }
        LINES.with(|lines| lines.take())
    }
}
