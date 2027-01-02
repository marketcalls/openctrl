//! What a person says about openctrl itself, and what needs no AI: which one it thinks with, and whether it asks. They would have to
//! open the settings for that otherwise, and take the mouse.

pub(crate) mod mode;

pub(crate) mod deciding;

use crate::ai::Thought;
use crate::spoken::{plain_words, usual::sounds_like};
use crate::{Mode, Wish, indian};
pub use deciding::{AboutDeciding, Source, about_deciding, can_only_be_about_deciding};
pub use mode::{AboutMode, about_mode, can_only_be_about_mode, speaks_of_a_mode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Itself {
    /// With the AI at this place in the list.
    ThinkWith(usize),
    WhichAi,
    /// It thinks so long from now on. Nothing means that openctrl decides.
    Think(Option<Thought>),
    /// With the AI alone or also with a decision model, and where that is.
    Decide(AboutDeciding),
}

/// Nothing if the words say more than that, because then they are a task. `ais` are names, each with its place in the list. One can
/// have several.
pub fn about_itself(wish: &Wish, ais: &[(&str, usize)]) -> Option<Itself> {
    // First, because "only" says nothing more behind the name of an AI.
    if let Some(about) = deciding::about_deciding(wish) {
        return Some(Itself::Decide(about));
    }
    let texts = [Some(wish.in_english()), Some(&*wish.words)];
    let mut texts = texts.into_iter().flatten();
    texts.find_map(|text| {
        if indian::itself::asks_which_ai(text) {
            return Some(Itself::WhichAi);
        }
        let text = indian::itself::without_from_now_on(text);
        // "Codex use pannu".
        let verb_last = || {
            let text = indian::without_do(text)?;
            if let Some(level) = effort(&text.split(' ').collect::<Vec<_>>()) {
                return Some(Itself::Think(level));
            }
            read(&format!("use {}", text.strip_suffix(" use")?), ais)
        };
        read(text, ais).or_else(verb_last)
    })
}

/// What they have chosen about how openctrl works. "Undo that" right after it is about this, and not about what was made before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// How it decides, or where the decisions come from.
    Way,
    Mode(Mode),
}

pub fn chosen(wish: &Wish) -> Option<Chosen> {
    if about_deciding(wish).is_some_and(AboutDeciding::is_a_choice) {
        return Some(Chosen::Way);
    }
    match about_mode(wish)? {
        AboutMode::Set(mode) => Some(Chosen::Mode(mode)),
        AboutMode::Which | AboutMode::Unclear => None,
    }
}

