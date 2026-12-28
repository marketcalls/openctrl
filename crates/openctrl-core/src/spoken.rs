//! Spoken commands as a person would have typed them. Addresses in English only, "stop" also in Indian languages.

use crate::address::Address;
use crate::indian;

/// They are never part of a name, so it begins after them.
const BEFORE: [&str; 23] = [
    "and", "then", "please", "to", "on", "at", "in", "from", "of", "for", "with", "about", "into",
    "a", "an", "website", "site", "page", "address", "tab", "url", "called", "named",
];
/// Where a page opens, as in "in the browser example dot com". Alone they may begin a name.
const BROWSERS: [&str; 6] = ["browser", "window", "chrome", "firefox", "safari", "edge"];
const IN: [&str; 5] = ["in", "on", "with", "using", "into"];
/// What can stand between the two.
const WHICH: [&str; 9] = [
    "the", "a", "an", "my", "this", "new", "another", "web", "google",
];
/// "In" in Indian languages, which stands after the word. In Latin letters, as some models write it.
const IN_AFTERWARDS: [&str; 10] = [
    "la", "le", "lo", "il", "alli", "me", "mein", "par", "pe", "ma",
];
/// They may belong to a name, but not where a command begins.
const VERBS: [&str; 23] = [
    "open", "go", "visit", "show", "search", "browse", "launch", "start", "load", "close", "try",
    "check", "type", "write", "enter", "rename", "click", "press", "opening", "visiting", "bring",
    "pull", "take",
];
/// What people say before a command, as in "can you open example dot com". Behind it, a command begins.
const LEADS: [&str; 41] = [
    "can", "could", "would", "will", "shall", "you", "we", "i", "me", "us", "want", "need", "like",
    "let", "lets", "let's", "just", "now", "also", "again", "next", "first", "quickly", "kindly",
    "hey", "hi", "hello", "ok", "okay", "yes", "yeah", "no", "well", "so", "um", "uh", "actually",
    "instead", "wait", "sorry", "mind",
];
/// What a command goes on with after an address.
const AFTER: [&str; 9] = [
    "and", "then", "slash", "in", "on", "with", "using", "for", "to",
];
/// Endings that are words as well, as in "the red dot in the corner".
const WORDS: [&str; 14] = [
    "in", "is", "it", "at", "be", "so", "to", "us", "no", "as", "am", "me", "my", "do",
];
/// In one part of an address. More of them are a sentence.
const MOST: usize = 4;

/// Nobody ends a sentence with one of these. They take a breath.
const UNFINISHED: [&str; 27] = [
    "and", "or", "but", "then", "to", "the", "a", "an", "in", "on", "at", "of", "for", "from",
    "with", "into", "about", "my", "your", "is", "that", "because", "called", "named", "say",
    "dot", "slash",
];

/// Whether the person will probably go on after a breath.
pub fn is_unfinished(spoken: &str) -> bool {
    // The model sets a full stop after every pause, so it says nothing.
    let mut words = spoken
        .split_whitespace()
        .rev()
        .map(|word| without_mark(word).0.to_lowercase());
    let last = words.next();
    let ends_an_address = words.next().is_some_and(|before| before == "dot");
    let goes_on = |last: String| {
        UNFINISHED.contains(&last.as_str()) || indian::GOES_ON.contains(&last.as_str())
    };
    last.is_some_and(goes_on) && !ends_an_address
}

const STOP: [&str; 2] = ["stop", "cancel"];
/// They change nothing about it.
const AROUND_STOP: [&str; 9] = [
    "it",
    "that",
    "this",
    "now",
    "please",
    "no",
    "ok",
    "okay",
    "everything",
];

/// The words, with "example dot com" as "example.com". Everything else stays as it is.
pub fn written(spoken: &str) -> String {
    let words: Vec<_> = spoken.split_whitespace().collect();
    let mut all: Vec<String> = Vec::new();
    let (mut rest, mut look) = (0, 0);
    while let Some(dot) = (look..words.len()).find(|at| is(words[*at], "dot")) {
        look = dot + 1;
        if let Some(found) = address(&words[rest..], dot - rest) {
            all.extend(
                words[rest..rest + found.begin]
                    .iter()
                    .map(|word| (*word).into()),
            );
            all.push(found.text);
            rest += found.end;
            look = rest;
        }
    }
    if all.is_empty() {
        return spoken.into();
    }
    all.extend(words[rest..].iter().map(|word| (*word).into()));
    all.join(" ")
}

