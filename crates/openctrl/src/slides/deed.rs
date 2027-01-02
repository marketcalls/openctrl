//! Takes back what one command did with presentations, and does it again. A presentation that was new goes into the trash, and a
//! changed one gets back what stood in it before. Somebody may have worked on it in the meantime. Then it stays as it is, and the
//! person hears that.

use super::version::Version;
use super::{Slides, called};
use crate::ending;
use openctrl_core::screen::{Signal, Trouble};
use openctrl_core::slides::{self, Closed, NotWritten};
use openctrl_core::task::Outcome;
use openctrl_desktop::keep::{NotTrashed, Trashed};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What one command did, as long as the person can say "undo that". Clones belong together.
#[derive(Clone, Default)]
pub struct Deed(Arc<Mutex<Vec<Change>>>);

/// What became of one file. All portions of a presentation are one of these.
struct Change {
    /// What stood in the file. Nothing if the command made it.
    before: Option<Version>,
    now: Version,
    back: Option<Back>,
}

/// It was taken back.
struct Back {
    /// Only for a file that was new.
    trashed: Option<Trashed>,
    was_shown: bool,
}

/// What the way back does on the screen.
pub trait Windows {
    /// See [`openctrl_core::slides::close`].
    fn close(&mut self, file: &Path) -> Result<Closed, Outcome>;

    /// See [`openctrl_core::slides::may_come_up`].
    fn may_come_up(&mut self) -> bool;
}

/// A test mostly only says what becomes of the window.
#[cfg(test)]
impl<T: FnMut(&Path) -> Result<Closed, Outcome>> Windows for T {
    fn close(&mut self, file: &Path) -> Result<Closed, Outcome> {
        self(file)
    }

    fn may_come_up(&mut self) -> bool {
        true
    }
}

impl PartialEq for Deed {
    fn eq(&self, other: &Deed) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Without the names of the files.
impl fmt::Debug for Deed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Deed with {} presentations", self.changes().len())
    }
}

impl Deed {
    /// Nobody leaves one half done: what fails stays as it was.
    fn changes(&self) -> MutexGuard<'_, Vec<Change>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A coding agent sends a long presentation in several calls, and they are one deed.
    pub fn still_grows(&self) -> bool {
        let changes = self.changes();
        changes.iter().any(|it| it.back.is_none() && it.now.goes_on)
    }

    /// All of it, or what is left of it.
    pub fn is_there(&self) -> bool {
        self.changes().iter().any(|it| it.back.is_none())
    }

    /// Or a part of it.
    pub fn is_taken_back(&self) -> bool {
        self.changes().iter().any(|it| it.back.is_some())
    }

    /// `before` is what this file held until now.
    pub(super) fn wrote(&self, before: Option<Version>, now: Version) {
        let mut changes = self.changes();
        let of_this_file = changes.iter().position(|it| it.now.file == now.file);
        match of_this_file.map(|at| &mut changes[at]) {
            Some(change) if change.back.is_none() => change.now = now,
            // Or it was taken back, and the command went on after that. So it begins anew.
            other => {
                let new = Change {
                    before,
                    now,
                    back: None,
                };
                match other {
                    Some(change) => *change = new,
                    None => changes.push(new),
                }
            }
        }
    }
}

impl Slides {
    /// For the person, if nobody has opened it.
    pub fn where_it_is(&self, deed: &Deed) -> String {
        let changes = deed.changes();
        let there = changes.iter().filter(|it| it.back.is_none());
        let all = there.map(|it| {
            let many = it.now.presentation.slides.len();
            slides::where_it_is(&it.now.file, self.folder_of(&it.now.file), many)
        });
        all.collect::<Vec<_>>().join(" ")
    }
}

const TRASH: &str = match cfg!(windows) {
    true => "the recycle bin",
    false => "the trash",
};

