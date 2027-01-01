//! The videos in the library that they share with the pictures. What is made of one stands in `films/`.
//!
//! As long as there is a recording, everything that is shown of a video is made of it, with the changes that were kept last. The album
//! only says that they are the same ones as those in the file that the person saved.

use super::disks::FOR_THE_PERSON;
use super::library::Library;
use super::{Store, files, locked, small};
use crate::films::folders::Folders;
use openctrl_core::album::{Album, Entry, Id, Kept, NOT_THERE, SavedFile, Time, Whereabouts};
use openctrl_core::film::{Changes, NextId, Part, Recording, Steps};
use openctrl_desktop::{film, video};
use openctrl_picture::{About, Pixmap, Thing, file};
use openctrl_ui::Pictures;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

const NOT_READ: &str = "I could not read the words in the video at this moment.";
const SAY_WHERE: &str =
    "Say where it is, such as “hide the top left corner”, or press “Hide” and draw around it.";

const NOT_KEPT: &str = "I could not keep what you changed in this video, because the disk did not take it.\nMake some room on it, and say it \
                        again.";
const HELD: &str = "What you changed in this video is kept, but another app has a copy of it open that is from before that.\nClose it \
                    there, and say “copy it” again.";
const NO_FILE: &str =
    "The saved file of this video is not there, or the video was changed.\nSay “save it” again.";
const NOT_LET_GO: &str = "I could not delete the recording of this video. Another app may have it open.\nClose it there, and say it again.";
/// What a video is called that shows more than one app, or none.
const RECORDING: &str = "Recording";

/// Two videos with the same text here look and sound the same.
pub fn looks(changes: &Changes) -> String {
    let changes = Changes {
        next_id: NextId(0), // it says nothing about the video
        ..changes.clone()
    };
    let text = serde_json::to_vec(&changes).unwrap_or_default();
    Sha256::digest(&text)
        .iter()
        .map(|it| format!("{it:02x}"))
        .collect()
}

/// As the library shows it, and how its file is called: "Notes 2027-01-01 at 10.42.07". Never the title of the window.
pub fn usual_name(entry: &Entry) -> String {
    let app = match entry.app.trim() {
        "" => RECORDING.into(),
        app => app.into(),
    };
    files::usual_name(&About {
        app,
        title: String::new(),
        taken: entry.taken,
        unread: None,
    })
}

/// The colors are in another order there. Nothing is transparent, so nothing else has to change.
pub fn pixmap(picture: &video::Picture) -> Option<Pixmap> {
    let mut same = Pixmap::new(picture.width, picture.height)?;
    let from = picture.pixels.as_chunks::<4>().0;
    for (to, [blue, green, red, _]) in same.data_mut().as_chunks_mut().0.iter_mut().zip(from) {
        *to = [*red, *green, *blue, 255];
    }
    Some(same)
}

impl Store {
    pub fn recordings(&self) -> &Folders {
        &self.recordings
    }

    /// A video that can still be cut.
    pub fn video(&self, id: &Id) -> Result<(Entry, Recording), String> {
        let entry = self.entry(id)?;
        let recording = self.recordings.open(&entry)?;
        Ok((entry, recording))
    }

    /// Each recording is there only once, however many ask for it at the same time.
    pub fn add_recording(&self, recording: &Recording, changes: &Changes) -> Result<Id, String> {
        let name = recording.name();
        let entry = Entry {
            held: Some(held(recording, self.now())),
            looks: Some(looks(changes)),
            ..recording.entry(changes)
        };
        self.library.with(|album| match of_recording(album, &name) {
            Some(id) => Ok(id),
            None => album.add(entry, None),
        })
    }

    /// The video that was made of this recording.
    pub fn of_recording(&self, name: &str) -> Option<Id> {
        self.library.with(|album| of_recording(album, name))
    }

    /// Nothing of the library shows any more how it was before, as soon as this is back. First the album: if only one of the two works,
    /// nobody may take an old file for a new one.
    pub fn keep_changes(&self, id: &Id, changes: &Changes, steps: &Steps) -> Result<(), String> {
        let recording = self.recordings.look_into(&self.entry(id)?)?;
        self.library.uses(id);
        let now = recording.entry(changes);
        let held = held(&recording, self.now());
        self.change_entry(id, |entry| {
            (entry.title, entry.seconds) = (now.title, now.seconds);
            entry.looks = Some(looks(changes));
            entry.held = Some(held);
        })?;
        let kept = recording.keep_changes(changes, steps);
        self.small.forget(id);
        kept.map_err(|why| {
            let is_written = recording.changes().is_ok_and(|it| it == *changes);
            let is_held = is_written && why.kind() != io::ErrorKind::StorageFull;
            if is_held { HELD } else { NOT_KEPT }.into()
        })
    }