/// Whether these words only ask to stop. With anything else among them, they mean something that only the AI can weigh.
pub fn stops(spoken: &str) -> bool {
    let words = spoken.split_whitespace().map(|word| without_mark(word).0);
    let words: Vec<_> = words.map(str::to_lowercase).collect();
    let is_any = |of: &[&[&str]]| {
        let is = |word: &&String| of.iter().any(|of| of.contains(&word.as_str()));
        words.iter().filter(is).count()
    };
    let stops = is_any(&[&STOP, indian::STOP]);
    let closed = is_any(&[indian::CLOSED]);
    let does = is_any(&[indian::DO]);
    let around = is_any(&[&AROUND_STOP, indian::POLITE]);
    (stops > 0 || closed > 0 && does > 0) && stops + closed + does + around >= words.len()
}

/// Whether the person wants to begin anew, so that nothing they said before counts.
pub fn starts_afresh(words: &str) -> bool {
    const AFRESH: [&[&str]; 14] = [
        &["forget", "that"],
        &["forget", "it"],
        &["forget", "everything"],
        &["forget", "all", "that"],
        &["forget", "what", "i", "said"],
        &["forget", "the", "conversation"],
        &["start", "over"],
        &["start", "afresh"],
        &["start", "fresh"],
        &["start", "again", "from", "scratch"],
        &["new", "conversation"],
        &["new", "chat"],
        &["start", "a", "new", "conversation"],
        &["clear", "the", "conversation"],
    ];
    let words = plain_words(words);
    let words: Vec<_> = words
        .iter()
        .map(String::as_str)
        .filter(|word| !["please", "ok", "okay", "now", "and"].contains(word))
        .collect();
    AFRESH.contains(&&words[..])
}

struct Found {
    text: String,
    /// Its first word, and the one after its last.
    begin: usize,
    end: usize,
}

fn address(words: &[&str], dot: usize) -> Option<Found> {
    let begin = begin(&words[..dot])?;
    let mut text = words[begin..dot].concat().to_lowercase();
    let mut dot = dot;
    // As in "news dot example dot org".
    while let Some(next) = next_dot(words, dot) {
        text = format!("{text}.{}", words[dot + 1..next].concat().to_lowercase());
        dot = next;
    }
    let (ending, mark) = without_mark(words.get(dot + 1)?);
    let ending = ending.to_lowercase();
    let mut end = dot + 2;
    let next = words.get(end).map(|word| word.to_lowercase());
    // "Example dot in open pannu", with the verb at the end.
    let is_done = |at: usize| {
        let word = words
            .get(at)
            .map(|word| without_mark(word).0.to_lowercase());
        word.is_some_and(|word| indian::DO.contains(&word.as_str()))
    };
    let goes_on = next.is_none_or(|next| {
        let next = without_mark(&next).0;
        AFTER.contains(&next) || indian::OPEN.contains(&next) || next == "open" && is_done(end + 1)
    });
    if WORDS.contains(&ending.as_str()) && mark.is_empty() && !goes_on {
        return None;
    }
    text = format!("{text}.{ending}");
    let mut mark = mark;
    while mark.is_empty() && words.get(end).is_some_and(|word| is(word, "slash")) {
        end += 1;
        if let Some(part) = words.get(end) {
            let part = without_mark(part);
            (text, mark) = (format!("{text}/{}", part.0), part.1);
            end += 1;
        }
    }
    Address::read(&text)?.ok()?;
    text += mark;
    Some(Found { text, begin, end })
}

/// How many words only say where the page opens. A name has to be left after them.
fn place(words: &[&str]) -> usize {
    let is_one = |of: &[&str], at: usize| of.contains(&words[at].to_lowercase().as_str());
    let ends = |at: &usize| {
        if !is_one(&BROWSERS, *at) {
            return None;
        }
        let before = (0..*at).rev().find(|at| !is_one(&WHICH, *at));
        if before.is_some_and(|before| is_one(&IN, before)) {
            return Some(at + 1);
        }
        let after = at + 1;
        (after < words.len() && is_one(&IN_AFTERWARDS, after)).then_some(after + 1)
    };
    let mut places = (0..words.len()).rev().filter_map(|at| ends(&at));
    places.find(|end| *end < words.len()).unwrap_or_default()
}

