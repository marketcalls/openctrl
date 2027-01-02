//! What a saved task shares with one that the AI does: the same steps, rules, questions and reports. Which step comes next, and
//! whether the screen is as it has to be, is decided in `learned`.

use super::memory::{Key, Rest};
use super::page;
use super::run::{Run, SETTLE};
use super::{Decided, Outcome, Report, SoFar, Worker, words};
use crate::action::Action;
use crate::ai::{Step, Usage};
use crate::learned::Expected;
use crate::safety::{Told, place_of};
use crate::screen::{Look, Trouble};

pub(crate) struct Replay<'w, 'a> {
    run: Run<'w, 'a>,
    /// Every step so far, also those that were not needed.
    all: Vec<Key>,
    done: Vec<Key>,
    /// Something was done, or the person was asked.
    tried: bool,
}

impl<'w, 'a> Replay<'w, 'a> {
    pub(crate) fn new(worker: &'w mut Worker<'a>, words: &str) -> Replay<'w, 'a> {
        let rest = Rest::new(Told {
            words: Some(words.into()),
            ..Told::default()
        });
        let mut run = Run::new(worker, rest);
        run.show();
        Replay {
            run,
            all: Vec::new(),
            done: Vec::new(),
            tried: false,
        }
    }

    pub(crate) fn look(&mut self) -> Result<(), Outcome> {
        let seen = self.run.look_again()?;
        self.run.waited = false;
        self.run.memory.see(seen);
        Ok(())
    }

    /// Lets the screen come to rest before the next look.
    pub(crate) fn look_later(&mut self) -> Result<(), Outcome> {
        self.run.hold()?;
        self.run.worker.desktop.settle(SETTLE);
        self.look()
    }

    /// Whether the front window is one that openctrl may see, and what it shows.
    pub(crate) fn seen(&self) -> (bool, &Look) {
        let seen = &self.run.memory.newest;
        (seen.hidden.is_none(), &seen.look)
    }

    pub(crate) fn tried(&self) -> bool {
        self.tried
    }

    /// Whether the person had something to add. Then only the AI knows how to go on.
    pub(crate) fn hears_something(&mut self) -> bool {
        self.run.hear_added()
    }

    /// Gives back whether it worked.
    pub(crate) fn act(&mut self, action: Action, expected: Expected) -> Result<bool, Outcome> {
        let run = &mut self.run;
        let memory = &mut run.memory;
        if expected.foreign {
            memory.told.has_read(None);
        }
        let words = memory.told.words.as_deref().unwrap_or_default();
        if page::foreign(&memory.newest.look, words) {
            let look = &memory.newest.look;
            memory
                .told
                .has_read(place_of(&look.front, look.window.as_ref()));
        }
        run.shown = memory.newest.clone();
        run.expected = Some(expected);
        let ended = run.hear(Step::Do(action)).is_break();
        run.expected = None;
        self.tried = true;
        if let Some(outcome) = run.reply.end.take() {
            return Err(outcome);
        }
        if !ended {
            self.all.extend(run.reply.steps.last().cloned());
            self.done.extend(run.reply.steps.last().cloned());
        }
        Ok(!ended)
    }

    /// The result of this step is already there.
    pub(crate) fn pass_over(&mut self, action: &Action) {
        let run = &mut self.run;
        run.shown = run.memory.newest.clone();
        let known = words::doing(action, &run.as_shown(action));
        run.tell_step(&known, "not needed, because it is already so.");
        self.all.push(Key::of(action, &run.shown.look));
    }

    /// For `Worker::go_on`. The AI hears what was done, and cannot do the same again by beginning anew.
    pub(crate) fn hand_over(self) -> Rest {
        let mut memory = self.run.memory;
        // What the person added just before a step.
        memory.talk.extend(self.run.reply.answers);
        if !self.tried {
            memory.notes.clear();
            return memory;
        }
        memory.record.misfit();
        memory.notes.push(HANDED_OVER.into());
        memory.broken = vec![self.all, self.done];
        memory.broken.retain(|steps| !steps.is_empty());
        memory
    }

    pub(crate) fn end(mut self, outcome: Outcome) -> Report {
        let stopped = self.run.worker.signal.check() == Err(Trouble::Stopped);
        let did = self.run.memory.did();
        let was = self.run.memory.what_was_there();
        let mut record = self.run.memory.record;
        if matches!(outcome, Outcome::Done(_) | Outcome::Said(_)) && !stopped {
            record.repeated();
        }
        Report {
            so_far: SoFar {
                was,
                did,
                for_good: self.run.memory.for_good,
                found_out: None,
                tried: Vec::new(),
            },
            // Whatever else was the reason, the person hears that Stop worked.
            outcome: if stopped { Outcome::Stopped } else { outcome },
            for_later: None,
            about: None,
            painted: self.run.memory.painted,
            ended_in: self.run.memory.ended_in,
            read_in: self.run.memory.told.read_in,
            must_be_read: false,
            turns: 0,
            decided: Decided::default(),
            usage: Usage::default(),
            rest: None,
            record,
        }
    }
}

const HANDED_OVER: &str = "openctrl did this by itself, the way that worked before for the same request. Then something was \
    different from before. What is reported as done above has been done. Send only what is left. If your next reply begins \
    with the same steps again, they are passed over.";
