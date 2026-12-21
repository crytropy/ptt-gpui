use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_NO_DATA,
    ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, HLOCAL, INVALID_HANDLE_VALUE,
    LocalFree, WIN32_ERROR,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_ANONYMOUS,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, PeekNamedPipe,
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
const LONGEST_SILENCE: Duration = Duration::from_secs(1);
const PAUSE_BETWEEN_KNOCKS: Duration = Duration::from_millis(20);
const LONGEST_PATH: usize = 32_768;
const ROOM_FOR_UNREAD_BYTES: u32 = 64;
const RING: &[u8] = b"\x07";
const CAME_FORWARD: &[u8] = b"\x06";

pub struct Doorbell {
    pipe: File,
    _claimed: OwnedHandle,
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
    let deadline = Instant::now() + LONGEST_WAIT_FOR_THE_FIRST;
    loop {
        let reason = match try_to_claim(&names, &only_me, deadline) {
            Ok(claim) => return Ok(claim),
            Err(Failure::GiveUp(error)) => return Err(error),
            Err(Failure::TryAgain(reason)) => reason,
        };
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("the first neither came forward nor ended: {reason}"),
            ));
        }
        sleep(PAUSE_BETWEEN_KNOCKS);
    }
}

enum Failure {
    TryAgain(io::Error),
    GiveUp(io::Error),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::GiveUp(error)
    }
}

fn try_to_claim(names: &Names, only_me: &OnlyMe, deadline: Instant) -> Result<Claim, Failure> {
    let Some(claimed) = take_mutex(&names.mutex, only_me)? else {
        ring(&names.pipe, deadline)?;
        return Ok(Claim::AlreadyRunning);
    };
    match listen(&names.pipe, only_me) {
        Ok(pipe) => Ok(Claim::First(Doorbell {
            pipe,
            _claimed: claimed,
        })),
        Err(error) if is_one_of(&error, &[ERROR_PIPE_BUSY, ERROR_ACCESS_DENIED]) => {
            let _an_old_first_still_closing = reach_the_first(&names.pipe)?;
            Err(Failure::TryAgain(error))
        }
        Err(error) => Err(error.into()),
    }
}

fn take_mutex(name: &str, only_me: &OnlyMe) -> io::Result<Option<OwnedHandle>> {
    let name = HSTRING::from(name);
    let mutex = unsafe { CreateMutexW(Some(&only_me.attributes()), false, &name) };
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let mutex = unsafe { OwnedHandle::from_raw_handle(mutex?.0) };
    Ok((!already_exists).then_some(mutex))
}

impl Doorbell {
    pub fn wait_for_ring(&self, come_forward: impl FnOnce() -> bool) -> io::Result<()> {
        self.hear_a_ring()?;
        if come_forward() {
            let _ = (&self.pipe).write_all(CAME_FORWARD);
            let _until_the_caller_hangs_up =
                wait_for_bytes(&self.pipe, Instant::now() + LONGEST_SILENCE);
        }
        unsafe { DisconnectNamedPipe(HANDLE(self.pipe.as_raw_handle())) }?;
        Ok(())
    }

    fn hear_a_ring(&self) -> io::Result<()> {
        let pipe = HANDLE(self.pipe.as_raw_handle());
        loop {
            match unsafe { ConnectNamedPipe(pipe, None) } {
                Err(error) if error.code() == ERROR_NO_DATA.to_hresult() => {
                    unsafe { DisconnectNamedPipe(pipe) }?;
                    continue;
                }
                Err(error) if error.code() != ERROR_PIPE_CONNECTED.to_hresult() => {
                    return Err(error.into());
                }
                _ => {}
            }
            let rang = matches!(
                wait_for_bytes(&self.pipe, Instant::now() + LONGEST_SILENCE),
                Waited::Arrived
            ) && (&self.pipe).read(&mut [0; RING.len()]).is_ok();
            if rang {
                return Ok(());
            }
            unsafe { DisconnectNamedPipe(pipe) }?;
        }
    }
}

enum Waited {
    Arrived,
    HungUp,
    TimedOut,
}

fn wait_for_bytes(pipe: &File, deadline: Instant) -> Waited {
    let handle = HANDLE(pipe.as_raw_handle());
    loop {
        let mut available = 0;
        if unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut available), None) }.is_err() {
            return Waited::HungUp;
        }
        if available > 0 {
            return Waited::Arrived;
        }
        if Instant::now() >= deadline {
            return Waited::TimedOut;
        }
        sleep(PAUSE_BETWEEN_KNOCKS);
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
    let pipe = HSTRING::from(pipe);
    let handle = unsafe {
        CreateNamedPipeW(
            &pipe,
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            ROOM_FOR_UNREAD_BYTES,
            ROOM_FOR_UNREAD_BYTES,
            0,
            Some(&only_me.attributes()),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

fn ring(pipe: &str, deadline: Instant) -> Result<(), Failure> {
    let (mut door, first_process) = reach_the_first(pipe)?;
    let _ = unsafe { AllowSetForegroundWindow(first_process) };
    door.write_all(RING).map_err(Failure::TryAgain)?;
    let mut answer = [0; CAME_FORWARD.len()];
    let came_forward = matches!(wait_for_bytes(&door, deadline), Waited::Arrived)
        && door.read_exact(&mut answer).is_ok()
        && answer == CAME_FORWARD;
    if came_forward {
        Ok(())
    } else {
        Err(Failure::TryAgain(io::Error::other(
            "it did not answer the ring",
        )))
    }
}

fn reach_the_first(pipe: &str) -> Result<(File, u32), Failure> {
    let door = File::options()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_ANONYMOUS.0)
        .open(pipe)
        .map_err(|error| {
            if is_one_of(&error, &[ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY]) {
                Failure::TryAgain(error)
            } else {
                Failure::GiveUp(error)
            }
        })?;
    let mut first_process = 0;
    unsafe { GetNamedPipeServerProcessId(HANDLE(door.as_raw_handle()), &mut first_process) }
        .map_err(|error| Failure::TryAgain(error.into()))?;
    if is_this_program_for_this_user(first_process).map_err(Failure::TryAgain)? {
        Ok((door, first_process))
    } else {
        Err(Failure::GiveUp(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "another program holds the door",
        )))
    }
}

fn is_one_of(error: &io::Error, expected: &[WIN32_ERROR]) -> bool {
    expected
        .iter()
        .any(|expected| error.raw_os_error() == Some(expected.0 as i32))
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