/// Where the name before the first dot begins.
fn begin(words: &[&str]) -> Option<usize> {
    let place = place(words);
    let (before, words) = words.split_at(place);
    // In "open in the browser open field dot in", the second one belongs to the name. In Indian languages the verb comes last.
    let is_verb = |word: &str| VERBS.contains(&word.to_lowercase().as_str());
    let is_afterwards = |word: &&str| IN_AFTERWARDS.contains(&word.to_lowercase().as_str());
    let has_verb =
        before.iter().any(|word| is_verb(word)) || before.last().is_some_and(is_afterwards);
    let begins = commands(words, has_verb);
    // Nobody mixes the letters of two languages in one name.
    let letters = words.last()?.is_ascii();
    let is_part = |at: usize| {
        let word = words[at].to_lowercase();
        let is_one = |of: &[&str]| of.contains(&word.as_str());
        let is_last = at + 1 == words.len();
        let leads = begins[at] && (is_verb(&word) || is_one(&LEADS) && !is_last);
        // "Open up", "show me" and "open the link".
        let follows = at > 0 && !is_last && {
            let after_verb = begins[at - 1] && is_verb(words[at - 1]);
            let after_article = WHICH.contains(&words[at - 1].to_lowercase().as_str());
            after_verb && is_one(&["up", "me", "us"]) || after_article && word == "link"
        };
        is_name(&word)
            && word.is_ascii() == letters
            && !is_one(&BEFORE)
            && !leads
            && !follows
            && !opens_browser(words, at)
    };
    let parts = (0..words.len()).rev().take_while(|at| is_part(*at));
    let count = parts.count();
    let begin = place + words.len() - count;
    (1..=MOST).contains(&count).then_some(begin)
}

/// At which words a command can begin.
fn commands(words: &[&str], has_verb: bool) -> Vec<bool> {
    let mut begins = Vec::with_capacity(words.len());
    for at in 0..words.len() {
        let Some(last) = at.checked_sub(1) else {
            begins.push(!has_verb);
            continue;
        };
        let before = words[last].to_lowercase();
        let to = before == "to" && !(at > 1 && is(words[at - 2], "go"));
        let after_lead = begins[last] && LEADS.contains(&before.as_str());
        let next = ["and", "then", "please"].contains(&before.as_str());
        begins.push(to || next || after_lead || !is_name(&before) || opens_browser(words, last));
    }
    begins
}

/// The browser in "open the browser open example dot com", which is a command of its own.
fn opens_browser(words: &[&str], at: usize) -> bool {
    let is_one = |of: &[&str], at: usize| of.contains(&words[at].to_lowercase().as_str());
    let before = (0..at).rev().find(|at| !is_one(&WHICH, *at));
    is_one(&BROWSERS, at)
        && at + 1 < words.len()
        && is_one(&VERBS, at + 1)
        && before.is_some_and(|before| is_one(&VERBS, before))
}

/// Another one that belongs to the same address.
fn next_dot(words: &[&str], dot: usize) -> Option<usize> {
    let next = (dot + 2..words.len()).find(|at| is(words[*at], "dot"))?;
    let between = &words[dot + 1..next];
    let is_part = |word: &&str| is_name(word) && !BEFORE.contains(&word.to_lowercase().as_str());
    (between.len() <= MOST && between.iter().all(is_part)).then_some(next)
}

fn is(word: &str, other: &str) -> bool {
    word.eq_ignore_ascii_case(other)
}

fn is_name(word: &str) -> bool {
    word.chars().all(|c| c.is_alphanumeric() || c == '-')
}

/// Without signs and capital letters. What an apostrophe joins stays one word.
pub(crate) fn plain_words(text: &str) -> Vec<String> {
    let text = text.replace(['\'', '\u{2019}'], "").to_lowercase();
    let is_sign =
        |c: char| c.is_ascii_punctuation() || MARKS.contains(&c) || "“”‘…–—¿¡".contains(c);
    text.split(|c: char| c.is_whitespace() || is_sign(c))
        .filter(|word| !word.is_empty())
        .map(Into::into)
        .collect()
}

/// The last ones end a sentence in Hindi, Bengali and Urdu.
const MARKS: [char; 8] = ['.', ',', ';', '!', '?', '।', '۔', '؟'];

