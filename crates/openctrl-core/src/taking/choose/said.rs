//! What somebody says while they choose an area: "window three", "the left half, with the pointer", "a little lower".
//!
//! Every word has to fit, or the sentence is for somebody else. Only to be asked while an area is chosen: elsewhere "bigger" and
//! "take it" mean something else.

mod changes;
mod sound;
mod video;

use super::{Kind, Of, Order, Part};
use crate::answer::{nth, only_number};
use crate::film::named_sources;
use crate::indian;
use crate::spoken::plain_words;
use crate::sum;
use crate::taking::Then;
use crate::taking::read::{SCREENS, amount, unit, wait};
use crate::taking::read::{without_pointer, without_then, without_wait};
use changes::change;
use std::time::Duration;

/// Nobody says more at once, and every "and" in it is tried.
const MOST_WORDS: usize = 30;

/// In the order in which they are to be done. Nothing if a part of the sentence has no meaning here.
pub fn read(text: &str) -> Option<Vec<Order>> {
    // "8 + 3" is no window 83, and "12 times 12" no size.
    (!sum::parts_digits(text) && sum::read(text).is_none()).then_some(())?;
    let orders = in_english(text);
    let is_certain = |orders: &Vec<Order>| !orders.iter().any(|it| matches!(it, Order::Named(_)));
    if orders.as_ref().is_some_and(is_certain) {
        return orders;
    }
    // "Teesri window" is the third one, and not one that is called so.
    let translated = || in_english(&indian::choosing::in_english(text)?);
    let about_video = || in_english(&indian::film::while_choosing(text)?);
    translated().or_else(about_video).or(orders)
}

/// Whether it is nothing but "no picture", and what it says.
type Clause = (bool, Option<Vec<Order>>);

fn in_english(text: &str) -> Option<Vec<Order>> {
    let parts = text.split([',', ';', '.', '!', '?', '।', '\n']);
    let parts = parts.map(plain_words).filter(|words| !words.is_empty());
    let clauses = parts.map(|words| {
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        (sound::says_no_picture(&words), clause(&words))
    });
    let clauses: Vec<Clause> = clauses.collect();
    let mut all = Vec::new();
    for (at, (says_none, orders)) in clauses.iter().enumerate() {
        if !(*says_none && says_what_instead(&clauses, at)) {
            all.extend(orders.clone()?);
        }
    }
    sound::belongs_to_its_picture(&mut all);
    takes_last(&mut all);
    (!all.is_empty()).then_some(all)
}

/// "Only sound, no picture" says it twice, and "no picture, a video" says what instead. Neither of them wants to leave.
fn says_what_instead(clauses: &[Clause], at: usize) -> bool {
    let wants = |(place, (says_none, orders)): (usize, &Clause)| {
        let is_video = |all: &[Order]| place > at && all.contains(&Order::Video(true));
        let is_it = |all: &Vec<Order>| sound::is_alone(all) || is_video(all);
        !says_none && orders.as_ref().is_some_and(is_it)
    };
    clauses.iter().enumerate().any(wants)
}

/// "Take it in five seconds" wants the five seconds first. Whoever says "cancel" as well wants nothing to begin, wherever that stands:
/// "stop, now" and "cancel, okay" end with a word that would take it.
fn takes_last(all: &mut Vec<Order>) {
    let taken = all.iter().position(|order| *order == Order::Take);
    let is_undone = taken.is_some_and(|at| all[at..].contains(&Order::Back));
    all.retain(|order| *order != Order::Take);
    if taken.is_some() && !is_undone && !all.contains(&Order::Leave) {
        all.push(Order::Take);
    }
}