    /// The person said these to openctrl, and the recording had ended before they were understood. So they are cut out like all others, if
    /// nobody has worked on the video since. `commands` are all of the recording, and there are never fewer of them later.
    pub fn cuts_out_late(&self, id: &Id, commands: &[Part]) -> Result<(), String> {
        let mut recording = self.recordings.look_into(&self.entry(id)?)?;
        if recording.was_changed() || recording.recorded.own_commands.len() >= commands.len() {
            return Ok(());
        }
        recording.recorded.own_commands = commands.to_vec().into();
        let changes = Changes::first(&recording.recorded);
        let now = recording.entry(&changes);
        self.change_entry(id, |entry| {
            entry.seconds = now.seconds;
            entry.looks = Some(looks(&changes));
        })?;
        recording.write().map_err(|_| NOT_KEPT.into())
    }

    /// Recordings that were deleted before openctrl ended. Nobody can say "undo" any more.
    pub fn trashes_what_was_deleted(&self) {
        for folder in self.recordings.left_aside() {
            let _ = self.desk.recording_to_trash(&folder); // or the next start does it
        }
    }

    /// Somebody works on it, so nobody lets go of its recording.
    pub fn uses_video(&self, id: &Id) {
        self.library.uses(id);
        let now = self.now();
        // If that cannot be noted, its recording goes a little earlier.
        let _ = self.change_entry(id, |entry| {
            if let Some(held) = &mut entry.held {
                held.used = now;
            }
        });
    }

    pub fn change_entry(&self, id: &Id, change: impl FnOnce(&mut Entry)) -> Result<(), String> {
        self.library.with(|album| album.change(id, change))
    }

    /// What it looks like now, as the album notes it. Two files with the same text here show the same.
    pub fn looks_of(&self, id: &Id) -> Result<Option<String>, String> {
        self.entry(id).map(|entry| entry.looks)
    }

    /// Its saved file, if that shows the video as it is now. Nothing that was hidden later is in it.
    pub fn file_as_it_looks(&self, id: &Id) -> Option<PathBuf> {
        let is_same = self.entry(id).is_ok_and(|it| it.file_is_as_it_looks());
        match is_same.then(|| self.look(id, FOR_THE_PERSON))?? {
            (_, Whereabouts::There(file) | Whereabouts::Renamed(file)) => Some(file),
            _ => None,
        }
    }

    /// `looks` is that of a file that has everything that the video has. A GIF and a smaller one do not, and they never take the place
    /// of one that does.
    pub fn video_is_saved(
        &self,
        id: &Id,
        file: &Path,
        looks: Option<String>,
    ) -> Result<(), String> {
        self.change_entry(id, |entry| {
            if looks.is_some() || !entry.file_is_as_it_looks() {
                entry.saved_as(file.into(), looks);
            }
        })
    }

    /// What can be read in a picture of a video. An error says why nobody can read it, or the person would believe that what they want
    /// to hide is not there.
    pub fn things_in(
        &self,
        picture: &Pixmap,
        scale: f32,
        about: &About,
    ) -> Result<Vec<Thing>, String> {
        let not_read = |why: &str| format!("{NOT_READ}\n{why}\n{SAY_WHERE}");
        let sheet = files::sheet(picture, scale, about, &*self.desk);
        let sheet = sheet.ok_or_else(|| not_read("It is no picture that I know."))?;
        match &sheet.about.unread {
            Some(why) => Err(not_read(why)),
            None => Ok(sheet.things.to_vec()),
        }
    }

    /// A new picture, as if it had just been taken.
    pub fn keep_moment(&self, picture: &Pixmap, scale: f32, about: &About) -> Result<Id, String> {
        self.keep(&files::with_words(picture, scale, about, &*self.desk))
    }

