//! What a person says about the two modes: "safe mode", "turn on YOLO", "stop asking me", "ask me before you send anything" and
//! "which mode is on?".
//!
//! Only whole sentences count. One word that is not known here, and it is a task, a text or meant for somebody else. That is how
//! "safe mode of Windows" and "ask me before you send it to Mara" change nothing.

use crate::spoken::plain_words;
use crate::{Mode, Wish, indian};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutMode {
    Set(Mode),
    /// They ask which one is on.
    Which,
    /// It can mean that they want no questions, and something else as well: "don't ask me". Nothing changes, and openctrl says how
    /// they get there.
    Unclear,
}

pub fn about_mode(wish: &Wish) -> Option<AboutMode> {
    said(wish).map(|(about, _)| about)
}

/// Whether nothing else can be meant. Behind a text that was just typed, a name alone can be the next words of that text.
pub fn can_only_be_about_mode(wish: &Wish) -> bool {
    said(wish).is_some_and(|(_, is_clear)| is_clear)
}

/// Whether the text names one, such as "which mode shall the camera have?". Then a name can be the answer to it.
pub fn speaks_of_a_mode(text: &str) -> bool {
    let words = plain_words(text);
    let is_named = |word: &String| ["mode", "modes", "yolo", "safe"].contains(&word.as_str());
    words.iter().any(is_named) || indian::mode::is_named(text)
}

/// What they said about it, and whether nothing else can be meant.
fn said(wish: &Wish) -> Option<(AboutMode, bool)> {
    let in_any_language = |text: &str| {
        let read = read(text, wish.spoken);
        read.or_else(|| indian::mode::read(text))
    };
    let own = Some(&wish.words).filter(|_| wish.translated_from.is_none());
    own.and_then(|words| in_any_language(words)).or_else(|| {
        let english = wish.english.as_ref().unwrap_or(&wish.words);
        let (about, is_clear) = in_any_language(english)?;
        // A translation can be wrong, and that may take the questions from nobody.
        let is_lost = about == AboutMode::Set(Mode::Yolo) && !speaks_of_a_mode(&wish.words);
        Some(match is_lost {
            true => (AboutMode::Unclear, false),
            false => (about, is_clear),
        })
    })
}

/// In all patterns, `#` is the name of a mode, `a|b` is one of the two, and `[a|b]` can also be missing.
const TURNS_ON: &[&str] = &[
    "[the] #",
    "# on",
    "go #",
    "go|be|stay|work|run in [the] #",
    "switch|change|go|move|set [it|openctrl|yourself] [back] to|into [the] #",
    "switch|change|go [back] to safe",
    "put [it|openctrl|yourself] in|into|on|to [the] #",
    "turn|switch|put|set on [the] #",
    "turn|switch|put|set [the] # on",
    "enable|activate|use [the] #",
    "i want [the] #",
    "set|change|switch|put [the|your] mode to|on #|safe",
];
const TURNS_OFF: &[&str] = &[
    "# off",
    "turn|switch off [the] #",
    "turn|switch [the] # off",
    "disable|deactivate|leave|exit|quit [the] #",
    "get|go out of [the] #",
    "no more #",
];
const ASKS_WHICH: &[&str] = &[
    "which|what mode is on|active [now]",
    "which|what mode are you in|using [now]",
    "which|what mode do you use",
    "which|what mode am i in|using",
    "what is your mode",
    "whats your mode",
    "is # [turned|switched] on|off|active",
    "are|am you|i in|using #",
];

/// `often` is how often, such as "every time" and "again".
const STOPS_ASKING: &[&str] = &[
    "stop asking [me] [often]",
    "stop asking me [all|any|so] [many|the|these|those] questions|things|anything|everything [often]",
    "stop asking [me] for [my|a] permission|confirmation|approval|confirmations [often]",
    "dont|never ask me [anything|questions] [often]",
    "dont|never ask me any questions [often]",
    "dont|never ask [me] for [my|a] permission|confirmation|approval [often]",
    "no [more] confirmation|confirmations",
    "you dont have|need to ask me [anything] [often]",
    "you dont have|need to ask me for [my|a] permission|confirmation [often]",
    "do everything without asking [me]",
    "work without asking [me]",
];
/// What people also say to each other. With "again" or "from now on" it is clear.
const PERHAPS_STOPS: &[&str] = &["dont ask me", "no more questions"];
const ASKS_FIRST: &[&str] = &[
    "always ask me [first]",
    "always ask [me] for [my|a] permission|confirmation [first]",
    "ask me for [my|a] permission|confirmation [first|often]",
    "start asking me [often]",
    "do nothing without-me",
];
/// What stands before "before you send anything".
const ASKS_BEFORE: &[&str] = &[
    "[always] ask [me] [first|often] [for] [my] [permission|confirmation]",
    "[always] confirm|check [with] [me] [first]",
];
/// The same with "do" before it is a question: "do you ask me before you send anything?"
const WHETHER: &[&str] = &["do|will|would you [always] ask me [first]"];

