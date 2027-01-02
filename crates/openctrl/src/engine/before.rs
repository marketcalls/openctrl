//! What openctrl did for the commands before, as far as the person can still mean it: with "again", "undo that" and "no, the other one".

use super::{Now, Task, filming, taking};
use crate::job::Ended;
use openctrl_core::slides::goes_back;
use openctrl_core::task::{Earlier, End};
use openctrl_core::touch::{self, Touch};
use openctrl_core::{App, Chosen, Meaning, Wish, chosen, meant};
use std::time::{Duration, Instant, SystemTime};

/// A command that is over.
pub(super) struct Before {
    pub(super) number: u64,
    /// By the clock, because no other time goes on while the computer sleeps.
    pub(super) since: SystemTime,
    pub(super) earlier: Earlier,
    pub(super) worked: Worked,
    /// The words are a text that was written.
    pub(super) wrote: bool,
    /// The Return key did something that the undo keys cannot take back.
    pub(super) entered: bool,
    /// As `Ended` has it.
    pub(super) only_moved: bool,
}

impl Before {
    pub(super) fn did_nothing(&self) -> bool {
        self.worked != Worked::Perhaps && self.earlier.end.did_nothing()
    }

    pub(super) fn is_recent(&self) -> bool {
        self.is_within(STILL_MEANT)
    }

    pub(super) fn is_within(&self, time: Duration) -> bool {
        self.since.elapsed().is_ok_and(|ago| ago < time)
    }
}

/// What came of a command that needs no AI.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Worked {
    /// Or it was one for the AI, which does not begin anew.
    Yes,
    /// Nothing was done.
    No,
    /// Some of it was done, or all of it.
    Perhaps,
    /// It was a recording, or would have been one. Only words that say so begin one.
    Recording,
}

impl Worked {
    pub(super) fn of(ended: &Ended, needed_no_ai: bool) -> Worked {
        match needed_no_ai && !taking::has_worked(ended) {
            true if ended.in_part => Worked::Perhaps,
            true => Worked::No,
            false => Worked::Yes,
        }
    }
}

pub(super) const PERHAPS_DONE: &str =
    "Part of it may have been done already. Say the command itself once more";

/// Like a talk that goes on. After a longer time, nobody means what was said before, and more would only make each command slower
/// and dearer. It is never written to the disk.
pub(super) const STILL_MEANT: Duration = Duration::from_secs(60 * 60);

pub(super) const MOST_BEFORE: usize = 12;

/// "Undo that", and everything else that means the same once something was done: "take that back", "इसे वापस लो".
pub(super) fn undoes(wish: &Wish) -> bool {
    touch::takes_back(wish.in_english()) || goes_back(wish)
}

/// Later, "undo that" is more likely about their own work.
pub(super) const JUST_DONE: Duration = Duration::from_secs(5 * 60);

impl Task {
    /// It is not over after all.
    pub(super) fn take_back(&mut self, number: u64) -> Option<Before> {
        let is_it = |before: &Before| before.number == number;
        let place = self.before.iter().rposition(is_it)?;
        Some(self.before.remove(place))
    }

    /// A new command ended it, and only now it is known what it had done until then. Whoever is told only that it is not
    /// finished does everything once more.
    pub(super) fn ended_late(&mut self, number: u64, end: End) {
        let mut before = self.before.iter_mut().rev();
        if let Some(before) = before.find(|before| before.number == number) {
            before.earlier.end = end;
        }
    }

    /// Whether the last thing that the person was told is a question.
    pub(super) fn asked_back(&self) -> bool {
        let last = self.before.last();
        last.is_some_and(|last| last.is_recent() && last.earlier.end.asks())
    }

    /// How to answer an app that asks something, if they were told that last.
    pub(super) fn app_asks(&self) -> Option<&str> {
        let last = self.before.last().filter(|last| last.is_recent())?;
        let end = &last.earlier.end;
        end.app_asks().then(|| end.text())
    }

    pub(super) fn over(&mut self, end: End) {
        self.ended(end, Worked::Yes);
    }