    /// The finished picture of one moment, for the library.
    pub(super) fn small_of_video(&self, id: &Id, entry: &Entry) -> Option<Arc<Pixmap>> {
        let Some(folder) = self.recordings.of(entry) else {
            // Only the file is left, and nothing of it is hidden any more.
            let bytes = self.library.with(|album| album.small(id))?;
            return file::read(&bytes).map(Arc::new);
        };
        let _only_once = locked(&self.drawing);
        if let Some(known) = self.small.get(id) {
            return known;
        }
        let recording = film::open(&folder).ok()?;
        let changes = recording.changes().ok()?;
        let small = small_picture(&recording, &changes);
        self.small.put(id, small.clone());
        // Whoever keeps changes writes them first, and then forgets this picture. So one of the two sees the other.
        if recording.changes().ok().as_ref() == Some(&changes) {
            return small;
        }
        self.small.forget(id);
        None
    }
}

/// Once a day, with everything else that the library lets go. `looks` asks the disk, as the library does for the person.
pub(super) fn tidy(
    library: &Library,
    recordings: &Folders,
    now: Time,
    looks: &dyn Fn(&SavedFile) -> Whereabouts,
) {
    let mut stays = library.in_use();
    // One that stays can mean that another one has to go, so it is asked again after each.
    while let Some(id) = library.with(|album| {
        let goes = album.recordings_to_let_go(now, &stays);
        goes.into_iter().next().map(|(id, _)| id)
    }) {
        let _ = let_go(&id, library, recordings, looks); // or tomorrow
        stays.push(id);
    }
}

/// Only the saved file is left. The person knows that one, so the library shows what it showed. If they deleted that file, or nobody can
/// say where it is now, the recording is all that there is, and it stays.
fn let_go(
    id: &Id,
    library: &Library,
    recordings: &Folders,
    looks: &dyn Fn(&SavedFile) -> Whereabouts,
) -> Result<(), String> {
    let entry = library.with(|album| album.get(id).cloned());
    let entry = entry.ok_or(NOT_THERE)?;
    if !has_its_file(id, library, looks) {
        return Err(NO_FILE.into());
    }
    let recording = recordings.open(&entry)?;
    let small = recording
        .changes()
        .ok()
        .and_then(|it| small_picture(&recording, &it))
        .and_then(|it| small::of(&it));
    if let Some((_, bytes)) = small {
        let _ = library.with(|album| album.keep_small(id, Some(&bytes)));
    }
    // That took a while, and nobody can bring the recording back.
    let was_used = library.with(|album| {
        let as_before = |now: &Entry| now.held == entry.held && now.file_is_as_it_looks();
        !album.get(id).is_some_and(as_before)
    });
    if was_used || library.in_use().contains(id) || !has_its_file(id, library, looks) {
        return Err(NO_FILE.into());
    }
    recording.take_back().map_err(|_| NOT_LET_GO)?;
    library.with(|album| album.recording_is_gone(id))
}

/// Whether the disk still has the file that stands for the video. Nobody holds the album while it looks.
fn has_its_file(id: &Id, library: &Library, looks: &dyn Fn(&SavedFile) -> Whereabouts) -> bool {
    let Some(saved) = library.with(|album| album.saved_file(id)) else {
        return false;
    };
    match looks(&saved) {
        Whereabouts::There(_) => true,
        Whereabouts::Renamed(now) => {
            library.with(|album| album.was_renamed(id, &saved, &now));
            true
        }
        Whereabouts::Gone | Whereabouts::OutOfReach => false,
    }
}

fn of_recording(album: &Album, name: &str) -> Option<Id> {
    let mut all = album.entries();
    let is_it = |entry: &Entry| entry.recording.as_deref() == Some(name);
    all.find(|(_, entry)| is_it(entry))
        .map(|(id, _)| id.clone())
}

fn held(recording: &Recording, now: [i32; 6]) -> Kept {
    Kept {
        bytes: recording.bytes(),
        used: now,
    }
}

/// The one that lies beside the recording, or a new one.
fn small_picture(recording: &Recording, changes: &Changes) -> Option<Arc<Pixmap>> {
    let there = recording.small().and_then(|it| fs::read(it).ok());
    if let Some(small) = there.and_then(|it| file::read(&it)) {
        return Some(Arc::new(small));
    }
    let at = changes.moment_to_show(&recording.recorded);
    let picture = film::picture_at(recording, changes, at).ok()?;
    let (small, bytes) = small::of(&pixmap(&picture)?)?;
    // If it cannot be kept, somebody makes it once more after the next start.
    let _ = recording.keep_small(&bytes, changes);
    Some(small)
}
