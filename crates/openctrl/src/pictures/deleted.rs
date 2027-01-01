//! What was deleted, as long as openctrl runs: each step with everything that it takes to bring it back.
//!
//! With a video its whole recording goes, too. As long as somebody can bring it back, it waits in a folder of openctrl, because a Mac
//! lets nobody take anything out of its trash. Then it goes into the trash of the system. If openctrl ends before that, the next start
//! does it.

use super::desk::Desk;
use super::library::Library;
use super::locked;
use crate::ending;
use crate::films::folders::{Aside, Folders};
use openctrl_core::album::{Id, Kind, NOT_THERE, Removed, TOO_LATE, Whereabouts};
use openctrl_desktop::keep::Trashed;
use openctrl_ui::{Back, Deletion};
use std::collections::VecDeque;
use std::sync::Mutex;

/// More steps than that nobody takes back.
pub const MOST: usize = 20;
const NO_COPY: &str =
    "I cannot bring a file back myself this time. If you want it again, say “open the trash”.";

/// All that went with one sentence.
type Step = Vec<One>;

#[derive(Default)]
pub struct Deleted(Mutex<Steps>);

#[derive(Default)]
struct Steps {
    /// Each with its number, the oldest first.
    all: VecDeque<(u64, Step)>,
    /// So many were there since the start, so no two have the same number.
    count: u64,
}

struct One {
    removed: Removed,
    kind: Kind,
    /// Nothing if there was no file.
    file: Option<Trashed>,
    /// Of a video.
    recording: Option<Aside>,
}

impl Deleted {
    /// What cannot go stays as a whole, and the person hears why.
    pub fn delete(
        &self,
        ids: &[Id],
        library: &Library,
        recordings: &Folders,
        desk: &dyn Desk,
    ) -> Result<Deletion, String> {
        let (mut step, mut stays) = (Step::new(), None);
        for id in ids {
            match delete(id, library, recordings, desk) {
                Ok(one) => step.push(one),
                Err(why) => stays = stays.or(Some(why)),
            }
        }
        if step.is_empty() {
            return Err(stays.unwrap_or_else(|| NOT_THERE.into()));
        }
        let kinds: Vec<_> = step.iter().map(|it| it.kind).collect();
        let mut told = format!("{} deleted", are(&kinds));
        if let Some(why) = stays {
            told += &format!(", but not all. {why}");
        }
        if step.iter().any(One::has_lost_its_file) {
            told += &format!("\n{NO_COPY}");
        }
        Ok(Deletion {
            number: self.keeps(step, library, desk),
            told,
        })
    }

    fn keeps(&self, step: Step, library: &Library, desk: &dyn Desk) -> u64 {
        let mut steps = locked(&self.0);
        steps.count += 1;
        let number = steps.count;
        steps.all.push_back((number, step));
        let oldest = match steps.all.len() > MOST {
            true => steps.all.pop_front(),
            false => None,
        };
        drop(steps);
        if let Some((_, step)) = oldest {
            forget(step, library, desk);
        }
        number
    }

    /// Only what went with this number. What does not come back can be tried again with the same one.
    pub fn bring_back(&self, number: u64, library: &Library) -> Back {
        let mut steps = locked(&self.0);
        let at = steps.all.iter().position(|(it, _)| *it == number);
        let Some((_, step)) = at.and_then(|at| steps.all.remove(at)) else {
            return Back {
                told: Err(TOO_LATE.into()),
                is_left: false,
            };
        };
        drop(steps);
        let (mut left, mut kinds) = (Step::new(), Vec::new());
        let (mut stays, mut lost) = (None, None);
        for one in step {
            // Before its entry, or the library would show a video that is not there.
            if let Some(why) = one.recording.as_ref().and_then(|it| it.back().err()) {
                left.push(one);
                stays = stays.or(Some(why));
                continue;
            }
            match library.with(|album| album.put_back(&one.removed)) {
                Ok(id) => {
                    kinds.push(one.kind);
                    lost = lost.or(file_back(&id, one, library).err());
                }
                Err(why) => {
                    if why != TOO_LATE {
                        left.push(one);
                    }
                    stays = stays.or(Some(why));
                }
            }
        }
        let is_left = !left.is_empty();
        if is_left {
            let mut steps = locked(&self.0);
            let at = steps.all.partition_point(|(it, _)| *it < number);
            steps.all.insert(at, (number, left));
        }
        if kinds.is_empty() {
            return Back {
                told: Err(stays.unwrap_or_else(|| TOO_LATE.into())),
                is_left,
            };
        }
        let mut told = format!("{} back", are(&kinds));
        if let Some(why) = lost {
            told += &format!(", but its file is not. {why}");
        }
        if let Some(why) = stays {
            told += &format!("\nNot all came back. {why}");
        }
        Back {
            told: Ok(told),
            is_left,
        }
    }