fn clause(words: &[&str]) -> Option<Vec<Order>> {
    if words.len() > MOST_WORDS {
        return None;
    }
    let is_around = |word: &&str| {
        matches!(
            *word,
            "please" | "kindly" | "the" | "also" | "my" | "openctrl"
        )
    };
    let all = words.iter().copied().filter(|word| !is_around(word));
    let all: Vec<_> = all
        .map(|word| if word == "just" { "only" } else { word })
        .collect();
    let bare: Vec<_> = all.iter().copied().filter(|it| *it != "only").collect();
    let [all, bare] = [&all, &bare].map(|it| match &it[..] {
        ["can" | "could" | "would" | "will", "you", rest @ ..]
        | ["i", "want" | "need" | "would", "to" | "like", rest @ ..]
        | ["ok" | "okay" | "and" | "then" | "now", rest @ ..]
            if !rest.is_empty() && words[0] != "then" =>
        {
            rest
        }
        it => it,
    });
    let is_meant = |all: &Vec<Order>| sound::is_meant_by_only(all) && sound::is_clear(words, all);
    orders(all).filter(is_meant).or_else(|| orders(bare))
}

fn orders(words: &[&str]) -> Option<Vec<Order>> {
    if words.is_empty() {
        return None;
    }
    if let Some(all) = sound::alone(words).or_else(|| video::with_sources(words, sound::alone)) {
        return Some(all);
    }
    // Before the windows, because "without the sound of the app" names none.
    if let Some(all) = video::starts(words).or_else(|| video::sources(words)) {
        return Some(all);
    }
    if let Some(order) = one(words) {
        return Some(vec![order]);
    }
    if let ["then", rest @ ..] = words {
        return orders(rest);
    }
    if let Some(all) = taken_at_once(words) {
        return Some(all);
    }
    if let Some(all) = video::with_sources(words, orders).or_else(|| with_a_wish(words)) {
        return Some(all);
    }
    // "Bigger and a little lower".
    let mut joins = (1..words.len().saturating_sub(1)).filter(|at| words[*at] == "and");
    joins.find_map(|at| {
        let rest = match &words[at + 1..] {
            ["then", rest @ ..] if one(&words[at + 1..]).is_none() => rest,
            rest => rest,
        };
        let mut all = orders(&words[..at])?;
        all.extend(orders(rest)?);
        Some(all)
    })
}

/// What a person adds at the end: how long to wait, the pointer, and what happens then.
fn with_a_wish(words: &[&str]) -> Option<Vec<Order>> {
    let (rest, wish) = if let Some((rest, is_in_it)) = without_pointer(words) {
        (rest, Order::Pointer(Some(is_in_it)))
    } else if let Some((rest, then)) = without_then(words) {
        (rest, Order::Then(then))
    } else {
        let (rest, time) = without_wait(words)?;
        if rest.len() == words.len() {
            return None;
        }
        (rest, Order::Wait(time))
    };
    let mut all = match rest {
        [] => Vec::new(),
        rest => orders(rest)?,
    };
    all.push(wish);
    Some(all)
}

/// "Take window three" and "copy the left half": the thing, and then its picture.
fn taken_at_once(words: &[&str]) -> Option<Vec<Order>> {
    let mut is_picture = false;
    let (then, thing) = match words {
        // What is chosen already.
        ["copy"] | ["copy", "it" | "this" | "that"] => {
            return Some(vec![Order::Then(Then::Copy), Order::Take]);
        }
        ["save"] | ["save", "it" | "this" | "that"] => {
            return Some(vec![Order::Then(Then::Save), Order::Take]);
        }
        ["edit"]
        | ["edit" | "open", "it" | "this" | "that"]
        | ["open", "editor"]
        | ["open", "it", "in", "editor"] => {
            return Some(vec![Order::Then(Then::Edit), Order::Take]);
        }
        ["copy" | "get", "words" | "text"]
        | ["copy" | "get", "words" | "text", "in" | "of" | "from", "it"] => {
            return Some(vec![Order::Then(Then::Words), Order::Take]);
        }
        [
            "copy" | "get",
            "words" | "text",
            "in" | "of" | "from",
            thing @ ..,
        ] => (Some(Then::Words), thing),
        [
            verb @ ("take" | "capture" | "grab" | "snap" | "copy" | "save"),
            thing @ ..,
        ] => {
            let then = match *verb {
                "copy" => Some(Then::Copy),
                "save" => Some(Then::Save),
                _ => None,
            };
            let thing = match thing {
                [
                    "a" | "an",
                    "picture" | "photo" | "screenshot",
                    "of",
                    thing @ ..,
                ] => {
                    is_picture = true;
                    thing
                }
                thing => thing,
            };
            (then, thing)
        }
        _ => return None,
    };
    let thing = one(thing).filter(is_a_thing)?;
    let first = is_picture.then_some(Order::Video(false));
    let then = then.map(Order::Then);
    let all = first.into_iter().chain([thing]).chain(then);
    Some(all.chain([Order::Take]).collect())
}

