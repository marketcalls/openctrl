//! What is the same for all steps that work beside the screen, such as writing a file and showing it. No control is pressed for them, and
//! the bar, the answer for the AI and the rules for opening an app are the same as for every other step.

use super::Outcome;
use super::ended_in::EndedIn;
use super::memory::Last;
use super::page;
use super::run::Run;
use super::step::{ADDED, NOTHING_AFTER};
use crate::action::Action;
use crate::safety::Verdict;
use crate::scene::State;
use crate::screen::{Look, Running, Signal, Target, Trouble};
use std::ops::ControlFlow;
use std::thread;
use std::time::{Duration, Instant};

/// So long an app has to come to the front. A large one needs some seconds to start.
const COMES_UP: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 15 });
const A_MOMENT: Duration = Duration::from_millis(100);

/// What the AI hears of a step that worked, and whether it has to look before the next one.
pub(super) struct Did {
    pub(super) told: String,
    pub(super) must_look: bool,
}

/// Why the system did not get it.
pub(super) enum StaysShut {
    /// The person made no pause, and the rest of their word would have landed in it.
    TheyType,
    /// For the AI.
    Because(String),
}

impl StaysShut {
    pub(super) fn for_ai(self) -> String {
        match self {
            StaysShut::TheyType => THEY_TYPE.into(),
            StaysShut::Because(why) => why,
        }
    }
}

const THEY_TYPE: &str = "The person is typing without a stop or holds something down, and that would land in what comes to the front. So \
    openctrl did not open it.";

/// An error is the reason for the AI.
pub(super) type Tried = Result<Did, String>;

pub(super) fn did(told: impl Into<String>) -> Tried {
    let told = told.into();
    let must_look = false;
    Ok(Did { told, must_look })
}

impl Run<'_, '_> {
    /// Does `what` as one step with these words in the bar. `only_looks` if nothing is different afterwards.
    pub(super) fn beside_the_screen(
        &mut self,
        doing: &str,
        only_looks: bool,
        what: impl FnOnce(&mut Self) -> Result<Tried, Outcome>,
    ) -> Result<ControlFlow<()>, Outcome> {
        if self.is_corrected() {
            self.tell_step(doing, ADDED);
            self.note(NOTHING_AFTER.into());
            return Ok(ControlFlow::Break(()));
        }
        self.as_a_step(doing, only_looks, what)
    }

    /// The same also if the person has just added something, because it only ends what was begun.
    pub(super) fn as_a_step(
        &mut self,
        doing: &str,
        only_looks: bool,
        what: impl FnOnce(&mut Self) -> Result<Tried, Outcome>,
    ) -> Result<ControlFlow<()>, Outcome> {
        self.memory.doubted = false;
        self.memory.announced = false;
        // A saved task has no AI, and only an AI can write a file.
        self.memory.record.spoil();
        self.begin(doing.into());
        match what(self)? {
            Ok(Did { told, must_look }) => {
                self.reply.ran = true;
                if !only_looks {
                    self.memory.left_out = None;
                    self.memory.drafts.is_there();
                }
                self.end_step(State::Done(self.began.elapsed()));
                self.tell_step(doing, &told);
                Ok(match must_look {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                })
            }
            Err(why) => {
                if !only_looks {
                    self.memory.last = Last::Failed;
                }
                self.end_step(State::Failed);
                self.tell_step(doing, &format!("not done. {why}"));
                self.note(NOTHING_AFTER.into());
                Ok(ControlFlow::Break(()))
            }
        }
    }

    /// Whether the person lets openctrl open this app.
    pub(super) fn may_open(&self, app: &Running) -> bool {
        let target = Target {
            app: app.clone(),
            ..Target::default()
        };
        self.allows(&Action::OpenApp(app.name.clone()), &target)
    }

    /// The same for something that the system opens by itself, such as a folder.
    pub(super) fn may_do(&mut self, action: &Action) -> bool {
        let found = self.worker.desktop.find(action, &Look::default());
        found.is_ok_and(|target| self.allows(action, &target))
    }

    fn allows(&self, action: &Action, target: &Target) -> bool {
        let verdict = (self.worker.judge)(action, target, &self.memory.told);
        matches!(verdict, Verdict::Go(_))
    }

    /// Lets the system open something in front of everything else, as soon as the person is not in the middle of a word. After a "wait"
    /// it does that once more: it may still open, and a second window harms nobody.
    pub(super) fn hands_over(
        &mut self,
        open: impl Fn(&Signal) -> Result<(), Trouble>,
    ) -> Result<Result<(), StaysShut>, Outcome> {
        loop {
            self.hold()?;
            match self.has_a_gap_for_a_file() {
                Ok(true) => {}
                Ok(false) => return Ok(Err(StaysShut::TheyType)),
                Err(_) => continue, // Stop or a pause, and both are held above
            }
            self.marks_leave();
            return Ok(Err(StaysShut::Because(match open(self.worker.signal) {
                Ok(()) => return Ok(Ok(())),
                Err(Trouble::Stopped) => return Err(Outcome::Stopped),
                Err(Trouble::Paused) => continue,
                Err(Trouble::Failed(why)) => {
                    let why = page::quote(&why, page::NAME, &mut self.memory.masker);
                    format!("The system says: {why}.")
                }
                Err(_) => "The system did not open it.".into(),
            })));
        }
    }

    /// Whether it comes to the front in time.
    pub(super) fn until_in_front(
        &mut self,
        is_there: impl Fn(&Look) -> bool,
    ) -> Result<bool, Outcome> {
        // A coding agent gives up at some time, and would never hear that it was opened.
        let end = Instant::now() + COMES_UP;
        let end = self.limit.map_or(end, |limit| end.min(limit.end));
        loop {
            self.settle()?;
            let seen = self.look(self.picture.is_some())?;
            let is_there = is_there(&seen.look);
            if is_there {
                self.memory.ended_in = EndedIn::of(&seen.look);
            }
            if is_there || Instant::now() >= end {
                self.memory.see(seen);
                self.memory.is_another_screen();
                self.memory.last = match is_there {
                    true => Last::Changed,
                    false => Last::Unseen,
                };
                return Ok(is_there);
            }
            self.hold()?;
            thread::sleep(A_MOMENT);
        }
    }
}
