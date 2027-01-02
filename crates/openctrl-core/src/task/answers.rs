//! What the person said to the questions of openctrl, so that nobody hears the same one twice and a no holds.

use super::done::Deeds;
use crate::safety::{Agreed, Question, Told};
use std::time::{Duration, SystemTime};

/// So often the AI may come back with what the person said no to, while it does nothing else. Then it has nothing better.
const INSISTS: u32 = 2;
/// For a coding agent a no holds only so long, because the person may have told it meanwhile that they want it after all. Nobody
/// but the agent hears that.
const A_WHILE: Duration = Duration::from_secs(60);

#[derive(Clone, Default)]
pub(super) struct Answers {
    /// The question to which they have just said yes, until something else was done.
    yes: Option<Agreed>,
    /// What they said yes to, and the app was too slow for it or lost the focus, so that nothing of it was done.
    not_done: Deeds,
    no: Deeds,
    /// What they said no to, and what nobody answered, for the end of the task.
    left_out: [Vec<String>; 2],
    /// How often the AI came back with it since anything else was done.
    came_back: u32,
}

/// Whether anybody was there to say no.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum No {
    Said,
    NoAnswer,
}

impl Answers {
    /// Directly before a step that changes something. `agreed` if the person was asked about it.
    pub(super) fn goes_on(&mut self, agreed: Option<&Question>, told: &Told) {
        self.yes = agreed.and_then(|question| question.agreed(told));
        self.came_back = 0;
        self.not_done.clear();
        if let Some(question) = agreed {
            let title = what(question);
            self.left_out
                .iter_mut()
                .for_each(|all| all.retain(|it| *it != title));
        }
    }

    /// Nothing at all was done of what they said yes to, so the same step needs no other one.
    pub(super) fn is_not_done(&mut self, agreed: Option<&Question>) {
        self.yes = None;
        if let Some(question) = agreed {
            self.not_done.add(question.deed(), SystemTime::now());
        }
    }

    /// Whether their last yes was also one to this.
    pub(super) fn have_agreed(&self, question: &Question, told: &Told) -> bool {
        let is_the_answer = |before: &Agreed| question.is_agreed(before, told);
        self.yes.as_ref().is_some_and(is_the_answer)
            || self.not_done.has_within(&question.deed(), A_WHILE)
    }

    pub(super) fn refuse(&mut self, question: &Question, no: No, for_an_agent: bool) {
        // An agent asks again when they are back.
        if no == No::Said || !for_an_agent {
            self.no.add(question.deed(), SystemTime::now());
        }
        let all = &mut self.left_out[usize::from(no == No::NoAnswer)];
        let title = what(question);
        if !all.contains(&title) {
            all.push(title);
        }
    }

    pub(super) fn have_refused(&mut self, question: &Question, for_an_agent: bool) -> bool {
        let deed = question.deed();
        let has = match for_an_agent {
            true => self.no.has_within(&deed, A_WHILE),
            false => self.no.has(&deed),
        };
        self.came_back += u32::from(has);
        has
    }

    /// Whether the AI only comes back with what the person does not want.
    pub(super) fn insists(&self) -> bool {
        self.came_back >= INSISTS
    }

    /// They said something new, and that may be that they want it after all.
    pub(super) fn may_be_different(&mut self) {
        self.no.clear();
        self.came_back = 0;
    }

    pub(super) fn have_left_out(&self) -> bool {
        self.left_out.iter().any(|all| !all.is_empty())
    }

    /// For the person, at the end.
    pub(super) fn take_left_out(&mut self) -> Vec<String> {
        let [no, unanswered] = std::mem::take(&mut self.left_out);
        let why = ["you said no", "nobody answered"];
        let both = [no, unanswered].into_iter().zip(why);
        let some = both.filter(|(all, _)| !all.is_empty());
        some.map(|(all, why)| format!("Left out, because {why}: {}.", all.join("; ")))
            .collect()
    }
}

/// "Pay $24.90 to Hill Street Books"
fn what(question: &Question) -> String {
    let title = question.wording().title;
    title.trim_end_matches('?').trim_end().into()
}
