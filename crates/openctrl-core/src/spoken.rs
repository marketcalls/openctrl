//! Spoken commands as a person would have typed them. Addresses in English only.

mod names;
mod site;
pub(crate) mod usual;

pub use names::names_to_hear;
pub use usual::with_usual_sites;

use crate::answer::one_number;
use crate::indian;
use std::ops::Range;

/// Nobody ends a sentence with one of these. They take a breath.
const UNFINISHED: [&str; 45] = [
    "and", "or", "but", "then", "to", "the", "a", "an", "at", "of", "for", "from", "with", "into",
    "about", "by", "as", "than", "until", "my", "your", "our", "their", "is", "because", "if",
    "when", "which", "called", "named", "saying", "dot", "slash", "dash", "hyphen", "comma", "uh",
    "um", "er", "hmm", "dont", "never", "without", "except", "unless",
];
/// Nor with these.
const BEGUN: [&[&str]; 9] = [
    &["can", "you"],
    &["could", "you"],
    &["would", "you"],
    &["will", "you"],
    &["want", "you"],
    &["need", "you"],
    &["i", "want"],
    &["i", "need"],
    &["at", "the", "rate"],
];
const PLEASE: [&str; 3] = ["please", "kindly", "just"];
/// They need more words where a command begins. "Press enter" and "what does it say" are whole sentences.
const NEEDS_MORE: [&str; 19] = [
    "open", "type", "search", "write", "say", "tell", "visit", "launch", "find", "show", "rename",
    "put", "add", "enter", "click", "press", "turn", "switch", "also",
];
/// A command begins after them.
const COMMAND: [&str; 13] = [
    "and", "then", "to", "you", "we", "please", "now", "just", "kindly", "so", "ok", "okay", "hey",
];
/// "That" begins what they say. Elsewhere it is the thing itself: "undo that".
const TELLS: [&str; 10] = [
    "tell", "say", "write", "message", "reply", "type", "know", "think", "sure", "so",
];

/// Whether the person will probably go on after a breath.
pub fn is_unfinished(spoken: &str) -> bool {
    // The model sets a full stop after every pause, so it says nothing.
    let words = spoken.split_whitespace();
    let words: Vec<_> = words
        .map(|word| without_mark(word).0.replace(APOSTROPHES, "").to_lowercase())
        .collect();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    // "Type करो" waits for the text like "type".
    let words = match words.iter().rposition(|word| *word == "type") {
        Some(at) if indian::after_do(&words[at + 1..].join(" ")).is_empty() => &words[..=at],
        _ => &words[..],
    };
    let is_begun = |words: &[&str]| BEGUN.iter().any(|begun| words.ends_with(begun));
    let Some((last, before)) = words.split_last() else {
        return false;
    };
    // Some countries are called "in" and "to".
    if before.last() == Some(&"dot") && *last != "dot" {
        return false;
    }
    let said = |of: &[&str], before: &[&str]| before.iter().any(|word| of.contains(word));
    match *last {
        // "Turn it on" and "log me in", but not "turn on".
        "on" => {
            let object = &before[..before.len().saturating_sub(1)];
            !said(&["turn", "switch", "leave", "keep"], object)
                && !before.ends_with(&["go"])
                && !before.ends_with(&["come"])
        }
        "in" => !said(
            &["log", "sign", "zoom"],
            &before[before.len().saturating_sub(2)..],
        ),
        "that" => said(&TELLS, before),
        // "Do not", but "why not?" and "I hope not" are whole.
        "not" => before
            .last()
            .is_none_or(|it| ["do", "does", "should", "must", "but", "and"].contains(it)),
        // "8 plus". A plan and a model can also be called so: "upgrade to plus".
        "plus" | "minus" | "+" | "divided" | "multiplied" => {
            let is_number =
                |it: &&str| it.starts_with(char::is_numeric) || one_number(it).is_some();
            before.last().is_some_and(is_number)
        }
        word if NEEDS_MORE.contains(&word) => before.last().is_none_or(|it| COMMAND.contains(it)),
        word if PLEASE.contains(&word) => before.is_empty() || is_begun(before),
        word => UNFINISHED.contains(&word) || is_begun(words) || indian::goes_on(word),
    }
}

