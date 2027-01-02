//! Works on what the person asked for, until it is done.

mod alive;
mod answers;
mod back;
mod beside;
mod computer;
mod conversation;
mod deciding;
mod done;
mod drafts;
mod earlier;
mod ended_in;
mod files;
mod listen;
mod memory;
mod no_questions;
mod offscreen;
mod page;
mod picture;
mod plain;
mod questions;
mod read_on;
mod replay;
mod rounds;
mod rules;
mod run;
mod same;
mod sketching;
mod slides;
mod step;
mod sums;
pub(crate) mod taken;
mod thought;
mod visit;
mod watch;
mod words;

#[cfg(test)]
mod around;
#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod forms;
#[cfg(test)]
mod last_words;
#[cfg(test)]
mod meant;
#[cfg(test)]
mod mistaken;
#[cfg(test)]
mod patience;
#[cfg(test)]
pub(crate) mod random;
#[cfg(test)]
pub(crate) mod real;
#[cfg(test)]
mod recipients;
#[cfg(test)]
mod safe_mode;
#[cfg(test)]
mod seeing;
#[cfg(test)]
mod slips;
#[cfg(test)]
mod software;
#[cfg(test)]
pub(crate) mod stage;
#[cfg(test)]
mod terminal;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod word_by_word;

use crate::Wish;
use crate::action::Action;
use crate::ai::{Ai, AiTrouble, DecisionModel, Usage};
use crate::hearing::Hears;
use crate::learned::Record;
use crate::projects::Workshop;
use crate::safety::{Painted, Question, Told, Verdict};
use crate::scene::Scene;
use crate::screen::{Desktop, Place, Signal, Target, Trouble};
use crate::slides::Presenter;
use std::fmt;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub use computer::{Computer, System};
pub use deciding::Decided;
pub use done::Done;
pub use earlier::{Earlier, End, Words};
pub use ended_in::EndedIn;
pub use memory::Rest;
pub(crate) use picture::{read_after_question, written_for};
pub(crate) use replay::Replay;
pub(crate) use same::is_same_title;
pub use step::NOT_FILLED;
pub(crate) use step::can_commit;
pub(crate) use visit::Nobody;
pub use visit::{Hands, Heard, Limit, Visit};

/// What a person says to a safety question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    Yes,
    No,
    /// They may be away. Counts as no.
    NoAnswer,
    /// They said something else instead. `Person::added` has the words.
    Instead,
}

/// The person in front of the screen, or the coding agent's user.
pub trait Person {
    fn show(&mut self, scene: Scene);

    /// Blocks until there is an answer. Nothing within the limit is no yes. The step in question is the one under way in the
    /// last scene, such as "Pressing Send". `again` is for one that ran before in this task. The question has to say so, or
    /// nobody knows that this may be the second time.
    fn allows(&mut self, question: &Question, again: bool, signal: &Signal) -> Consent;

    /// Whether they want their own words to be the yes to everything that they asked for. A coding agent then needs no yes either.
    fn wants_no_questions(&self) -> bool {
        false
    }

    /// A question from the AI, or whether a step worked. An answer to it never counts as a yes to a safety question. `about` is
    /// what the AI said just before it, for example the list to choose from.
    fn answers(
        &mut self,
        question: &str,
        about: &str,
        choices: &[String],
        signal: &Signal,
    ) -> Option<Wish>;

    /// The person is speaking or said "wait". Blocks until they resume or stop.
    fn wait_for_resume(&mut self, signal: &Signal);

    /// The same, and calls `left` once if that takes so long that they may have left the computer. Ends at `end` all the same, and also if
    /// there is another reason to wait than before.
    fn wait_until_back(&mut self, signal: &Signal, _end: Option<Instant>, _left: &mut dyn FnMut()) {
        self.wait_for_resume(signal);
    }

    /// Words that the person added since the last call.
    fn added(&mut self) -> Vec<Wish>;

    /// Lets some time pass, while the last scene says why. Ends early when the person stops or pauses the task.
    fn waits(&mut self, time: Duration, signal: &Signal) {
        let end = Instant::now() + time;
        while signal.check().is_ok() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            thread::sleep(left.min(NOTICED));
        }
    }
}

/// A wait notices so quickly that the person has pressed Stop.
const NOTICED: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The AI says so, and the last step changed something on the screen.
    Done(String),
    /// An answer. Also if the AI says that it is done but openctrl could see no change. Then the text says that too.
    Said(String),
    Stopped,
    /// The person said no.
    Refused,
    Stuck(Trouble),
    /// The day's spending limit, which the person sets. They can let it go on.
    TooExpensive,
    AiFailed(AiTrouble),
}

