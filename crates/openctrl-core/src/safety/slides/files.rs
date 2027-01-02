//! What the words of the person say about the file of a presentation, besides what stands in it: that the old one is to stay, that it
//! is not to be opened, and that somebody is to get it.

use super::super::Told;
use super::super::ordered::{About, Verbs};
use super::about::{is_slides, parts};
use crate::indian;

/// What somebody else gets.
const SENDS: Verbs = Verbs {
    all: "send, mail, email, forward, share",
    on_buttons: "",
    weak: "",
    about: About::Letters,
    can_wait: true,
};
/// The one that is there already
const OLD: &[&str] = &[
    "old", "original", "first", "previous", "current", "existing",
];
const NEW: &[&str] = &[
    "new",
    "different",
    "another",
    "other",
    "separate",
    "second",
    "own",
];
const FILES: &[&str] = &["file", "files", "one", "version", "copy"];

impl Told {
    /// Whether the file is to stay as it is, and what is new goes into another one.
    pub(crate) fn spares_the_old_file(&self) -> bool {
        let all = [&self.words, &self.english].into_iter().flatten();
        self.request().spares_the_old_file()
            || all.into_iter().any(|words| {
                parts(words).any(|part| wants_two_files(&part))
                    || indian::slides::keeps_the_old_one(words)
            })
    }

    /// "But don't open it", and not "don't open my mail".
    pub(crate) fn wants_it_closed(&self) -> bool {
        let all = [&self.words, &self.english].into_iter().flatten();
        all.into_iter().any(|words| {
            parts(words).any(|part| stays_closed(&part) || indian::slides::stays_closed(&part))
        })
    }

    /// "Make a presentation about tea and send it to Mara"
    pub(crate) fn wants_it_sent(&self) -> bool {
        self.request().orders(&SENDS)
    }
}

fn is(list: &[&str], word: Option<&String>) -> bool {
    word.is_some_and(|word| list.contains(&word.as_str()))
}

fn is_a_file(word: Option<&String>) -> bool {
    is(FILES, word) || word.is_some_and(|word| is_slides(word))
}

/// "Without opening it", "do not open the file"
fn stays_closed(part: &[String]) -> bool {
    const NO: &[&str] = &["dont", "not", "never", "without", "neednt"];
    const IT: &[&str] = &[
        "it",
        "that",
        "this",
        "them",
        "anything",
        "yet",
        "now",
        "afterwards",
        "up",
        "then",
    ];
    /// "Do not ever open it"
    const NEAR: usize = 2;
    (0..part.len()).any(|at| {
        let is_open = is(&["open", "opening"], part.get(at));
        let is_denied = (at.saturating_sub(NEAR)..at).any(|no| is(NO, part.get(no)));
        let next = match is(&["the"], part.get(at + 1)) {
            true => at + 2,
            false => at + 1,
        };
        let is_it = next >= part.len() || is(IT, part.get(next)) || is_a_file(part.get(next));
        is_open && is_denied && is_it
    })
}

/// "Keep the old one", "don't touch the original", "save it under a new name", "make a copy of the presentation"
fn wants_two_files(part: &[String]) -> bool {
    const KEEPS: &[&str] = &["keep", "leave", "keeping", "leaving"];
    const NO: &[&str] = &["dont", "not", "never", "without"];
    const CHANGES: &[&str] = &[
        "change",
        "touch",
        "edit",
        "alter",
        "modify",
        "replace",
        "lose",
        "changing",
        "touching",
        "editing",
        "altering",
        "modifying",
        "replacing",
        "losing",
        "overwriting",
    ];
    let has_before = |at: usize, list: &[&str]| (0..at).any(|it| is(list, part.get(it)));
    // "The old one", "the original", but not "the old title"
    let is_the_old_one = |at: usize| {
        let next = part.get(at + 1);
        is(OLD, part.get(at))
            && (is_a_file(next)
                || is(
                    &["as", "and", "but", "unchanged", "untouched", "alone", "too"],
                    next,
                )
                || next.is_none())
    };
    let is_spared = |at: usize| {
        is_the_old_one(at)
            && (has_before(at, KEEPS) || has_before(at, NO) && has_before(at, CHANGES))
    };
    let at = |at: usize, word: &str| part.get(at).is_some_and(|it| it == word);
    // "Under a new name", "as a new file", "in a separate file"
    let is_new = |begin: usize| {
        let named = if at(begin, "a") || at(begin, "an") {
            begin + 1
        } else {
            begin
        };
        is(NEW, part.get(named)) && (at(named + 1, "name") || is_a_file(part.get(named + 1)))
    };
    // "A copy of the presentation", and not "a copy of slide 3"
    let is_a_copy = |begin: usize| {
        let named = if is(NEW, part.get(begin + 1)) {
            begin + 2
        } else {
            begin + 1
        };
        let is_copy = is(&["copy", "duplicate", "version"], part.get(named))
            && (named > begin + 1 || !at(named, "version"));
        let of = part[part.len().min(named + 1)..].iter().take(3);
        is(&["a", "another"], part.get(begin)) && is_copy && !of.into_iter().any(|it| it == "slide")
    };
    (0..part.len()).any(|it| {
        let goes_there = is(&["under", "as", "with", "into", "in"], part.get(it));
        is_spared(it) || goes_there && is_new(it + 1) || is_a_copy(it)
    }) || at(0, "duplicate")
}
