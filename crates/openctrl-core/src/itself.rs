//! What a person says about openctrl itself, and what needs no AI: which one it thinks with. They would have to open the settings
//! for that otherwise, and take the mouse.

use crate::spoken::{plain_words, usual::sounds_like};
use crate::{Wish, indian};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Itself {
    /// With the AI at this place in the list.
    ThinkWith(usize),
    WhichAi,
}

/// Nothing if the words say more than that, because then they are a task. `ais` are names, each with its place in the list. One can
/// have several.
pub fn about_itself(wish: &Wish, ais: &[(&str, usize)]) -> Option<Itself> {
    let texts = [Some(wish.in_english()), Some(&*wish.words)];
    let mut texts = texts.into_iter().flatten();
    texts.find_map(|text| {
        // "Codex use pannu".
        let verb_last = || {
            let text = indian::without_do(text)?;
            read(&format!("use {}", text.strip_suffix(" use")?), ais)
        };
        read(text, ais).or_else(verb_last)
    })
}

const BEFORE: [&str; 13] = [
    "please", "now", "ok", "okay", "hey", "can", "could", "you", "just", "then", "and", "i", "want",
];
const AFTER: [&str; 5] = ["please", "now", "instead", "again", "only"];
const FROM_NOW_ON: [&str; 3] = ["from", "now", "on"];
const MY: [&str; 5] = ["your", "the", "my", "own", "our"];
const AN_AI: [&str; 5] = ["ai", "model", "llm", "agent", "brain"];

fn read(text: &str, ais: &[(&str, usize)]) -> Option<Itself> {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let words = without(&words);
    if asks_which(words) {
        return Some(Itself::WhichAi);
    }
    let name = match words {
        ["use", name @ ..] | ["think" | "work", "with", name @ ..] => name,
        ["switch" | "change", rest @ ..] => {
            let rest = after(&MY, rest);
            let rest = rest.strip_prefix(&["ai"]).unwrap_or(rest);
            let rest = after(&AN_AI, rest);
            rest.strip_prefix(&["to"])?
        }
        _ => return None,
    };
    // Not "the": "use the cloud" names no AI.
    let name = after(&["your", "my", "own", "our"], without_role(name)).concat();
    let apart = |(called, place): &(&str, usize)| Some((sounds_like(&name, called)?, *place));
    let mut near: Vec<_> = ais.iter().filter_map(apart).collect();
    near.sort_unstable();
    let (least, place) = *near.first()?;
    // Of two that sound alike, nobody knows which one is meant.
    let is_clear = near.iter().all(|it| it.1 == place || it.0 > least);
    is_clear.then_some(Itself::ThinkWith(place))
}

/// What is around it and changes nothing.
fn without<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    let mut words = after(&BEFORE, words);
    loop {
        words = match words {
            [rest @ .., last] if AFTER.contains(last) => rest,
            [rest @ .., one, two, three] if [*one, *two, *three] == FROM_NOW_ON => rest,
            _ => return words,
        }
    }
}

fn after<'a, 'b>(these: &[&str], words: &'a [&'b str]) -> &'a [&'b str] {
    let first = words.iter().position(|word| !these.contains(word));
    &words[first.unwrap_or(words.len())..]
}

/// "... as your AI".
fn without_role<'a, 'b>(name: &'a [&'b str]) -> &'a [&'b str] {
    match name {
        [name @ .., "as", whose, ai] if MY.contains(whose) && AN_AI.contains(ai) => name,
        _ => name,
    }
}

