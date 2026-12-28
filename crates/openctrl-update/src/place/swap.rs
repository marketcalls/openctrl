use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The two folders that were swapped.
#[derive(Debug)]
pub struct WayBack {
    installed: PathBuf,
    previous: PathBuf,
}

/// Hidden, because it stands in the folder with the person's apps for a moment.
pub fn work(place: &Path) -> PathBuf {
    place.with_file_name(".openctrl-update")
}

pub fn put_in(new: &Path, place: &Path, _work: &Path) -> io::Result<WayBack> {
    swap(new, place)?;
    Ok(WayBack {
        installed: place.into(),
        previous: new.into(),
    })
}

impl WayBack {
    pub fn go(&self) -> io::Result<()> {
        swap(&self.previous, &self.installed)
    }
}

fn swap(one: &Path, other: &Path) -> io::Result<()> {
    let one = CString::new(one.as_os_str().as_bytes())?;
    let other = CString::new(other.as_os_str().as_bytes())?;
    // SAFETY: both paths live until the call returns.
    match unsafe { libc::renamex_np(one.as_ptr(), other.as_ptr(), libc::RENAME_SWAP) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}
