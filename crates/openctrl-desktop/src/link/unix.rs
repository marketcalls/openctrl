//! The line on macOS and Linux: a socket that is a file in a folder of the person.

use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, mem};

pub struct Listener {
    socket: UnixListener,
    place: PathBuf,
}

pub struct Stream(UnixStream);

/// The file of the socket. Its path has to be short, because the system allows only about 100 letters.
#[derive(Clone, Debug)]
pub struct Place(PathBuf);

impl Place {
    pub fn usual() -> io::Result<Place> {
        let home = std::env::home_dir().ok_or(io::ErrorKind::NotFound)?;
        Ok(Place(if cfg!(target_os = "macos") {
            home.join("Library/Application Support/openctrl/agents.sock")
        } else {
            home.join(".local/share/openctrl/agents.sock")
        }))
    }

    pub fn for_test(name: &str) -> io::Result<Place> {
        let folder = std::env::temp_dir().join("openctrl-link");
        Ok(Place(folder.join(format!("{name}.sock"))))
    }
}

/// Nobody else may even look into the folder, so nobody else can reach the socket.
fn make_private(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(0o700).create(folder)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
}

impl Listener {
    pub fn open(place: &Place) -> io::Result<Listener> {
        let place = place.0.clone();
        make_private(place.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let socket = match UnixListener::bind(&place) {
            Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                if UnixStream::connect(&place).is_ok() {
                    return Err(error);
                }
                // Left behind by an app that did not end properly. Nobody answers there.
                fs::remove_file(&place)?;
                UnixListener::bind(&place)?
            }
            socket => socket?,
        };
        fs::set_permissions(&place, fs::Permissions::from_mode(0o600))?;
        Ok(Listener { socket, place })
    }

    pub fn accept(&self) -> io::Result<Stream> {
        loop {
            let (stream, _) = self.socket.accept()?;
            // The folder keeps others out already. This also holds if its rights were changed by hand.
            if user(&stream)? == own_user() {
                return Ok(Stream(stream));
            }
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.place);
    }
}

pub fn call(place: &Place) -> io::Result<Stream> {
    let stream = UnixStream::connect(&place.0)?;
    if user(&stream)? != own_user() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(Stream(stream))
}

fn own_user() -> libc::uid_t {
    // SAFETY: takes nothing and cannot fail.
    unsafe { libc::geteuid() }
}

#[cfg(target_os = "macos")]
fn user(stream: &UnixStream) -> io::Result<libc::uid_t> {
    let (mut user, mut group) = (0, 0);
    // SAFETY: the socket is open, and both numbers live until the call returns.
    match unsafe { libc::getpeereid(stream.as_raw_fd(), &mut user, &mut group) } {
        0 => Ok(user),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(target_os = "linux")]
fn user(stream: &UnixStream) -> io::Result<libc::uid_t> {
    let peer: libc::ucred = option(stream, libc::SOL_SOCKET, libc::SO_PEERCRED)?;
    Ok(peer.uid)
}

/// Reads an option of the socket. `T` has to be the plain C type that the option is made of.
fn option<T: Copy>(stream: &UnixStream, level: i32, name: i32) -> io::Result<T> {
    let mut value = mem::MaybeUninit::<T>::zeroed();
    let mut size = size_of::<T>() as libc::socklen_t;
    // SAFETY: the system writes at most `size` bytes. Zero is a valid value of the numbers these options consist of.
    unsafe {
        let value_at = value.as_mut_ptr().cast();
        match libc::getsockopt(stream.as_raw_fd(), level, name, value_at, &mut size) {
            0 => Ok(value.assume_init()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Stream {
    #[cfg(target_os = "macos")]
    pub fn process(&self) -> Option<u32> {
        let id: libc::pid_t = option(&self.0, libc::SOL_LOCAL, libc::LOCAL_PEERPID).ok()?;
        u32::try_from(id).ok()
    }

    #[cfg(target_os = "linux")]
    pub fn process(&self) -> Option<u32> {
        let peer: libc::ucred = option(&self.0, libc::SOL_SOCKET, libc::SO_PEERCRED).ok()?;
        u32::try_from(peer.pid).ok()
    }

    /// Every app may come to the front by itself here.
    pub fn let_it_come_to_the_front(&self) {}

    pub fn is_ready(&self, limit: Duration) -> io::Result<bool> {
        let since = Instant::now();
        loop {
            // Rounded up, or the last part of a millisecond would be spent asking again and again.
            let left = limit
                .saturating_sub(since.elapsed())
                .as_nanos()
                .div_ceil(1_000_000);
            let mut ask = libc::pollfd {
                fd: self.0.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one entry, which lives until the call returns.
            match unsafe { libc::poll(&raw mut ask, 1, left.try_into().unwrap_or(i32::MAX)) } {
                0 if since.elapsed() >= limit => return Ok(false),
                0 => {}
                1.. => return Ok(true),
                _ => match io::Error::last_os_error() {
                    error if error.kind() == io::ErrorKind::Interrupted => {}
                    error => return Err(error),
                },
            }
        }
    }

    pub fn is_gone(&self) -> bool {
        let mut byte = 0u8;
        let flags = libc::MSG_PEEK | libc::MSG_DONTWAIT;
        // SAFETY: looks at one byte and leaves it there.
        let seen = unsafe { libc::recv(self.0.as_raw_fd(), (&raw mut byte).cast(), 1, flags) };
        match seen {
            0 => true,
            1.. => false,
            _ => io::Error::last_os_error().kind() != io::ErrorKind::WouldBlock,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.0.read(bytes)
    }
}

impl Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_person_can_open_it() {
        let listener = Listener::open(&Place::for_test("mode").unwrap()).unwrap();
        let mode =
            |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&listener.place), 0o600);
        assert_eq!(mode(listener.place.parent().unwrap()), 0o700);
    }

    #[test]
    fn a_socket_that_a_crash_left_behind_is_no_obstacle() {
        let same = Place::for_test("crash").unwrap();
        let left = Listener::open(&same).unwrap();
        let place = left.place.clone();
        // A second name for the file keeps it when its app ends.
        fs::hard_link(&place, place.with_extension("kept")).unwrap();
        drop(left);
        fs::rename(place.with_extension("kept"), &place).unwrap();
        drop(Listener::open(&same).unwrap());
        assert!(!place.exists());
    }
}
