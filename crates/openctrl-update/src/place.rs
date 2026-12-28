//! Puts a new version in the place of the installed one, and keeps the old one until the new one runs.

use crate::archive::unpack;
use crate::{Genuine, Trouble};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// Renames single files, because Windows does not let go of a folder that a program runs from.
#[cfg(any(test, not(target_os = "macos")))]
mod files;
/// Swaps two whole folders in one move. There is no moment without an app.
#[cfg(target_os = "macos")]
mod swap;

#[cfg(not(target_os = "macos"))]
use files as system;
#[cfg(target_os = "macos")]
use swap as system;

/// What every file of a new version starts with, and what has to be in it.
#[cfg(target_os = "macos")]
const INSIDE: (&str, &str) = ("openctrl.app", "Contents/MacOS/openctrl");
#[cfg(target_os = "windows")]
const INSIDE: (&str, &str) = ("openctrl", "openctrl.exe");
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const INSIDE: (&str, &str) = ("openctrl", "openctrl");

/// So many updates can go by while a program from before the first one still runs.
const MOST_WORKS: usize = 9;

/// The openctrl that is installed on this computer.
#[derive(Clone, Debug)]
pub struct Installed {
    /// The app on a Mac, elsewhere the folder with the program in it.
    place: PathBuf,
}

/// The version from before, which can still come back.
#[derive(Debug)]
pub struct Previous {
    way_back: system::WayBack,
    work: PathBuf,
}

impl Installed {
    /// Nothing can be replaced if this one was not installed, such as a copy that still sits in the downloaded file.
    pub fn this() -> Result<Installed, Trouble> {
        let program = env::current_exe().and_then(fs::canonicalize);
        installed(&program.map_err(|_| Trouble::CannotReplace)?).ok_or(Trouble::CannotReplace)
    }

    pub fn place(&self) -> &Path {
        &self.place
    }

    /// Both versions have to be on the same disk, so these are right next to the app. The first one is enough, unless something
    /// in it cannot be deleted yet.
    fn works(&self) -> impl Iterator<Item = PathBuf> {
        let first = system::work(&self.place);
        let name = first.file_name().unwrap_or_default().to_string_lossy();
        let more: Vec<_> = (2..=MOST_WORKS)
            .map(|number| first.with_file_name(format!("{name}-{number}")))
            .collect();
        std::iter::once(first).chain(more)
    }

    pub fn replace(&self, new: &Genuine) -> Result<Previous, Trouble> {
        self.replace_with(new.bytes())
    }

    pub(crate) fn replace_with(&self, packed: &[u8]) -> Result<Previous, Trouble> {
        // On Windows, a program that still runs cannot be deleted, such as the helper that a coding agent started before the
        // last update.
        let work = self.works().find(|work| remove(work).is_ok());
        let work = work.ok_or(Trouble::CannotReplace)?;
        let new = work.join("new");
        fs::create_dir_all(&new).map_err(|_| Trouble::CannotReplace)?;
        let replaced = self.put_in(packed, &new, &work);
        if replaced.is_err() {
            let _ = remove(&work);
        }
        Ok(Previous {
            way_back: replaced?,
            work,
        })
    }

    fn put_in(&self, packed: &[u8], new: &Path, work: &Path) -> Result<system::WayBack, Trouble> {
        unpack(packed, new).map_err(|error| match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::PermissionDenied => Trouble::CannotReplace,
            _ => Trouble::NotOurs,
        })?;
        let new = new.join(INSIDE.0);
        if !new.join(INSIDE.1).is_file() {
            return Err(Trouble::NotOurs);
        }
        system::put_in(&new, &self.place, work).map_err(|_| Trouble::CannotReplace)
    }

    /// Clears away what an earlier update left. On Windows the old program cannot do that itself while it runs.
    pub fn tidy(&self) {
        for work in self.works() {
            let _ = remove(&work);
        }
    }
}

impl Previous {
    pub(crate) fn work(&self) -> &Path {
        &self.work
    }

    /// The new version did not start.
    pub fn back(self) -> io::Result<()> {
        self.way_back.go()?;
        let _ = remove(&self.work);
        Ok(())
    }

    /// The new version runs.
    pub fn forget(self) {
        let _ = remove(&self.work);
    }
}

#[cfg(target_os = "macos")]
fn installed(program: &Path) -> Option<Installed> {
    let place = program.ancestors().nth(3)?;
    let is_app = place.extension().is_some_and(|kind| kind == "app");
    // The system runs an app from such places when nobody has put it into a folder yet.
    let borrowed =
        place.starts_with("/Volumes") || place.iter().any(|part| part == "AppTranslocation");
    (is_app && !borrowed).then(|| Installed {
        place: place.into(),
    })
}

/// The installer puts it there, and nobody needs the rights of an administrator for it.
#[cfg(target_os = "windows")]
fn installed(program: &Path) -> Option<Installed> {
    let usual = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("Programs\\openctrl");
    let place = program.parent()?;
    (fs::canonicalize(usual).ok()? == place).then(|| Installed {
        place: place.into(),
    })
}

/// On Linux, the system's own package manager does this.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn installed(_: &Path) -> Option<Installed> {
    None
}

