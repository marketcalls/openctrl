//! Where the decisions come from, as people say it: "take the decisions from Jev", "use Gemini for the decisions".

use crate::decisions::{DecisionsFrom, KeyOf};
use crate::spoken::usual::sounds_like;

/// Where decisions come from, as people say it. Most of them name the model and not the way to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// At Google, or over OpenRouter if only that key is there.
    Gemini,
    /// At OpenAI, or over OpenRouter if only that key is there.
    OpenAi,
    Exactly(DecisionsFrom),
    /// The first one for which there is a key.
    Any,
}

impl Source {
    /// Nothing if openctrl chooses. `keys` are those that are there.
    pub fn with(self, keys: &[KeyOf]) -> Option<DecisionsFrom> {
        let (itself, over) = match self {
            Source::Gemini => (DecisionsFrom::Gemini, DecisionsFrom::GeminiOverOpenRouter),
            Source::OpenAi => (DecisionsFrom::OpenAi, DecisionsFrom::OpenAiOverOpenRouter),
            Source::Exactly(from) => return Some(from),
            Source::Any => return None,
        };
        let has_key = |it: DecisionsFrom| keys.contains(&it.key());
        let is_over = !has_key(itself) && has_key(over);
        Some(if is_over { over } else { itself })
    }
}

/// What people call them. Nobody who listens for a living knows the name of a small model.
const NAMES: [(&str, Source); 6] = [
    ("gemini", Source::Gemini),
    ("google", Source::Gemini),
    ("google gemini", Source::Gemini),
    ("openai", Source::OpenAi),
    ("jev", JEV),
    // The first one of the three there.
    (
        "openrouter",
        Source::Exactly(DecisionsFrom::GeminiOverOpenRouter),
    ),
];
pub(super) const JEV: Source = Source::Exactly(DecisionsFrom::JevOverOpenRouter);
/// What a speech service makes of it: first names. So that counts only if it was spoken, and only where decisions come from.
const HEARD_AS_JEV: [&str; 5] = ["jeff", "jef", "geoff", "jeb", "gev"];

/// "Take the decisions from Jev", "use Gemini for the decisions", "let Jev decide".
pub(super) fn source(words: &[&str], is_spoken: bool) -> Option<Source> {
    let name = match words {
        ["take" | "get" | "use" | "fetch", rest @ ..] => {
            let of_it = |rest: &[&str]| -> Option<usize> {
                let begin = usize::from(matches!(rest, ["the" | "your" | "my", ..]));
                matches!(
                    rest.get(begin..begin + 2)?,
                    ["decisions" | "decision", "from" | "of"]
                )
                .then_some(begin + 2)
            };
            match (of_it(rest), rest) {
                (Some(begin), _) => &rest[begin..],
                (
                    None,
                    [name @ .., "for", "decisions"]
                    | [name @ .., "for", "the" | "your", "decisions"],
                ) => name,
                _ => return None,
            }
        }
        ["ask", name @ .., "for", "the", "decisions"] | ["let", name @ .., "decide"] => name,
        _ => return None,
    };
    let heard = is_spoken && !matches!(words, ["let", ..]);
    named(name, heard)
}

/// `heard` says that a first name that sounds like it can be meant, too.
pub(crate) fn named(name: &[&str], heard: bool) -> Option<Source> {
    if let ["any", ..] | ["whatever" | "wherever" | "whoever", ..] = name {
        let rest = &name[1..];
        let fits = matches!(
            rest,
            [] | ["of", "them"] | ["has", "a", "key"] | ["is", "there"] | ["you", "want" | "like"]
        );
        return fits.then_some(Source::Any);
    }
    let over = name
        .iter()
        .position(|it| ["over", "through", "via", "by"].contains(it));
    let Some(over) = over else {
        return one(name, heard);
    };
    let (model, router) = (one(&name[..over], heard)?, one(&name[over + 1..], false)?);
    if router != one(&["openrouter"], false)? {
        return None;
    }
    Some(Source::Exactly(match model {
        Source::Gemini => DecisionsFrom::GeminiOverOpenRouter,
        Source::OpenAi => DecisionsFrom::OpenAiOverOpenRouter,
        JEV => DecisionsFrom::JevOverOpenRouter,
        _ => return None,
    }))
}

pub(super) fn one(name: &[&str], heard: bool) -> Option<Source> {
    if let [one] = name
        && heard
        && HEARD_AS_JEV.contains(one)
    {
        return Some(JEV);
    }
    let name = name.concat();
    let apart = |(called, source): &(&str, Source)| {
        let called = called.replace(' ', "");
        let apart = sounds_like(&name, &called)?;
        // Of so few letters, each one counts.
        (apart == 0 || called.len() > 4).then_some((apart, *source))
    };
    let near: Vec<_> = NAMES.iter().filter_map(apart).collect();
    let (least, source) = *near.iter().min_by_key(|it| it.0)?;
    let is_clear = near.iter().all(|it| it.1 == source || it.0 > least);
    is_clear.then_some(source)
}
