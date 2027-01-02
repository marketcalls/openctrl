//! What the library shows of a recording: its title, its app, how long and how large it is, and a small picture.

use super::folder::remove;
use super::{Changes, Millis, Recorded, Recording};
use crate::album::{Entry, Kind};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// A JPEG. Nothing is in it that is not in the finished video.
const SMALL: &str = "small.jpg";
/// Right at the beginning one often sees only how somebody gets ready.
const A_MOMENT_LATER: u64 = 1_000;

impl Recording {
    /// All recordings in this folder, the newest first. Also those that nobody ended, and the one that runs now. Whatever cannot be
    /// opened is left out, and stays where it is.
    pub fn all(among: &Path) -> Vec<Recording> {
        let folders = fs::read_dir(among).into_iter().flatten().flatten();
        let folders = folders.map(|it| it.path()).filter(|it| it.is_dir());
        let mut all: Vec<Recording> = folders.filter_map(|it| Recording::open(&it).ok()).collect();
        // They are named after the time, and the name is there even if the text file is lost.
        all.sort_by(|one, other| other.folder().cmp(one.folder()));
        all
    }

    /// The name of its folder, by which the library finds it again.
    pub fn name(&self) -> String {
        let name = self.folder().file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    /// The small picture, if there is one.
    pub fn small(&self) -> Option<PathBuf> {
        let file = self.made(SMALL);
        file.is_file().then_some(file)
    }

    /// `jpeg` shows the finished picture of [`Changes::moment_to_show`] with these changes. [`Recording::keep_changes`] takes it away
    /// again. It takes a while to draw one, so the person may have hidden something meanwhile, or a newer openctrl did in a way that
    /// nobody here knows. Then it is not kept, and this gives back `false`.
    pub fn keep_small(&self, jpeg: &[u8], of: &Changes) -> io::Result<bool> {
        let fits = || {
            let now = self.changes();
            // Nothing of a recording comes back that was thrown away meanwhile.
            self.is_there()
                && now.is_ok_and(|now| now == *of && now.understood(&self.recorded).is_ok())
        };
        if !fits() {
            return Ok(false);
        }
        let kept = self.put_made(SMALL, jpeg);
        // Or both at the same moment: whoever keeps changes writes them first and then takes the picture away, also a half one.
        if fits() {
            return kept.map(|()| true);
        }
        remove(&self.made(SMALL))?;
        Ok(false)
    }

    /// For the library. There is no file in it, because nobody has saved one yet: what lies in the folder still shows everything that
    /// was cut out or hidden. As soon as anything is hidden, the title is not there either. It stands in the window, and nobody knows
    /// whether that is the place that nobody is to see.
    pub fn entry(&self, changes: &Changes) -> Entry {
        let recorded = &self.recorded;
        let title = match changes.hidden.is_empty() {
            true => recorded.title.clone(),
            false => String::new(),
        };
        Entry {
            kind: Kind::Video,
            taken: recorded.began,
            app: recorded.app.clone(),
            title,
            width: recorded.width,
            height: recorded.height,
            seconds: changes.cuts(recorded).length().as_secs_f32(),
            recording: Some(self.name()),
            ..Entry::default()
        }
    }
}

impl Changes {
    /// Which moment of the recording the small picture shows.
    pub fn moment_to_show(&self, recorded: &Recorded) -> Millis {
        let cuts = self.cuts(recorded);
        let half = Millis::from(cuts.length()).0 / 2;
        let finished = Millis(A_MOMENT_LATER.min(half));
        cuts.in_file(finished.into()).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Area;
    use crate::film::folder::tests::Place;
    use crate::film::{End, NotOpened, Part, Steps};

    fn recorded(second: i32) -> Recorded {
        Recorded {
            app: "Notes".into(),
            title: "How to book".into(),
            began: [2027, 1, 2, 9, 5, second],
            width: 1_280,
            height: 720,
            length: Millis(48_000),
            own_commands: vec![Part::between(Millis(0), Millis(500))].into(),
            end: Some(End::Stopped),
            ..Recorded::default()
        }
    }

    #[test]
    fn the_library_gets_all_of_them_and_the_newest_first() {
        let place = Place::new();
        for second in [7, 9, 8] {
            Recording::create(&place.0, recorded(second)).unwrap();
        }
        let never_ended = place.0.join("20270103-101500");
        fs::create_dir(&never_ended).unwrap();
        fs::write(never_ended.join("screen.mp4"), "a video").unwrap();
        fs::create_dir(place.0.join("something else")).unwrap();
        fs::write(place.0.join("letter.txt"), "mine").unwrap();
        let all = Recording::all(&place.0);
        let names: Vec<_> = all.iter().map(Recording::name).collect();
        assert_eq!(
            names,
            [
                "20270103-101500",
                "20270102-090509",
                "20270102-090508",
                "20270102-090507"
            ]
        );
        assert!(all[0].was_cut_short() && !all[1].was_cut_short());
        assert!(Recording::all(&place.0.join("nowhere")).is_empty());
    }

    #[test]
    fn the_library_knows_how_long_the_finished_video_is() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded(7)).unwrap();
        let mut changes = recording.changes().unwrap();
        changes.cut_out(Part::between(Millis(10_000), Millis(20_000)));
        let entry = recording.entry(&changes);
        assert_eq!((&*entry.title, &*entry.app), ("How to book", "Notes"));
        assert_eq!((entry.width, entry.height), (1_280, 720));
        assert_eq!((entry.kind, entry.seconds), (Kind::Video, 37.5));
        assert_eq!(entry.recording.as_deref(), Some("20270102-090507"));
        assert_eq!(entry.file, None, "nobody saved it yet");
        changes.hide(Area::default(), Part::between(Millis(0), Millis(9)));
        assert_eq!(recording.entry(&changes).title, "");
    }