/// How openctrl decides, or whether it asks. No picture, no video and no AI can do anything with these words.
pub fn is_about_how_it_works(wish: &Wish) -> bool {
    about_deciding(wish).is_some_and(|about| !about.is_a_guess()) || about_mode(wish).is_some()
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
    if asks_which(words) || asks_for_effort(words) {
        return Some(Itself::WhichAi);
    }
    if let Some(level) = effort(words) {
        return Some(Itself::Think(level));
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
            [rest @ .., "for", "this" | "that" | "it" | "everything"] => rest,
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

/// "Set the effort to high." Whoever makes these models calls it that.
fn effort(words: &[&str]) -> Option<Option<Thought>> {
    let words = match words {
        [verb, rest @ ..] if SETS.contains(verb) => rest,
        _ => words,
    };
    let words = after(&["thinking", "reasoning"], after(&AN_AI, after(&MY, words)));
    let level = match words {
        ["effort", rest @ ..] => {
            let rest = rest.strip_prefix(&["level"]).unwrap_or(rest);
            let rest = match rest {
                ["of", whose @ ..] => after(&AN_AI, after(&MY, whose)),
                _ => rest,
            };
            after(&["to", "ko", "the"], rest)
        }
        [level @ .., "effort"] => level,
        _ => return None,
    };
    Some(match level {
        ["automatic" | "auto" | "automatically"] => None,
        ["low" | "lowest" | "minimum" | "minimal"] => Some(Thought::Little),
        ["medium" | "normal"] => Some(Thought::More),
        // Whatever listens writes this.
        ["high" | "hi"] => Some(Thought::Much),
        ["extra" | "very" | "x", "high"] | ["xhigh"] => Some(Thought::VeryMuch),
        ["max" | "maximum" | "highest"] => Some(Thought::Most),
        _ => return None,
    })
}

const SETS: [&str; 10] = [
    "set", "change", "switch", "make", "put", "use", "increase", "raise", "reduce", "lower",
];

/// The answer about the AI tells this as well.
fn asks_for_effort(words: &[&str]) -> bool {
    let words = words.strip_suffix(&["level"]).unwrap_or(words);
    matches!(
        words,
        ["what" | "which" | "whats", "effort", "are", "you", "using"]
            | ["what" | "which" | "whats", "effort", "do", "you", "use"]
            | ["whats", "your", "effort"]
            | ["what", "is" | "s", "your", "effort"]
    )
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
            ("use cloud code for this", 0),
            ("Please use Claude Code for everything.", 0),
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
        for words in "आज से Codex use करो|ab se Codex use karo|இனிமேல் Codex use பண்ணு|inime Codex use pannu|Ab se Codex use karo."
            .split('|')
        {
            assert_eq!(meant(words), Some(Itself::ThinkWith(1)), "{words}");
        }
        for words in "அவன் எந்த AI use பண்ற|எந்த AI நல்லது|यह कौन सा model है|कौन सा phone use करते हो|नीचे कौन सा AI है|\
                      अब से mail मत भेजो|इनमें से Codex use करो|तुम कौन सा AI use करोगे कल|एंड से Codex use करो|எந்த AI"
            .split('|')
        {
            assert_eq!(meant(words), None, "{words}");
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
        for words in "நீ என்ன AI use பண்ணுற|நீங்க எந்த AI use பண்றீங்க?|nee entha AI use panra|तुम कौन सा AI use करते हो|aap kaunsa AI use kar rahe ho|\
                      kaunsa model use karte ho|tum kaun sa model ho|మీరు ఏ AI use చేస్తున్నారు|তুমি কোন AI use করছ|ನೀವು ಯಾವ AI use ಮಾಡ್ತೀರ"
            .split('|')
        {
            assert_eq!(meant(words), Some(Itself::WhichAi), "{words}");
        }
        for words in "what is your effort|What's your effort level?|which effort are you using|what effort do you use".split('|') {
            assert_eq!(meant(words), Some(Itself::WhichAi), "{words}");
        }
    }

    #[test]
    fn it_can_be_told_how_long_to_think() {
        for (thought, all) in [
            (
                Some(Thought::Little),
                "set the effort to low|low effort|use low effort please",
            ),
            (
                Some(Thought::More),
                "effort medium|set your effort to medium|change the effort to normal",
            ),
            (
                Some(Thought::Much),
                "set the effort to high|Set effort to high.|high effort|use high effort from now on|\
                 can you set the effort to high|switch the effort to high|set the model effort to high|\
                 set the effort of the model to high|set the effort level to high|change your thinking effort to high|\
                 make the effort high|increase the effort to high",
            ),
            (
                Some(Thought::VeryMuch),
                "set the effort to extra high|very high effort|effort x high|set the effort to X-high",
            ),
            (
                Some(Thought::Most),
                "set the effort to max|maximum effort|use the maximum effort|set the effort to the highest",
            ),
            (
                None,
                "set the effort to automatic|automatic effort|set the effort to auto",
            ),
        ] {
            for words in all.split('|') {
                assert_eq!(meant(words), Some(Itself::Think(thought)), "{words}");
            }
        }
        for words in [
            "effort high pannu",
            "effort ko high karo",
            "effort high करो",
        ] {
            let high = Some(Itself::Think(Some(Thought::Much)));
            assert_eq!(meant(words), high, "{words}");
        }
        for words in "effort|set the effort|lower effort|high|set the volume to high|make an effort|set the effort in the sheet to high|\
                      type high effort|what is the effort|a high effort is needed|set the effort to 5|\
                      set the effort to high and open the mail"
            .split('|')
        {
            assert_eq!(meant(words), None, "{words}");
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
            "what are you using for it",
            "what is this",
            "which are you",
            "what do you use",
        ] {
            assert_eq!(about_itself(&words.into(), &[]), None, "{words}");
        }
    }
}
