//! The line on Windows: a named pipe that only this person may open.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE,
    HLOCAL, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE,
    OPEN_EXISTING, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT, PeekNamedPipe, WaitNamedPipeW,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HSTRING, PWSTR};

const BUFFER: u32 = 64 * 1024;
/// How long a caller waits while the app answers another one.
const BUSY_LIMIT: u32 = 2_000;
const LOOK_AGAIN: Duration = Duration::from_millis(5);

pub struct Listener {
    name: HSTRING,
    person: String,
    /// The end that the next caller gets. There is always one, so no other program can take the name.
    next: Mutex<OwnedHandle>,
}

pub struct Stream {
    pipe: File,
    is_app: bool,
}

/// The name of the pipe. Every person has their own, because all people on a computer share these names.
#[derive(Clone, Debug)]
pub struct Place(String);

impl Place {
    pub fn usual() -> io::Result<Place> {
        Ok(Place("agents".into()))
    }

    pub fn for_test(name: &str) -> io::Result<Place> {
        Ok(Place(format!("test-{name}")))
    }

    fn pipe(&self, person: &str) -> HSTRING {
        HSTRING::from(format!(r"\\.\pipe\openctrl-{person}-{}", self.0))
    }
}

impl Listener {
    pub fn open(place: &Place) -> io::Result<Listener> {
        // SAFETY: takes nothing and cannot fail.
        let person = person(unsafe { GetCurrentProcessId() })?;
        let name = place.pipe(&person);
        let next = Mutex::new(new_end(&name, &person, FILE_FLAG_FIRST_PIPE_INSTANCE)?);
        Ok(Listener { name, person, next })
    }

    pub fn accept(&self) -> io::Result<Stream> {
        let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
        let pipe = HANDLE(next.as_raw_handle());
        // SAFETY: the pipe stays open until the call returns.
        match unsafe { ConnectNamedPipe(pipe, None) } {
            Err(error) if error.code() != ERROR_PIPE_CONNECTED.to_hresult() => {
                return Err(error.into());
            }
            _ => {}
        }
        let after = new_end(&self.name, &self.person, FILE_FLAGS_AND_ATTRIBUTES(0))?;
        Ok(Stream {
            pipe: std::mem::replace(&mut *next, after).into(),
            is_app: true,
        })
    }
}

fn new_end(
    name: &HSTRING,
    person: &str,
    first: FILE_FLAGS_AND_ATTRIBUTES,
) -> io::Result<OwnedHandle> {
    // Nobody but this person has any right to it.
    let rights = HSTRING::from(format!("D:P(A;;GA;;;{person})"));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the system allocates the descriptor. It is used only by the call below and then given back once.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &rights,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let pipe = CreateNamedPipeW(
            name,
            PIPE_ACCESS_DUPLEX | first,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            Some(&security),
        );
        let failed = io::Error::last_os_error();
        LocalFree(Some(HLOCAL(descriptor.0)));
        if pipe.is_invalid() {
            return Err(failed);
        }
        Ok(OwnedHandle::from_raw_handle(pipe.0))
    }
}

pub fn call(place: &Place) -> io::Result<Stream> {
    // SAFETY: takes nothing and cannot fail.
    let me = person(unsafe { GetCurrentProcessId() })?;
    let name = place.pipe(&me);
    let open = || {
        // SAFETY: the name lives until the call returns. The other side may ask who calls, but not act in their name.
        unsafe {
            CreateFileW(
                &name,
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        }
    };
    let pipe = loop {
        match open() {
            Ok(pipe) => break pipe,
            Err(error) if error.code() == ERROR_PIPE_BUSY.to_hresult() => {
                // SAFETY: the name lives until the call returns.
                unsafe { WaitNamedPipeW(&name, BUSY_LIMIT).ok()? };
            }
            Err(error) => return Err(error.into()),
        }
    };
    // SAFETY: the handle is new and has no other owner.
    let pipe = File::from(unsafe { OwnedHandle::from_raw_handle(pipe.0) });
    let stream = Stream {
        pipe,
        is_app: false,
    };
    // Another person could have taken the name first, and would then read everything.
    let app = stream.process().ok_or(io::ErrorKind::NotConnected)?;
    if person(app)? != me {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(stream)
}

/// Who runs this process, as the system writes it: `S-1-5-21-…`.
fn person(process: u32) -> io::Result<String> {
    // SAFETY: every handle is closed once. The buffer is large and aligned enough for what the system says it needs, and the text
    // that the system allocates is given back once.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)?;
        let mut token = HANDLE::default();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token);
        let _ = CloseHandle(process);
        opened?;
        let mut size = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size); // only asks for the size
        let mut buffer = vec![0u64; (size as usize).div_ceil(8).max(1)];
        let read = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size,
            &mut size,
        );
        let _ = CloseHandle(token);
        read?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text)?;
        let person = text.to_string().map_err(|_| io::ErrorKind::InvalidData);
        LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(person?)
    }
}

impl Stream {
    fn handle(&self) -> HANDLE {
        HANDLE(self.pipe.as_raw_handle())
    }

    pub fn process(&self) -> Option<u32> {
        let mut id = 0;
        // SAFETY: the pipe is open, and the number lives until the call returns.
        let asked = unsafe {
            if self.is_app {
                GetNamedPipeClientProcessId(self.handle(), &mut id)
            } else {
                GetNamedPipeServerProcessId(self.handle(), &mut id)
            }
        };
        asked.ok()?;
        Some(id)
    }

    pub fn let_it_come_to_the_front(&self) {
        if let Some(process) = self.process() {
            // SAFETY: takes a number, also of a process that is gone.
            let _ = unsafe { AllowSetForegroundWindow(process) };
        }
    }

    /// The system has no way to wait for this without taking the text out, so this looks again and again.
    pub fn is_ready(&self, limit: Duration) -> io::Result<bool> {
        let since = Instant::now();
        loop {
            let mut waiting = 0;
            // SAFETY: the pipe is open, and the number lives until the call returns.
            let seen =
                unsafe { PeekNamedPipe(self.handle(), None, 0, None, Some(&mut waiting), None) };
            if seen.is_err() || waiting > 0 {
                return Ok(true);
            }
            let left = limit.saturating_sub(since.elapsed());
            if left.is_zero() {
                return Ok(false);
            }
            thread::sleep(left.min(LOOK_AGAIN));
        }
    }

    pub fn is_gone(&self) -> bool {
        // SAFETY: the pipe is open. Only asks, and takes nothing out.
        unsafe { PeekNamedPipe(self.handle(), None, 0, None, None, None).is_err() }
    }
}

impl Read for Stream {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.pipe.read(bytes)
    }
}

impl Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pipe.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(()) // nothing is held back, and the system's own flush would wait until everything was read
    }
}
