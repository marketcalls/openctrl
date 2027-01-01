//! Puts a file or a folder into the trash of the system, and brings it back. Nothing here deletes anything for good.

use super::{Saved, name_of, save};
use openctrl_core::screen::Trouble;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

/// A file or a folder that is in the trash now. Keep this as long as the person can say "undo".
#[derive(Debug)]
pub struct Trashed {
    from: PathBuf,
    /// Where it is in the trash, and what tells it from another one that gets this name later. Nothing if the system does not say.
    now: Option<(PathBuf, Traits)>,
    copy: Option<Copy>,
}

type Traits = (u64, Option<SystemTime>);

/// Nothing for a folder that does not say when it was made.
fn traits(about: &Metadata) -> Option<Traits> {
    match about.is_dir() {
        // The system can write something into a folder in the trash, so neither its size nor its last change stays the same.
        true => Some((0, Some(about.created().ok()?))),
        false => Some((about.len(), about.modified().ok())),
    }
}

/// What was in the file, because a system can keep openctrl out of the trash. Then the file is written once more.
#[derive(Debug)]
struct Copy(Vec<u8>);

/// In bytes, of all copies together.
static COPIED: AtomicU64 = AtomicU64::new(0);
const MOST_OF_ONE: u64 = 30_000_000;
const MOST_OF_ALL: u64 = 200_000_000;

impl Copy {
    /// Nothing for what is too large, such as a video.
    fn of(file: &Path, size: u64) -> Option<Copy> {
        let has_room = |all: u64| (all + size <= MOST_OF_ALL).then_some(all + size);
        let order = Ordering::Relaxed;
        if size > MOST_OF_ONE || COPIED.try_update(order, order, has_room).is_err() {
            return None;
        }
        let bytes = fs::read(file).unwrap_or_default();
        if bytes.len() as u64 == size {
            return Some(Copy(bytes));
        }
        COPIED.fetch_sub(size, order);
        None
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        COPIED.fetch_sub(self.0.len() as u64, Ordering::Relaxed);
    }
}

impl Trashed {
    /// `put` gives back where the file is then, if the system says so, or why it is still where it was.
    pub(super) fn put(
        file: &Path,
        put: impl FnOnce(&Path) -> Result<Option<PathBuf>, String>,
    ) -> Result<Trashed, Trouble> {
        let about = fs::symlink_metadata(file).ok();
        let about = about.filter(Metadata::is_file).ok_or_else(|| {
            Trouble::Failed("The file is not there any more. Somebody moved or deleted it.".into())
        })?;
        let copy = Copy::of(file, about.len());
        let now = put(file).map_err(Trouble::Failed)?;
        Ok(Trashed {
            from: file.into(),
            now: now.zip(traits(&about)),
            copy,
        })
    }

    /// The same with a folder and everything in it. What is in one can be large, so there is no copy of it.
    pub(super) fn put_folder(
        folder: &Path,
        put: impl FnOnce(&Path) -> Result<Option<PathBuf>, String>,
    ) -> Result<Trashed, Trouble> {
        let about = fs::symlink_metadata(folder).ok().filter(Metadata::is_dir);
        let about = about.ok_or_else(|| {
            Trouble::Failed("It is not there any more. Somebody moved or deleted it.".into())
        })?;
        let now = put(folder).map_err(Trouble::Failed)?;
        Ok(Trashed {
            from: folder.into(),
            now: now.zip(traits(&about)),
            copy: None,
        })
    }

    /// Where it was.
    pub fn from(&self) -> &Path {
        &self.from
    }

    /// If not, tell the person right after deleting it, and not only when they want it back.
    pub fn can_come_back(&self) -> bool {
        self.copy.is_some() || self.in_trash().is_some()
    }

    fn in_trash(&self) -> Option<&Path> {
        let (now, before) = self.now.as_ref()?;
        let about = fs::symlink_metadata(now).ok()?;
        (traits(&about).as_ref() == Some(before)).then_some(now)
    }

    /// To where it was. If something else has its name now, a file gets another one, and a folder stays in the trash, because others
    /// know it by its name.
    pub fn back(&self) -> Result<Saved, Trouble> {
        let moved = self.in_trash().map(|now| match now.is_dir() {
            true => save::put_folder_back(now, &self.from),
            false => save::put_back(now, &self.from),
        });
        let file = match (moved, &self.copy) {
            (Some(Ok(file)), _) => file,
            (Some(Err(_)) | None, Some(copy)) => {
                let folder = self.from.parent().map(name_of).unwrap_or_default();
                let written = save::write_back(&copy.0, &self.from);
                written.map_err(|why| Trouble::Failed(save::in_words(&why, &folder)))?
            }
            _ => return Err(Trouble::Failed(NOT_BACK.into())),
        };
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let told = format!("“{name}” is back");
        Ok(Saved { file, told })
    }
}

