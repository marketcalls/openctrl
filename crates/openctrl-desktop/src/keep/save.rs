//! Writes a file so that there is never half of one, and never in the place of another one unless the person said so.

use super::free;
use openctrl_core::private_file::{self, secured};
use openctrl_core::screen::visible;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// Under this name, in the first place that is free, see [`free::put`]. Gives back where it is.
pub(crate) fn put_new(
    folder: &Path,
    name: &str,
    ending: &str,
    bytes: &[u8],
) -> io::Result<PathBuf> {
    Beside::write(folder, bytes)?.put_new(name, ending)
}

/// In the place of this file, if `may` still says so as soon as the new one is written. It is asked again before every try, because
/// another app can hold the file for a while and write into it. Otherwise, or if it holds it for longer, the new one comes beside it
/// under this name. Gives back where it is.
pub(crate) fn put_over(
    file: &Path,
    name: &str,
    bytes: &[u8],
    mut may: impl FnMut() -> bool,
) -> io::Result<PathBuf> {
    let (folder, called, ending) = parts(file).ok_or(ErrorKind::InvalidFilename)?;
    let beside = Beside::write(folder, bytes)?;
    if beside.takes_the_place_of(&format!("{called}.{ending}"), &mut may)? {
        return Ok(file.into());
    }
    beside.put_new(name, ending)
}

/// Moves a file to where it was. If something else is there now, it gets another name.
pub(super) fn put_back(file: &Path, to: &Path) -> io::Result<PathBuf> {
    fs::metadata(file)?;
    let (folder, name, ending) = parts(to).ok_or(ErrorKind::InvalidFilename)?;
    free::put(file, folder, name, ending)
}

/// The same with a copy of it, which can lie on another disk and stays where it is.
pub(super) fn copy_back(copy: &Path, to: &Path) -> io::Result<PathBuf> {
    let (folder, name, ending) = parts(to).ok_or(ErrorKind::InvalidFilename)?;
    Beside::copy(folder, copy)?.put_new(name, ending)
}

/// Moves a folder to where it was, if nothing else is there now.
pub(super) fn put_folder_back(folder: &Path, to: &Path) -> io::Result<PathBuf> {
    // A system can put a folder in the place of an empty one.
    if fs::symlink_metadata(to).is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    private_file::rename(folder, to).map(|()| to.into())
}

fn parts(file: &Path) -> Option<(&Path, &str, &str)> {
    let ending = file.extension().map_or(Some(""), |it| it.to_str())?;
    Some((file.parent()?, file.file_stem()?.to_str()?, ending))
}

/// A file with a name that nobody looks for, in the folder where it will get its real one. So nobody finds half of it, and it never
/// has to go from one disk to another. It is gone afterwards, whatever happens.
pub(crate) struct Beside {
    folder: PathBuf,
    path: PathBuf,
}

const FIRST: &str = ".openctrl-";
const LAST: &str = ".part";
/// Nobody writes a file for so long. One that is older was left by a crash.
const OLD: Duration = Duration::from_secs(24 * 3_600);

