//! Gives a finished file its name, and never one that something else has. It gets it in one step, so that not even a crash leaves an
//! empty file with the name of a real one.

use openctrl_core::private_file::{self, patiently};
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// More with the same name are a mistake.
pub(super) const MOST: usize = 1_000;
/// Many programs for Windows open no file whose whole path has 260 signs or more, and neither does its recycle bin take one. Some apps
/// put a file with a slightly longer name beside it. Other systems have no such limit.
const LONGEST: Option<usize> = if cfg!(windows) { Some(240) } else { None };

/// "Report.png", "Report (2).png" and so on, in the first place that is free. Gives back where it is.
pub(super) fn put(file: &Path, folder: &Path, name: &str, ending: &str) -> io::Result<PathBuf> {
    let name = match LONGEST {
        Some(longest) => short_enough(name, folder, ending, longest),
        None => name,
    };
    let dot = if ending.is_empty() { "" } else { "." };
    for number in 1..=MOST {
        let place = folder.join(match number {
            1 => format!("{name}{dot}{ending}"),
            number => format!("{name} ({number}){dot}{ending}"),
        });
        match moves(file, &place) {
            Err(why) if why.kind() == ErrorKind::AlreadyExists => {}
            done => return done.map(|()| place),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Says "already exists" if something has this name.
fn moves(file: &Path, place: &Path) -> io::Result<()> {
    match patiently(|| system::rename_to_free(file, place)) {
        Err(why) if why.kind() != ErrorKind::AlreadyExists => in_two_steps(file, place),
        done => done,
    }
}

/// For a disk that cannot do it in one, such as some on other computers. An empty file holds the name meanwhile.
fn in_two_steps(file: &Path, place: &Path) -> io::Result<()> {
    File::create_new(place)?;
    private_file::rename(file, place).inspect_err(|_| drop(fs::remove_file(place)))
}

/// The beginning of this name that still fits behind its folder. If the folder leaves no room for a name, nothing would help, and the
/// file gets the whole one.
fn short_enough<'a>(name: &'a str, folder: &Path, ending: &str, longest: usize) -> &'a str {
    const SHORTEST: usize = 16;
    /// Behind the name can stand a number.
    const MORE: usize = " (1000).".len() + "\\".len();
    let taken = signs(&folder.to_string_lossy()) + signs(ending) + MORE;
    let room = longest.saturating_sub(taken);
    if room < SHORTEST || signs(name) <= room {
        return name;
    }
    let mut length = 0;
    let end = name.char_indices().find(|(_, letter)| {
        length += letter.len_utf16();
        length > room
    });
    let end = end.map_or(name.len(), |(at, _)| at);
    name[..end].trim_end_matches(['.', ' '])
}

/// As Windows counts them.
fn signs(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(target_os = "macos")]
mod system {
    use std::ffi::CString;
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    pub fn rename_to_free(from: &Path, to: &Path) -> io::Result<()> {
        let from = CString::new(from.as_os_str().as_bytes())?;
        let to = CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: both paths live until the call returns.
        match unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

#[cfg(target_os = "windows")]
mod system {
    use std::io;
    use std::path::Path;
    use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
    use windows::core::HSTRING;

    pub fn rename_to_free(from: &Path, to: &Path) -> io::Result<()> {
        let (from, to) = (HSTRING::from(from), HSTRING::from(to));
        // SAFETY: both paths live until the call returns. Without a flag, it takes the place of nothing.
        let moved = unsafe { MoveFileExW(&from, &to, MOVE_FILE_FLAGS(0)) };
        // What the system says itself, because its error in the other form has another number.
        moved.map_err(|_| io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    use std::io::{self, ErrorKind};
    use std::path::Path;

    /// Comes with Linux.
    pub fn rename_to_free(_: &Path, _: &Path) -> io::Result<()> {
        Err(ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let name = format!("openctrl-test-{}-free-{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Folder(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn both_ways_take_the_place_of_nothing() {
        let folder = Folder::new("ways");
        let [file, place, taken] = ["file", "place", "taken"].map(|it| folder.0.join(it));
        for way in [moves, in_two_steps] {
            fs::write(&taken, b"theirs").unwrap();
            fs::write(&file, b"new").unwrap();
            let refused = way(&file, &taken).unwrap_err();
            assert_eq!(refused.kind(), ErrorKind::AlreadyExists);
            assert_eq!(fs::read(&taken).unwrap(), b"theirs");
            way(&file, &place).unwrap();
            assert_eq!(fs::read(&place).unwrap(), b"new");
            fs::remove_file(&place).unwrap();
            // Without a file, nothing stays behind.
            assert!(way(&file, &place).is_err());
            assert!(!place.exists());
        }
        fs::create_dir(folder.0.join("folder")).unwrap();
        fs::write(&file, b"new").unwrap();
        let refused = moves(&file, &folder.0.join("folder")).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::AlreadyExists);
    }

    /// On a Mac and on Windows, the usual disks can do it in one step.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn the_system_does_it_in_one_step() {
        let folder = Folder::new("one");
        let (file, place) = (folder.0.join("file"), folder.0.join("place"));
        fs::write(&file, b"new").unwrap();
        system::rename_to_free(&file, &place).unwrap();
        fs::write(&file, b"newer").unwrap();
        let refused = system::rename_to_free(&file, &place).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::AlreadyExists, "{refused:?}");
        assert_eq!(fs::read(&place).unwrap(), b"new");
    }

    #[test]
    fn a_name_is_as_long_as_its_folder_allows() {
        let long = "Water ".repeat(20);
        let long = long.trim();
        let folder = |length: usize| PathBuf::from("f".repeat(length));
        for (length, expected) in [(50, 119), (150, 77), (200, 27), (230, 119)] {
            let name = short_enough(long, &folder(length), "pptx", 240);
            assert!(long.starts_with(name) && !name.ends_with(' '), "{name}");
            assert_eq!(name.len(), expected, "{length}");
            if name != long {
                assert!(length + 1 + name.len() + " (1000).pptx".len() <= 240);
            }
        }
        // Signs that need two numbers stay whole.
        let name = "🌊".repeat(60);
        let short = short_enough(&name, &folder(171), "pptx", 240);
        assert_eq!(short.chars().count(), 28);
    }

    /// Programs there open no file with a longer path.
    #[cfg(target_os = "windows")]
    #[test]
    fn a_deep_folder_gets_a_file_that_every_program_can_open() {
        let folder = Folder::new("deep");
        let free = 200_usize.saturating_sub(signs(&folder.0.to_string_lossy()) + 1);
        let deep = folder.0.join("d".repeat(free.max(1)));
        fs::create_dir(&deep).unwrap();
        for _ in 0..2 {
            let file = folder.0.join("file");
            fs::write(&file, b"new").unwrap();
            let put = put(&file, &deep, &"Water ".repeat(20), "pptx").unwrap();
            println!("{} signs", signs(&put.to_string_lossy()));
            assert!(signs(&put.to_string_lossy()) < 260);
            assert_eq!(fs::read(put).unwrap(), b"new");
        }
    }
}
