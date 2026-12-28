//! Spoken commands as a person would have typed them. Addresses in English only, "stop" also in Indian languages.

use crate::address::Address;

/// They are never part of a name, so it begins after them.
const BEFORE: [&str; 20] = [
    "and", "then", "please", "to", "on", "at", "in", "from", "of", "for", "with", "about", "into",
    "a", "an", "website", "site", "page", "address", "tab",
];
/// They may belong to a name, but not where a command begins.
const VERBS: [&str; 18] = [
    "open", "go", "visit", "show", "search", "browse", "launch", "start", "load", "close", "try",
    "check", "type", "write", "enter", "rename", "click", "press",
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

/// The same in Indian languages: "and", "then", "or", and "having done" as in "Chrome open பண்ணி". The words so far come in Latin
/// letters.
const UNFINISHED_IN_INDIA: [&str; 37] = [
    "aur",
    "phir",
    "karke",
    "और",
    "फिर",
    "या",
    "करके",
    "matrum",
    "appuram",
    "panni",
    "மற்றும்",
    "அப்புறம்",
    "பிறகு",
    "அல்லது",
    "பண்ணி",
    "mariyu",
    "tarvata",
    "chesi",
    "మరియు",
    "తర్వాత",
    "లేదా",
    "చేసి",
    "mattu",
    "ಮತ್ತು",
    "ನಂತರ",
    "ಅಥವಾ",
    "pinne",
    "പിന്നെ",
    "അല്ലെങ്കിൽ",
    "tarpor",
    "আর",
    "এবং",
    "তারপর",
    "आणि",
    "किंवा",
    "અને",
    "ਅਤੇ",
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
        UNFINISHED.contains(&last.as_str()) || UNFINISHED_IN_INDIA.contains(&last.as_str())
    };
    last.is_some_and(goes_on) && !ends_an_address
}

const STOP: [&str; 2] = ["stop", "cancel"];
/// The same, by language. "बंद" and its like need "do" after them. Whoever says only that may also mean "close it", and that asks
/// for an end, too.
const STOP_IN_INDIA: [&str; 46] = [
    // Hindi, Marathi and Nepali
    "रुको",
    "रुकिए",
    "रुक",
    "रोको",
    "रोकिए",
    "रोक",
    "बंद",
    "स्टॉप",
    "थांबा",
    "थांब",
    "थांबवा",
    // Tamil
    "நிறுத்து",
    "நிறுத்துங்க",
    "நிறுத்துங்கள்",
    "ஸ்டாப்",
    // Telugu
    "ఆపు",
    "ఆపండి",
    "ఆగు",
    "ఆగండి",
    "స్టాప్",
    // Kannada
    "ನಿಲ್ಲಿಸು",
    "ನಿಲ್ಲಿಸಿ",
    "ನಿಲ್ಲು",
    "ಸ್ಟಾಪ್",
    // Malayalam, whose "r" can be written in two ways
    "നിർത്തൂ",
    "നിര്\u{200d}ത്തൂ",
    "നിർത്തുക",
    "നിര്\u{200d}ത്തുക",
    "സ്റ്റോപ്പ്",
    // Bengali and Assamese
    "থামো",
    "থামুন",
    "থামাও",
    "থামান",
    "বন্ধ",
    "স্টপ",
    // Gujarati
    "રોકો",
    "થોભો",
    "અટકો",
    "બંધ",
    // Punjabi
    "ਰੁਕੋ",
    "ਰੋਕੋ",
    "ਬੰਦ",
    // Odia
    "ବନ୍ଦ",
    // Urdu
    "رکو",
    "روکو",
    "بند",
];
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

/// "Do", "please" and "now" in these languages.
const AROUND_STOP_IN_INDIA: [&str; 29] = [
    "करो",
    "करें",
    "करा",
    "कर",
    "दो",
    "जाओ",
    "कृपया",
    "अभी",
    "பண்ணு",
    "பண்ணுங்க",
    "பண்ணுங்கள்",
    "செய்",
    "இப்போ",
    "చెయ్",
    "చెయ్యి",
    "చేయండి",
    "ಮಾಡು",
    "ಮಾಡಿ",
    "ചെയ്യൂ",
    "ചെയ്യുക",
    "করো",
    "করুন",
    "কর",
    "কৰক",
    "કરો",
    "ਕਰੋ",
    "କର",
    "କରନ୍ତୁ",
    "کرو",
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
    let is_any = |of: [&[&str]; 2], word: &str| of.iter().any(|of| of.contains(&word));
    let is_stop = |word: &String| is_any([&STOP, &STOP_IN_INDIA], word);
    let is_around = |word: &String| is_any([&AROUND_STOP, &AROUND_STOP_IN_INDIA], word);
    words.iter().any(is_stop) && words.iter().all(|word| is_stop(word) || is_around(word))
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
    let goes_on = next.is_none_or(|next| AFTER.contains(&next.as_str()));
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

/// Where the name before the first dot begins.
fn begin(words: &[&str]) -> Option<usize> {
    let is_part = |at: usize| {
        let word = words[at].to_lowercase();
        let begins = at == 0 || {
            let before = words[at - 1].to_lowercase();
            let to = before == "to" && !(at > 1 && is(words[at - 2], "go"));
            to || !is_name(&before) || ["and", "then", "please"].contains(&before.as_str())
        };
        is_name(&word)
            && !BEFORE.contains(&word.as_str())
            && !(begins && VERBS.contains(&word.as_str()))
    };
    let parts = (0..words.len()).rev().take_while(|at| is_part(*at));
    let count = parts.count();
    (1..=MOST).contains(&count).then(|| words.len() - count)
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
        for spoken in ["Open open field dot in", "Go to open field dot in."] {
            let Meaning::Visit(address) = understand(&written(spoken), &[]) else {
                panic!("{spoken}")
            };
            assert_eq!(address.host(), "openfield.in");
        }
    }
}