/// Also fine if it is not there.
fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::archive::tests::pack;
    use tar::EntryType::{Directory, Regular};
    use tempfile::TempDir;

    /// An installed app with one extra file that did not come from us.
    pub(crate) fn computer() -> (TempDir, Installed) {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join(INSIDE.0);
        let program = place.join(INSIDE.1);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(program, "old").unwrap();
        (folder, Installed { place })
    }

    pub(crate) fn new_version(text: &[u8]) -> Vec<u8> {
        let program = format!("{}/{}", INSIDE.0, INSIDE.1);
        let more = format!("{}/more", INSIDE.0);
        pack(&[
            (&format!("{}/", INSIDE.0), Directory, 0o755, b""),
            (&program, Regular, 0o755, text),
            (&more, Regular, 0o644, b"more"),
        ])
    }

    pub(crate) fn running(installed: &Installed) -> String {
        fs::read_to_string(installed.place.join(INSIDE.1)).unwrap()
    }

    fn names(folder: &Path) -> Vec<String> {
        let entries = fs::read_dir(folder).unwrap();
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_new_version_takes_the_place_of_the_old_one() {
        let (folder, installed) = computer();
        let previous = installed.replace_with(&new_version(b"new")).unwrap();
        assert_eq!(running(&installed), "new");
        assert!(installed.place.join("more").exists());
        previous.forget();
        installed.tidy();
        assert_eq!(names(folder.path()), [INSIDE.0]);
        assert_eq!(running(&installed), "new");
    }

    #[test]
    fn the_old_version_comes_back() {
        let (folder, installed) = computer();
        let previous = installed.replace_with(&new_version(b"broken")).unwrap();
        previous.back().unwrap();
        assert_eq!(running(&installed), "old");
        assert!(!installed.place.join("more").exists());
        installed.tidy();
        assert_eq!(names(folder.path()), [INSIDE.0]);
        // And the next one can still be installed.
        installed
            .replace_with(&new_version(b"new"))
            .unwrap()
            .forget();
        assert_eq!(running(&installed), "new");
    }

    #[test]
    fn what_an_earlier_try_left_is_no_obstacle() {
        let (_folder, installed) = computer();
        fs::create_dir_all(system::work(&installed.place).join("old/deep")).unwrap();
        fs::write(system::work(&installed.place).join("junk"), "junk").unwrap();
        installed
            .replace_with(&new_version(b"new"))
            .unwrap()
            .forget();
        assert_eq!(running(&installed), "new");
    }

    /// On Windows, a helper that a coding agent started before the last update still runs there.
    #[cfg(unix)]
    #[test]
    fn what_cannot_be_deleted_yet_does_not_stop_the_next_update() {
        use std::os::unix::fs::PermissionsExt;
        let (folder, installed) = computer();
        let old = system::work(&installed.place).join("old");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("helper"), "runs").unwrap();
        let rights = |mode| fs::set_permissions(&old, fs::Permissions::from_mode(mode)).unwrap();
        rights(0o555);
        let replaced = installed.replace_with(&new_version(b"new"));
        assert!(old.join("helper").exists());
        rights(0o755);
        replaced.unwrap().forget();
        assert_eq!(running(&installed), "new");
        installed.tidy();
        assert_eq!(names(folder.path()), [INSIDE.0]);
    }

    #[test]
    fn a_file_without_openctrl_in_it_changes_nothing() {
        let (folder, installed) = computer();
        for packed in [
            pack(&[("other/openctrl", Regular, 0o755, b"new")]),
            pack(&[(&format!("{}/other", INSIDE.0), Regular, 0o755, b"new")]),
            b"no archive".to_vec(),
        ] {
            assert_eq!(
                installed.replace_with(&packed).unwrap_err(),
                Trouble::NotOurs
            );
            assert_eq!(running(&installed), "old");
            assert_eq!(names(folder.path()), [INSIDE.0]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_belongs_to_somebody_else_changes_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let (folder, installed) = computer();
        let rights = |mode| fs::set_permissions(folder.path(), fs::Permissions::from_mode(mode));
        rights(0o555).unwrap();
        #[cfg(not(target_os = "macos"))]
        fs::set_permissions(&installed.place, fs::Permissions::from_mode(0o555)).unwrap();
        let replaced = installed.replace_with(&new_version(b"new"));
        rights(0o755).unwrap();
        #[cfg(not(target_os = "macos"))]
        fs::set_permissions(&installed.place, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(replaced.unwrap_err(), Trouble::CannotReplace);
        assert_eq!(running(&installed), "old");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_an_app_in_a_real_place_can_be_replaced() {
        let place = |program: &str| installed(Path::new(program)).map(|found| found.place);
        assert_eq!(
            place("/Applications/openctrl.app/Contents/MacOS/openctrl"),
            Some("/Applications/openctrl.app".into())
        );
        assert_eq!(place("/work/openctrl/target/debug/openctrl"), None);
        assert_eq!(place("/openctrl"), None);
        // Here the system runs an app that was never moved out of the downloads.
        let hidden =
            "/private/var/folders/x/AppTranslocation/1/d/openctrl.app/Contents/MacOS/openctrl";
        assert_eq!(place(hidden), None);
        // The window of the downloaded file.
        assert_eq!(
            place("/Volumes/openctrl/openctrl.app/Contents/MacOS/openctrl"),
            None
        );
    }
}
