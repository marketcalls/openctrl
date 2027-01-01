//! Sentences that ask for a picture. "Take a screenshot" is not one of them: that is saved at once, and `local` reads it.

use super::{Take, Then, What};
use crate::answer::only_number;
use crate::indian::taking;
use crate::local;
use crate::spoken::plain_words;
use std::time::Duration;

/// Nobody waits longer for a picture. Whoever says more means something else.
pub const LONGEST_WAIT: Duration = Duration::from_mins(10);
/// "In a few seconds" and "in a moment".
const SHORT_WAIT: u32 = 5;

const NOUNS: [&str; 8] = [
    "picture",
    "pictures",
    "photo",
    "photograph",
    "pic",
    "image",
    "snapshot",
    "snap",
];
/// Words for a part of the screen that one draws.
const AREAS: [&str; 7] = [
    "area",
    "areas",
    "region",
    "part",
    "section",
    "rectangle",
    "selection",
];
const SCREENS: [&str; 4] = ["screen", "display", "monitor", "desktop"];
const WHOLE: [&str; 6] = ["whole", "entire", "full", "complete", "long", "all"];
/// What goes on below the window.
const PAGES: [&str; 11] = [
    "page",
    "webpage",
    "site",
    "website",
    "article",
    "document",
    "conversation",
    "chat",
    "list",
    "thread",
    "feed",
];
const WINDOWS: [&str; 5] = ["window", "app", "application", "program", "dialog"];
/// The kinds of controls by which a person names one.
const CONTROLS: [&str; 24] = [
    "button", "buttons", "link", "field", "box", "checkbox", "menu", "icon", "tab", "switch",
    "slider", "list", "table", "toolbar", "sidebar", "bar", "heading", "title", "label", "row",
    "panel", "chart", "graph", "banner",
];

/// What to take, if the whole text says it. Nothing for everything that [`local::read`] does at once today, so this can be asked
/// first. One sentence is in both, and here it opens the editor: "take a picture of this window".
pub fn read(text: &str) -> Option<Take> {
    let is_done_at_once = local::read(text).is_some() || local::read_pictured(text).is_some();
    let take = meant(text)?;
    (!is_done_at_once || is_this_window(text)).then_some(take)
}

/// The same if more follows, such as "Take a picture of this window. Put a red arrow on Save." Also gives what follows. It is only
/// for the editor if that understands it: "send it to Sam" is for an AI, and then so is the picture.
pub fn read_with_more(text: &str) -> Option<(Take, &str)> {
    // The longest beginning counts, or "and copy it" would be left over.
    let ends = text.char_indices().rev().filter_map(|(at, c)| {
        let rest = &text[at..];
        if matches!(c, '.' | '!' | '?' | ';' | ',' | '\n' | '।') {
            let rest = &rest[c.len_utf8()..];
            return (rest.is_empty() || rest.starts_with(char::is_whitespace))
                .then_some((at, rest));
        }
        let joins = [" and then ", " then ", " and ", " फिर ", " और ", " அப்புறம் "];
        let join = joins.iter().find(|it| rest.starts_with(**it))?;
        Some((at, &rest[join.len()..]))
    });
    let is_sign = |c: char| c.is_whitespace() || ",.;".contains(c);
    ends.filter(|(_, rest)| rest.chars().any(char::is_alphanumeric))
        .find_map(|(at, rest)| Some((meant(&text[..at])?, rest.trim_start_matches(is_sign))))
        .map(|(take, rest)| {
            let and = ["and then ", "then ", "and ", "फिर ", "और ", "அப்புறம் "];
            let rest = and
                .iter()
                .find_map(|it| rest.strip_prefix(it))
                .unwrap_or(rest);
            (take, rest)
        })
}

