//! Works on what the person asked for, until it is done.

use crate::action::Action;
use crate::ai::{Ai, AiTrouble, Usage};
use crate::safety::{Question, Told, Verdict};
use crate::scene::Scene;
use crate::screen::{Desktop, Signal, Target, Trouble};

/// The person in front of the screen, or the coding agent's user.
pub trait Person {
    fn show(&mut self, scene: Scene);

    /// Blocks until there is an answer. Nothing within the limit counts as no.
    fn allows(&mut self, question: &Question, signal: &Signal) -> bool;

    /// A question from the AI. An answer to it never counts as a yes to a safety question.
    fn answers(&mut self, question: &str, choices: &[String], signal: &Signal) -> Option<String>;

    /// The person took the mouse. Blocks until they resume or stop.
    fn wait_for_resume(&mut self, signal: &Signal);

    /// Words that the person added since the last call.
    fn added(&mut self) -> Vec<String>;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Done(String),
    Said(String),
    Stopped,
    /// The person said no.
    Refused,
    Stuck(Trouble),
    /// After the highest number of turns. The person can let it go on.
    TooLong,
    /// The day's spending limit.
    TooExpensive,
    AiFailed(AiTrouble),
}

/// What it takes to work on a task.
pub struct Worker<'a> {
    pub desktop: &'a mut dyn Desktop,
    pub ai: &'a dyn Ai,
    pub person: &'a mut dyn Person,
    /// `Rules::judge`. Whatever stands here, only the rules can make an approval.
    pub judge: &'a dyn Fn(&Action, &Target, &Told) -> Verdict,
    pub signal: &'a Signal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub outcome: Outcome,
    pub turns: u32,
    pub usage: Usage,
}

impl Worker<'_> {
    pub fn work(&mut self, told: Told) -> Report {
        let _ = told;
        Report {
            outcome: Outcome::Stuck(Trouble::Failed("not built yet".into())),
            turns: 0,
            usage: Usage::default(),
        }
    }
}