fn is_a_thing(order: &Order) -> bool {
    matches!(
        order,
        Order::Kind(_)
            | Order::Window(_)
            | Order::Windows(..)
            | Order::Named(_)
            | Order::Display(_)
            | Order::Part(..)
            | Order::Last
    )
}

/// One order, from its first to its last word.
fn one(words: &[&str]) -> Option<Order> {
    does(words)
        .or_else(|| video::makes(words))
        .or_else(|| kind(words))
        .or_else(|| window(words).map(Order::Window))
        .or_else(|| windows(words))
        .or_else(|| display(words))
        .or_else(|| part(words))
        .or_else(|| wish(words))
        .or_else(|| size(words))
        .or_else(|| change(words))
        .or_else(|| named(words))
}

fn does(words: &[&str]) -> Option<Order> {
    Some(match words {
        ["take", "it" | "this" | "that"]
        | ["take", "it" | "this" | "that", "now"]
        | ["take", "now"]
        | ["take" | "capture" | "snap" | "shoot" | "done" | "ok" | "okay" | "yes" | "go" | "now"]
        | ["capture" | "snap" | "use", "it" | "this" | "that"]
        | ["thats" | "that", "it"]
        | ["thats" | "this", "is", "it"]
        | ["thats", "right" | "good" | "fine"] => Order::Take,
        ["cancel" | "stop" | "leave" | "escape" | "close" | "exit" | "quit" | "nevermind"]
        | ["cancel" | "stop" | "close", "it" | "this" | "that"]
        | ["never", "mind"]
        | ["go", "away"]
        | ["forget", "it"]
        | ["no" | "dont" | "not", "a", "picture"]
        | ["no", "picture"]
        | ["dont", "take", "it"] => Order::Leave,
        ["undo" | "back"]
        | ["undo", "it" | "this" | "that"]
        | ["go", "back"]
        | ["as", "before"]
        | ["like", "before"] => Order::Back,
        [
            "last" | "same" | "previous",
            "area" | "part" | "one" | "place" | "region",
        ]
        | [
            "same" | "area",
            "as" | "from" | "of",
            "last" | "before",
            "time",
        ]
        | ["same", "as", "before"]
        | ["same", "area" | "one", "as", "last", "time"]
        | ["same", "area" | "one", "as", "before"]
        | ["same", "area", "again"]
        | ["as", "last", "time"] => Order::Last,
        _ => return None,
    })
}

fn kind(words: &[&str]) -> Option<Order> {
    let words = match words {
        ["a" | "an" | "one", rest @ ..] => rest,
        [
            "choose" | "draw" | "select" | "pick" | "show",
            "a" | "an",
            rest @ ..,
        ]
        | ["choose" | "draw" | "select" | "pick" | "show", rest @ ..]
            if !rest.is_empty() =>
        {
            rest
        }
        words => words,
    };
    let kind = match words {
        ["area" | "region" | "part" | "section"] | ["area", "myself"] => Kind::Area,
        ["window" | "windows"] | ["this", "window"] | ["window", "in", "front"] => Kind::Window,
        ["screen" | "screens" | "everything"]
        | [
            "whole" | "full" | "entire" | "complete" | "all",
            "screen" | "screens" | "display",
        ]
        | ["both" | "all", "screens" | "displays" | "monitors"] => Kind::Screen,
        ["page"]
        | [
            "long" | "whole" | "full" | "entire" | "complete" | "scrolling",
            "page",
        ]
        | ["this", "whole" | "long", "page"]
        | ["page", "to", "bottom" | "end"] => Kind::LongPage,
        ["words" | "text"]
        | ["words" | "text", "in" | "of" | "from", "it"]
        | ["take", "words" | "text"] => Kind::Words,
        _ => return None,
    };
    Some(Order::Kind(kind))
}