    /// A command that needs no AI did not work.
    pub(super) fn failed(&mut self, end: End) {
        self.ended(end, Worked::No);
    }

    /// What "try again" is about, if it is only that. A task that ended in the middle goes on with these words.
    pub(super) fn what_failed(&mut self) -> Option<Wish> {
        let is_free = matches!(self.now, Now::Finished);
        let last = self.before.last().filter(|_| is_free)?;
        if last.worked != Worked::No || !last.is_recent() {
            return None;
        }
        Some(self.before.pop()?.earlier.wish)
    }

    /// The command that openctrl has just done something for.
    pub(super) fn last_done(&self) -> Option<&Before> {
        let just_now = self.before.iter().rev();
        let mut just_now = just_now.take_while(|it| it.is_within(JUST_DONE));
        just_now.find(|it| it.has_done_something())
    }

    /// What they have chosen right before about openctrl itself. In the apps, nothing was done then. What a coding agent has done since is
    /// newer, and words that were written into a text are no choice.
    pub(super) fn chosen_last(&self) -> Option<Chosen> {
        self.chosen_beside().or_else(|| {
            let last = self.before.last()?;
            let is_last =
                last.is_within(JUST_DONE) && !last.wrote && !self.agent_did_after(last.since);
            chosen(&last.earlier.wish).filter(|_| is_last)
        })
    }

    /// The choice that these words take back. Then they are not about what was made before it.
    pub(super) fn takes_choice_back(&self, wish: &Wish) -> Option<Chosen> {
        self.chosen_last().filter(|_| undoes(wish))
    }

    /// What "undo that" is about, if openctrl has just done something. Otherwise they mean what they did themselves.
    pub(super) fn what_was_done(&self, apps: &[App]) -> Option<Touch> {
        let last = self.last_done()?;
        let by_keys = match meant(&last.earlier.wish, apps) {
            // As if they had begun with "type".
            _ if last.wrote => Touch::Type(String::new(), None).taken_back_by(),
            _ if last.entered => None,
            Meaning::Touch(touch) => touch.taken_back_by(),
            _ => None,
        };
        Some(by_keys.unwrap_or(Touch::TakeBack))
    }

    /// What they asked for then, as long as nothing was done about it since. Otherwise it may be gone already, and the same words
    /// fit something else too.
    pub(super) fn is_to_be_taken_back(&self) -> Option<String> {
        let last = self.last_done()?;
        let mut done = self.before.iter().rev();
        let newest = done.find(|it| !it.did_nothing())?;
        let is_newest = newest.number == last.number;
        is_newest.then(|| last.earlier.wish.in_english().to_owned())
    }

    /// Why "try again" does nothing now. Nothing if it does.
    pub(super) fn is_not_repeated(&self) -> Option<&'static str> {
        match self.before.last().filter(|last| last.is_recent())?.worked {
            Worked::Perhaps => Some(PERHAPS_DONE),
            Worked::Recording => Some(filming::SAY_IT_WHOLE),
            Worked::Yes | Worked::No => None,
        }
    }

    pub(super) fn ended(&mut self, end: End, worked: Worked) {
        self.ended_in = None;
        if let Now::Waiting = self.now {
            self.now = Now::Finished; // it needed nothing but an answer
        }
        let Some(wish) = self.wish.take() else { return };
        self.over_since = Some(Instant::now());
        let ago = Duration::ZERO;
        self.before.push(Before {
            number: self.number,
            since: SystemTime::now(),
            earlier: Earlier { wish, end, ago },
            worked,
            wrote: false,
            entered: false,
            only_moved: false,
        });
        let old = self.before.len().saturating_sub(MOST_BEFORE);
        self.before.drain(..old);
    }

    /// What the next command may go on from.
    pub(super) fn just_before(&self, now: SystemTime) -> Vec<Earlier> {
        let before = self.before.iter().filter_map(|before| {
            Some(Earlier {
                ago: now.duration_since(before.since).ok()?,
                ..before.earlier.clone()
            })
        });
        before.filter(|earlier| earlier.ago < STILL_MEANT).collect()
    }
}
