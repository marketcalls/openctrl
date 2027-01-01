//! Files that only this person may read, and of which there is always a whole one.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

/// What a file is called that is not finished yet.
pub const UNFINISHED: &str = "new";

/// Writes a new file beside it and puts that in its place. Whoever reads meanwhile finds the old one or the new one, never half
/// of it. Two starts of openctrl can do this at the same time.
pub fn replace(file: &Path, bytes: &[u8]) -> io::Result<()> {
    make_folder(file.parent().unwrap_or(Path::new("")))?;
    replace_there(file, bytes)
}

/// The same, but only if its folder is there. So a folder that somebody deletes meanwhile does not come back with one file in it.
pub(crate) fn replace_there(file: &Path, bytes: &[u8]) -> io::Result<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let ending = format!("{}-{number}.{UNFINISHED}", std::process::id());
    let beside = file.with_extension(ending);
    let put = || {
        let mut new = only_for_the_person(&beside)?;
        new.write_all(bytes)?;
        to_disk(&new)?;
        drop(new);
        rename(&beside, file)
    };
    put().inspect_err(|_| drop(fs::remove_file(&beside)))
}

/// Waits until everything in this file would survive a pulled plug, as far as its disk can promise that.
pub fn to_disk(file: &File) -> io::Result<()> {
    secured(file.sync_all(), || Ok(()))
}

/// Whether the file is as safe as it can be there. `full` is what the system said to the strongest wish of this kind, and `usual`
/// asks for less. A folder on another computer often knows neither. Nothing is lost by that, because the file is complete.
pub fn secured(full: io::Result<()>, usual: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    match full {
        Err(why) if is_unknown(&why) => match usual() {
            Err(why) if !is_unknown(&why) => Err(why),
            _ => Ok(()),
        },
        full => full,
    }
}

/// The disk does not know what it was asked for. That is no fault of the file.
fn is_unknown(error: &io::Error) -> bool {
    const KINDS: [io::ErrorKind; 2] = [io::ErrorKind::Unsupported, io::ErrorKind::InvalidInput];
    // By the numbers of the system: "not for this kind of file", and on Windows "invalid function" and "not supported".
    let numbers: &[i32] = if cfg!(windows) { &[1, 50] } else { &[25] };
    let number = error.raw_os_error();
    KINDS.contains(&error.kind()) || number.is_some_and(|it| numbers.contains(&it))
}

/// Puts it in the place of the other one.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    patiently(|| fs::rename(from, to))
}

pub(crate) fn remove_file(file: &Path) -> io::Result<()> {
    patiently(|| fs::remove_file(file))
}

/// With everything in it.
pub(crate) fn remove_folder(folder: &Path) -> io::Result<()> {
    patiently(|| fs::remove_dir_all(folder))
}

/// On Windows a program that looks for viruses often holds a file for a moment right after it was written, and then this tries again
/// for a quarter of a second.
fn patiently(mut work: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    const AGAIN: u32 = 9;
    let mut left = AGAIN;
    loop {
        match work() {
            Err(why) if is_held(&why) && left > 0 => thread::sleep(Duration::from_millis(25)),
            done => return done,
        }
        left -= 1;
    }
}

/// Whether another program has the file open. Windows also says "access denied" then.
pub fn is_held(error: &io::Error) -> bool {
    const SHARING: i32 = 32;
    const LOCKED: i32 = 33;
    cfg!(windows)
        && (error.kind() == io::ErrorKind::PermissionDenied
            || [Some(SHARING), Some(LOCKED)].contains(&error.raw_os_error()))
}

/// With everything above it that is missing.
#[cfg(unix)]
pub fn make_folder(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    const ONLY_THEM: u32 = 0o700;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(ONLY_THEM)
        .create(folder)?;
    // One that was there already can be open to others.
    let rights = fs::metadata(folder)?.permissions();
    if rights.mode() & 0o077 != 0 {
        fs::set_permissions(folder, fs::Permissions::from_mode(ONLY_THEM))?;
    }
    Ok(())
}

/// On Windows the folder of a person is closed to others anyway.
#[cfg(not(unix))]
pub fn make_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)
}

#[cfg(unix)]
fn only_for_the_person(file: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = File::options();
    options.write(true).create_new(true).mode(0o600).open(file)
}

#[cfg(not(unix))]
fn only_for_the_person(file: &Path) -> io::Result<File> {
    File::create_new(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the system says it.
    fn cannot() -> Vec<io::Error> {
        let numbers: &[i32] = match () {
            () if cfg!(target_os = "macos") => &[22, 25, 45, 102],
            () if cfg!(windows) => &[1, 50, 87, 120],
            () => &[22, 25, 95],
        };
        numbers
            .iter()
            .map(|it| io::Error::from_raw_os_error(*it))
            .collect()
    }

    /// A folder on another computer often cannot do it. The file is complete nevertheless, and minutes of work went into it.
    #[test]
    fn a_disk_that_cannot_promise_anything_costs_nothing() {
        for why in cannot() {
            println!("{why}");
            let mut is_asked = false;
            let usual = || {
                is_asked = true;
                Ok(())
            };
            assert!(secured(Err(why), usual).is_ok() && is_asked);
        }
        for (one, other) in cannot().into_iter().zip(cannot()) {
            assert!(secured(Err(one), || Err(other)).is_ok());
        }
    }

    #[test]
    fn a_disk_that_fails_is_told() {
        let full = || io::Error::from(io::ErrorKind::StorageFull);
        let asks_less =
            || panic!("the system forgets what went wrong, and would say that all is well");
        assert!(secured(Err(full()), asks_less).is_err());
        for why in cannot() {
            assert!(secured(Err(why), || Err(full())).is_err());
        }
        assert!(secured(Ok(()), || panic!("there is no reason")).is_ok());
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let name = format!("openctrl-test-{}-private-{name}", std::process::id());
        std::env::temp_dir().join(name)
    }

    #[test]
    fn a_file_is_whole_and_nothing_stays_beside_it() {
        let folder = folder("whole");
        let file = folder.join("deep").join("one.json");
        for text in ["first", "", "a longer one than before"] {
            replace(&file, text.as_bytes()).unwrap();
            assert_eq!(fs::read(&file).unwrap(), text.as_bytes());
        }
        let count = fs::read_dir(file.parent().unwrap()).unwrap().count();
        assert_eq!(count, 1);
        // A folder is in the way, so the new one cannot get there.
        let taken = folder.join("taken.json");
        fs::create_dir_all(taken.join("inside")).unwrap();
        assert!(replace(&taken, b"new").is_err());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_may_look_into_it() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("rights");
        fs::create_dir_all(&folder).unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        let file = folder.join("one.json");
        replace(&file, b"words").unwrap();
        let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(rights(&file), 0o600);
        assert_eq!(rights(&folder), 0o700);
        fs::remove_dir_all(&folder).unwrap();
    }
}
