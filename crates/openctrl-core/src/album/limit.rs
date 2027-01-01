//! What keeps the album from growing without end:
//!
//! 1. An original is kept for 90 days after it was last opened or changed. Then only the saved file is left, and that is the
//!    person's own: nobody here ever deletes it.
//! 2. All originals together need at most 2 GB. Those that were not used for the longest time go first.
//! 3. The album lists the newest 10,000. What leaves the list stays where it was saved.
//!
//! Recordings have limits of their own, see `recordings.rs`.
//!
//! Where nothing was ever saved, or something was changed after that, the original is the only one that shows the picture as it is now.
//! It does not go because of its age, and under the second rule it goes last.

use super::day::Day;
use super::{Album, Entry, Id, Time};
use std::time::SystemTime;

pub const DAYS_KEPT: i32 = 90;
/// Of all originals together.
pub const MOST_BYTES: u64 = 2_000_000_000;
pub const MOST_ENTRIES: usize = 10_000;

/// What was let go of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tidied {
    pub originals: usize,
    pub entries: usize,
}

impl Album {
    /// Once a day is enough. `now` is what the clock of the person shows. Whatever becomes of the others, those that are `open` stay as
    /// they are.
    pub fn tidy(&mut self, now: Time, open: &[Id]) -> Tidied {
        self.tidy_to(now, open, MOST_BYTES, MOST_ENTRIES)
    }

    pub(super) fn tidy_to(
        &mut self,
        now: Time,
        open: &[Id],
        most_bytes: u64,
        most_entries: usize,
    ) -> Tidied {
        self.disk.sweep(SystemTime::now());
        let mut tidied = Tidied::default();
        let stays = |id: &Id| open.contains(id);
        for id in self.too_many(most_entries) {
            if stays(&id) {
                continue;
            }
            if let Ok(removed) = self.remove(&id) {
                self.forget(removed);
                tidied.entries += 1;
            }
        }
        for id in self.too_old(now, most_bytes) {
            if stays(&id) {
                continue;
            }
            let is_gone = self.disk.drop_original(&id).is_ok();
            if is_gone && self.change(&id, |entry| entry.original = None).is_ok() {
                tidied.originals += 1;
            }
        }
        tidied
    }

    /// The oldest ones. One that no file shows as it looks now would be lost with its entry, so it stays. So does one with a recording:
    /// nobody else knows where that lies.
    fn too_many(&self, most: usize) -> Vec<Id> {
        let late = self.all.iter().skip(most);
        let late = late.filter(|shelf| shelf.entry.recording.is_none());
        let saved = late.filter(|shelf| shelf.entry.original.is_none() || is_saved(&shelf.entry));
        saved.map(|shelf| shelf.id.clone()).collect()
    }

    fn too_old(&self, now: Time, most_bytes: u64) -> Vec<Id> {
        let first = Day::of(now).plus(-DAYS_KEPT);
        let with_original = self.all.iter().filter_map(|shelf| {
            let kept = shelf.entry.original?;
            Some((is_saved(&shelf.entry), kept, &shelf.id))
        });
        let mut all: Vec<_> = with_original.collect();
        // The ones to let go of first are at the beginning.
        all.sort_by(|(saved, kept, id), (other_saved, other, other_id)| {
            (!saved, kept.used, id).cmp(&(!other_saved, other.used, other_id))
        });
        let mut bytes: u64 = all.iter().map(|(_, kept, _)| kept.bytes).sum();
        let goes = all.into_iter().filter(|(saved, kept, _)| {
            let goes = *saved && Day::of(kept.used) < first || bytes > most_bytes;
            bytes -= if goes { kept.bytes } else { 0 };
            goes
        });
        goes.map(|(_, _, id)| id.clone()).collect()
    }
}

/// As it looks now, and not before something in it was hidden. Also if the person has deleted the file since: then they want neither.
fn is_saved(entry: &Entry) -> bool {
    entry.file_is_as_it_looks()
}