/// "Without asking me" and "without my permission".
const WITHOUT_ME: &[&str] = &[
    "without asking me [first]",
    "without my permission|okay|ok|yes|confirmation|approval",
    "without asking",
];

const OFTEN: [&[&str]; 8] = [
    &["any", "more"],
    &["anymore"],
    &["every", "single", "time"],
    &["every", "time"],
    &["each", "time"],
    &["all", "the", "time"],
    &["ever", "again"],
    &["again"],
];

/// What safe mode asks about, as people say it.
const DEEDS: &str = "send sending pay paying spend spending buy buying order ordering book booking transfer transferring subscribe \
                     subscribing post posting publish publishing share sharing submit submitting delete deleting remove removing \
                     call calling do doing change changing";
/// What can stand behind such a word and names nothing certain. "It" and "this" are not here: that is about one order.
const THINGS: &str = "anything something things stuff money a any message messages mail mails email emails file files access \
                      dangerous risky important sensitive or and";

/// Before the sentence and behind it, without any meaning of its own.
const BEFORE: [&[&str]; 16] = [
    &["please"],
    &["now"],
    &["okay"],
    &["ok"],
    &["hey"],
    &["openctrl"],
    &["open", "control"],
    &["from", "now", "on"],
    &["can", "you"],
    &["could", "you"],
    &["you", "can"],
    &["you", "should"],
    &["i", "want", "you", "to"],
    &["i", "would", "like"],
    &["id", "like"],
    &["i", "want", "to"],
];
const AFTER: [&[&str]; 9] = [
    &["please"],
    &["from", "now", "on"],
    &["for", "everything"],
    &["for", "now"],
    &["now"],
    &["instead"],
    &["again"],
    &["openctrl"],
    &["thank", "you"],
];

/// `is_spoken` says that some of the words may have been heard wrong.
fn read(text: &str, is_spoken: bool) -> Option<(AboutMode, bool)> {
    let text = text.trim();
    let words = plain_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let lasts = words.contains(&"again") || words.windows(3).any(|it| it == ["from", "now", "on"]);
    let words = with_one_word_each(without(&words));
    let (words, named) = named(&words, is_spoken)?;
    let fits_any = |patterns: &[&str]| patterns.iter().any(|it| fits(it, &words));
    if let Some(mode) = named {
        let is_alone = fits("[the] #", &words);
        return match () {
            // "YOLO mode?"
            () if is_alone && text.ends_with('?') => Some((AboutMode::Which, false)),
            () if fits_any(TURNS_ON) => Some((AboutMode::Set(mode), !is_alone)),
            () if fits_any(TURNS_OFF) => Some((AboutMode::Set(mode.other()), true)),
            () if fits_any(ASKS_WHICH) => Some((AboutMode::Which, true)),
            () => None,
        };
    }
    match () {
        () if fits_any(ASKS_WHICH) => Some((AboutMode::Which, true)),
        () if fits_any(PERHAPS_STOPS) && !lasts => Some((AboutMode::Unclear, false)),
        // Somebody who writes can begin a sentence like that.
        () if fits_any(STOPS_ASKING) || fits_any(PERHAPS_STOPS) => {
            Some((AboutMode::Set(Mode::Yolo), words[0] != "no"))
        }
        () if fits_any(ASKS_FIRST) => Some((AboutMode::Set(Mode::Safe), true)),
        () => before_what(&words).map(|about| (about, true)),
    }
}

/// "Ask me before you send anything", "don't ask me before you send", and "never send anything without asking me".
fn before_what(words: &[&str]) -> Option<AboutMode> {
    if let ["dont" | "never", deeds @ .., "without-me"] = words {
        return are_deeds(deeds).then_some(AboutMode::Set(Mode::Safe));
    }
    let place = words.iter().position(|word| *word == "before")?;
    let (asks, deeds) = (&words[..place], &words[place + 1..]);
    let deeds = deeds.strip_prefix(&["you"]).unwrap_or(deeds);
    let fits_any = |patterns: &[&str]| patterns.iter().any(|it| fits(it, asks));
    if !are_deeds(deeds) {
        return None;
    }
    match () {
        () if fits_any(ASKS_BEFORE) => Some(AboutMode::Set(Mode::Safe)),
        () if fits_any(STOPS_ASKING) => Some(AboutMode::Set(Mode::Yolo)),
        () if fits_any(WHETHER) => Some(AboutMode::Which),
        () => None,
    }
}