/// In dollars. Checked before every request, so the last one can still go a little over. If the provider publishes no price, a task
/// has no limit, and ends by itself only if it gets nowhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
    pub per_day: f64,
    /// By everything else today. What this task costs is added by itself.
    pub spent_today: f64,
}

impl Budget {
    /// Without a limit, the person hears once that a day has cost this much.
    pub const WORTH_TELLING: f64 = 5.0;
}

impl Default for Budget {
    fn default() -> Budget {
        Budget {
            per_day: 5.0,
            spent_today: 0.0,
        }
    }
}

/// What it takes to work on a task.
pub struct Worker<'a> {
    pub desktop: &'a mut dyn Desktop,
    pub ai: &'a dyn Ai,
    pub person: &'a mut dyn Person,
    /// `Rules::judge`. Whatever stands here, only the rules can make an approval.
    pub judge: &'a dyn Fn(&Action, &Target, &Told) -> Verdict,
    pub signal: &'a Signal,
    pub budget: Budget,
    pub computer: Computer,
    /// Where it writes software for the person. Nothing if it cannot do that here.
    pub workshop: Option<&'a dyn Workshop>,
    /// Turns what an app plays into words. Nothing if it cannot do that here, and then the AI is not told of the step.
    pub hears: Option<&'a dyn Hears>,
    /// Writes presentations and opens them. Nothing if it cannot do that here, and then the AI is not told of these steps.
    pub presenter: Option<&'a dyn Presenter>,
    /// Picks what to press, quicker than the AI. When it is asked stands in `computer.decides`. Nothing if the AI decides alone, and
    /// nothing if there is no key for one. It can be asked on another thread, and nobody has to wait for an answer that came too late.
    pub decisions: Option<Arc<dyn DecisionModel>>,
}

#[derive(Debug)]
pub struct Report {
    pub outcome: Outcome,
    /// What the AI said there, or in `found_out`, for the next task: "(a password)" instead of a value that was hidden from it.
    /// Nothing if openctrl did it without an AI.
    pub for_later: Option<String>,
    /// Where on the screen it is what the answer is about. Only with `Outcome::Said`.
    pub about: Option<Place>,
    /// Where the last step was done, for somebody who wants to see what came of it. Nothing if there is nothing to look at.
    pub ended_in: Option<EndedIn>,
    /// Where text from somebody else was read, as `Told` has it. What the AI says at the end may come from there.
    pub read_in: Vec<String>,
    /// Where this task drew, played or clicked on what an app paints itself, as `Told` has it.
    pub painted: Vec<Painted>,
    pub so_far: SoFar,
    /// It is done, but at the end stands an answer, a question, a doubt or what was left out.
    pub must_be_read: bool,
    /// Requests to the AI.
    pub turns: u32,
    /// What the decision model did, if there was one.
    pub decided: Decided,
    pub usage: Usage,
    /// For `Worker::go_on`, after `TooExpensive` and `AiFailed`.
    pub rest: Option<Rest>,
    /// For `learned::Memory::learn`.
    pub record: Record,
}

/// What there is of a task, however it ended.
#[derive(Clone, Default, PartialEq)]
pub struct SoFar {
    /// The steps that worked, in the words of the bar.
    pub did: Vec<String>,
    /// Those that nobody can take back, also if nobody knows whether they worked.
    pub for_good: Vec<ForGood>,
    /// What stood in the fields before this task changed them. Only for the AI, if the person wants it back.
    pub was: Vec<String>,
    /// Answers that the AI had already given when the task ended without being done.
    pub found_out: Option<String>,
    /// The last steps that came to nothing new, in the words of the bar. Empty if the task got on until its end.
    pub tried: Vec<String>,
}

/// A step that sent, deleted or paid something.
#[derive(Clone, PartialEq, Eq)]
pub struct ForGood {
    /// In the words of the bar, such as "Pressing Send".
    pub step: String,
    /// Who got it, or what is gone.
    pub about: String,
    pub is_message: bool,
    pub is_certain: bool,
}

impl fmt::Display for ForGood {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.step)?;
        if !self.about.is_empty() {
            write!(f, ": {}", self.about)?;
        }
        match self.is_certain {
            true => Ok(()),
            false => f.write_str(" (nobody knows whether that worked)"),
        }
    }
}

/// Without anything that was typed or shown.
impl fmt::Debug for SoFar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} steps", self.did.len())
    }
}

impl Worker<'_> {
    /// Blocks until the task ends, so never on the UI thread.
    pub fn work(&mut self, told: Told) -> Report {
        self.go_on(Rest::new(told))
    }

    /// Works on where it ended, because the person allows more money, or because the AI works again. Starting the
    /// same request anew instead would do everything twice.
    pub fn go_on(&mut self, rest: Rest) -> Report {
        run::Run::new(self, rest).work()
    }
}