    /// The small picture would show what the person has just hidden.
    #[test]
    fn a_small_picture_does_not_outlive_a_change() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded(7)).unwrap();
        let changes = recording.changes().unwrap();
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        assert_eq!(recording.small(), None);
        assert!(recording.keep_small(b"a picture", &changes).unwrap());
        assert_eq!(fs::read(recording.small().unwrap()).unwrap(), b"a picture");
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        assert_eq!(recording.small(), None);
        assert!(recording.keep_small(b"another one", &changes).unwrap());
        let folder = recording.folder().to_owned();
        recording.take_back().unwrap();
        assert_eq!(Recording::open(&folder), Err(NotOpened::NotThere));
        assert!(!folder.exists());
    }

    /// Somebody hides something while the picture is still drawn.
    #[test]
    fn a_small_picture_that_comes_too_late_is_not_kept() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded(7)).unwrap();
        let before = recording.changes().unwrap();
        let mut changes = before.clone();
        changes.hide(Area::default(), Part::between(Millis(0), Millis(9)));
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        assert!(!recording.keep_small(b"an old one", &before).unwrap());
        assert_eq!(recording.small(), None);
        changes.unknown.insert("silent".into(), 7.into());
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        let changes = recording.changes().unwrap();
        assert!(!recording.keep_small(b"too much", &changes).unwrap());
        assert_eq!(recording.small(), None);

        let gone = Recording::create(&place.0, recorded(8)).unwrap();
        let (folder, changes) = (gone.folder().to_owned(), gone.changes().unwrap());
        gone.clone().take_back().unwrap();
        assert!(!gone.keep_small(b"of nothing", &changes).unwrap());
        assert!(!folder.exists());
    }

    #[test]
    fn the_small_picture_shows_something_that_is_left() {
        let recorded = recorded(7);
        let mut changes = Changes::first(&recorded);
        assert_eq!(changes.moment_to_show(&recorded), Millis(1_500));
        changes.start = Millis(12_000);
        assert_eq!(changes.moment_to_show(&recorded), Millis(13_000));
        changes.end = Some(Millis(12_600));
        assert_eq!(changes.moment_to_show(&recorded), Millis(12_300));
        let nothing = Recorded::default();
        assert_eq!(changes.moment_to_show(&nothing), Millis(0));
    }
}