impl Slides {
    /// What the person hears, a line for each presentation. An error if nothing has changed.
    pub fn take_back(
        &self,
        deed: &Deed,
        windows: &mut dyn Windows,
        signal: &Signal,
    ) -> Result<Vec<String>, Outcome> {
        let mut changes = deed.changes();
        let done = changes.iter_mut().rev().filter(|it| it.back.is_none());
        all(done.map(|it| self.takes_back(it, windows, signal)))
            .unwrap_or_else(|| Err(Outcome::Said("That is taken back already.".into())))
    }

    /// The same for what was taken back.
    pub fn do_again(
        &self,
        deed: &Deed,
        windows: &mut dyn Windows,
        signal: &Signal,
    ) -> Result<Vec<String>, Outcome> {
        let mut changes = deed.changes();
        let back = changes.iter_mut().filter(|it| it.back.is_some());
        all(back.map(|it| self.does_again(it, windows, signal)))
            .unwrap_or_else(|| Err(Outcome::Said("That is back already.".into())))
    }

    fn takes_back(
        &self,
        change: &mut Change,
        windows: &mut dyn Windows,
        signal: &Signal,
    ) -> Result<String, Outcome> {
        let was_shown = self.is_free(&change.now, windows, signal)?;
        // Closing the window can take seconds.
        signal.check().map_err(halted)?;
        let Some(before) = &change.before else {
            let trashed = Some(self.puts_away(&change.now)?);
            change.back = Some(Back { trashed, was_shown });
            return Ok(format!("“{}” is in {TRASH}", called(&change.now.file)));
        };
        let before = self.write_anew(before, Some(&change.now), signal)?;
        let mut told = told(&change.now, &before, "is as it was before");
        if was_shown {
            told += self.shows_again(&before.file, windows, signal);
        }
        change.before = Some(before);
        change.back = Some(Back {
            trashed: None,
            was_shown,
        });
        Ok(told)
    }

    fn does_again(
        &self,
        change: &mut Change,
        windows: &mut dyn Windows,
        signal: &Signal,
    ) -> Result<String, Outcome> {
        let mut was_shown = change.back.as_ref().is_some_and(|it| it.was_shown);
        let now = match &change.before {
            Some(before) => {
                was_shown |= self.is_free(before, windows, signal)?;
                self.write_anew(&change.now, Some(before), signal)?
            }
            None => {
                let trashed = change.back.as_ref().and_then(|it| it.trashed.as_ref());
                self.brings_back(&change.now, trashed, signal)?
            }
        };
        let mut told = told(change.before.as_ref().unwrap_or(&now), &now, "is back");
        if was_shown {
            told += self.shows_again(&now.file, windows, signal);
        }
        change.now = now;
        change.back = None;
        Ok(told)
    }

    /// An error if somebody has worked on it, or if its window stays. Says whether a window showed it, which is closed now.
    fn is_free(
        &self,
        version: &Version,
        windows: &mut dyn Windows,
        signal: &Signal,
    ) -> Result<bool, Outcome> {
        let name = called(&version.file);
        let stays = |left: &str| {
            Outcome::Said(format!(
                "Somebody has worked on “{name}” since then, so it stays as it is{left}.\nSay “undo” to take back the last change in the app."
            ))
        };
        if !version.file.is_file() {
            return Err(Outcome::Said(format!(
                "“{name}” is not where I saved it.\nSomebody moved or deleted it."
            )));
        }
        if !version.is_untouched() {
            return Err(stays(""));
        }
        match windows.close(&version.file)? {
            Closed::NotOpen => Ok(false),
            Closed::Stays => Err(stays("")),
            Closed::Gone if version.is_untouched() => Ok(true),
            // Some apps save without a question when a window closes.
            Closed::Gone => {
                let left = self.shows_again(&version.file, windows, signal);
                Err(stays(left))
            }
        }
    }

