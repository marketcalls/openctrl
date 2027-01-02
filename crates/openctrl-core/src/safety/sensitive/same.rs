//! Many apps ask themselves before they send, pay or delete. Whoever has just said yes to openctrl is not asked about the same thing
//! once more, and neither is somebody whose command was typed, before it is sent off.

use super::super::ordered::is_in;
use super::super::unasked::words_of;
use super::super::{Question, Told};
use super::Sensitive;
use crate::action::Action;
use crate::safety::place_of;
use crate::screen::{Role, Target};
use std::collections::HashSet;

/// What the person has just said yes to.
#[derive(Clone, Debug)]
pub(crate) struct Agreed {
    kind: Sensitive,
    place: String,
    title: String,
    about: String,
    is_command: bool,
    /// Every word and every number that stood there.
    words: HashSet<String>,
}

/// On the button of the second question.
const YES: &str = "yes ok okay confirm continue proceed go ahead anyway now it this sure the message mail post order send share publish \
                   pay buy place delete remove move to trash bin allow";

/// Then it is about more than what they said yes to.
const MORE: &str = "all every everything everyone everybody other others entire whole account contents inside too also permanently \
                    immediately forever again another additional more";

impl Question {
    /// Nothing if nobody can say where it was.
    pub(crate) fn agreed(&self, told: &Told) -> Option<Agreed> {
        let target = &self.pending.target;
        let texts = [&self.title, &self.about].into_iter().chain(&target.around);
        let fields = target.fields.iter().map(|field| &field.content);
        Some(Agreed {
            kind: self.sensitive_for(told)?,
            place: place_of(&target.app, target.window.as_ref())?,
            title: self.title.clone(),
            about: self.about.clone(),
            is_command: self.is_command(),
            words: texts.chain(fields).flat_map(|it| words_of(it)).collect(),
        })
    }

    /// Whether the yes to that one is the answer to this one, too.
    pub(crate) fn is_agreed(&self, before: &Agreed, told: &Told) -> bool {
        let target = &self.pending.target;
        let is_there = || {
            let place = place_of(&target.app, target.window.as_ref());
            place.as_ref() == Some(&before.place) && target.inner_pages.is_empty()
        };
        if self.sensitive_for(told) != Some(before.kind) || !is_there() {
            return false;
        }
        match before.is_command {
            // The line was typed, and now Return sends it off.
            true => {
                let is_return =
                    matches!(&self.pending.action, Action::Key(_, keys) if keys.key == "return");
                is_return
                    && self.is_command()
                    && (&self.title, &self.about) == (&before.title, &before.about)
            }
            false => self.only_asks_back() && says_nothing_new(target, &before.words),
        }
    }

    fn is_command(&self) -> bool {
        let acts = &self.needs.acts;
        !acts.is_empty() && acts.iter().all(|act| act.is_a_command())
    }

    /// A button in a dialog that says little more than yes.
    fn only_asks_back(&self) -> bool {
        let target = &self.pending.target;
        let in_dialog = target.certain || target.window.as_ref().is_some_and(|it| it.dialog);
        let button = match self.pending.action {
            Action::Press(_) | Action::ClickAt { .. } => target.control.as_ref(),
            Action::Key(..) => target.pressed_by_key.as_ref(),
            _ => None,
        };
        let button = button.filter(|it| it.role == Role::Button && it.row.is_none());
        let says_yes = button.is_some_and(|button| {
            let words = words_of(&button.name);
            !words.is_empty() && words.iter().all(|word| is_in(YES, word))
        });
        in_dialog && target.complete && says_yes
    }
}

/// No sum, no number, no name in quotes and no "all" that they have not seen before.
fn says_nothing_new(target: &Target, known: &HashSet<String>) -> bool {
    target.around.iter().all(|text| {
        let is_known = |word: &String| known.contains(word);
        let counts = |word: &&String| word.contains(char::is_numeric) || is_in(MORE, word);
        let quoted = text.split(['\u{201c}', '\u{201d}', '"']).skip(1).step_by(2);
        words_of(text).iter().filter(counts).all(is_known)
            && quoted.flat_map(words_of).all(|word| is_known(&word))
    })
}
