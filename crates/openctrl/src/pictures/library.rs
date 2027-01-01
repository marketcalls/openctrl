//! The album of the person, for several at the same time. It is read when somebody needs it, and let go of when nobody looks at it.

use super::idle::{Idle, LONG};
use super::{locked, videos};
use crate::films::folders::Folders;
use openctrl_core::album::{Album, Id, SavedFile, Time, Whereabouts};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What another openctrl did is seen after this time at the latest. Looking for it takes a moment if there are many pictures.
pub const FRESH: Duration = match cfg!(test) {
    true => Duration::ZERO,
    false => Duration::from_secs(2),
};

pub struct Library {
    folder: PathBuf,
    /// See [`FRESH`].
    fresh: Duration,
    /// And when somebody looked for changes the last time.
    album: Idle<(Album, Instant)>,
    /// Those that somebody may work on, since all windows were closed the last time.
    in_use: Mutex<HashSet<Id>>,
}

impl Library {
    pub fn new(folder: PathBuf, fresh: Duration) -> Library {
        Library {
            folder,
            fresh,
            album: Idle::new(LONG),
            in_use: Mutex::default(),
        }
    }

    /// All others wait meanwhile, so what takes long and needs no album is done before. After a fault in the middle of a change, it is
    /// read once more: the disk knows how far that got.
    pub fn with<T>(&self, work: impl FnOnce(&mut Album) -> T) -> T {
        let open = || (Album::open(&self.folder), Instant::now());
        self.album.with(open, |(album, looked)| {
            if looked.elapsed() >= self.fresh {
                album.refresh();
                *looked = Instant::now();
            }
            work(album)
        })
    }

    pub fn uses(&self, id: &Id) {
        locked(&self.in_use).insert(id.clone());
    }

    pub fn in_use(&self) -> Vec<Id> {
        locked(&self.in_use).iter().cloned().collect()
    }

    /// All windows are closed.
    pub fn is_left_alone(&self) {
        locked(&self.in_use).clear();
    }

    /// Nobody looks at it any more, so it needs no memory.
    pub fn let_go(&self) {
        self.album.let_go();
    }

    /// Lets go of old originals and recordings once a day. Nothing happens to what somebody works on. `looks` asks the disk where a saved
    /// file is.
    pub fn tidy(&self, recordings: &Folders, now: Time, looks: &dyn Fn(&SavedFile) -> Whereabouts) {
        let [year, month, day, ..] = now;
        let today = format!("{year}-{month:02}-{day:02}");
        let file = self.tidied();
        let is_done = fs::read_to_string(&file).is_ok_and(|it| it == today);
        // Who never took a picture finds no new folder.
        if is_done || !self.folder.is_dir() {
            return;
        }
        let in_use = self.in_use();
        self.with(|album| album.tidy(now, &in_use));
        videos::tidy(self, recordings, now, looks);
        // If this does not work, it tidies up once more, which does no harm.
        let _ = openctrl_core::private_file::replace(&file, today.as_bytes());
    }

    /// Has the day in it on which that happened the last time.
    fn tidied(&self) -> PathBuf {
        self.folder.join("tidied")
    }
}
