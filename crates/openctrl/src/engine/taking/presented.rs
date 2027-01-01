//! "Undo that" after a presentation was made or changed, and "do it again" after that. What becomes of the files is in
//! [`slides`](crate::slides). Here is the rest of it: closing the window that shows one, and what the next command may be about.

use super::last::{self, Last};
use super::{Done, ends};
use crate::ending::Problem;
use crate::engine::Task;
use crate::face::Face;
use crate::job::{Ended, Tools};
use crate::slides::{Deed, presenter};
use openctrl_core::Wish;
use openctrl_core::safety::Told;
use openctrl_core::screen::Signal;
use openctrl_core::slides::close;
use openctrl_core::task::{Hands, Outcome};
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Back,
    Again,
}

pub(super) struct Goes<'a> {
    deed: &'a Deed,
    way: Way,
    last: &'a Last,
}

impl<'a> Goes<'a> {
    pub fn back(deed: &'a Deed, last: &'a Last) -> Goes<'a> {
        let way = Way::Back;
        Goes { deed, way, last }
    }

    pub fn again(deed: &'a Deed, last: &'a Last) -> Goes<'a> {
        let way = Way::Again;
        Goes { deed, way, last }
    }

    pub fn carry_out(
        &self,
        told: &Told,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
    ) -> Result<Ended, Problem> {
        let Some(slides) = tools.slides() else {
            return Ok(ends(Outcome::Said(
                "I cannot do that with a presentation here.".into(),
            )));
        };
        // Stop has to work, because closing a window can wait for its app.
        let _watch = tools.watch(signal)?;
        let mut desktop = tools.desktop()?;
        let rules = tools.rules()?;
        begins(false);
        let command = slides.begins(None);
        let mut hands = Hands {
            desktop: &mut *desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            presenter: presenter(Some(&command)),
            did: false,
            entered: false,
        };
        let mut closes = |file: &Path| close(file, told, &mut hands);
        let done = match self.way {
            Way::Back => slides.take_back(self.deed, &mut closes, signal),
            Way::Again => slides.do_again(self.deed, &mut closes, signal),
        };
        let is_there = !self.deed.is_taken_back();
        if !is_there {
            self.last.can_be_done_again(self.deed);
        } else if self.way == Way::Again {
            let words = told.words.as_deref().unwrap_or_default();
            self.last.did(words, last::Deed::Slides(self.deed.clone()));
        }
        let mut lines = match done {
            Ok(lines) => lines.into_iter(),
            Err(why) => return Ok(ends(why)),
        };
        let text = lines.next().unwrap_or_default();
        let more = lines.collect();
        Ok(Done { text, more }.ends(is_there))
    }
}

/// Right after "undo that". "Redo" alone is the key, as "undo" alone is.
pub(super) fn says_once_more(wish: &Wish) -> bool {
    const POLITE: [&str; 6] = ["please", "now", "ok", "okay", "yes", "no"];
    let says = |text: &str| {
        let words = text.split(|letter: char| !letter.is_alphanumeric());
        let words = words.filter(|it| !it.is_empty()).map(str::to_lowercase);
        let words: Vec<_> = words.filter(|it| !POLITE.contains(&&**it)).collect();
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        matches!(
            words[..],
            ["do", "it" | "this" | "that", "again"]
                | ["redo", "it" | "this" | "that"]
                | [
                    "put" | "bring" | "get" | "take",
                    "it" | "this" | "that",
                    "back"
                ]
        )
    };
    wish.says_again() || says(wish.in_english()) || says(&wish.words)
}

impl Task {
    /// "Undo that" is about these from now on. `number` is the one of the command that made them.
    pub(in crate::engine) fn has_presented(&self, number: u64, deed: Option<Deed>, last: &Last) {
        let Some(deed) = deed else { return };
        let mut before = self.before.iter().rev();
        if let Some(before) = before.find(|it| it.number == number) {
            last.did(&before.earlier.wish.words, last::Deed::Slides(deed));
        }
    }
}
