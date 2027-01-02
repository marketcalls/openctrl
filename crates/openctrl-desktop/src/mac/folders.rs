//! The person's own folders. On the disk of a Mac they have these names in every language.

use super::act::Done;
use super::find::Found;
use super::{Mac, apps};
use openctrl_core::folder::Folder;
use openctrl_core::screen::{Signal, Trouble};
use std::path::{Path, PathBuf};

impl Mac {
    pub(super) fn open_folder(&self, found: &Found, folder: Folder, signal: &Signal) -> Done {
        let home = std::env::home_dir().ok_or(Trouble::Gone)?;
        let manager = found.path.as_deref().ok_or(Trouble::Gone)?;
        signal.check()?;
        apps::show_in(&found.target.app, &place(&home, folder), signal)?;
        self.until_in_front(manager, signal).map(|()| None)
    }
}

pub fn place(home: &Path, folder: Folder) -> PathBuf {
    let name = match folder {
        Folder::Home => return home.into(),
        Folder::Desktop => "Desktop",
        Folder::Documents => "Documents",
        Folder::Downloads => "Downloads",
        Folder::Pictures => "Pictures",
        Folder::Music => "Music",
        Folder::Videos => "Movies",
        Folder::Trash => ".Trash",
    };
    home.join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every Mac has them, so a wrong name shows here. The home folder of a build machine can lack the one for deleted files.
    #[test]
    fn every_folder_is_there() {
        let home = std::env::home_dir().unwrap();
        for folder in Folder::ALL {
            let place = place(&home, folder);
            assert!(place.is_dir() || folder == Folder::Trash, "{folder:?}");
        }
    }
}
