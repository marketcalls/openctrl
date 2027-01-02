//! How long a recording stays that a video was made of. It is far larger than the original of a picture, so it has limits of its own:
//!
//! 1. It is kept for 30 days after it was last opened or changed. Then only the saved video is left, and that is the person's own:
//!    nobody here ever deletes it.
//! 2. All recordings together need at most 20 GB, which is some hours. Those that were not used for the longest time go first, but
//!    each has at least a week.
//!
//! Both hold only for one that was saved as it looks now, in its full size. Any other one is the only thing that shows the video, so it
//! never goes by itself, however old and however large it is. Nor does one that is open.
//!
//! The album does not know whether that file is still on the disk. So whoever deletes a recording looks for the file right before.

use super::day::Day;
use super::{Album, Entry, Id, Time};

pub const DAYS_RECORDED: i32 = 30;
pub const SURE_DAYS: i32 = 7;
/// Of all recordings together.
pub const MOST_RECORDED: u64 = 20_000_000_000;

impl Album {
    /// Each with the name of its folder, which only the app can delete, and only if [`SavedFile::look`](super::SavedFile::look) finds the
    /// saved file. Once that is done, [`Album::recording_is_gone`].
    pub fn recordings_to_let_go(&self, now: Time, open: &[Id]) -> Vec<(Id, String)> {
        self.recordings_beyond(now, open, MOST_RECORDED)
    }

    fn recordings_beyond(&self, now: Time, open: &[Id], most: u64) -> Vec<(Id, String)> {
        let today = Day::of(now);
        let used = |it: &Entry| it.held.map_or(it.taken, |held| held.used);
        let bytes = |it: &Entry| it.held.map_or(0, |held| held.bytes);
        let all = self.entries().filter(|(_, it)| it.recording.is_some());
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|(id, it)| (used(it), *id));
        let mut total: u64 = all.iter().map(|(_, it)| bytes(it)).sum();
        let goes = all.into_iter().filter_map(|(id, it)| {
            let used = Day::of(used(it));
            let is_old = used < today.plus(-DAYS_RECORDED);
            let needs_room = total > most && used < today.plus(-SURE_DAYS);
            let may_go = it.file_is_as_it_looks() && !open.contains(id);
            if !may_go || !is_old && !needs_room {
                return None;
            }
            total -= bytes(it);
            Some((id.clone(), it.recording.clone()?))
        });
        goes.collect()
    }

    /// Only the saved file is left, and it shows what the video looked like.
    pub fn recording_is_gone(&mut self, id: &Id) -> Result<(), String> {
        self.change(id, |entry| (entry.recording, entry.held) = (None, None))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Folder, NOW, entry};
    use super::*;
    use crate::album::{Kept, Kind};

    /// Used for the last time on this day of 2026. Now it is the first day of 2027.
    fn video(folder: &Folder, [month, day]: [i32; 2], gigabytes: u64, is_saved: bool) -> Entry {
        let used = [2026, month, day, 0, 0, 0];
        let mut video = Entry {
            kind: Kind::Video,
            recording: Some(format!("2026{month:02}{day:02}-000000")),
            held: Some(Kept {
                bytes: gigabytes * 1_000_000_000,
                used,
            }),
            looks: Some("cut".into()),
            ..entry([2026, 1, 1, 0, month, day], "", "")
        };
        if is_saved {
            video.saved_as(folder.file("saved.mp4", b"saved"), Some("cut".into()));
        }
        video
    }

    #[test]
    fn only_old_ones_go_that_were_saved() {
        let folder = Folder::new("recordings-old");
        let mut album = folder.album();
        let mut add = |used, is_saved| album.add(video(&folder, used, 1, is_saved), None).unwrap();
        let old = add([12, 1], true);
        let _never_saved = add([3, 1], false);
        let _young = add([12, 2], true);
        let mut cut_later = video(&folder, [6, 1], 1, true);
        cut_later.looks = Some("cut again".into());
        album.add(cut_later, None).unwrap();
        let goes = album.recordings_to_let_go(NOW, &[]);
        assert_eq!(goes, [(old.clone(), "20261201-000000".into())]);
        let is_open = std::slice::from_ref(&old);
        assert!(album.recordings_to_let_go(NOW, is_open).is_empty());
        album.recording_is_gone(&old).unwrap();
        let left = album.get(&old).unwrap();
        assert!(left.recording.is_none() && left.file_is_as_it_looks());
        assert!(album.recordings_to_let_go(NOW, &[]).is_empty());
    }

    #[test]
    fn without_room_the_oldest_go_but_each_has_a_week() {
        let folder = Folder::new("recordings-room");
        let mut album = folder.album();
        let mut add = |used, gigabytes, is_saved| {
            let video = video(&folder, used, gigabytes, is_saved);
            album.add(video, None).unwrap()
        };
        let first = add([12, 12], 3, true);
        let second = add([12, 22], 3, true);
        let _third = add([12, 23], 3, true);
        let _never_saved = add([12, 7], 9, false);
        let _young = add([12, 30], 9, true);
        let goes = |most: u64| {
            let goes = album.recordings_beyond(NOW, &[], most * 1_000_000_000);
            goes.into_iter().map(|it| it.0).collect::<Vec<_>>()
        };
        assert_eq!(goes(27), []);
        assert_eq!(goes(26), std::slice::from_ref(&first));
        assert_eq!(goes(21), [first, second]);
        assert_eq!(goes(0).len(), 3, "the others are young, or the only one");
    }
}
