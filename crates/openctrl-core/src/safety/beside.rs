//! "Save", "Accept" and "Extend" say little. What stands beside them says that somebody gets an answer, that it costs something, or
//! that somebody may do more afterwards. Safe mode asks then. YOLO mode goes on as before, so no order is needed for any of this.

mod access;
mod answers;

use super::Sensitive;
use super::decision::{Decision, ask, counts_as};
use super::judge::{Judge, says};
use super::meaning;
use super::names::{self, shown};
use super::ordered::is_in;
use crate::screen::{Control, Role};

/// What ends a dialog or a form.
const SAVES: &str =
    "save done update apply confirm ok okay change set submit create add continue finish";
/// Words beside one of them that say nothing more.
const LITTLE: &str = "changes change it now and close my the new role roles password event";

/// What is found: the kind, the question, and the verb for yes.
struct Beside {
    kind: Sensitive,
    title: String,
    verb: &'static str,
}

impl Beside {
    fn new(kind: Sensitive, title: impl Into<String>, verb: &'static str) -> Option<Beside> {
        let title = title.into();
        Some(Beside { kind, title, verb })
    }
}

impl Judge<'_> {
    pub(super) fn beside(&self, control: &Control) -> Decision {
        let words = names::read(&control.name).words;
        let words = words.as_slice();
        let found = self
            .lets_somebody_in(control, words)
            .or_else(|| self.answers(control, words))
            .or_else(|| self.costs_something(control, words));
        found.map_or(Decision::Go, |it| {
            counts_as(it.kind, ask(it.title, self.about(), it.verb, false))
        })
    }

    /// "Finish" below what has to be paid, and "Extend" beside what one more hour costs.
    fn costs_something(&self, control: &Control, words: &[String]) -> Option<Beside> {
        const ENDS: [&str; 5] = ["finish", "finalize", "finalise", "complete", "finish order"];
        const EXTENDS: &str = "extend prolong";
        let around = self.texts_around(control);
        let has_price = || around.iter().any(|it| meaning::names_a_price(it));
        let name = shown(&control.name, 40);
        let ends = || {
            ENDS.contains(&words.join(" ").as_str())
                && self.names_a_card()
                && meaning::names_a_total(around.iter().copied())
        };
        let extends = || words.first().is_some_and(|it| is_in(EXTENDS, it)) && has_price();
        let is_it = self.is_button(control) && (ends() || extends());
        is_it.then(|| Beside::new(Sensitive::Pays, format!("{name}?"), "Pay"))?
    }

    /// Something that takes effect when it is pressed. A tab and a field do not.
    fn is_button(&self, control: &Control) -> bool {
        matches!(
            control.role,
            Role::Button | Role::Link | Role::MenuItem | Role::Image | Role::Group | Role::Other
        )
    }

    /// Whether one of the texts around has one of these phrases.
    pub(super) fn speaks_of(&self, control: &Control, phrases: &[&str]) -> bool {
        let around = self.texts_around(control);
        let mut texts = around.iter();
        texts.any(|text| says(&names::read(text).words, phrases))
    }
}

/// "Save", "Save changes" and "Update role"
fn saves(words: &[String]) -> bool {
    words.first().is_some_and(|it| is_in(SAVES, it))
        && words.iter().skip(1).all(|it| is_in(LITTLE, it))
}
