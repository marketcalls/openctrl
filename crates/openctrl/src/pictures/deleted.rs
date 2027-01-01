//! What was deleted, as long as openctrl runs: each step with everything that it takes to bring it back.

use super::desk::Desk;
use super::library::Library;
use super::locked;
use crate::ending;
use openctrl_core::album::{Id, NOT_THERE, Removed, Whereabouts};
use openctrl_desktop::keep::Trashed;
use openctrl_ui::Told;
use std::sync::Mutex;

/// More steps than that nobody takes back.
const MOST: usize = 20;
const NOTHING: &str = "There is nothing to bring back.";
const NO_COPY: &str =
    "I cannot bring a file back myself this time. If you want it again, say “open the trash”.";

/// All that went with one sentence.
type Step = Vec<One>;

#[derive(Default)]
pub struct Deleted(Mutex<Vec<Step>>);

struct One {
    removed: Removed,
    /// Nothing if there was no file.
    file: Option<Trashed>,
}

impl Deleted {
    /// What cannot go stays as a whole, and the person hears why.
    pub fn delete(&self, ids: &[Id], library: &Library, desk: &dyn Desk) -> Told {
        let (mut step, mut stays) = (Step::new(), None);
        for id in ids {
            match delete(id, library, desk) {
                Ok(one) => step.push(one),
                Err(why) => stays = stays.or(Some(why)),
            }
        }
        if step.is_empty() {
            return Err(stays.unwrap_or_else(|| NOT_THERE.into()));
        }
        let mut told = match step.len() {
            1 => "The picture is deleted".into(),
            count => format!("{count} pictures are deleted"),
        };
        if let Some(why) = stays {
            told += &format!(", but not all. {why}");
        }
        if step.iter().any(One::has_lost_its_file) {
            told += &format!("\n{NO_COPY}");
        }
        let mut steps = locked(&self.0);
        steps.push(step);
        if steps.len() > MOST {
            forget(steps.remove(0), library);
        }
        Ok(told)
    }

    /// The last step. What does not come back can be tried again.
    pub fn bring_back(&self, library: &Library) -> Told {
        let step = locked(&self.0).pop().ok_or(NOTHING)?;
        let (mut left, mut count) = (Step::new(), 0);
        let (mut stays, mut file) = (None, None);
        for one in step {
            match library.with(|album| album.put_back(&one.removed)) {
                Ok(id) => {
                    count += 1;
                    file = file.or(file_back(&id, one, library).err());
                }
                Err(why) => {
                    stays = stays.or(Some(why));
                    left.push(one);
                }
            }
        }
        if !left.is_empty() {
            locked(&self.0).push(left);
        }
        if count == 0 {
            return Err(stays.unwrap_or_else(|| NOTHING.into()));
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
        Ok(told)
    }

    /// openctrl is about to end, and then nobody can bring it back.
    pub fn let_go(&self, library: &Library) {
        for step in locked(&self.0).drain(..) {
            forget(step, library);
        }
    }
}

impl One {
    fn has_lost_its_file(&self) -> bool {
        self.file.as_ref().is_some_and(|it| !it.can_come_back())
    }
}

fn delete(id: &Id, library: &Library, desk: &dyn Desk) -> Result<One, String> {
    let (removed, file) = library.with(|album| {
        let file = match album.whereabouts(id) {
            Whereabouts::There(file) | Whereabouts::Renamed(file) => Some(file),
            Whereabouts::Gone | Whereabouts::Never => None,
        };
        album.remove(id).map(|removed| (removed, file))
    })?;
    let Some(file) = file else {
        return Ok(One {
            removed,
            file: None,
        });
    };
    match desk.to_trash(&file, removed.folder()) {
        Ok(trashed) => Ok(One {
            removed,
            file: Some(trashed),
        }),
        // Somebody else was quicker.
        Err(_) if !file.exists() => Ok(One {
            removed,
            file: None,
        }),
        Err(why) => match library.with(|album| album.put_back(&removed)) {
            Ok(_) => {
                library.with(|album| album.forget(removed));
                Err(ending::in_words(why))
            }
            // Then it waits for "undo", and its file is where it was.
            Err(_) => Ok(One {
                removed,
                file: None,
            }),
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
