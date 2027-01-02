//! What shows that somebody wants slides where their words do not say it. No list of words is complete, and a coding agent does not pass
//! on the words of its person at all. But an AI that asks how many slides there are to be has understood what they want.

use super::super::questions;
use super::Run;
use crate::indian;
use crate::safety::{Slides, Wanted};
use crate::spoken::plain_words;

impl Run<'_, '_> {
    /// Which text a question is about, for whoever decides whether the person hears it.
    pub(in crate::task) fn is_asked_about(&mut self, question: &str) -> Wanted {
        let is_for_an_agent = self.memory.told.words.is_none();
        let names_slides = questions::speaks_of_slides(question);
        match self.worker.presenter.is_some() {
            // An agent stays for many jobs, so that counts only for a while.
            true if is_for_an_agent => {
                let is_at_it = self.memory.shelf.has_just_written();
                if names_slides || is_at_it && questions::is_about_the_work(question) {
                    return Wanted::Slides;
                }
            }
            true if names_slides && questions::asks_about_slides(question) => {
                self.takes_for_an_order(Slides::Makes);
            }
            _ => {}
        }
        self.memory.wanted()
    }

    /// Takes an answer that lists slides for a sign that some were ordered, if the person wants something made at all.
    pub(in crate::task) fn hears_an_outline(&mut self, answer: &str) {
        let is_known = self.memory.shelf.ordered != Slides::Nothing;
        if !is_known
            && self.worker.presenter.is_some()
            && lists_slides(answer)
            && self.memory.told.wants_something_made()
        {
            self.takes_for_an_order(Slides::Makes);
        }
    }

    /// What was ordered is at least this. Nobody knows it of a coding agent.
    pub(super) fn takes_for_an_order(&mut self, slides: Slides) {
        let memory = &mut self.memory;
        if memory.told.words.is_some() {
            memory.shelf.ordered = memory.shelf.ordered.max(slides);
        }
    }
}

/// "Slide 1: Tea" in several lines, also behind a mark for a list or a heading.
fn lists_slides(answer: &str) -> bool {
    const SEVERAL: usize = 2;
    let begins_one = |line: &&str| {
        let words = plain_words(line);
        let mut words = words.iter().skip_while(|it| is_number(it));
        words
            .next()
            .is_some_and(|it| it == "slide" || indian::slides::is_slides(it))
            && words.next().is_some_and(|it| is_number(it))
    };
    answer.lines().filter(begins_one).count() >= SEVERAL
}

fn is_number(word: &str) -> bool {
    word.chars().all(char::is_numeric)
}