    /// In the place of `over`, if there is one.
    fn write_anew(
        &self,
        version: &Version,
        over: Option<&Version>,
        signal: &Signal,
    ) -> Result<Version, Outcome> {
        let made = self.make(&version.presentation, signal).map_err(why_not)?;
        signal.check().map_err(halted)?;
        let put = self.put(&version.presentation.name, &made.bytes, over);
        let file = put.map_err(Outcome::Stuck)?;
        Ok(self.keeps(file, made, version.goes_on).0)
    }

    fn puts_away(&self, version: &Version) -> Result<Trashed, Outcome> {
        let trashed = self.desk.to_trash(&version.file).map_err(|why| {
            Outcome::Said(match why {
                NotTrashed::NoTrash => format!(
                    "“{}” is still there, because {TRASH} does not take it.",
                    called(&version.file)
                ),
                NotTrashed::Because(why) => why,
            })
        })?;
        self.kept.remove(&version.file);
        Ok(trashed)
    }

    /// Out of the trash. If the system keeps openctrl out of that, or if it was emptied, the same file is written once more.
    fn brings_back(
        &self,
        version: &Version,
        trashed: Option<&Trashed>,
        signal: &Signal,
    ) -> Result<Version, Outcome> {
        signal.check().map_err(halted)?;
        let Some(Ok(saved)) = trashed.map(Trashed::back) else {
            return self.write_anew(version, None, signal);
        };
        let version = version.clone().at(saved.file);
        self.kept.put(version.clone());
        Ok(version)
    }

    /// Where it was open before, unless they are in the middle of a word. That would go on in the presentation. If it does not work, the
    /// person has heard at least what became of it. Gives back what they hear besides.
    fn shows_again(&self, file: &Path, windows: &mut dyn Windows, signal: &Signal) -> &'static str {
        if !windows.may_come_up() {
            return LEFT_CLOSED;
        }
        // Nobody may hold this while it opens, because that writes down the app once more.
        let last = self.last_app();
        if let Some(app) = last.or_else(|| self.desk.app_for(None)) {
            let _ = self.open(file, &app, signal);
        }
        ""
    }
}

const LEFT_CLOSED: &str = ". I left it closed, because you were typing";

fn told(before: &Version, now: &Version, what: &str) -> String {
    let (was, is) = (called(&before.file), called(&now.file));
    match was == is {
        true => format!("“{is}” {what}"),
        false => format!("“{is}” {what}. “{was}” stays, because somebody uses it"),
    }
}

/// Before anything was done.
fn halted(trouble: Trouble) -> Outcome {
    match trouble {
        Trouble::Stopped => Outcome::Stopped,
        Trouble::Paused => Outcome::Said(
            "You said “wait”, so it stays as it is.\nSay it again when you are ready.".into(),
        ),
        trouble => Outcome::Stuck(trouble),
    }
}

fn why_not(why: NotWritten) -> Outcome {
    match why {
        NotWritten::Trouble(trouble) => halted(trouble),
        NotWritten::Refused(why) => Outcome::Said(why),
        NotWritten::TooMany(_) => {
            Outcome::Said("It would have too many slides, so it stays as it is.".into())
        }
    }
}

/// The lines of all of them, and each one that stays as it is says why. Nothing if there are none.
fn all(
    changes: impl Iterator<Item = Result<String, Outcome>>,
) -> Option<Result<Vec<String>, Outcome>> {
    let (mut done, mut not) = (Vec::new(), Vec::new());
    for change in changes {
        match change {
            Ok(told) => done.push(told),
            Err(why) => not.push(why),
        }
        if let Some(Outcome::Stopped) = not.last() {
            break;
        }
    }
    if done.is_empty() {
        return not.into_iter().next().map(Err);
    }
    done.extend(not.into_iter().filter_map(|why| match why {
        Outcome::Said(why) => Some(why),
        Outcome::Stuck(trouble) => Some(ending::in_words(trouble)),
        _ => None,
    }));
    Some(Ok(done))
}