/// What was said first, and what the person added later. After "but don't" and a breath, "send it" is no order. Anything else is a
/// sentence of its own: "Where is it from?" is whole, and "delete it" after it is an order.
pub fn joined(before: &str, more: &str) -> String {
    if holds_back(before) && is_unfinished(before) {
        let before = before.trim_end().trim_end_matches(MARKS);
        return format!("{before} {}", more.trim_start());
    }
    format!("{before}\n{more}")
}

/// Whether the last sentence says what not to do, or what to leave out.
fn holds_back(text: &str) -> bool {
    const WORDS: [&str; 9] = [
        "dont", "not", "never", "without", "except", "unless", "apart", "avoid", "nor",
    ];
    let text = text.trim_end();
    if text.ends_with(['?', '\u{61f}']) {
        return false;
    }
    let ends = ['.', '!', '?', '…', '।', '۔', '؟', '\n'];
    let last = text.trim_end_matches(MARKS).rsplit(ends).next();
    let words = plain_words(last.unwrap_or_default());
    words.iter().any(|word| WORDS.contains(&word.as_str()))
}

/// The words, with "example dot com" as "example.com". Everything else stays as it is.
pub fn written(spoken: &str) -> String {
    let words: Vec<_> = spoken.split_whitespace().collect();
    let mut all: Vec<&str> = Vec::new();
    let sites = site::find(&words);
    let mut rest = 0;
    for site in &sites {
        all.extend(&words[rest..site.said.start]);
        all.push(&site.text);
        rest = site.said.end;
    }
    if sites.is_empty() {
        return spoken.into();
    }
    all.extend(&words[rest..]);
    all.join(" ")
}

fn is_name(word: &str) -> bool {
    word.chars().all(|c| c.is_alphanumeric() || c == '-')
}

/// Its first `words`. Whoever tells at length what they want says first what it is, and nobody has to read a whole book for that.
pub fn begin_of(text: &str, words: usize) -> &str {
    let mut spaces = text.match_indices(char::is_whitespace);
    spaces.nth(words).map_or(text, |(end, _)| &text[..end])
}

/// Without signs and capital letters. What an apostrophe joins stays one word.
pub fn plain_words(text: &str) -> Vec<String> {
    let text = text.replace(APOSTROPHES, "").to_lowercase();
    text.split(is_between_words)
        .filter(|word| !word.is_empty())
        .map(Into::into)
        .collect()
}

/// The same words, with the place of each in the text.
pub(crate) fn words_with_places(text: &str) -> Vec<(Range<usize>, String)> {
    let ends = |c: char| !APOSTROPHES.contains(&c) && is_between_words(c);
    let pieces = text.split(ends).filter_map(|piece| {
        let word = piece.trim_matches(APOSTROPHES);
        let start = word.as_ptr() as usize - text.as_ptr() as usize;
        let plain = word.replace(APOSTROPHES, "").to_lowercase();
        (!plain.is_empty()).then(|| (start..start + word.len(), plain))
    });
    pieces.collect()
}

const APOSTROPHES: [char; 2] = ['\'', '\u{2019}'];

fn is_between_words(c: char) -> bool {
    c.is_whitespace() || c.is_ascii_punctuation() || MARKS.contains(&c) || "“”‘…–—¿¡".contains(c)
}

