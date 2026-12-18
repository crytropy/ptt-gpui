use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, HLOCAL,
    INVALID_HANDLE_VALUE, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HSTRING, PWSTR};

use super::Claim;

const LONGEST_WAIT_FOR_THE_FIRST: Duration = Duration::from_secs(5);
const PAUSE_BETWEEN_KNOCKS: Duration = Duration::from_millis(20);
const LONGEST_PATH: usize = 32_768;
const RING: &[u8] = b"\x07";

pub struct Doorbell {
    _claimed: OwnedHandle,
    pipe: File,
}

pub struct Names {
    pub mutex: String,
    pub pipe: String,
}

pub fn names_of(name: &str) -> io::Result<Names> {
    let user = user_of(unsafe { GetCurrentProcess() })?;
    let mut session = 0;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }?;
    Ok(Names {
        mutex: format!(r"Local\{name}-{user}"),
        pipe: format!(r"\\.\pipe\{name}-{user}-session-{session}"),
    })
}

pub fn claim(name: &str) -> io::Result<Claim> {
    let names = names_of(name)?;
    let only_me = OnlyMe::new()?;
    let mutex = unsafe {
        CreateMutexW(
            Some(&only_me.attributes()),
            false,
            &HSTRING::from(names.mutex),
        )
    }?;
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let mutex = unsafe { OwnedHandle::from_raw_handle(mutex.0) };
    if already_exists {
        drop(mutex);
        ring(&names.pipe)?;
        return Ok(Claim::AlreadyRunning);
    }
    Ok(Claim::First(Doorbell {
        _claimed: mutex,
        pipe: listen(&names.pipe, &only_me)?,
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

struct OnlyMe(PSECURITY_DESCRIPTOR);

impl OnlyMe {
    fn new() -> io::Result<Self> {
        let user = user_of(unsafe { GetCurrentProcess() })?;
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(format!("D:P(A;;GA;;;{user})")),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }?;
        Ok(Self(descriptor))
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for OnlyMe {
    fn drop(&mut self) {
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

fn listen(pipe: &str, only_me: &OnlyMe) -> io::Result<File> {
    let handle = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(pipe),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            0,
            0,
            Some(&only_me.attributes()),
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
    unsafe { GetNamedPipeServerProcessId(HANDLE(door.as_raw_handle()), &mut first) }?;
    if !is_this_program_for_this_user(first)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "another program holds the door",
        ));
    }
    let _ = unsafe { AllowSetForegroundWindow(first) };
    door.write_all(RING)
}

fn is_not_listening_yet(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
        || error.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32)
}

fn is_this_program_for_this_user(process: u32) -> io::Result<bool> {
    let other = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) }?;
    let other = unsafe { OwnedHandle::from_raw_handle(other.0) };
    let other = HANDLE(other.as_raw_handle());
    let this = unsafe { GetCurrentProcess() };
    Ok(user_of(other)? == user_of(this)? && program_of(other)? == program_of(this)?)
}

fn user_of(process: HANDLE) -> io::Result<String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }?;
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let token = HANDLE(token.as_raw_handle());
    let mut length = 0;
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut length) };
    let mut buffer = vec![0u64; (length as usize).div_ceil(size_of::<u64>())];
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        )
    }?;
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }?;
    let sid = unsafe { text.to_string() };
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    sid.map_err(io::Error::other)
}

fn program_of(process: HANDLE) -> io::Result<String> {
    let mut path = vec![0u16; LONGEST_PATH];
    let mut length = path.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        )
    }?;
    Ok(String::from_utf16_lossy(&path[..length as usize]).to_lowercase())
}