/// "Window three", "the third window", "number three" and "three".
fn window(words: &[&str]) -> Option<usize> {
    let (words, is_named) = match words {
        ["window" | "windows", rest @ ..] | [rest @ .., "window"] => (rest, true),
        rest => (rest, false),
    };
    // "Second" alone is a time.
    which(words).filter(|_| is_named || words.len() > 1 || which_place(words).is_none())
}

fn which(words: &[&str]) -> Option<usize> {
    let number = || usize::try_from(only_number(words)?).ok();
    which_place(words).or_else(number).filter(|it| *it > 0)
}

fn which_place(words: &[&str]) -> Option<usize> {
    match words {
        [word] | [word, "one"] => nth(word),
        _ => None,
    }
}

/// "From the first to the third window", "windows one and three".
fn windows(words: &[&str]) -> Option<Order> {
    let words = words.strip_prefix(&["from"]).unwrap_or(words);
    let has_one = |words: &[&str]| words.iter().any(|it| matches!(*it, "window" | "windows"));
    if !has_one(words) {
        return None;
    }
    let mut joins = (1..words.len().saturating_sub(1))
        .filter(|at| matches!(words[*at], "to" | "through" | "until" | "and"));
    joins.find_map(|at| {
        let side = |words: &[&str]| {
            let words: Vec<_> = words
                .iter()
                .filter(|it| !matches!(**it, "window" | "windows"))
                .copied()
                .collect();
            which(&words)
        };
        Some(Order::Windows(side(&words[..at])?, side(&words[at + 1..])?))
    })
}

/// "Screen two", "the second screen" and "this screen".
fn display(words: &[&str]) -> Option<Order> {
    let which = match words {
        ["this" | "whole", "this", screen] | ["this", "whole", screen] | ["this", screen]
            if SCREENS.contains(screen) =>
        {
            None
        }
        ["main", screen] if SCREENS.contains(screen) => Some(1),
        ["other", screen] if SCREENS.contains(screen) => Some(2),
        ["whole", screen, rest @ ..] | [screen, rest @ ..] if SCREENS.contains(screen) => {
            Some(which(rest)?)
        }
        ["whole", rest @ .., screen] | [rest @ .., screen] if SCREENS.contains(screen) => {
            Some(which(rest)?)
        }
        _ => return None,
    };
    Some(Order::Display(which))
}

/// "The left half", "the top right corner of window two".
fn part(words: &[&str]) -> Option<Order> {
    let (words, of) = match words.iter().position(|it| *it == "of") {
        Some(at) => (&words[..at], part_of(&words[at + 1..])?),
        None => (words, Of::Here),
    };
    let (left, right) = ((0.0, 0.5), (0.5, 0.5));
    let whole = (0.0, 1.0);
    let side = |word: &str| match word {
        "left" => Some((left, whole)),
        "right" => Some((right, whole)),
        "top" | "upper" => Some((whole, left)),
        "bottom" | "lower" => Some((whole, right)),
        _ => None,
    };
    let corner = |one: &str, two: &str| {
        let (one, two) = (side(one)?, side(two)?);
        match (one, two) {
            ((across, full), (other, down)) | ((other, down), (across, full))
                if full == whole && other == whole =>
            {
                Some((across, down))
            }
            _ => None,
        }
    };
    let third = 1.0 / 3.0;
    let (across, down) = match words {
        [one, "half" | "side"] | ["half", one] => side(one)?,
        ["middle" | "center" | "centre", "third"] => ((third, third), whole),
        [one, "third"] => match *one {
            "left" => ((0.0, third), whole),
            "right" => ((2.0 * third, third), whole),
            "top" | "upper" => (whole, (0.0, third)),
            "bottom" | "lower" => (whole, (2.0 * third, third)),
            _ => return None,
        },
        [one, two, "corner" | "quarter" | "side"]
        | ["corner" | "quarter", one, two]
        | [one, two] => corner(one, two)?,
        ["middle" | "center" | "centre"] => ((0.25, 0.5), (0.25, 0.5)),
        _ => return None,
    };
    let part = Part {
        left: across.0,
        top: down.0,
        width: across.1,
        height: down.1,
    };
    Some(Order::Part(part, of))
}