    /// openctrl is about to end, and then nobody can bring it back.
    pub fn let_go(&self, library: &Library, desk: &dyn Desk) {
        for (_, step) in std::mem::take(&mut locked(&self.0).all) {
            forget(step, library, desk);
        }
    }
}

/// The beginning of what the person hears, such as "The video is".
fn are(kinds: &[Kind]) -> String {
    let is_picture = |kind: &Kind| *kind == Kind::Picture;
    let has_pictures = kinds.iter().any(is_picture);
    match kinds {
        [one] if is_picture(one) => "The picture is".into(),
        [_] => "The video is".into(),
        _ if kinds.iter().all(is_picture) => format!("{} pictures are", kinds.len()),
        _ if has_pictures => format!("{} pictures and videos are", kinds.len()),
        _ => format!("{} videos are", kinds.len()),
    }
}

impl One {
    fn has_lost_its_file(&self) -> bool {
        self.file.as_ref().is_some_and(|it| !it.can_come_back())
    }
}

fn delete(
    id: &Id,
    library: &Library,
    recordings: &Folders,
    desk: &dyn Desk,
) -> Result<One, String> {
    let entry = library.with(|album| album.get(id).cloned());
    let entry = entry.ok_or(NOT_THERE)?;
    // First, because it may have to stay, and nothing else has happened yet.
    let recording = recordings.set_aside(&entry)?;
    match delete_entry(id, library, desk) {
        Ok((removed, file)) => Ok(One {
            removed,
            kind: entry.kind,
            file,
            recording,
        }),
        Err(why) => {
            // If that fails, it goes into the trash with the next start, and the person finds it there.
            let _ = recording.map(|it| it.back());
            Err(why)
        }
    }
}

/// With the file that the person has saved.
fn delete_entry(
    id: &Id,
    library: &Library,
    desk: &dyn Desk,
) -> Result<(Removed, Option<Trashed>), String> {
    let (removed, file) = library.with(|album| {
        let file = match album.whereabouts(id) {
            Whereabouts::There(file) | Whereabouts::Renamed(file) => Some(file),
            Whereabouts::Gone | Whereabouts::Never => None,
        };
        album.remove(id).map(|removed| (removed, file))
    })?;
    let Some(file) = file else {
        return Ok((removed, None));
    };
    match desk.to_trash(&file, removed.folder()) {
        Ok(trashed) => Ok((removed, Some(trashed))),
        // Somebody else was quicker.
        Err(_) if !file.exists() => Ok((removed, None)),
        Err(why) => match library.with(|album| album.put_back(&removed)) {
            Ok(_) => {
                library.with(|album| album.forget(removed));
                Err(ending::in_words(why))
            }
            // Then it waits for "undo", and its file is where it was.
            Err(_) => Ok((removed, None)),
        },
    }
}

/// Its entry is there again, and may have got another id.
fn file_back(id: &Id, one: One, library: &Library) -> Result<(), String> {
    let back = one.file.as_ref().map(Trashed::back).transpose();
    // The copy lies in the folder that goes now.
    drop(one.file);
    library.with(|album| {
        album.forget(one.removed);
        match back {
            Ok(Some(saved)) => album.change(id, |entry| {
                // The same file, only in another place.
                let looks = entry.file_looks.clone();
                entry.saved_as(saved.file, looks);
            }),
            Ok(None) => Ok(()),
            Err(why) => Err(ending::in_words(why)),
        }
    })
}

fn forget(step: Step, library: &Library, desk: &dyn Desk) {
    for one in step {
        drop(one.file);
        if let Some(recording) = one.recording {
            let _ = desk.recording_to_trash(recording.folder()); // or the next start does it
        }
        library.with(|album| album.forget(one.removed));
    }
}
