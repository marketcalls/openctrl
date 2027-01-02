//! The five ways, as people name them, and switching the decisions on and off.

use super::AboutDeciding;
use super::source::named;
use crate::decisions::{Deciding, DecidingWith};

/// A way that somebody named, and whether they did it with its whole name behind a verb that is for openctrl. "Just use the decisions"
/// can be a part of an order, and "use decisions first" is not.
pub(super) type Named = (Deciding, bool);

/// "Use AI only", "turn off the decisions", "sort first".
pub(super) fn way(words: &[&str]) -> Option<Named> {
    switched(words)
        .or_else(|| only_the_ai(words))
        .or_else(|| chosen(words))
}

/// "Use sort first with Jev", "decide with Gemini".
pub(super) fn with_a_source(words: &[&str], is_spoken: bool) -> Option<(AboutDeciding, bool)> {
    let places = words.iter().enumerate();
    let mut places = places.filter(|(_, it)| ["with", "from"].contains(it));
    places.find_map(|(at, _)| {
        let (way, name) = (&words[..at], &words[at + 1..]);
        let name = match name {
            ["the", "decisions", "from", name @ ..] => name,
            _ => name,
        };
        let (way, is_clear) = match way {
            ["decide"] => (Deciding::DecisionsFirst, false),
            way => self::way(way)?,
        };
        let has_source = way.group() == DecidingWith::AiAndDecisions;
        let source = has_source.then(|| named(name, is_spoken))??;
        Some((AboutDeciding::WayFrom(way, source), is_clear))
    })
}

/// On and off, as with everything else in a house.
fn switched(words: &[&str]) -> Option<Named> {
    let off = |name| {
        let name = without_the(name);
        let is_decisions = is_decisions(name)
            || whole(name).is_some_and(|it| it.group() == DecidingWith::AiAndDecisions)
            || is_both(name);
        is_decisions.then_some(Deciding::AiOnly)
    };
    let on = |name| {
        let name = without_the(name);
        let is_decisions = is_decisions(name) || is_both(name);
        whole(name).or(is_decisions.then_some(Deciding::DecisionsFirst))
    };
    match words {
        ["turn" | "switch", "off", name @ ..] | ["turn" | "switch", name @ .., "off"] => {
            Some((off(name)?, true))
        }
        ["turn" | "switch", "on", name @ ..] | ["turn" | "switch", name @ .., "on"] => {
            Some((on(name)?, true))
        }
        ["disable", name @ ..]
        | ["stop", "using", name @ ..]
        | ["dont", "use", name @ ..]
        | ["do", "not", "use", name @ ..] => Some((off(name)?, false)),
        ["enable", name @ ..] => Some((on(name)?, false)),
        ["use", "no", name @ ..] | ["no" | "without", name @ ..] if is_decisions(name) => {
            Some((Deciding::AiOnly, false))
        }
        _ => None,
    }
}

/// "Only use AI" and "let the AI decide". These have the words in another order than the name of the way.
fn only_the_ai(words: &[&str]) -> Option<Named> {
    let ai = match words {
        ["only" | "just", "use", ai @ ..]
        | ["let", "only", ai @ .., "decide"]
        | ["let", ai @ .., "decide"]
        | ["let", ai @ .., "decide", "everything"]
        | ["only", ai @ .., "decides"] => ai,
        _ => return None,
    };
    matches!(ai, ["ai"] | ["the" | "my", "ai"]).then_some((Deciding::AiOnly, false))
}

fn chosen(words: &[&str]) -> Option<Named> {
    let (name, verb) = match words {
        ["use", name @ ..]
        | ["switch", "to", name @ ..]
        | ["go" | "switch" | "change", "back", "to", name @ ..] => (name, Some(true)),
        ["take" | "choose" | "pick" | "select", name @ ..]
        | ["change" | "go", "to", name @ ..]
        | ["back", "to", name @ ..]
        | ["work" | "decide", "with", name @ ..]
        | [
            "set" | "change",
            "the" | "your",
            "way" | "mode",
            "to",
            name @ ..,
        ]
        | [
            "set" | "change",
            "the" | "your",
            "way",
            "you",
            "decide",
            "to",
            name @ ..,
        ]
        | ["decide", name @ ..] => (name, Some(false)),
        name => (name, None),
    };
    let name = without_the(name);
    let name = name.strip_suffix(&["mode"]).unwrap_or(name);
    if let Some(way) = whole(name) {
        return Some((way, verb == Some(true)));
    }
    let way = match name {
        // "AI + Decisions", as the window has it. The sign is no word, and some say it.
        ["ai", "decisions"] | ["ai", "plus", "decisions"] => Deciding::DecisionsFirst,
        _ => verb.and_then(|_| said_otherwise(name, words))?,
    };
    Some((way, false))
}

/// Exactly as the window has them. "+" is no word.
fn whole(name: &[&str]) -> Option<Deciding> {
    Some(match name {
        ["ai", "only"] => Deciding::AiOnly,
        ["ai", "only", "as" | "like", "before"] | ["ai", "only", "the", "old", "way"] => {
            Deciding::AiOnlyAsBefore
        }
        ["decisions" | "decision", "first"] => Deciding::DecisionsFirst,
        ["ai", "decisions", "together"] => Deciding::Together,
        [
            "ai",
            "and" | "with" | "plus",
            "decisions" | "decision",
            rest @ ..,
        ]
        | ["ai", "and" | "with" | "plus", "the", "decisions", rest @ ..]
        | ["decisions", "and" | "with" | "plus", "ai", rest @ ..]
            if matches!(rest, ["together"] | ["at", "the", "same", "time"]) =>
        {
            Deciding::Together
        }
        ["sort" | "sorting", "first"] => Deciding::SortFirst,
        _ => return None,
    })
}

/// What counts only with a verb. `words` are all of them.
fn said_otherwise(name: &[&str], words: &[&str]) -> Option<Deciding> {
    Some(match name {
        ["only" | "just", "ai"]
        | ["only" | "just", "the" | "my", "ai"]
        | ["ai", "alone"]
        | ["ai", "by", "itself"] => Deciding::AiOnly,
        ["only" | "just", "ai", "as" | "like", "before"]
        | ["only" | "just", "the", "ai", "as" | "like", "before"] => Deciding::AiOnlyAsBefore,
        name if is_both(name) => Deciding::DecisionsFirst,
        // "Go to decisions" and "select the decisions" are about a page.
        ["decisions"]
            if matches!(
                words,
                ["use", ..] | ["work" | "decide", "with", ..] | ["switch", "to", ..]
            ) =>
        {
            Deciding::DecisionsFirst
        }
        name if name != ["decisions"] && name != ["decision"] && is_decisions(name) => {
            Deciding::DecisionsFirst
        }
        _ => return None,
    })
}

/// The name of the group.
fn is_both(name: &[&str]) -> bool {
    matches!(
        name,
        ["ai", "and" | "with" | "plus", "decisions" | "decision"]
            | ["ai", "and" | "with" | "plus", "the", "decisions"]
            | ["decisions", "and" | "with" | "plus", "ai"]
            | ["ai", "decisions"]
    )
}

fn is_decisions(name: &[&str]) -> bool {
    matches!(
        without_the(name),
        ["decisions" | "decision"] | ["a", "decision", "model"] | ["decision", "model" | "models"]
    )
}

fn without_the<'a, 'b>(name: &'a [&'b str]) -> &'a [&'b str] {
    match name {
        ["the" | "my" | "your", rest @ ..] => rest,
        _ => name,
    }
}
