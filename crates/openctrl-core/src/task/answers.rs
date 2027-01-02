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
    /// What nobody answered. That is no no, so it counts only while openctrl asks.
    unanswered: Deeds,
    /// The messages among what they said no to. Another word in one makes no other message of it.
    messages: Vec<(String, SystemTime)>,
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
    /// Directly before a step that changes something. `agreed` if the person was asked about it, and `title` if they were or would
    /// have been.
    pub(super) fn goes_on(&mut self, agreed: Option<&Question>, title: Option<&str>, told: &Told) {
        self.yes = agreed.and_then(|question| question.agreed(told));
        self.came_back = 0;
        self.not_done.clear();
        for all in &mut self.left_out {
            all.retain(|it| Some(it.as_str()) != title);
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
        let now = SystemTime::now();
        let title = what(question);
        match no {
            No::Said => self.no.add(question.deed(), now),
            // An agent asks again when they are back.
            No::NoAnswer if for_an_agent => {}
            No::NoAnswer => self.unanswered.add(question.deed(), now),
        }
        if no == No::Said && question.sends_a_message() {
            self.messages.push((title.clone(), now));
        }
        let all = &mut self.left_out[usize::from(no == No::NoAnswer)];
        if !all.contains(&title) {
            all.push(title);
        }
    }

    /// Whether it is missing so far, because they said no or nobody was there.
    pub(super) fn leave_out(&self, question: &Question) -> bool {
        let title = what(question);
        self.left_out.iter().flatten().any(|it| *it == title)
    }

    /// Call this only for a step that the AI wants to do, because it counts how often it comes back.
    pub(super) fn have_refused(
        &mut self,
        question: &Question,
        for_an_agent: bool,
        asks: bool,
    ) -> bool {
        let has = self.hold_back(question, for_an_agent, asks);
        self.came_back += u32::from(has);
        has
    }

    /// `asks` in safe mode. Without it nobody is asked about another message to the same person, so the no to the first one counts.
    fn hold_back(&self, question: &Question, for_an_agent: bool, asks: bool) -> bool {
        let deed = question.deed();
        let is_same_message = || {
            let title = what(question);
            let is_new = |at: &SystemTime| at.elapsed().is_ok_and(|ago| ago < A_WHILE);
            let mut all = self.messages.iter();
            all.any(|(it, at)| *it == title && (!for_an_agent || is_new(at)))
        };
        let has = match for_an_agent {
            true => self.no.has_within(&deed, A_WHILE),
            false => self.no.has(&deed),
        };
        has || match asks {
            true => self.unanswered.has(&deed),
            false => question.sends_a_message() && is_same_message(),
        }
    }

    /// Whether the AI only comes back with what the person does not want.
    pub(super) fn insists(&self) -> bool {
        self.came_back >= INSISTS
    }

    /// They said something new, and that may be that they want it after all.
    pub(super) fn may_be_different(&mut self) {
        self.no.clear();
        self.unanswered.clear();
        self.messages.clear();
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
pub(super) fn what(question: &Question) -> String {
    let title = question.wording().title;
    title.trim_end_matches('?').trim_end().into()
}
