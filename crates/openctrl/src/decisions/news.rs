//! What the person hears once if a source does not work: what it was, who decides now, and what helps.

use super::health::News;
use openctrl_core::ai::AiTrouble;
use openctrl_core::decisions::{Deciding, DecisionsFrom, KeyOf};
use openctrl_core::settings::Settings;

/// `next` is asked from the next order on. Nothing means that the AI decides alone.
pub(super) fn in_words(news: &News, set: &Settings, next: Option<DecisionsFrom>) -> String {
    let (from, trouble, rests) = match news {
        News::KeyStore(why) => {
            return format!(
                "I could not get the key for the decisions, so my AI did this alone: {why}"
            );
        }
        News::Trouble {
            from,
            trouble,
            rests,
        } => (*from, trouble, *rests),
    };
    let what = what(from, trouble);
    if !rests {
        return format!("{what} So my AI went on alone.");
    }
    let now = match next {
        Some(next) => format!(
            "My AI went on alone. From the next order on, the decisions come from {}.",
            next.name()
        ),
        None => ALONE.into(),
    };
    format!("{what} {now}{}", help(trouble, set.decides))
}

/// What is wrong at the moment with the one that would be asked, and what helps. The window shows the same.
pub(super) fn while_it_rests(from: DecisionsFrom, trouble: &AiTrouble, way: Deciding) -> String {
    format!("{} {ALONE}{}", what(from, trouble), help(trouble, way))
}

const ALONE: &str = "My AI decides alone until that is better.";

fn help(trouble: &AiTrouble, way: Deciding) -> String {
    match trouble {
        AiTrouble::KeyMissing | AiTrouble::KeyRefused => {
            " Copy a new key, and say \u{201c}use the key I copied\u{201d}.".into()
        }
        AiTrouble::Limit(_) => {
            let way = way.name();
            format!(" If you have added credit, say \u{201c}{way}\u{201d}, and I try it again.")
        }
        _ => String::new(),
    }
}

/// Why a new key was not taken.
pub(super) fn why_not(whose: KeyOf, trouble: AiTrouble) -> String {
    let name = whose.name();
    match trouble {
        AiTrouble::KeyMissing | AiTrouble::KeyRefused => format!("{name} does not take this key."),
        AiTrouble::NoInternet => "There is no internet connection.".into(),
        AiTrouble::Unreachable(words)
        | AiTrouble::Limit(words)
        | AiTrouble::Wait(_, words)
        | AiTrouble::WrongChoice(words)
        | AiTrouble::TooLong(words)
        | AiTrouble::Other(words) => words,
        AiTrouble::BrokenReply
        | AiTrouble::UselessReply(_)
        | AiTrouble::Endless
        | AiTrouble::Stopped => format!("The answer of {name} broke off. Please try again."),
    }
}

fn what(from: DecisionsFrom, trouble: &AiTrouble) -> String {
    match trouble {
        AiTrouble::KeyMissing | AiTrouble::KeyRefused => format!(
            "{} does not take your key for the decisions.",
            from.key().name()
        ),
        AiTrouble::Unreachable(words)
        | AiTrouble::Limit(words)
        | AiTrouble::Wait(_, words)
        | AiTrouble::WrongChoice(words)
        | AiTrouble::TooLong(words)
        | AiTrouble::Other(words) => format!("The decisions come from {}. {words}", from.name()),
        AiTrouble::NoInternet => format!(
            "The decisions come from {}, and there is no internet connection.",
            from.name()
        ),
        AiTrouble::BrokenReply
        | AiTrouble::UselessReply(_)
        | AiTrouble::Endless
        | AiTrouble::Stopped => format!(
            "The answers of {} about the decisions make no sense.",
            from.name()
        ),
    }
}
