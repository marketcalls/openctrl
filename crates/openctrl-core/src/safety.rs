//! Decides about every single action. Judges what the action would really reach on the screen, never what the AI says about it.

use crate::action::Action;
use crate::screen::Target;

/// The only thing that a desktop accepts. Only this file can make one, so there is no way around the rules:
///
/// ```compile_fail
/// use openctrl_core::{action::Action, safety::Approved, screen::Target};
/// let approved = Approved { action: Action::OpenApp("Mail".into()), target: Target::default() };
/// ```
#[derive(Debug, PartialEq)]
pub struct Approved {
    action: Action,
    target: Target,
}

impl Approved {
    pub fn action(&self) -> &Action {
        &self.action
    }

    /// Exactly what was judged. If it is something else by now, the approval does not count.
    pub fn target(&self) -> &Target {
        &self.target
    }
}

/// Where the task comes from, and what is known about what the person wants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// The person's own words. Nothing if a coding agent or another program asks, because then nobody knows them.
    pub words: Option<String>,
    /// Text from the web, mail, a chat or a document was read during this task. It may hold planted instructions.
    pub read_foreign_text: bool,
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Go(Approved),
    Ask(Question),
    /// Why not, in words for the person.
    Never(String),
}

/// Something that only the person can allow.
#[derive(Debug, PartialEq)]
pub struct Question {
    /// Such as "Delete 3 files?"
    pub title: String,
    /// The exact words or things that it is about.
    pub about: String,
    /// What the button for yes says, such as "Delete".
    pub yes: String,
    /// It cannot be taken back.
    pub danger: bool,
    pending: Approved,
}

impl Question {
    /// Only after the person said yes to exactly this question.
    pub fn person_said_yes(self) -> Approved {
        self.pending
    }
}

/// The rules, with what the person set.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// Apps by id, and websites by host, that openctrl must not see or touch.
    pub hidden: Vec<String>,
    /// Encrypted mail and messaging apps by id that the person allowed.
    pub allowed_messengers: Vec<String>,
    /// The app that the connected coding agent runs in, by id. It must not be able to approve itself.
    pub agent_runs_in: Option<String>,
}

impl Rules {
    pub fn judge(&self, action: &Action, target: &Target, told: &Told) -> Verdict {
        let _ = (action, target, told);
        Verdict::Never("The safety rules are not built yet.".into())
    }
}

/// For tests of the parts that need a verdict but do not care how it came about.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    pub fn go(action: &Action, target: &Target) -> Verdict {
        Verdict::Go(approved(action, target))
    }

    pub fn ask(action: &Action, target: &Target, title: &str) -> Verdict {
        Verdict::Ask(Question {
            title: title.into(),
            about: String::new(),
            yes: "Yes".into(),
            danger: false,
            pending: approved(action, target),
        })
    }

    fn approved(action: &Action, target: &Target) -> Approved {
        Approved {
            action: action.clone(),
            target: target.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_approves_exactly_what_was_asked() {
        let action = Action::CloseApp("Notes".into());
        let target = Target::default();
        let Verdict::Ask(question) = fake::ask(&action, &target, "Close Notes?") else {
            unreachable!()
        };
        assert_eq!(
            fake::go(&action, &target),
            Verdict::Go(question.person_said_yes())
        );
    }
}