impl Beside {
    /// With nothing in it yet. What a crash left here long ago goes now.
    fn begin(folder: &Path) -> io::Result<(Beside, File)> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        sweep(folder);
        for _ in 0..free::MOST {
            let number = COUNT.fetch_add(1, Ordering::Relaxed);
            let path = folder.join(format!("{FIRST}{}-{number}{LAST}", std::process::id()));
            match File::create_new(&path) {
                // A crash left it a moment ago, or another computer writes it into this folder now. So it stays.
                Err(why) if why.kind() == ErrorKind::AlreadyExists => {}
                file => {
                    let folder = folder.into();
                    return file.map(|file| (Beside { folder, path }, file));
                }
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// Nothing is there yet, but it can be written.
    pub(super) fn empty(folder: &Path) -> io::Result<Beside> {
        let (beside, file) = Beside::begin(folder)?;
        drop(file);
        fs::remove_file(&beside.path)?;
        Ok(beside)
    }

    fn copy(folder: &Path, file: &Path) -> io::Result<Beside> {
        let beside = Beside::empty(folder)?;
        fs::copy(file, &beside.path)?;
        Ok(beside)
    }

    pub(super) fn write(folder: &Path, bytes: &[u8]) -> io::Result<Beside> {
        let (beside, mut file) = Beside::begin(folder)?;
        file.write_all(bytes)?;
        to_disk(&file)?;
        Ok(beside)
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Where it is to be written.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// In the first place that is free.
    pub(super) fn put_new(self, name: &str, ending: &str) -> io::Result<PathBuf> {
        free::put(&self.path, &self.folder, name, ending)
    }

    /// In the place of the file that has this name. Says so if that one is open in another app or protected: then it stays, and the
    /// new one gets another name.
    pub(super) fn put_over(self, name: &str, ending: &str) -> io::Result<(PathBuf, bool)> {
        let called = format!("{name}.{ending}");
        if self.takes_the_place_of(&called, &mut || true)? {
            return Ok((self.folder.join(called), false));
        }
        let is_kept = self.folder.join(called).exists();
        self.put_new(name, ending).map(|file| (file, is_kept))
    }

    /// Of the file that is called like this. Not if there is none, if another app holds it, if it is protected, or if `may` does not
    /// say so.
    fn takes_the_place_of(&self, called: &str, may: &mut dyn FnMut() -> bool) -> io::Result<bool> {
        let file = self.folder.join(called);
        if !file.is_file() {
            return Ok(false);
        }
        let rename = || fs::rename(&self.path, &file);
        match if_allowed(may, private_file::is_held, rename) {
            Ok(done) => Ok(done),
            Err(why)
                if why.kind() == ErrorKind::PermissionDenied || private_file::is_held(&why) =>
            {
                Ok(false)
            }
            Err(why) => Err(why),
        }
    }
}

/// Tries it again as long as somebody holds the file, and asks before every try. Says whether it was done.
fn if_allowed(
    may: &mut dyn FnMut() -> bool,
    is_held: impl Fn(&io::Error) -> bool,
    mut work: impl FnMut() -> io::Result<()>,
) -> io::Result<bool> {
    private_file::again_while(is_held, || match may() {
        true => work().map(|()| true),
        false => Ok(false),
    })
}

/// Waits until everything in this file would survive a pulled plug, as far as its disk can promise that.
pub(crate) fn to_disk(file: &File) -> io::Result<()> {
    secured(file.sync_all(), || hand_over(file))
}

/// Gives it to the disk, which may still keep it in its own memory. A Mac knows that as something else than the full promise.
#[cfg(unix)]
fn hand_over(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: the file is open until after the call.
    match unsafe { libc::fsync(file.as_raw_fd()) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Windows has only the one.
#[cfg(not(unix))]
fn hand_over(_: &File) -> io::Result<()> {
    Ok(())
}

fn is_half(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    name.starts_with(FIRST) && name.ends_with(LAST)
}

/// For one that nobody writes any more. If it is not there, all is well, and a file that is not one of these stays.
pub(crate) fn take_half_away(file: &Path) -> io::Result<()> {
    match is_half(file).then(|| fs::remove_file(file)) {
        Some(Err(why)) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// Deletes what a crash left in this folder. Half of a long video can be large, and nobody would ever find it.
fn sweep(folder: &Path) {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    for file in files {
        let age = || file.metadata().ok()?.modified().ok()?.elapsed().ok();
        if is_half(&file.path()) && age().is_some_and(|it| it > OLD) {
            let _ = fs::remove_file(file.path()); // the next time then
        }
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        // It is there only if it did not get into its place.
        let _ = fs::remove_file(&self.path);
    }
}

/// A name that every system takes, and that leads into no other folder. Whoever made the name may have taken it from the screen.
pub(super) fn name_for(wish: &str, ending: &str) -> String {
    const MOST_LETTERS: usize = 100;
    /// Some disks count bytes, and no more than 255.
    const MOST_BYTES: usize = 200;
    let wish = visible(wish);
    let has_ending = |it: &str| {
        let at = it.len().checked_sub(ending.len() + 1);
        at.filter(|at| it.is_char_boundary(*at) && it[*at..].starts_with('.'))
            .filter(|at| it[at + 1..].eq_ignore_ascii_case(ending))
    };
    let wish = has_ending(&wish).map_or(wish.as_str(), |at| &wish[..at]);
    let fits = |c: char| match c {
        '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
        c if c.is_control() => ' ',
        c => c,
    };
    let clean: String = wish.chars().map(fits).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut name = String::new();
    for c in clean
        .trim_start_matches(['.', ' '])
        .chars()
        .take(MOST_LETTERS)
    {
        if name.len() + c.len_utf8() > MOST_BYTES {
            break;
        }
        name.push(c);
    }
    let name = name.trim_end_matches(['.', ' ']);
    match name {
        "" => "Picture".into(),
        name if is_device(name) => format!("{name} picture"),
        name => name.into(),
    }
}

/// On Windows these lead to a device, whatever comes behind a dot.
fn is_device(name: &str) -> bool {
    let name = name.split('.').next().unwrap_or(name).trim().to_lowercase();
    let numbered = |of: &str| {
        let number = name.strip_prefix(of);
        number.is_some_and(|it| it.chars().count() == 1 && it != "0")
    };
    ["con", "prn", "aux", "nul"].contains(&name.as_str()) || numbered("com") || numbered("lpt")
}

/// Why it is not there, and what the person can say now. They cannot name a folder, so every sentence here is one that works: a second
/// try, a name, or the clipboard.
pub(super) fn in_words(why: &io::Error, folder: &str) -> String {
    use ErrorKind::*;
    match why.kind() {
        StorageFull | QuotaExceeded | FileTooLarge => format!(
            "There is no room for it in {folder}. It is still here.\nDelete something that you do not need and say “save it” again, or \
             say “copy it”."
        ),
        PermissionDenied => not_allowed(folder, cfg!(windows)),
        ReadOnlyFilesystem => format!(
            "Nothing can be saved in {folder}, because it can only be read. It is still here.\nSay “copy it”, and paste it where you \
             need it."
        ),
        NotFound | NotADirectory => format!(
            "The folder {folder} is not there any more. It is still here.\nBring the folder back and say “save it” again, or say “copy \
             it”."
        ),
        InvalidFilename => {
            "This name does not work for a file.\nSay “save it as” and another name.".into()
        }
        AlreadyExists => format!(
            "There are too many with this name in {folder}.\nSay “save it as” and another name."
        ),
        _ => format!(
            "{folder} did not take it. It is still here.\nSay “save it” to try again, or “copy it”."
        ),
    }
}

/// Windows has no setting for this, but its protection against ransomware keeps programs out of some folders.
fn not_allowed(folder: &str, on_windows: bool) -> String {
    let allow = match on_windows {
        true => "If “Controlled folder access” is on in Windows Security, allow openctrl there",
        false => "Allow openctrl to use this folder in the privacy settings of the system",
    };
    format!(
        "I may not write into {folder}. It is still here.\n{allow} and say “save it” again, or say “copy it”."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::{editor, film};
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    use std::sync::atomic::AtomicBool;
    use std::thread;
    use std::time::SystemTime;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let name = format!("openctrl-test-{}-keep-{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Folder(folder)
        }

        /// The names of all files, also the hidden ones.
        fn names(&self) -> Vec<String> {
            let files = fs::read_dir(&self.0).unwrap().flatten();
            let mut names: Vec<_> = files
                .map(|it| it.file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_one_never_takes_the_place_of_another() {
        let folder = Folder::new("new");
        for (bytes, name) in [
            (&b"one"[..], "Report.png"),
            (b"two", "Report (2).png"),
            (b"", "Report (3).png"),
        ] {
            let file = put_new(&folder.0, "Report", "png", bytes).unwrap();
            assert_eq!(file, folder.0.join(name));
            assert_eq!(fs::read(file).unwrap(), bytes);
        }
        assert_eq!(folder.names().len(), 3, "nothing stays beside them");
    }

    /// As a disk asks for it that does not know the full promise.
    #[test]
    fn a_file_can_be_handed_over_while_somebody_writes_it() {
        let folder = Folder::new("handed");
        let mut file = File::create_new(folder.0.join("video")).unwrap();
        file.write_all(b"one").unwrap();
        hand_over(&file).unwrap();
        to_disk(&file).unwrap();
    }

    /// Say where a folder of another computer is, one that this one may write to: `OPENCTRL_SHARED=/Volumes/...`.
    #[test]
    #[ignore = "needs a folder on another computer"]
    fn a_folder_on_another_computer_takes_a_file() {
        let Some(shared) = std::env::var_os("OPENCTRL_SHARED") else {
            println!("NOT TRIED: OPENCTRL_SHARED names no folder");
            return;
        };
        let bytes = vec![7; 20 << 20];
        let file = put_new(Path::new(&shared), "openctrl test", "bin", &bytes).unwrap();
        let full = File::options().write(true).open(&file).unwrap().sync_all();
        let found = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        println!("the full promise: {full:?}");
        assert!(found == bytes, "something is missing");
    }

    #[test]
    fn many_at_the_same_time_all_get_a_place() {
        let folder = Folder::new("many");
        thread::scope(|scope| {
            for number in 0..8_u8 {
                let folder = &folder.0;
                scope.spawn(move || put_new(folder, "Same", "png", &[number; 500]).unwrap());
            }
        });
        let mut all: Vec<_> = folder
            .names()
            .iter()
            .map(|name| fs::read(folder.0.join(name)).unwrap())
            .collect();
        all.sort();
        let expected: Vec<_> = (0..8_u8).map(|number| vec![number; 500]).collect();
        assert_eq!(all, expected);
    }

    #[test]
    fn it_replaces_only_what_it_is_told_to() {
        let folder = Folder::new("over");
        put_new(&folder.0, "Report", "png", b"old").unwrap();
        let put_over = |name: &str| {
            let beside = Beside::write(&folder.0, b"new").unwrap();
            beside.put_over(name, "png").unwrap()
        };
        let (file, is_kept) = put_over("Report");
        assert_eq!(
            (fs::read(&file).unwrap(), is_kept),
            (b"new".to_vec(), false)
        );
        assert_eq!(folder.names(), ["Report.png"]);
        // Nothing is there, so there is nothing to replace.
        let (file, is_kept) = put_over("Other");
        assert_eq!((file, is_kept), (folder.0.join("Other.png"), false));
        // A folder with this name is never replaced.
        fs::create_dir(folder.0.join("Trip.png")).unwrap();
        let (file, is_kept) = put_over("Trip");
        assert_eq!((file, is_kept), (folder.0.join("Trip (2).png"), true));
    }

    /// On Windows, a program can hold the file for two seconds. The person can save their own work in that time.
    #[test]
    fn before_every_try_it_asks_whether_the_file_is_still_ours() {
        let folder = Folder::new("asks");
        let file = folder.0.join("Report.png");
        fs::write(&file, b"ours").unwrap();
        let held = || io::Error::from(ErrorKind::ResourceBusy);
        let is_held = |why: &io::Error| why.kind() == ErrorKind::ResourceBusy;
        let mut tries = 0;
        let replaces = || {
            tries += 1;
            if tries == 2 {
                fs::write(&file, b"theirs")?;
            }
            if tries < 4 {
                return Err(held());
            }
            fs::write(&file, b"new")
        };
        let is_ours = || fs::read(&file).is_ok_and(|it| it == b"ours");
        assert!(!if_allowed(&mut { is_ours }, is_held, replaces).unwrap());
        assert_eq!((fs::read(&file).unwrap(), tries), (b"theirs".to_vec(), 2));
        // Nobody writes into it, and it is free after a moment.
        fs::write(&file, b"ours").unwrap();
        tries = 2;
        let replaces = || {
            tries += 1;
            match tries {
                3 => Err(held()),
                _ => fs::write(&file, b"new"),
            }
        };
        assert!(if_allowed(&mut { is_ours }, is_held, replaces).unwrap());
        assert_eq!(fs::read(&file).unwrap(), b"new");
    }

    /// The same with a program that really holds it.
    #[cfg(target_os = "windows")]
    #[test]
    fn what_somebody_saves_while_openctrl_waits_stays() {
        use std::os::windows::fs::OpenOptionsExt;
        const OTHERS_MAY_READ: u32 = 1;
        let folder = Folder::new("held");
        let file = folder.0.join("Report.png");
        fs::write(&file, b"ours").unwrap();
        let mut options = File::options();
        let options = options.read(true).write(true).share_mode(OTHERS_MAY_READ);
        let mut theirs = Some(options.open(&file).unwrap());
        let mut asked = 0;
        let is_ours = || {
            asked += 1;
            // The first try fails, because they hold it. They save and let go before the second one.
            if let Some(mut theirs) = theirs.take_if(|_| asked == 2) {
                theirs.write_all(b"theirs").unwrap();
            }
            fs::read(&file).is_ok_and(|it| it == b"ours")
        };
        let put = put_over(&file, "Report", b"new", is_ours).unwrap();
        println!("the new one is {put:?}");
        assert_eq!(fs::read(&file).unwrap(), b"theirs");
        assert_eq!(fs::read(put).unwrap(), b"new");
    }

    #[test]
    fn what_a_crash_left_goes_after_a_day() {
        let folder = Folder::new("sweep");
        let leave = |name: &str, age: Duration| {
            let file = File::create_new(folder.0.join(name)).unwrap();
            file.set_modified(SystemTime::now() - age).unwrap();
        };
        leave(".openctrl-1-7.part", OLD * 2);
        leave(".openctrl-1-8.part", OLD / 2);
        leave("trip.part", OLD * 2);
        let beside = Beside::empty(&folder.0).unwrap();
        assert!(!beside.path().exists());
        assert_eq!(folder.names(), [".openctrl-1-8.part", "trip.part"]);
        fs::write(beside.path(), b"video").unwrap();
        drop(beside);
        assert_eq!(folder.names().len(), 2, "nobody wanted it");
        let missing = Beside::empty(&folder.0.join("missing"));
        assert!(missing.is_err_and(|it| it.kind() == ErrorKind::NotFound));
    }

    /// Two with the same number: this openctrl has the number of one that has crashed, or another computer writes into the same folder.
    #[test]
    fn what_another_one_has_begun_is_in_nobodys_way() {
        let folder = Folder::new("begun");
        let half = |number: u32| format!("{FIRST}{}-{number}{LAST}", std::process::id());
        let all: Vec<String> = (0..500).map(half).collect();
        for name in &all {
            fs::write(folder.0.join(name), b"half").unwrap();
        }
        let old = File::options().write(true).open(folder.0.join(&all[0]));
        old.unwrap()
            .set_modified(SystemTime::now() - OLD * 2)
            .unwrap();
        let file = put_new(&folder.0, "Report", "png", b"one").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"one");
        let file = put_over(&file, "Report", b"two", || true).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"two");
        let copy = copy_back(&file, &folder.0.join("Copy.png")).unwrap();
        assert_eq!(fs::read(copy).unwrap(), b"two");
        // Only what a crash left long ago is gone.
        assert_eq!(folder.names().len(), all.len() - 1 + 2);
    }

    /// After a crash at any moment, somebody would find a file that is no presentation.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn nobody_ever_sees_an_empty_file_with_a_real_name() {
        let folder = Folder::new("empty");
        let is_over = AtomicBool::new(false);
        let (looks, empty) = thread::scope(|scope| {
            let looks = scope.spawn(|| {
                let (mut looks, mut empty) = (0, Vec::new());
                while !is_over.load(Ordering::Relaxed) {
                    looks += 1;
                    for name in folder.names() {
                        let about = fs::metadata(folder.0.join(&name));
                        if name.ends_with(".png") && about.is_ok_and(|it| it.len() == 0) {
                            empty.push(name);
                        }
                    }
                }
                (looks, empty)
            });
            for number in 0..200 {
                put_new(&folder.0, &format!("Report {number}"), "png", b"one").unwrap();
            }
            is_over.store(true, Ordering::Relaxed);
            looks.join().unwrap()
        });
        println!("{looks} looks, {} times an empty one", empty.len());
        assert!(empty.is_empty());
    }

    #[test]
    fn what_came_back_finds_its_place() {
        let folder = Folder::new("back");
        let (away, place) = (folder.0.join("away"), folder.0.join("Report.png"));
        fs::write(&away, b"one").unwrap();
        assert_eq!(put_back(&away, &place).unwrap(), place);
        assert!(!away.exists());
        fs::write(&away, b"two").unwrap();
        let second = put_back(&away, &place).unwrap();
        assert_eq!(second, folder.0.join("Report (2).png"));
        assert_eq!(fs::read(&place).unwrap(), b"one");
        assert!(put_back(&away, &place).is_err());
        let bare = folder.0.join("bare");
        assert_eq!(copy_back(&place, &bare).unwrap(), bare);
        assert_eq!(fs::read(&bare).unwrap(), b"one");
        assert!(copy_back(&folder.0.join("none"), &bare).is_err());
        assert_eq!(folder.names().len(), 3);
    }

    #[test]
    fn a_folder_that_is_gone_is_told_in_words() {
        let folder = Folder::new("gone").0.join("inside");
        let why = put_new(&folder, "Report", "png", b"one").unwrap_err();
        assert!(in_words(&why, "Trips").contains("not there any more"));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_takes_nothing_is_told_in_words() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("closed");
        let rights = |mode| fs::set_permissions(&folder.0, fs::Permissions::from_mode(mode));
        rights(0o500).unwrap();
        let done = put_new(&folder.0, "Report", "png", b"one");
        rights(0o700).unwrap();
        // Whoever may do everything can write there, too.
        if let Err(why) = done {
            assert!(in_words(&why, "Trips").contains("may not write into Trips"));
            assert!(folder.names().is_empty());
        }
    }

    #[test]
    fn every_trouble_says_what_to_do() {
        use ErrorKind::*;
        for kind in [
            StorageFull,
            PermissionDenied,
            ReadOnlyFilesystem,
            NotFound,
            InvalidFilename,
            AlreadyExists,
            TimedOut,
        ] {
            let text = in_words(&kind.into(), "Trips");
            assert!(text.contains("ay ") || text.contains("Delete"), "{text}");
            assert!(!text.contains("error"), "{text}");
        }
    }

    /// What stands between the marks is what they say next, and nobody understands a folder there.
    #[test]
    fn what_it_tells_to_say_is_understood() {
        use ErrorKind::*;
        let kinds = [
            StorageFull,
            QuotaExceeded,
            FileTooLarge,
            PermissionDenied,
            ReadOnlyFilesystem,
            NotFound,
            NotADirectory,
            InvalidFilename,
            AlreadyExists,
            TimedOut,
        ];
        let mut texts = kinds.map(|kind| in_words(&kind.into(), "Trips")).to_vec();
        texts.push(super::super::NO_FOLDER.into());
        // Each system has words of its own for this one.
        texts.extend([false, true].map(|on_windows| not_allowed("Trips", on_windows)));
        for text in texts {
            let mut all = 0;
            for said in text.split('\u{201c}').skip(1) {
                let said = said.split('\u{201d}').next().unwrap();
                if said == "Controlled folder access" {
                    continue; // the name of a switch in the system
                }
                // They say a name of their own behind it.
                let said = match said.ends_with(" as") {
                    true => format!("{said} plan"),
                    false => said.into(),
                };
                let picture = editor::understand(&said, &editor::Seen::default());
                assert!(matches!(picture, editor::Said::Orders(_)), "{said}: {text}");
                let video = film::understand(&said, &film::Seen::default());
                assert!(matches!(video, film::Said::Orders(_)), "{said}: {text}");
                all += 1;
            }
            assert!(all > 0, "{text}");
            assert!(!text.contains("another folder"), "{text}");
        }
    }

    #[test]
    fn a_name_from_anywhere_becomes_one_for_a_file() {
        let long = "ü".repeat(500);
        for (wish, name) in [
            ("Report", "Report"),
            ("Report.png", "Report"),
            ("Report.PNG", "Report"),
            ("Version 1.2", "Version 1.2"),
            ("../../etc/passwd", "-..-etc-passwd"),
            ("C:\\Windows\\x", "C--Windows-x"),
            ("Invoice 12/2026: due?", "Invoice 12-2026- due-"),
            ("  two\nlines\t ", "two lines"),
            (".hidden", "hidden"),
            ("dots...", "dots"),
            ("", "Picture"),
            (" . ", "Picture"),
            (".png", "Picture"),
            ("CON", "CON picture"),
            ("nul.txt", "nul.txt picture"),
            ("com1", "com1 picture"),
            ("Company", "Company"),
            ("பில்", "பில்"),
        ] {
            assert_eq!(name_for(wish, "png"), name, "{wish:?}");
        }
        let name = name_for(&long, "png");
        assert_eq!(name.chars().count(), 100);
        let folder = Folder::new("names");
        put_new(&folder.0, &name_for(&"👩‍👩‍👧 ".repeat(90), "png"), "png", b"x").unwrap();
        put_new(&folder.0, &name, "png", b"x").unwrap();
    }
}