/// The last ones end a sentence in Hindi, Bengali and Urdu.
const MARKS: [char; 9] = ['.', ',', ';', '!', '?', '…', '।', '۔', '؟'];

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
    fn a_breath_after_a_verb_or_a_filler_is_no_end() {
        const WAITS: &str = "Open the calculator and uh|um|Uh.|open the calculator um|Can you|Can you open|Could you please|\
            Please|please can you|I want you to|I want you|Open|Type.|Search|write|Okay, open|and then type|\
            Open the calculator and also|Write an email to Sam saying|Write Sam a mail and say|Tell Sam that|write that|\
            If|open the calculator if|when|Search for|Sam at the rate|open my dash|write hello Sam comma|turn on|\
            switch off the light and turn|zoom in on|put this on|Chrome open பண்ணிட்டு|Chrome open pannitu|Chrome खोलकर|\
            Sam को|sam ko|Sam-க்கு|Samக்கு|मुझे|उसके बाद|लेकिन|ஆனா|அப்பறம்|तो|Chrome में|Chrome खोल के|\
            open www dot example dot|Open example dot com slash|Don't|Don\u{2019}t.|do not|Write Sam a mail, but don't|\
            what is 8 plus|2,450 divided|Eight minus|\
            Write it, but please do not|never|Buy it without|Delete all of them except|open it unless";
        const ENDS: &str = "Turn it on.|turn the light on|switch it on|Undo that.|delete that|send that|Log in.|sign in|\
            log me in|zoom in|what is that|What does it say|read what they say|thank you|Thank you.|how are you|\
            Is the shop open|Calculator open|press enter|click search|Open the calculator, please.|open calculator now|\
            open calculator also|upgrade to plus|what is 8 plus 3|\
            Yes.|No.|Okay.|Next.|Go.|stop this|Chrome खोल दो|Chrome திற|example dot in|\
            open example dot to|Can you open the calculator|what can I type|Why not?|of course not|I hope not|never mind";
        for words in WAITS.split('|') {
            assert!(is_unfinished(words), "{words}");
        }
        for words in ENDS.split('|') {
            assert!(!is_unfinished(words), "{words}");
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
            "Purane mails delete karo par",
            "పాత మెయిల్స్ delete చెయ్యి కానీ",
            "ಹಳೆಯ mail delete ಮಾಡು ಆದರೆ",
            "പഴയ mail delete ചെയ്യൂ പക്ഷേ",
            "পুরনো mail delete করো কিন্তু",
            "जुने mail delete करा पण",
            "Chat-la Ravikku",
            "Chat-la Ravi kitta",
            "Type करो",
            "Now type pannu",
            "type kar do ki",
        ] {
            assert!(is_unfinished(words), "{words}");
        }
        for words in [
            "Chrome open karo.",
            "Chrome open பண்ணு.",
            "Chrome खोलो।",
            "வணக்கம் type பண்ணு",
            // These end like "to Ravi" in their language.
            "திரைல என்ன இருக்கு?",
            "screen-la enna irukku",
            "இந்த mail-ஐ நீக்கு",
            "ஒரு புது குறிப்பை உருவாக்கு",
            "இதை நாலால் பெருக்கு",
            "కిందికి",
            "ಕೆಳಗೆ",
            "चला",
            "ખોલને",
            "show my PAN",
            // So do these orders in Tamil: "make", "delete", "shorten", "enlarge", "explain".
            "நீர் மாசுபாடு பற்றி எட்டு ஸ்லைடு கொண்ட ஒரு பிபிடி உருவாக்கு",
            "இந்த பத்தியை நீக்கு.",
            "அதை சுருக்கு",
            "தலைப்பை பெரிதாக்கு",
            "இதை விளக்கு",
            "oru presentation uruvakku",
        ] {
            assert!(!is_unfinished(words), "{words}");
        }
        for name in ["ரவிக்கு", "சீதாக்கு", "அம்மாக்கு"]
        {
            assert!(is_unfinished(name), "{name}");
        }
    }

    /// What takes something back must reach the words that come after the breath.
    #[test]
    fn what_comes_after_a_breath_belongs_to_the_words_before_it() {
        for (before, more, all) in [
            (
                "Write it, but don't.",
                "Send it.",
                "Write it, but don't Send it.",
            ),
            (
                "Delete all except",
                "the first",
                "Delete all except the first",
            ),
            (
                "Open the notes.",
                "Read them.",
                "Open the notes.\nRead them.",
            ),
            ("Don't stop.", "Go on", "Don't stop.\nGo on"),
            (
                "I don't want you to",
                "send it",
                "I don't want you to send it",
            ),
            // Whole sentences can end like this as well, and then the next one is an order of its own.
            (
                "Who is this mail from?",
                "Delete it.",
                "Who is this mail from?\nDelete it.",
            ),
            (
                "Ask him where the party is.",
                "Don't send it.",
                "Ask him where the party is.\nDon't send it.",
            ),
            (
                "Don't call him. Tell me what this is about",
                "Send it",
                "Don't call him. Tell me what this is about\nSend it",
            ),
            (
                "What does he not know about?",
                "Send it",
                "What does he not know about?\nSend it",
            ),
        ] {
            assert_eq!(joined(before, more), all);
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
            // A verb belongs to a name only in the middle.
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
                "Open in a new window daily example dot com",
                "Open in a new window dailyexample.com",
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
            // The same words can be a name.
            ("Open edge dot com", "Open edge.com"),
            ("Read it on water edge dot com", "Read it on wateredge.com"),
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
            ("Open now dot com", "Open now.com"),
            ("Open field up now dot com", "Open fieldupnow.com"),
        ] {
            assert_eq!(written(spoken), expected);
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
