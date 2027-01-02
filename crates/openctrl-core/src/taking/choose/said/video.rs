//! What somebody says about a video while they choose: that it is one, what is recorded with it, and that it begins.

use super::{Order, is_a_thing, one};
use crate::film::{Source, named_sources};

/// "Make it a video", "a picture instead". It only changes what the bar is about, and nothing is taken and nothing recorded.
pub(super) fn makes(words: &[&str]) -> Option<Order> {
    let words = what_it_becomes(words);
    match () {
        () if is(VIDEO, words) => Some(Order::Video(true)),
        () if is(PICTURE, words) => Some(Order::Video(false)),
        () => None,
    }
}

/// The words behind "make it", "switch to" and the like, and before "instead".
pub(super) fn what_it_becomes<'a, 'b>(words: &'b [&'a str]) -> &'b [&'a str] {
    let words = match words {
        [
            "make" | "take" | "change" | "switch" | "turn" | "do",
            "it" | "this" | "that",
            "to" | "into" | "as",
            rest @ ..,
        ]
        | ["make" | "take" | "do", "it" | "this" | "that", rest @ ..]
        | ["change" | "switch" | "go", "to", rest @ ..]
        | ["not", "a", "picture" | "photo" | "video", "but", rest @ ..]
        | ["as" | "choose", rest @ ..] => rest,
        ["make" | "take" | "record" | "shoot", rest @ ..]
            if rest.first() == Some(&"a") && is(VIDEO, rest) =>
        {
            rest
        }
        rest => rest,
    };
    match words {
        [rest @ .., "instead" | "mode"] => rest,
        rest => rest,
    }
}

const VIDEO: &[&str] = &[
    "video",
    "film",
    "movie",
    "clip",
    "recording",
    "screen recording",
];
const PICTURE: &[&str] = &["picture", "photo", "screenshot", "image", "still"];

fn is(known: &[&str], words: &[&str]) -> bool {
    let words = words.strip_prefix(&["a"]).unwrap_or(words);
    known.contains(&&*words.join(" "))
}

/// That it begins. "Start" alone is about whatever stands in the bar, and "record" is never a picture, as "a picture" is never a
/// recording.
pub(super) fn starts(words: &[&str]) -> Option<Vec<Order>> {
    let words = match words {
        [words @ .., "now"] if !words.is_empty() => words,
        words => words,
    };
    match words {
        ["start" | "begin"] | ["start" | "begin", "it" | "this" | "that"] => {
            Some(vec![Order::Take])
        }
        ["record" | "film"]
        | ["record" | "film", "it" | "this" | "that"]
        | ["start" | "begin", "recording" | "video" | "filming"]
        | ["start" | "begin", "to", "record" | "film"]
        | ["start" | "begin", "a", "recording" | "video"] => {
            Some(vec![Order::Video(true), Order::Take])
        }
        ["take", "picture" | "photo" | "screenshot"]
        | ["take", "a", "picture" | "photo" | "screenshot"] => {
            Some(vec![Order::Video(false), Order::Take])
        }
        ["record" | "film", "a", "video", "of", thing @ ..]
        | [
            "make" | "take" | "shoot",
            "a",
            "video" | "film" | "recording",
            "of",
            thing @ ..,
        ]
        | ["record" | "film", thing @ ..] => {
            let thing = one(thing).filter(is_a_thing)?;
            Some(vec![Order::Video(true), thing, Order::Take])
        }
        _ => None,
    }
}

/// "With my voice and the camera", "no sound", "the camera", "turn off the camera".
pub(super) fn sources(words: &[&str]) -> Option<Vec<Order>> {
    match words {
        ["with" | "without" | "no" | "including" | "plus", ..] => named(words, true),
        ["turn" | "switch", "on", name @ ..]
        | ["turn" | "switch", name @ .., "on"]
        | [name @ .., "on"]
        | ["record" | "include" | "add" | "use" | "show", name @ ..] => named(name, true),
        ["turn" | "switch", "off", name @ ..]
        | ["turn" | "switch", name @ .., "off"]
        | [name @ .., "off"]
        | ["leave", "out", name @ ..]
        | ["dont" | "not", "record", name @ ..] => named(name, false),
        ["mute", name @ ..] => {
            // "Mute the sound" is about the computer itself, as everywhere.
            let is_computer = |it: &Order| matches!(it, Order::With(Source::Computer, _));
            named(name, false).filter(|all| !all.iter().any(is_computer))
        }
        // A name alone turns it on, also if it is on already: who says it twice wants to be sure, and would lose an hour of their
        // voice. "Me" and "everything" alone can be about anything, and the pointer has words of its own.
        ["me" | "mouse" | "everything"] => None,
        name => {
            let all = named(name, true)?;
            let is_pointer = |it: &Order| matches!(it, Order::Pointer(_));
            (!all.iter().any(is_pointer)).then_some(all)
        }
    }
}

fn named(words: &[&str], is_on: bool) -> Option<Vec<Order>> {
    // "Turn off only my voice" says nothing about the other sound, and must not turn it on.
    let words = words.iter().copied();
    let words: Vec<_> = words.filter(|it| is_on || *it != "only").collect();
    let all = named_sources(&words)?;
    let orders = all.into_iter().map(|(source, on)| {
        // "Turn off" turns around what stands before the name, which is nothing there.
        let on = Some(on == is_on);
        match source {
            Source::Pointer => Order::Pointer(on),
            source => Order::With(source, on),
        }
    });
    let orders: Vec<_> = orders.collect();
    (!orders.is_empty()).then_some(orders)
}

/// "Window three with my voice": something else, which `reads` knows, and then what is recorded with it.
pub(super) fn with_sources(
    words: &[&str],
    reads: fn(&[&str]) -> Option<Vec<Order>>,
) -> Option<Vec<Order>> {
    let begins = |word: &str| matches!(word, "with" | "without" | "including" | "plus" | "no");
    let mut places = (1..words.len()).filter(|at| begins(words[*at]));
    places.find_map(|at| {
        let named = named(&words[at..], true)?;
        let before = match &words[..at] {
            [before @ .., "and" | "but"] => before,
            before => before,
        };
        let mut all = reads(before)?;
        all.extend(named);
        Some(all)
    })
}