fn part_of(words: &[&str]) -> Option<Of> {
    match words {
        ["it" | "that" | "this" | "area" | "window"] | ["this" | "that", "area" | "window"] => {
            Some(Of::It)
        }
        [screen] | ["this" | "whole", screen] if SCREENS.contains(screen) => Some(Of::Here),
        words => match display(words) {
            Some(Order::Display(Some(number))) => Some(Of::Display(number)),
            _ => window(words).map(Of::Window),
        },
    }
}

/// The pointer, the time to wait and what happens then, if that is all they say.
fn wish(words: &[&str]) -> Option<Order> {
    let pointer = |words: &[&str]| {
        matches!(words, ["pointer" | "cursor"] | ["mouse", "pointer"])
            .then_some(())
            .is_some()
    };
    Some(match words {
        words if pointer(words) => Order::Pointer(None),
        ["with" | "show" | "include", rest @ ..]
        | ["turn" | "switch", "on", rest @ ..]
        | ["turn" | "switch", rest @ .., "on"]
        | [rest @ .., "on"]
            if pointer(rest) =>
        {
            Order::Pointer(Some(true))
        }
        ["without" | "no" | "hide", rest @ ..]
        | ["turn" | "switch", "off", rest @ ..]
        | ["turn" | "switch", rest @ .., "off"]
        | [rest @ .., "off"]
            if pointer(rest) =>
        {
            Order::Pointer(Some(false))
        }
        ["no" | "without", "wait" | "waiting" | "delay" | "timer"]
        | ["dont", "wait"]
        | ["at", "once"]
        | ["immediately"] => Order::Wait(Duration::ZERO),
        ["wait", count @ .., last] | [count @ .., last] if unit(last).is_some() => {
            Order::Wait(wait(amount(count)?, unit(last)?)?)
        }
        ["wait"] | ["wait", "a", "moment"] => Order::Wait(wait(1, unit("moment")?)?),
        ["then", "open", "editor"]
        | ["then", "edit"]
        | ["then", "edit", "it"]
        | ["then", "open", "it"] => Order::Then(Then::Edit),
        ["then", "save"] | ["then", "save", "it"] => Order::Then(Then::Save),
        ["then", "copy"] | ["then", "copy", "it"] => Order::Then(Then::Copy),
        ["then", "copy", "words" | "text"] => Order::Then(Then::Words),
        _ => return None,
    })
}

/// "800 by 600".
fn size(words: &[&str]) -> Option<Order> {
    let words = match words {
        ["make", "it" | "this", rest @ ..] => rest,
        rest => rest,
    };
    let words = words
        .strip_suffix(&["pixels"])
        .or_else(|| words.strip_suffix(&["large"]))
        .unwrap_or(words);
    let at = words
        .iter()
        .position(|it| matches!(*it, "by" | "x" | "times"))?;
    let side = |words: &[&str]| {
        let words = words.strip_suffix(&["pixels"]).unwrap_or(words);
        only_number(words).filter(|it| *it > 0)
    };
    let (width, height) = (side(&words[..at])?, side(&words[at + 1..])?);
    Some(Order::Size(width as f32, height as f32))
}

/// "The window of the calculator", "the calculator window". Without the word, a name can be anything. "A window with my voice" names a
/// sound, and no window.
fn named(words: &[&str]) -> Option<Order> {
    let name = match words {
        ["window", "with", name @ ..] if named_sources(name).is_some() => return None,
        [
            "window" | "app",
            "of" | "from" | "called" | "named" | "with",
            name @ ..,
        ]
        | [name @ .., "window" | "app"] => name,
        _ => return None,
    };
    let is_name = !name.is_empty() && !name.iter().any(|it| matches!(*it, "and" | "to" | "not"));
    is_name.then(|| Order::Named(name.join(" ")))
}

#[cfg(test)]
mod tests;