fn asks_which(words: &[&str]) -> bool {
    let ["which" | "what", rest @ ..] = words else {
        return false;
    };
    let of_it = after(&AN_AI, rest);
    let names_it = of_it.len() < rest.len();
    matches!(
        of_it,
        ["are", "you"]
            | ["are", "you", "using" | "running"]
            | ["are", "you", "running", "on"]
            | ["are", "you", "thinking" | "working", "with"]
            | ["do", "you", "use"]
            | ["do", "you", "think" | "work", "with"]
            | ["is", "this" | "that" | "it"]
    ) && names_it
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIS: [(&str, usize); 6] = [
        ("Claude Code", 0),
        ("Claude", 0),
        ("Codex", 1),
        ("ChatGPT", 1),
        ("Anthropic", 2),
        ("OpenRouter", 3),
    ];

    fn meant(words: &str) -> Option<Itself> {
        about_itself(&words.into(), &AIS)
    }

    #[test]
    fn the_ai_is_chosen_by_its_name() {
        for (place, all) in [
            (
                0,
                "use Claude Code|Use Claude Code.|please use claude code now|think with Claude Code|use Claude|\
                 switch your AI to Claude Code|change the AI to Claude Code|can you use Claude Code from now on|\
                 use Claude Code as your AI|switch to Claude Code|use Claude Code instead",
            ),
            (
                1,
                "use Codex|use ChatGPT|work with Codex|change your model to Codex|use my ChatGPT|use my own Codex",
            ),
            (2, "use Anthropic|think with Anthropic"),
            (3, "use OpenRouter|use open router"),
        ] {
            for words in all.split('|') {
                assert_eq!(meant(words), Some(Itself::ThinkWith(place)), "{words}");
            }
        }
    }

    /// Whatever listens does not know these names.
    #[test]
    fn a_name_that_was_heard_wrong_counts_too() {
        for (words, place) in [
            ("Use cloud code.", 0),
            ("Use Claud code.", 0),
            ("Use clod code.", 0),
            ("Use codecs.", 1),
            ("Use code x.", 1),
            ("Use Kodex.", 1),
            ("Use chat GPT.", 1),
        ] {
            let wish = Wish::spoken(words, None);
            let meant = about_itself(&wish, &AIS);
            assert_eq!(meant, Some(Itself::ThinkWith(place)), "{words}");
        }
    }

    #[test]
    fn in_an_indian_language_too() {
        for words in [
            "Codex use pannu",
            "Claude Code use karo",
            "Codex use பண்ணு",
            "Codex use करो",
        ] {
            assert!(
                matches!(meant(words), Some(Itself::ThinkWith(_))),
                "{words}"
            );
        }
        let wish = Wish::spoken("கோடெக்ஸ் பயன்படுத்து", Some("Use Codex."));
        assert_eq!(about_itself(&wish, &AIS), Some(Itself::ThinkWith(1)));
    }

    #[test]
    fn it_can_be_asked_which_one_it_is() {
        for words in "which AI are you using?|What AI do you use?|which model are you using|what model are you|\
                      Which AI is this?|which AI model do you use|what model are you running on|which AI do you think with"
            .split('|')
        {
            assert_eq!(meant(words), Some(Itself::WhichAi), "{words}");
        }
    }

    /// These are tasks, or meant for somebody else.
    #[test]
    fn whatever_says_more_is_for_the_ai() {
        for words in "use Codex to write a game|open Codex|open Claude Code|don't use Codex|do not use Claude Code|use Chrome|\
                      use the calculator|use code|use the cloud|use it|use|which AI is the best|what model is this car|\
                      which AI does Kim use|ask Claude Code to do it|use Claude Code and Codex|think about Codex|\
                      tell Kim to use Codex|type use Codex|use a coupon code|what is Codex|switch to the browser|\
                      change the model to 2024|use Codex in the terminal"
            .split('|')
        {
            assert_eq!(meant(words), None, "{words}");
        }
        assert_eq!(about_itself(&"use Codex".into(), &[]), None);
    }

    /// Of two that sound alike, the nearer one is meant. If both are as near, nobody knows it.
    #[test]
    fn the_nearest_name_counts() {
        let ais = [("Lantana", 0), ("Lantano", 1), ("Lantana Two", 2)];
        let meant = |words: &str| about_itself(&words.into(), &ais);
        assert_eq!(meant("use lantano"), Some(Itself::ThinkWith(1)));
        assert_eq!(meant("use lantana two"), Some(Itself::ThinkWith(2)));
        assert_eq!(meant("use lantani"), None);
    }

    #[test]
    fn a_question_about_something_else_is_for_the_ai() {
        for words in [
            "what are you using",
            "what is this",
            "which are you",
            "what do you use",
        ] {
            assert_eq!(about_itself(&words.into(), &[]), None, "{words}");
        }
    }
}