/// The one sentence that `local` saves at once and that opens the editor here, because it says "picture" and not "screenshot".
fn is_this_window(text: &str) -> bool {
    let words = plain_words(text);
    let is_around = |word: &&String| {
        matches!(
            word.as_str(),
            "please" | "can" | "could" | "would" | "you" | "now" | "just" | "the" | "only"
        )
    };
    let words: Vec<_> = words.iter().filter(|it| !is_around(it)).collect();
    let words: Vec<_> = words.iter().map(|it| it.as_str()).collect();
    matches!(
        words[..],
        ["take" | "make" | "grab", "a", "picture", "of", "window"]
            | [
                "take" | "make" | "grab",
                "a",
                "picture",
                "of",
                "this" | "current" | "active" | "front",
                "window"
            ]
    )
}

fn meant(text: &str) -> Option<Take> {
    let english = taking::in_english(text);
    let words = plain_words(english.as_deref().unwrap_or(text));
    let is_around = |word: &str| {
        matches!(
            word,
            "please" | "kindly" | "just" | "the" | "my" | "now" | "only" | "also" | "openctrl"
        )
    };
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let words: Vec<_> = words.into_iter().filter(|it| !is_around(it)).collect();
    let words = match &words[..] {
        ["can" | "could" | "would" | "will", "you", words @ ..] => words,
        ["i", "want" | "need", "you", "to", words @ ..]
        | ["i", "want" | "need", "to", words @ ..] => words,
        words => words,
    };
    // That is what `local` is for, or an AI.
    if words.iter().any(|it| it.starts_with("screenshot")) || has(words, &["screen", "shot"]) {
        return None;
    }
    let mut asked = Asked::default();
    let words = asked.without_wishes(words)?;
    let (what, then) = thing(words, asked.is_long)?;
    Some(Take {
        what,
        pointer: asked.pointer,
        wait: asked.wait,
        then: asked.then.unwrap_or(then),
    })
}

fn has(words: &[&str], part: &[&str]) -> bool {
    words.windows(part.len()).any(|it| it == part)
}

/// What a person adds to it, such as "in five seconds", "with the pointer" and "and copy it".
#[derive(Default)]
struct Asked {
    pointer: bool,
    wait: Duration,
    then: Option<Then>,
    is_long: bool,
}

