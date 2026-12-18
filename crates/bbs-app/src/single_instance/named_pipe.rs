use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::HSTRING;

use super::Claim;

const LONGEST_WAIT_FOR_THE_FIRST: Duration = Duration::from_secs(5);
const PAUSE_BETWEEN_KNOCKS: Duration = Duration::from_millis(20);
const RING: &[u8] = b"\x07";

pub struct Doorbell {
    _claimed: OwnedHandle,
    pipe: File,
}

pub fn claim(name: &str) -> io::Result<Claim> {
    let mutex = unsafe { CreateMutexW(None, false, &HSTRING::from(format!("Local\\{name}"))) }?;
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let mutex = unsafe { OwnedHandle::from_raw_handle(mutex.0) };
    let pipe = pipe_name(name)?;
    if already_exists {
        drop(mutex);
        ring(&pipe)?;
        return Ok(Claim::AlreadyRunning);
    }
    Ok(Claim::First(Doorbell {
        _claimed: mutex,
        pipe: listen(&pipe)?,
    }))
}

impl Doorbell {
    pub fn wait_for_ring(&self) -> io::Result<()> {
        let pipe = HANDLE(self.pipe.as_raw_handle());
        match unsafe { ConnectNamedPipe(pipe, None) } {
            Err(error) if error.code() != ERROR_PIPE_CONNECTED.to_hresult() => {
                return Err(error.into());
            }
            _ => {}
        }
        let _ = (&self.pipe).read(&mut [0; RING.len()]);
        unsafe { DisconnectNamedPipe(pipe) }?;
        Ok(())
    }
}

fn pipe_name(name: &str) -> io::Result<String> {
    let mut session = 0;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }?;
    Ok(format!(r"\\.\pipe\{name}-session-{session}"))
}

fn listen(pipe: &str) -> io::Result<File> {
    let handle = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(pipe),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            0,
            0,
            None,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

fn ring(pipe: &str) -> io::Result<()> {
    let deadline = Instant::now() + LONGEST_WAIT_FOR_THE_FIRST;
    let mut door = loop {
        match File::options().write(true).open(pipe) {
            Ok(door) => break door,
            Err(error) if Instant::now() < deadline && is_not_listening_yet(&error) => {
                std::thread::sleep(PAUSE_BETWEEN_KNOCKS);
            }
            Err(error) => return Err(error),
        }
    };
    let mut first = 0;
    if unsafe { GetNamedPipeServerProcessId(HANDLE(door.as_raw_handle()), &mut first) }.is_ok() {
        let _ = unsafe { AllowSetForegroundWindow(first) };
    }
    door.write_all(RING)
}

fn is_not_listening_yet(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
        || error.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32)
}
