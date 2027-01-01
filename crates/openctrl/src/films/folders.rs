//! The folders of all recordings. The library knows each of them only by its name.

use super::in_words;
use openctrl_core::album::{Entry, Kind};
use openctrl_core::film::Recording;
use openctrl_core::private_file::{make_folder, rename};
use openctrl_desktop::film;
use std::fs;
use std::path::{Component, Path, PathBuf};

const NO_VIDEO: &str = "This is a picture and no video. Say “open it” to work on it.";
const IS_GONE: &str = "The recording of this video is not kept any more, because you had saved it. So I cannot cut it again.\nSay “show it \
                       in its folder” to play the video.";
const NOT_DELETED: &str = "I could not delete this video, because the disk did not take the change.\nMake some room on it, and say it again.";
const NOT_BACK: &str = "I could not bring the recording of this video back. Another app may have it open.\nClose it there, and say “undo” \
                        again.";

#[derive(Clone, Debug)]
pub struct Folders(PathBuf);

impl Folders {
    /// `folder` is one of openctrl on this computer, and the recordings get one of their own in it.
    pub fn below(folder: &Path) -> Folders {
        Folders(folder.join("recordings"))
    }

    /// The one that all of them are in.
    pub fn all(&self) -> &Path {
        &self.0
    }

    /// Where the recording of a video is. Nothing if there is none any more.
    pub fn of(&self, entry: &Entry) -> Option<PathBuf> {
        entry
            .recording
            .as_deref()
            .and_then(|name| self.called(name))
    }

    /// The name stands in a file, and what is in this folder can be deleted. So it must not lead anywhere else.
    pub fn called(&self, name: &str) -> Option<PathBuf> {
        let parts: Vec<_> = Path::new(name).components().collect();
        let is_name = matches!(parts[..], [Component::Normal(only)] if only == name);
        let folder = self.0.join(name);
        (is_name && Recording::is_one(&folder)).then_some(folder)
    }

    /// Reads the video if nobody ended the recording, so this can take a while.
    pub fn open(&self, entry: &Entry) -> Result<Recording, String> {
        film::open(&self.folder_of(entry)?).map_err(|why| in_words(&why))
    }

    /// The same without looking into the video, for one that was opened before.
    pub fn look_into(&self, entry: &Entry) -> Result<Recording, String> {
        Recording::open(&self.folder_of(entry)?).map_err(|why| in_words(&why.into()))
    }

    /// It is deleted, and can come back. Nothing if the entry has no recording.
    pub fn set_aside(&self, entry: &Entry) -> Result<Option<Aside>, String> {
        let Some(folder) = self.of(entry) else {
            return Ok(None);
        };
        let among = self.deleted();
        make_folder(&among).map_err(|_| NOT_DELETED)?;
        let now = among.join(folder.file_name().unwrap_or_default());
        film::set_aside(&folder, &now).map_err(|why| in_words(&why))?;
        Ok(Some(Aside { from: folder, now }))
    }

    /// Where recordings wait that the person can still bring back.
    fn deleted(&self) -> PathBuf {
        self.0.join("deleted")
    }

    /// Those that were still waiting when openctrl ended. Nobody can bring them back from here any more.
    pub fn left_aside(&self) -> Vec<PathBuf> {
        let all = fs::read_dir(self.deleted()).into_iter().flatten().flatten();
        let all = all.map(|it| it.path());
        all.filter(|it| Recording::is_one(it)).collect()
    }

    fn folder_of(&self, entry: &Entry) -> Result<PathBuf, String> {
        if entry.kind != Kind::Video {
            return Err(NO_VIDEO.into());
        }
        self.of(entry).ok_or_else(|| IS_GONE.into())
    }
}

/// A recording that was deleted and can come back.
pub struct Aside {
    from: PathBuf,
    now: PathBuf,
}

impl Aside {
    /// Where it is now.
    pub fn folder(&self) -> &Path {
        &self.now
    }

    /// To where it was, and with the same name, because the library knows it only by that one. Nothing happens if it is there already.
    pub fn back(&self) -> Result<(), String> {
        if !self.now.is_dir() && self.from.is_dir() {
            return Ok(());
        }
        rename(&self.now, &self.from).map_err(|_| NOT_BACK.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The library is a folder with files that anybody can write who uses this computer.
    #[test]
    fn a_name_leads_to_no_other_folder() {
        let name = format!("openctrl-test-{}-recordings", std::process::id());
        let all = std::env::temp_dir().join(name);
        let folders = Folders::below(&all);
        let one = "20270101-104207";
        for folder in [folders.all().join(one), all.join(one)] {
            fs::create_dir_all(folder).unwrap();
        }
        let inside = Some(folders.all().join(one));
        assert_eq!(folders.called(one), inside);
        let outside = all.join(one);
        for name in [
            "",
            "..",
            "../20270101-104207",
            "./20270101-104207",
            "20270101-104208",
            &outside.to_string_lossy(),
        ] {
            assert_eq!(folders.called(name), None, "{name}");
        }
        fs::remove_dir_all(all).unwrap();
    }
}