impl Asked {
    /// The words without them. Nothing if it is to wait for too long.
    fn without_wishes<'a>(&mut self, mut words: &'a [&'a str]) -> Option<&'a [&'a str]> {
        loop {
            let (rest, wait) = self.without_one(words)?;
            self.wait += wait;
            if rest.len() == words.len() {
                return (self.wait <= LONGEST_WAIT).then_some(words);
            }
            words = rest;
        }
    }

    fn without_one<'a>(&mut self, words: &'a [&'a str]) -> Option<(&'a [&'a str], Duration)> {
        if let Some(rest) = without_pointer(words) {
            self.pointer = true;
            return Some((rest, Duration::ZERO));
        }
        if let Some(rest) = without_way_down(words) {
            self.is_long = true;
            return Some((rest, Duration::ZERO));
        }
        if let Some((rest, then)) = without_then(words) {
            self.then = self.then.or(Some(then));
            return Some((rest, Duration::ZERO));
        }
        without_wait(words)
    }
}

fn without_pointer<'a>(words: &'a [&'a str]) -> Option<&'a [&'a str]> {
    let words = match words {
        [words @ .., "pointer" | "cursor"] => words,
        [words @ .., "mouse"] if words.last() == Some(&"with") => words,
        [
            words @ ..,
            "with" | "including",
            "pointer" | "cursor",
            "in" | "on",
            "it",
        ] => {
            return Some(words);
        }
        _ => return None,
    };
    let words = words.strip_suffix(&["mouse"]).unwrap_or(words);
    match words {
        [words @ .., "with" | "including" | "and"] => Some(words),
        _ => None,
    }
}

/// "From top to bottom" says that it goes on below the window.
fn without_way_down<'a>(words: &'a [&'a str]) -> Option<&'a [&'a str]> {
    match words {
        [
            words @ ..,
            "from",
            "top" | "start" | "beginning",
            "to",
            "bottom" | "end",
        ]
        | [words @ .., "top", "to", "bottom"]
        | [words @ .., "down", "to", "bottom" | "end"]
        | [words @ .., "to", "bottom" | "end"]
        | [words @ .., "while" | "by" | "with", "scrolling"]
        | [words @ .., "all", "way", "down"] => Some(words),
        _ => None,
    }
}

/// "And copy it", "and save it", and the words before it.
pub(crate) fn without_then<'a>(words: &'a [&'a str]) -> Option<(&'a [&'a str], Then)> {
    let is_it = |word: &str| matches!(word, "it" | "that" | "this" | "them");
    match words {
        [words @ .., "and", "copy"] | [words @ .., "to" | "into" | "on", "clipboard"] => {
            // "And copy it to the clipboard" has both.
            let words = match words {
                [words @ .., "and", "copy" | "put", it] if is_it(it) => words,
                words => words,
            };
            Some((words, Then::Copy))
        }
        [words @ .., "and", "copy", it] if is_it(it) => Some((words, Then::Copy)),
        [words @ .., "and", "save" | "keep"] | [words @ .., "as", "file"] => {
            let words = match words {
                [words @ .., "and", "save" | "keep", it] if is_it(it) => words,
                words => words,
            };
            Some((words, Then::Save))
        }
        [words @ .., "and", "save" | "keep", it] if is_it(it) => Some((words, Then::Save)),
        [words @ .., "and", "edit" | "open", it] if is_it(it) => Some((words, Then::Edit)),
        [words @ .., "and", "open", it, "in", "editor"] if is_it(it) => Some((words, Then::Edit)),
        [words @ .., "for" | "in", "editor"] | [words @ .., "to", "edit"] => {
            Some((words, Then::Edit))
        }
        [words @ .., "and", "copy", "text" | "words"] => Some((words, Then::Words)),
        _ => None,
    }
}

/// "In five seconds", and the words around it. Nothing for a time that is too long. Otherwise the same words if none is in them.
pub(crate) fn without_wait<'a>(words: &'a [&'a str]) -> Option<(&'a [&'a str], Duration)> {
    let Some(unit) = words.iter().position(|it| unit(it).is_some()) else {
        return Some((words, Duration::ZERO));
    };
    let seconds = unit_of(words[unit]);
    // At the beginning: "in five seconds take ...", "wait five seconds and take ...".
    if let ["in" | "after" | "wait", count @ ..] = &words[..unit]
        && let Some(count) = amount(count)
    {
        let rest = match &words[unit + 1..] {
            ["and", "then", rest @ ..] | ["and" | "then", rest @ ..] => rest,
            rest => rest,
        };
        return Some((rest, wait(count, seconds)?));
    }
    let tail = &words[unit + 1..];
    if !matches!(
        tail,
        [] | ["from"] | ["later"] | ["delay" | "timer"] | ["of", "delay"]
    ) {
        return Some((words, Duration::ZERO));
    }
    let begins = |word: &&str| matches!(*word, "in" | "after" | "with" | "of");
    let Some(begin) = words[..unit].iter().rposition(begins) else {
        return Some((words, Duration::ZERO));
    };
    let Some(count) = amount(&words[begin + 1..unit]) else {
        return Some((words, Duration::ZERO));
    };
    let rest = match &words[..=begin] {
        [rest @ .., "with", "a", "delay" | "timer", "of"]
        | [rest @ .., "with", "delay" | "timer", "of"] => rest,
        [.., "of"] => return Some((words, Duration::ZERO)),
        [rest @ .., _] => rest,
        [] => words,
    };
    Some((rest, wait(count, seconds)?))
}

fn unit(word: &str) -> Option<u32> {
    match word {
        "second" | "seconds" | "sec" | "secs" => Some(1),
        "moment" => Some(SHORT_WAIT),
        "minute" | "minutes" => Some(60),
        _ => None,
    }
}

fn unit_of(word: &str) -> u32 {
    unit(word).unwrap_or(1)
}

/// How many seconds or minutes.
fn amount(words: &[&str]) -> Option<u32> {
    match words {
        ["a" | "one"] => Some(1),
        ["a", "few"] | ["few"] | ["some"] => Some(SHORT_WAIT),
        ["a", number @ ..] | number => only_number(number),
    }
}

fn wait(count: u32, seconds: u32) -> Option<Duration> {
    let wait = Duration::from_secs(u64::from(count) * u64::from(seconds));
    (wait <= LONGEST_WAIT).then_some(wait)
}

/// What is in the picture, and what happens to it if the person did not say it.
fn thing(words: &[&str], is_long: bool) -> Option<(What, Then)> {
    let (what, then) = match words {
        [
            "copy" | "get" | "grab" | "take",
            "text" | "words" | "writing",
            "in" | "of" | "from" | "inside" | "on" | "within",
            thing @ ..,
        ] => (place(thing)?, Then::Words),
        ["capture"] if is_long => (What::Front, Then::Edit),
        ["capture", "a" | "an", noun, "of" | "from", thing @ ..] if NOUNS.contains(noun) => {
            (place(thing)?, Then::Edit)
        }
        ["capture", thing @ ..] => (place(thing)?, Then::Edit),
        [
            verb @ ("take" | "make" | "grab" | "get" | "snap" | "save" | "copy"),
            thing @ ..,
        ] => {
            let then = match *verb {
                "save" => Then::Save,
                "copy" => Then::Copy,
                _ => Then::Edit,
            };
            let what = pictured(thing)?;
            // "Save the picture" is about one that is there, and "make a picture of a cat on a table" wants a drawing.
            let names_it = thing.iter().any(|it| matches!(*it, "of" | "from"));
            let is_drawing = *verb == "make" && matches!(what, What::Control(_));
            let is_certain = names_it || matches!(*verb, "take" | "grab" | "snap");
            if is_drawing || !is_certain {
                return None;
            }
            (what, then)
        }
        _ => return None,
    };
    match (is_long, &what) {
        (false, _) => Some((what, then)),
        (true, What::Front | What::Screen | What::LongPage) => Some((What::LongPage, then)),
        // Nobody knows how to scroll in an app that is not in front, or in a button.
        (true, _) => None,
    }
}

/// "A picture of the save button", "a long picture of this page" and "a picture".
fn pictured(words: &[&str]) -> Option<What> {
    let words = match words {
        ["a" | "an" | "one" | "another", "new", words @ ..]
        | ["a" | "an" | "one" | "another", words @ ..] => words,
        words => words,
    };
    let noun = words.iter().position(|it| NOUNS.contains(it))?;
    let what = match &words[noun + 1..] {
        ["of" | "from", thing @ ..] => place(thing)?,
        ["again"] if words[..noun].last() == Some(&"same") => return Some(What::LastArea),
        // "Take pictures" is about a camera.
        [] if words[noun] != "pictures" => What::Front,
        _ => return None,
    };
    match &words[..noun] {
        [] => Some(what),
        ["long" | "scrolling" | "scrolled" | "full" | "whole"] => match what {
            What::Front | What::LongPage => Some(What::LongPage),
            What::Screen => Some(What::Screen),
            _ => None,
        },
        ["window"] if what == What::Front => Some(What::Front),
        _ => None,
    }
}

/// Nothing if it can be something outside of the screen, such as "my dog".
pub(crate) fn place(words: &[&str]) -> Option<What> {
    let is_this = matches!(
        words,
        ["this" | "that" | "current" | "active" | "front", ..]
    );
    let words = match words {
        [
            "this" | "that" | "a" | "an" | "one" | "current" | "active" | "front",
            words @ ..,
        ] => words,
        words => words,
    };
    match words {
        [] if is_this => return Some(What::Front),
        ["it" | "here"] if !is_this => return Some(What::Front),
        ["everything"] | ["everything", "on", "screen"] => return Some(What::Screen),
        ["last" | "same" | "previous", area] if AREAS.contains(area) => {
            return Some(What::LastArea);
        }
        ["last" | "same" | "previous", area, "again" | "as"] if AREAS.contains(area) => {
            return Some(What::LastArea);
        }
        [window] if WINDOWS.contains(window) || PAGES.contains(window) => {
            return Some(What::Front);
        }
        ["whole" | "entire" | "full" | "complete", "window"] => return Some(What::Front),
        [whole, page] if WHOLE.contains(whole) && PAGES.contains(page) => {
            return Some(What::LongPage);
        }
        _ => {}
    }
    screen(words)
        .or_else(|| by_hand(words))
        .or_else(|| named(words))
}

fn screen(words: &[&str]) -> Option<What> {
    let number = |words: &[&str]| {
        let number = match words {
            ["main" | "first"] => 1,
            ["second" | "other"] => 2,
            ["third"] => 3,
            ["fourth"] => 4,
            words => usize::try_from(only_number(words)?).ok()?,
        };
        (number > 0).then_some(What::Display(number))
    };
    match words {
        [screen] if SCREENS.contains(screen) => Some(What::Screen),
        [whole, screen] if WHOLE.contains(whole) && SCREENS.contains(screen) => Some(What::Screen),
        ["all" | "both", "screens" | "displays" | "monitors"]
        | ["all", "of", "screen"]
        | ["all", "of", "screens" | "displays" | "monitors"] => Some(What::Screen),
        [which, screen] if SCREENS.contains(screen) => number(&[which]),
        [screen, which @ ..] if SCREENS.contains(screen) => number(which),
        _ => None,
    }
}

/// "An area", "a part of the screen" and "the area that I draw".
fn by_hand(words: &[&str]) -> Option<What> {
    let words = match words {
        ["selected" | "small", words @ ..] => words,
        words => words,
    };
    let [area, more @ ..] = words else {
        return None;
    };
    let is_about = match more {
        [] => true,
        ["of" | "on", "this" | "my", on] | ["of" | "on", on] => {
            SCREENS.contains(on) || WINDOWS.contains(on) || PAGES.contains(on) || *on == "it"
        }
        ["that" | "which", "i", verb @ ..] | ["i", verb @ ..] => matches!(
            verb,
            ["draw" | "choose" | "select" | "pick" | "mark" | "show"]
                | [
                    "draw" | "choose" | "select" | "pick" | "mark" | "show",
                    "you"
                ]
                | ["will", "draw" | "choose" | "select" | "pick" | "mark"]
        ),
        _ => false,
    };
    (AREAS.contains(area) && is_about).then_some(What::AreaByHand)
}

/// An app or a control. Without the word for its kind it can be anything in the world.
fn named(words: &[&str]) -> Option<What> {
    let speaks_of_two = words.iter().any(|it| matches!(*it, "and" | "or" | "then"));
    if speaks_of_two || words.len() > 8 {
        return None;
    }
    match words {
        ["window" | "app", "of" | "from" | "called", name @ ..] if !name.is_empty() => {
            let name = name.strip_suffix(&["app"]).unwrap_or(name);
            (!name.is_empty()).then(|| What::App(name.join(" ")))
        }
        [name @ .., kind] if !name.is_empty() && WINDOWS.contains(kind) => {
            let name = name.strip_suffix(&["app"]).unwrap_or(name);
            (!name.is_empty()).then(|| What::App(name.join(" ")))
        }
        [.., kind] | [kind, "called" | "named" | "with", ..] if CONTROLS.contains(kind) => {
            Some(What::Control(words.join(" ")))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
