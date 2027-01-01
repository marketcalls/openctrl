//! The disk of a recording: how much room it has, and that what was recorded is really on it.

use crate::keep::to_disk;
use std::fs::File;
use std::io;
use std::path::Path;

/// In bytes, for this person. Nothing if nobody can tell.
#[cfg(unix)]
pub(super) fn room(folder: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;
    let folder = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut disk = MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: the text ends with a zero, and there is room for the whole answer.
    let is_known = unsafe { libc::statfs(folder.as_ptr(), disk.as_mut_ptr()) } == 0;
    // SAFETY: the system has filled it, and all zeros are a valid value too.
    let disk = unsafe { disk.assume_init() };
    is_known.then(|| disk.f_bavail.saturating_mul(u64::from(disk.f_bsize)))
}

#[cfg(windows)]
pub(super) fn room(folder: &Path) -> Option<u64> {
    use ::windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use ::windows::core::HSTRING;
    let mut free = 0;
    // SAFETY: the name ends with a zero, and the number lives until after the call.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// Waits until everything of this file that was written so far would survive a pulled plug. Somebody else may be writing it. It can
/// take longer than a picture is seen, so never on the thread that writes.
pub(super) fn secure(file: &Path) -> io::Result<()> {
    // Windows only does this for somebody who may write. Opening it changes nothing.
    to_disk(&File::options().write(true).open(file)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::tests::Folder;
    use std::io::Write;

    #[test]
    fn a_disk_has_room_and_a_missing_one_has_none() {
        let folder = Folder::new();
        assert!(room(&folder.file("")).is_some_and(|it| it > 0));
        assert_eq!(room(&folder.file("missing")), None);
    }

    #[test]
    fn a_file_that_somebody_writes_can_be_secured() {
        let folder = Folder::new();
        let file = folder.file("video");
        let mut writer = File::create_new(&file).unwrap();
        writer.write_all(b"one").unwrap();
        secure(&file).unwrap();
        writer.write_all(b" and two").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"one and two");
        assert!(secure(&folder.file("missing")).is_err());
    }
}