/// The word, and the sign that ends the sentence.
fn without_mark(word: &str) -> (&str, &str) {
    word.split_at(word.trim_end_matches(MARKS).len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Meaning, understand};

    #[test]
    fn a_sentence_that_stops_in_the_middle_is_not_finished() {
        for words in [
            "Open the calculator and",
            "Send a message to.",
            "open example dot",
            "Rename it to a file called",
        ] {
            assert!(is_unfinished(words), "{words}");
        }
        for words in [
            "",
            "Open the calculator.",
            "Turn it on again",
            "Stop.",
            "Scroll down",
        ] {
            assert!(!is_unfinished(words), "{words}");
        }
        // Some countries are called "in" and "to".
        for words in [
            "Open example dot in",
            "go to example dot to.",
            "visit example.in",
        ] {
            assert!(!is_unfinished(words), "{words}");
        }
    }

    #[test]
    fn only_a_plain_stop_stops() {
        for words in [
            "Stop.",
            "stop",
            "Stop stop!",
            "stop it",
            "Stop that.",
            "stop now",
            "Please stop.",
            "No, stop!",
            "Okay, stop it please.",
            "Cancel.",
            "cancel that",
        ] {
            assert!(stops(words), "{words}");
        }
        for words in [
            "",
            "please",
            "no",
            "it",
            "Stop the music.",
            "Stop at the second page.",
            "Do not stop.",
            "Don't stop.",
            "Cancel my subscription.",
            "Open the bus stop.",
            "Non-stop.",
        ] {
            assert!(!stops(words), "{words}");
        }
    }

    /// Nobody can wait for a translation while something goes wrong.
    #[test]
    fn a_plain_stop_stops_in_indian_languages_too() {
        for words in [
            "रुको।",
            "रुक जाओ",
            "कृपया रुकिए।",
            "बंद करो।",
            "stop करो",
            "நிறுத்து.",
            "நிறுத்துங்க",
            "stop பண்ணு.",
            "ఆపు.",
            "ఆపండి",
            "ನಿಲ್ಲಿಸು.",
            "ನಿಲ್ಲಿಸಿ",
            "നിർത്തൂ.",
            "നിര്‍ത്തൂ",
            "থামো।",
            "বন্ধ করো",
            "थांबा.",
            "રોકો",
            "ਰੁਕੋ।",
            "ବନ୍ଦ କର।",
            "رکو۔",
            "بند کرو",
        ] {
            assert!(stops(words), "{words}");
        }
        for words in [
            "Chrome बंद करो।",
            "गाना बंद करो",
            "करो",
            "மியூசிக்கை நிறுத்து.",
            "பண்ணு",
            "TV বন্ধ করো",
            // "Closed" in Hindi, and something else in English.
            "band",
        ] {
            assert!(!stops(words), "{words}");
        }
    }

    /// The words so far come in Latin letters from the service, and in their own ones at the end.
    #[test]
    fn a_breath_is_no_end_in_indian_languages_either() {
        for words in [
            "Chrome open karke",
            "Chrome open करके",
            "Chrome open panni",
            "Chrome open பண்ணி",
            "calculator kholo aur",
            "Chrome open chesi",
            "Chrome খোলো আর",
        ] {
            assert!(is_unfinished(words), "{words}");
        }
        for words in ["Chrome open karo.", "Chrome open பண்ணு.", "Chrome खोलो।"]
        {
            assert!(!is_unfinished(words), "{words}");
        }
    }

    #[test]
    fn a_spoken_address_becomes_a_written_one() {
        for (spoken, expected) in [
            // As the model for English wrote them.
            ("Open open field dot in", "Open openfield.in"),
            (
                "Open the calculator and open open field dot in",
                "Open the calculator and open openfield.in",
            ),
            ("Go to example dot com", "Go to example.com"),
            ("Visit news dot example dot org", "Visit news.example.org"),
            (
                "Open Wikipedia dot org slash wiki",
                "Open wikipedia.org/wiki",
            ),
            // With signs, and more than one.
            ("Please open Example dot com.", "Please open example.com."),
            (
                "Open the calculator. Open open field dot in, then wait.",
                "Open the calculator. Open openfield.in, then wait.",
            ),
            (
                "Open example dot com and example dot org",
                "Open example.com and example.org",
            ),
            (
                "Open docs dot open field dot in slash",
                "Open docs.openfield.in",
            ),
            // The article belongs to many names, a verb does so only in the middle.
            ("Open the daily example dot com", "Open thedailyexample.com"),
            (
                "Go to open field dot in in a new tab",
                "Go to openfield.in in a new tab",
            ),
            (
                "I want to open example dot com",
                "I want to open example.com",
            ),
            (
                "Search for a hotel on 99 examples dot com",
                "Search for a hotel on 99examples.com",
            ),
            (
                "Write to sam at example dot com",
                "Write to sam at example.com",
            ),
        ] {
            assert_eq!(written(spoken), expected);
        }
    }

    #[test]
    fn where_to_open_it_is_no_part_of_the_name() {
        for (spoken, expected) in [
            (
                "Open in the browser sketch dot open field dot in",
                "Open in the browser sketch.openfield.in",
            ),
            (
                "open in browser sketch dot example dot in",
                "open in browser sketch.example.in",
            ),
            (
                "Open in a new window the daily example dot com",
                "Open in a new window thedailyexample.com",
            ),
            (
                "In my web browser open sketch dot example dot in",
                "In my web browser open sketch.example.in",
            ),
            (
                "Using Chrome go to open field dot in",
                "Using Chrome go to openfield.in",
            ),
            (
                "Open in Chrome open field dot in",
                "Open in Chrome openfield.in",
            ),
            (
                "Open a site called open field dot in",
                "Open a site called openfield.in",
            ),
            (
                "Chrome la open field dot in open pannu",
                "Chrome la openfield.in open pannu",
            ),
            (
                "Chrome में open field dot com खोलो",
                "Chrome में openfield.com खोलो",
            ),
            // Names can begin with the same words.
            ("Open browser field dot com", "Open browserfield.com"),
            ("Open the window field dot com", "Open thewindowfield.com"),
            ("Read it on the edge dot com", "Read it on theedge.com"),
        ] {
            assert_eq!(written(spoken), expected);
        }
    }

    /// The words of the person do not become a part of the address, however they ask.
    #[test]
    fn a_polite_command_is_no_part_of_the_name() {
        for before in [
            "Can you open",
            "can you please open",
            "Could you just open",
            "Would you kindly open",
            "Hey, can you open",
            "Hey can you open",
            "Okay now open",
            "Also open",
            "and also open",
            "Now go to",
            "I want you to open",
            "I want to visit",
            "I need you to quickly open",
            "Let's open",
            "No, open",
            "no wait open",
            "Would you mind opening",
            "Next open",
            "Open the calculator and then also open",
            "Can we visit",
            "Please bring up",
            "Can you open up",
            "Open Chrome and open",
            "Open the browser open",
            "Open Chrome go to",
            "Open the link",
            "Can you open the website",
        ] {
            let spoken = format!("{before} sketch dot open field dot in");
            let expected = format!("{before} sketch.openfield.in");
            assert_eq!(written(&spoken), expected);
        }
        // Names can hold these words, too.
        for (spoken, expected) in [
            ("Open you field dot com", "Open youfield.com"),
            ("Open up field dot com", "Open up field.com"),
            ("Open we field dot com", "Open wefield.com"),
            ("Open next field dot com", "Open nextfield.com"),
            ("Open the next field dot com", "Open thenextfield.com"),
            ("Open now dot com", "Open now.com"),
            ("Open field up now dot com", "Open fieldupnow.com"),
            ("Open chrome field dot com", "Open chromefield.com"),
        ] {
            assert_eq!(written(spoken), expected);
        }
    }

    #[test]
    fn a_new_beginning_is_only_that() {
        for words in [
            "Forget that.",
            "Okay, forget it",
            "Start over please",
            "New conversation",
        ] {
            assert!(starts_afresh(words), "{words}");
        }
        for words in [
            "",
            "forget",
            "Forget that meeting",
            "Start over the video",
            "new chat with Sam",
        ] {
            assert!(!starts_afresh(words), "{words}");
        }
    }

    #[test]
    fn a_dot_that_is_no_address_stays_a_dot() {
        for spoken in [
            "",
            "dot",
            "Open the calculator",
            "Click the red dot in the corner",
            "Click the dot",
            "Connect every dot in this picture",
            "Rename it to notes dot txt",
            "Open main dot rs",
            "Type dot com",
            "Zoom in on the dot at the top",
            "Write  two   spaces",
        ] {
            assert_eq!(written(spoken), spoken);
        }
    }

    #[test]
    fn a_spoken_address_opens_without_the_ai() {
        for spoken in [
            "Open open field dot in",
            "Go to open field dot in.",
            "Open in the browser open field dot in",
            "Open open field dot in in the browser.",
        ] {
            let Meaning::Visit(address) = understand(&written(spoken), &[]) else {
                panic!("{spoken}")
            };
            assert_eq!(address.host(), "openfield.in");
        }
    }
}