/// "Send, pay or delete anything", and nothing that names one message or one file.
fn are_deeds(words: &[&str]) -> bool {
    let is = |list: &str, word: &str| list.split_whitespace().any(|it| it == word);
    let has_one = words.iter().any(|word| is(DEEDS, word));
    has_one && words.iter().all(|word| is(DEEDS, word) || is(THINGS, word))
}

/// The sentence without what is only around it.
fn without<'a, 'b>(mut words: &'a [&'b str]) -> &'a [&'b str] {
    loop {
        let before = BEFORE.iter().find_map(|it| words.strip_prefix(*it));
        let after = || AFTER.iter().find_map(|it| words.strip_suffix(*it));
        match before.or_else(after) {
            Some(rest) => words = rest,
            None => return words,
        }
    }
}

/// With "dont" for "do not", "often" for "every time", and "without-me" for "without asking me".
fn with_one_word_each<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let mut all = Vec::with_capacity(words.len());
    let mut rest = words;
    while let [first, after @ ..] = rest {
        let often = OFTEN.iter().find_map(|it| rest.strip_prefix(*it));
        // The longer one first, or "me" would be left over.
        let ends_without_me = WITHOUT_ME.iter().any(|it| fits(it, rest));
        match (often, rest) {
            // "Work without asking me" says the opposite, so its words stay.
            _ if ends_without_me && !matches!(all[..], ["do", "everything"] | ["work"]) => {
                all.push("without-me");
                return all;
            }
            (_, ["do", "not", after @ ..]) => {
                all.push("dont");
                rest = after;
            }
            (Some(after), _) => {
                all.push("often");
                rest = after;
            }
            _ => {
                all.push(*first);
                rest = after;
            }
        }
    }
    all
}

/// The words with a `#` for the name of a mode, and which one it is. Nothing if two are named.
fn named<'a>(words: &[&'a str], is_spoken: bool) -> Option<(Vec<&'a str>, Option<Mode>)> {
    let mut all: Vec<&str> = Vec::with_capacity(words.len());
    let mut named = None;
    let mut rest = words;
    while let [first, after @ ..] = rest {
        let (mode, after) = match rest {
            ["yo", "lo", "mode", after @ ..] | ["yolo", "mode", after @ ..] => (Mode::Yolo, after),
            ["yolomode", after @ ..] => (Mode::Yolo, after),
            // A name of its own only with a verb: "YOLO" alone is what people shout.
            ["yolo", after @ ..] if words.len() > 1 => (Mode::Yolo, after),
            ["safe", "mode", after @ ..] | ["safemode", after @ ..] => (Mode::Safe, after),
            ["save", "mode", after @ ..] if is_spoken => (Mode::Safe, after),
            ["safe", "mood", after @ ..] if is_spoken => (Mode::Safe, after),
            _ => {
                all.push(*first);
                rest = after;
                continue;
            }
        };
        if named.replace(mode).is_some() {
            return None;
        }
        all.push("#");
        rest = after;
    }
    // "Set the mode to safe".
    if named.is_none() && all.last() == Some(&"safe") {
        named = Some(Mode::Safe);
    }
    // A word that was misheard takes no questions away.
    let is_misheard = words.contains(&"save") || words.contains(&"mood");
    if is_misheard && !TURNS_ON.iter().any(|it| fits(it, &all)) {
        return None;
    }
    Some((all, named))
}

/// Whether the pattern fits all the words.
pub(crate) fn fits(pattern: &str, words: &[&str]) -> bool {
    let (first, rest) = pattern.split_once(' ').unwrap_or((pattern, ""));
    if first.is_empty() {
        return words.is_empty();
    }
    let inside = first.strip_prefix('[').and_then(|it| it.strip_suffix(']'));
    let is_one = |word: &str| inside.unwrap_or(first).split('|').any(|it| it == word);
    let (is_there, after) = match words.split_first() {
        Some((word, after)) => (is_one(word), after),
        None => (false, words),
    };
    is_there && fits(rest, after) || inside.is_some() && fits(rest, words)
}

#[cfg(test)]
mod tests;
