//! What was deleted, as long as openctrl runs: each step with everything that it takes to bring it back.
//!
//! With a video its whole recording goes, too. As long as somebody can bring it back, it waits in a folder of openctrl, because a Mac
//! lets nobody take anything out of its trash. Then it goes into the trash of the system. If openctrl ends before that, the next start
//! does it.

use super::desk::Desk;
use super::files;
use super::library::Library;
use super::locked;
use crate::ending;
use crate::films::folders::{Aside, Folders};
use openctrl_core::album::{Id, Kind, NOT_THERE, Removed, SavedFile, TOO_LATE, Whereabouts};
use openctrl_desktop::keep::{NotTrashed, Trashed};
use openctrl_ui::{Back, Deletion};
use std::collections::VecDeque;
use std::path::PathBuf;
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
    /// Nothing if there was no file, or if it stays.
    file: Option<Trashed>,
    stays: Option<Stays>,
    /// Of a video.
    recording: Option<Aside>,
}

/// A file that is not deleted although its picture is out of the library. Otherwise nobody would ever get that out.
struct Stays {
    file: PathBuf,
    /// Or else the trash does not take it.
    is_out_of_reach: bool,
}

/// As the system calls it.
const TRASH: &str = match cfg!(windows) {
    true => "the recycle bin",
    false => "the trash",
};

/// What somebody needs who deletes one.
pub struct Around<'a> {
    pub library: &'a Library,
    pub recordings: &'a Folders,
    pub desk: &'a dyn Desk,
    /// The file of a picture or a video, and where it is now.
    pub look: &'a dyn Fn(&Id) -> Option<(SavedFile, Whereabouts)>,
}

impl Deleted {
    /// What cannot go stays as a whole, and the person hears why.
    pub fn delete(&self, ids: &[Id], around: &Around) -> Result<Deletion, String> {
        let (mut step, mut stays) = (Step::new(), None);
        for id in ids {
            match delete(id, around) {
                Ok(one) => step.push(one),
                Err(why) => stays = stays.or(Some(why)),
            }
        }
        if step.is_empty() {
            return Err(stays.unwrap_or_else(|| NOT_THERE.into()));
        }
        let kinds: Vec<_> = step.iter().map(|it| it.kind).collect();
        let mut left = step.iter().filter_map(|it| it.stays.as_ref());
        let (first, more) = (left.next(), left.count());
        let mut told = match (&kinds[..], first) {
            (_, None) => format!("{} deleted", are(&kinds)),
            ([_], Some(_)) => format!("It is out of your {}", what(&kinds)),
            (all, Some(_)) => format!("{} are out of your {}", all.len(), what(&kinds)),
        };
        if let Some(why) = stays {
            told += &format!(", but not all. {why}");
        }
        if let Some(first) = first {
            told += &format!("\n{}", first.why());
        }
        if more > 0 {
            told += &format!(" The same with {more} more.");
        }
        if step.iter().any(One::has_lost_its_file) {
            told += &format!("\n{NO_COPY}");
        }
        Ok(Deletion {
            number: self.keeps(step, around.library, around.desk),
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

impl Stays {
    fn why(&self) -> String {
        let folder = files::folder_of(&self.file);
        let name = self.file.file_name().unwrap_or_default();
        let name = name.to_string_lossy();
        match self.is_out_of_reach {
            true => format!(
                "Its file “{name}” is not deleted: {folder} is not there now, for example because its disk is not connected."
            ),
            false => {
                format!("Its file “{name}” is still in {folder}, because {TRASH} does not take it.")
            }
        }
    }
}

/// The beginning of what the person hears, such as "The video is".
fn are(kinds: &[Kind]) -> String {
    match kinds {
        [Kind::Picture] => "The picture is".into(),
        [_] => "The video is".into(),
        _ => format!("{} {} are", kinds.len(), what(kinds)),
    }
}

fn what(kinds: &[Kind]) -> &'static str {
    let is_picture = |kind: &Kind| *kind == Kind::Picture;
    match (kinds.iter().any(is_picture), kinds.iter().all(is_picture)) {
        (_, true) => "pictures",
        (true, false) => "pictures and videos",
        (false, _) => "videos",
    }
}

impl One {
    fn has_lost_its_file(&self) -> bool {
        self.file.as_ref().is_some_and(|it| !it.can_come_back())
    }
}

fn delete(id: &Id, around: &Around) -> Result<One, String> {
    let entry = around.library.with(|album| album.get(id).cloned());
    let entry = entry.ok_or(NOT_THERE)?;
    // First, because it may have to stay, and nothing else has happened yet.
    let recording = around.recordings.set_aside(&entry)?;
    match delete_entry(id, around) {
        Ok(gone) => Ok(One {
            removed: gone.removed,
            kind: entry.kind,
            file: gone.file,
            stays: gone.stays,
            recording,
        }),
        Err(why) => {
            // If that fails, it goes into the trash with the next start, and the person finds it there.
            let _ = recording.map(|it| it.back());
            Err(why)
        }
    }
}

/// What is not in the library any more, and the file that the person has saved.
struct Gone {
    removed: Removed,
    file: Option<Trashed>,
    stays: Option<Stays>,
}

fn delete_entry(id: &Id, around: &Around) -> Result<Gone, String> {
    let library = around.library;
    let found = (around.look)(id);
    let removed = library.with(|album| album.remove(id))?;
    let gone = |removed, file, stays| {
        Ok(Gone {
            removed,
            file,
            stays,
        })
    };
    let stays = |file, is_out_of_reach| {
        Some(Stays {
            file,
            is_out_of_reach,
        })
    };
    let file = match found {
        Some((_, Whereabouts::There(file) | Whereabouts::Renamed(file))) => file,
        Some((saved, Whereabouts::OutOfReach)) => {
            return gone(removed, None, stays(saved.file, true));
        }
        Some((_, Whereabouts::Gone)) | None => return gone(removed, None, None),
    };
    match around.desk.to_trash(&file, removed.folder()) {
        Ok(trashed) => gone(removed, Some(trashed), None),
        Err(NotTrashed::NoTrash) => gone(removed, None, stays(file, false)),
        // Somebody else was quicker.
        Err(_) if !file.exists() => gone(removed, None, None),
        Err(NotTrashed::Because(why)) => match library.with(|album| album.put_back(&removed)) {
            Ok(_) => {
                library.with(|album| album.forget(removed));
                Err(why)
            }
            // Then it waits for "undo", and its file is where it was.
            Err(_) => gone(removed, None, None),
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
