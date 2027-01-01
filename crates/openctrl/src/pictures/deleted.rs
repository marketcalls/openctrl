//! What was deleted, as long as openctrl runs: each step with everything that it takes to bring it back.

use super::desk::Desk;
use super::files;
use super::library::Library;
use super::locked;
use crate::ending;
use openctrl_core::album::{Id, NOT_THERE, Removed, SavedFile, TOO_LATE, Whereabouts};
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
    /// Nothing if there was no file, or if it stays.
    file: Option<Trashed>,
    stays: Option<Stays>,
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

impl Deleted {
    /// What cannot go stays as a whole, and the person hears why.
    pub fn delete(
        &self,
        ids: &[Id],
        library: &Library,
        desk: &dyn Desk,
        look: &Look,
    ) -> Result<Deletion, String> {
        let (mut step, mut stays) = (Step::new(), None);
        for id in ids {
            match delete(id, library, desk, look) {
                Ok(one) => step.push(one),
                Err(why) => stays = stays.or(Some(why)),
            }
        }
        if step.is_empty() {
            return Err(stays.unwrap_or_else(|| NOT_THERE.into()));
        }
        let mut left = step.iter().filter_map(|it| it.stays.as_ref());
        let (first, more) = (left.next(), left.count());
        let mut told = match (step.len(), first) {
            (1, None) => "The picture is deleted".into(),
            (1, Some(_)) => "It is out of your pictures".into(),
            (count, None) => format!("{count} pictures are deleted"),
            (count, Some(_)) => format!("{count} are out of your pictures"),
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
            number: self.keeps(step, library),
            told,
        })
    }

    fn keeps(&self, step: Step, library: &Library) -> u64 {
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
            forget(step, library);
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
        let (mut left, mut count) = (Step::new(), 0);
        let (mut stays, mut file) = (None, None);
        for one in step {
            match library.with(|album| album.put_back(&one.removed)) {
                Ok(id) => {
                    count += 1;
                    file = file.or(file_back(&id, one, library).err());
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
        if count == 0 {
            return Back {
                told: Err(stays.unwrap_or_else(|| TOO_LATE.into())),
                is_left,
            };
        }
        let mut told = match count {
            1 => "The picture is back".into(),
            count => format!("{count} pictures are back"),
        };
        if let Some(why) = file {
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
    pub fn let_go(&self, library: &Library) {
        for (_, step) in std::mem::take(&mut locked(&self.0).all) {
            forget(step, library);
        }
    }
}

/// The file of a picture, and where it is now.
type Look<'a> = dyn Fn(&Id) -> Option<(SavedFile, Whereabouts)> + 'a;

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

impl One {
    fn has_lost_its_file(&self) -> bool {
        self.file.as_ref().is_some_and(|it| !it.can_come_back())
    }
}

fn delete(id: &Id, library: &Library, desk: &dyn Desk, look: &Look) -> Result<One, String> {
    let found = look(id);
    let removed = library.with(|album| album.remove(id))?;
    let gone = |removed, file, stays| {
        Ok(One {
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
    match desk.to_trash(&file, removed.folder()) {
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

fn forget(step: Step, library: &Library) {
    for one in step {
        drop(one.file);
        library.with(|album| album.forget(one.removed));
    }
}