const NOT_BACK: &str = "I cannot bring it back myself.\nSay “open the trash”. If it is still there, the system can put it back.";

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// They all count the same bytes.
    fn alone() -> MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A folder with a trash of its own, so that nothing gets into the real one.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let name = format!("openctrl-test-{}-trash-{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(folder.join("trash")).unwrap();
            Folder(folder)
        }

        fn file(&self, bytes: &[u8]) -> PathBuf {
            let file = self.0.join("Report.png");
            fs::write(&file, bytes).unwrap();
            file
        }

        fn in_trash(&self) -> PathBuf {
            self.0.join("trash").join("Report.png")
        }

        fn put(&self, file: &Path) -> Trashed {
            let put = |file: &Path| {
                fs::rename(file, self.in_trash()).unwrap();
                Ok(Some(self.in_trash()))
            };
            Trashed::put(file, put).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn it_comes_back_to_where_it_was() {
        let _alone = alone();
        let folder = Folder::new("back");
        let file = folder.file(b"picture");
        let trashed = folder.put(&file);
        assert!(!file.exists() && trashed.can_come_back());
        let back = trashed.back().unwrap();
        assert_eq!(
            (back.file, back.told),
            (file.clone(), "“Report.png” is back".into())
        );
        assert_eq!(fs::read(&file).unwrap(), b"picture");
        assert!(!folder.in_trash().exists());
    }

    #[test]
    fn what_has_its_name_now_stays() {
        let _alone = alone();
        let folder = Folder::new("taken");
        let trashed = folder.put(&folder.file(b"old"));
        let file = folder.file(b"new");
        let back = trashed.back().unwrap();
        assert_eq!(back.file, folder.0.join("Report (2).png"));
        assert_eq!(fs::read(file).unwrap(), b"new");
        assert_eq!(fs::read(back.file).unwrap(), b"old");
    }

    #[test]
    fn a_folder_goes_with_everything_in_it_and_comes_back_as_a_whole() {
        let _alone = alone();
        let folder = Folder::new("folder");
        let (video, there) = (
            folder.0.join("20270102-090507"),
            folder.0.join("trash").join("1"),
        );
        fs::create_dir(&video).unwrap();
        fs::write(video.join("screen.mp4"), b"pictures").unwrap();
        fs::write(video.join("nobody knows this one"), b"something").unwrap();
        let put = |from: &Path| {
            fs::rename(from, &there).unwrap();
            Ok(Some(there.clone()))
        };
        let trashed = Trashed::put_folder(&video, put).unwrap();
        assert!(!video.exists());
        // The system looks into it and leaves something there.
        fs::write(there.join(".seen"), b"").unwrap();
        fs::create_dir(&video).unwrap();
        fs::write(video.join("screen.mp4"), b"another one").unwrap();
        assert!(trashed.can_come_back() && trashed.back().is_err());
        assert_eq!(fs::read(video.join("screen.mp4")).unwrap(), b"another one");
        fs::remove_dir_all(&video).unwrap();
        assert_eq!(trashed.back().unwrap().file, video);
        assert_eq!(fs::read_dir(&video).unwrap().count(), 3);
        for nothing in [folder.0.join("none"), video.join("screen.mp4")] {
            let put = Trashed::put_folder(&nothing, |_| panic!("there is no such folder"));
            assert!(put.is_err());
        }
    }

    /// The trash was emptied, and another file with the same name is in it now.
    #[test]
    fn another_file_in_the_trash_is_not_taken_for_it() {
        let _alone = alone();
        let folder = Folder::new("other");
        let trashed = folder.put(&folder.file(b"mine"));
        fs::write(folder.in_trash(), b"somebody else's").unwrap();
        let back = trashed.back().unwrap();
        assert_eq!(fs::read(back.file).unwrap(), b"mine");
        assert_eq!(fs::read(folder.in_trash()).unwrap(), b"somebody else's");
    }

    #[test]
    fn whoever_cannot_get_it_back_hears_that() {
        let _alone = alone();
        let folder = Folder::new("large");
        let file = folder.file(b"");
        let large = fs::File::options().write(true).open(&file).unwrap();
        large.set_len(MOST_OF_ONE + 1).unwrap();
        drop(large);
        let gone = |file: &Path| {
            fs::remove_file(file).unwrap();
            Ok(None)
        };
        let trashed = Trashed::put(&file, gone).unwrap();
        assert!(!trashed.can_come_back());
        assert_eq!(trashed.back(), Err(Trouble::Failed(NOT_BACK.into())));
    }

    #[test]
    fn what_could_not_be_deleted_is_still_there() {
        let _alone = alone();
        let folder = Folder::new("refused");
        let file = folder.file(b"picture");
        let refused = Trashed::put(&file, |_| Err("No trash here.".into()));
        assert_eq!(
            refused.unwrap_err(),
            Trouble::Failed("No trash here.".into())
        );
        assert!(file.exists());
        for nothing in [folder.0.join("none.png"), folder.0.join("trash")] {
            let put = Trashed::put(&nothing, |_| panic!("there is nothing to delete"));
            assert!(put.is_err());
        }
        assert_eq!(COPIED.load(Ordering::Relaxed), 0, "no copy stays in memory");
    }
}
