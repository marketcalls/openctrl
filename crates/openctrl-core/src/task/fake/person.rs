//! Answers what was prepared, and remembers what it saw.

use super::world::{Moment, Shared, stopped};
use crate::Wish;
use crate::safety::Question;
use crate::scene::Scene;
use crate::screen::Signal;
use crate::task::{Consent, Person};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub struct FakePerson {
    pub world: Shared,
    /// What the person says to safety questions. When none is left, yes to what their own words name, and only the first time.
    pub yes: VecDeque<bool>,
    /// They are away, so no safety question gets an answer.
    pub is_away: bool,
    pub answers: VecDeque<Wish>,
    pub adds: VecDeque<Vec<Wish>>,
    /// What the person says while openctrl waits for them, one for every time.
    pub in_pause: VecDeque<String>,
    /// What they say to each safety question instead of a yes or a no, if anything.
    pub in_question: VecDeque<Option<&'static str>>,
    pub scenes: Vec<Scene>,
    /// So many scenes had been shown when they last answered.
    pub answered_at: usize,
    pub questions: Vec<String>,
    /// For each safety question, whether it says that the step ran before.
    pub again: Vec<bool>,
    /// What stood above each question of the AI.
    pub abouts: Vec<String>,
    pub choices: Vec<String>,
    pub waits: Vec<Duration>,
    pub wants_no_questions: bool,
    /// Right after they answered a safety question, they say "YOLO mode".
    pub then_wants_none: bool,
    /// They stay away for long after each pause.
    pub leaves: bool,
}

impl Person for FakePerson {
    fn show(&mut self, scene: Scene) {
        self.scenes.push(scene);
    }

    fn allows(&mut self, question: &Question, again: bool, signal: &Signal) -> Consent {
        self.again.push(again);
        let mut world = self.world.borrow_mut();
        world.not_after_the_end("A question");
        let is_ordered = !self.questions.contains(&question.title) && world.is_ordered(question);
        self.questions.push(question.title.clone());
        self.wants_no_questions |= self.then_wants_none;
        world.old = true;
        world.now(Moment::Question);
        if let Some(Some(words)) = self.in_question.pop_front() {
            self.adds.push_front(vec![words.into()]);
            return Consent::Instead;
        }
        let yes = self.yes.pop_front().unwrap_or(is_ordered) && !stopped(signal);
        world.allowed = yes.then(|| question.title.clone());
        world.no_questions = self.wants_no_questions;
        match yes {
            true => Consent::Yes,
            false if self.is_away => Consent::NoAnswer,
            false => Consent::No,
        }
    }

    fn wants_no_questions(&self) -> bool {
        self.wants_no_questions
    }

    fn answers(
        &mut self,
        question: &str,
        about: &str,
        choices: &[String],
        signal: &Signal,
    ) -> Option<Wish> {
        self.abouts.push(about.into());
        self.choices.extend_from_slice(choices);
        let mut world = self.world.borrow_mut();
        world.not_after_the_end("A question");
        self.questions.push(question.into());
        world.old = true;
        world.now(Moment::Answer);
        self.answered_at = self.scenes.len();
        self.answers.pop_front().filter(|_| !stopped(signal))
    }

    fn wait_for_resume(&mut self, signal: &Signal) {
        let mut world = self.world.borrow_mut();
        world.old = true;
        world.now(Moment::Pause);
        if let Some(words) = self.in_pause.pop_front() {
            self.adds.push_front(vec![words.into()]);
        }
        signal.resume();
    }

    fn wait_until_back(&mut self, signal: &Signal, end: Option<Instant>, left: &mut dyn FnMut()) {
        if self.leaves {
            left();
        }
        if end.is_some() {
            return; // and nobody has left the password field by then
        }
        self.wait_for_resume(signal);
    }

    fn waits(&mut self, time: Duration, _: &Signal) {
        self.waits.push(time);
        self.world.borrow_mut().now(Moment::Wait);
    }

    fn added(&mut self) -> Vec<Wish> {
        let added = self.adds.pop_front().unwrap_or_default();
        for wish in &added {
            let mut world = self.world.borrow_mut();
            world.words += "\n";
            world.words += wish.in_english();
        }
        added
    }
}
