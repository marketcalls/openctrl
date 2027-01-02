//! What people say in Hindi and Tamil for a picture of the screen. The word for the picture and "take" stand at the end.

use super::library::SAVE;
use super::{OF, command, does, is, pictures, without_endings, without_marks};

const PICTURE: &[&str] = &[
    "picture",
    "photo",
    "pic",
    "image", // Hindi
    "पिक्चर",
    "फोटो",
    "फ़ोटो",
    "तस्वीर",
    "चित्र",
    "tasveer",
    "tasvir", // Tamil
    "படம்",
    "படத்தை",
    "போட்டோ",
    "ஃபோட்டோ",
    "புகைப்படம்",
    "padam",
    "pukaippadam",
];

/// "Take" and "pull", and "give" behind it.
const TAKES: &[&str] = &[
    "लो",
    "ले",
    "लें",
    "लीजिए",
    "लीजिये",
    "खींचो",
    "खींच",
    "खींचिए",
    "खिंचो",
    "निकालो",
    "निकाल",
    "lo",
    "le",
    "lijiye",
    "kheecho",
    "khincho",
    "khicho",
    "nikalo",
    "எடு",
    "எடுங்க",
    "எடுங்கள்",
    "எடுக்கவும்",
    "பிடி",
    "edu",
    "edunga",
    "eduthu",
    "எடுத்து",
    "எடுத்துட்டு",
    "எடுத்துக்கோ",
    "எடுத்துக்கோங்க",
    "எடுத்துடு",
    "எடுத்திடு",
    "लेकर",
    "lekar",
    "கொடு",
    "குடு",
    "kodu",
    "kudu",
];

const COPY: &[&str] = &["copy", "कॉपी", "காப்பி", "நகல்"];
const TEXT: &[&str] = &[
    "text",
    "words",
    "टेक्स्ट",
    "शब्द",
    "लिखा",
    "டெக்ஸ்ட்",
    "டெக்ஸ்டை",
    "எழுத்து",
    "எழுத்தை",
    "வார்த்தைகளை",
];

/// Each with the English word for it. An empty one says nothing.
const WORDS: &[(&str, &[&str])] = &[
    (
        "this",
        &[
            "इस",
            "इसका",
            "इसकी",
            "यह",
            "ये",
            "is",
            "yeh",
            "iss",
            "இந்த",
            "இதை",
            "இது",
            "indha",
            "intha",
            "idha",
        ],
    ),
    (
        "window",
        &[
            "विंडो",
            "विन्डो",
            "खिड़की",
            "விண்டோ",
            "விண்டோவை",
            "விண்டோவ",
            "ஜன்னலை",
            "சாளரத்தை",
        ],
    ),
    (
        "whole",
        &[
            "पूरी",
            "पूरे",
            "पूरा",
            "सारी",
            "सारे",
            "poori",
            "puri",
            "poore",
            "pure",
            "poora",
            "pura",
            "முழு",
            "முழுசா",
            "முழுவதும்",
            "முழுவதையும்",
            "முழுமையாக",
            "muzhu",
            "mulu",
            "muzhusa",
        ],
    ),
    (
        "screen",
        &[
            "स्क्रीन",
            "ஸ்கிரீன்",
            "ஸ்கிரீனை",
            "ஸ்க்ரீன்",
            "ஸ்க்ரீனை",
            "திரை",
            "திரையை",
            "thirai",
            "thiraiyai",
        ],
    ),
    (
        "page",
        &[
            "पेज",
            "पन्ने",
            "पन्ना",
            "panna",
            "பக்கம்",
            "பக்கத்தை",
            "பேஜ்",
            "பேஜை",
            "pakkam",
            "pakkathai",
        ],
    ),
    (
        "area",
        &[
            "हिस्से",
            "हिस्सा",
            "भाग",
            "एरिया",
            "जगह",
            "hisse",
            "hissa",
            "பகுதி",
            "பகுதியை",
            "பகுதியில்",
            "இடத்தை",
            "ஏரியா",
            "ஏரியாவை",
            "paguthi",
            "pakuthi",
            "paguthiyai",
        ],
    ),
    ("button", &["बटन", "பட்டன்", "பட்டனை", "பொத்தான்", "பொத்தானை"]),
    ("a", &["एक", "ek", "ஒரு", "oru"]),
    (
        "pointer",
        &["पॉइंटर", "पॉइन्टर", "कर्सर", "பாயிண்டர்", "கர்சர்", "pointerudan"],
    ),
    ("mouse", &["माउस", "மவுஸ்"]),
    (
        "with",
        &[
            "साथ",
            "saath",
            "sath",
            "உடன்",
            "ஓட",
            "ஓடு",
            "சேர்த்து",
            "udan",
            "oda",
            "serthu",
        ],
    ),
    (
        "without",
        &["बिना", "बगैर", "bina", "இல்லாமல்", "இல்லாம", "illama", "illamal"],
    ),
    (
        "",
        &[
            "के",
            "की",
            "का",
            "को",
            "में",
            "से",
            "ke",
            "ki",
            "ka",
            "ko",
            "mein",
            "me",
            "वाला",
            "वाले",
            "ஐ",
            "ஐயும்",
            "யை",
            "யும்",
            "உள்ள",
            "இருக்கிற",
            "இருக்கும்",
            "இல்",
            "ல",
            "ulla",
            "la",
            "ai",
            "ஒன்னு",
        ],
    ),
];

const SECOND: &[&str] = &[
    "second",
    "seconds",
    "सेकंड",
    "सेकेंड",
    "सेकंद",
    "நொடி",
    "நொடியில்",
    "நொடிகளில்",
    "நொடிகள்",
    "செகண்ட்",
    "செகண்ட்ல",
    "விநாடி",
    "விநாடியில்",
    "nodi",
    "nodiyil",
];
/// "In" and "after", behind the seconds.
const AFTER: &[&str] = &[
    "में",
    "बाद",
    "के",
    "रुककर",
    "mein",
    "me",
    "baad",
    "ke",
    "கழித்து",
    "அப்புறம்",
    "பிறகு",
    "இல்",
    "ல",
    "kazhichu",
    "kalichu",
    "la",
];

/// The numbers that people wait for.
const NUMBERS: &[(u32, &[&str])] = &[
    (2, &["two", "दो", "do", "இரண்டு", "ரெண்டு", "rendu"]),
    (3, &["three", "तीन", "teen", "மூன்று", "மூணு", "moonu"]),
    (4, &["four", "चार", "chaar", "char", "நான்கு", "நாலு", "naalu"]),
    (
        5,
        &[
            "five",
            "पाँच",
            "पांच",
            "paanch",
            "panch",
            "ஐந்து",
            "அஞ்சு",
            "anju",
            "ainthu",
        ],
    ),
    (10, &["ten", "दस", "das", "பத்து", "pathu", "paththu"]),
    (15, &["fifteen", "पंद्रह", "पन्द्रह", "பதினைந்து"]),
    (20, &["twenty", "बीस", "bees", "இருபது"]),
    (30, &["thirty", "तीस", "tees", "முப்பது"]),
];

/// The same sentence in English, if it asks for a picture or for the text in one. "Take a picture of this window" for "इस window
/// की photo लो".
pub fn in_english(text: &str) -> Option<String> {
    // "Window-ஐ" and "screenஐ" are two words.
    let text = without_endings(&text.replace('-', " "));
    let words = command(&text);
    let (seconds, words) = without_seconds(&words);
    let (words, then) = without_then(words);
    let (thing, verb) = asked_for(words)?;
    let mut said: Vec<&str> = Vec::new();
    for word in thing {
        match named(word).or_else(|| named(word.strip_suffix("யும்")?)) {
            Some(("", _)) => {}
            Some((english, _)) => said.push(english),
            // "Of" is an ending here, and in English the words in between say it.
            None if is(OF, word) => {}
            None => said.push(word),
        }
    }
    // "ஒரு படம்" and "एक फोटो": it stands before the word for the picture.
    said.pop_if(|last| *last == "a");
    let with_pointer = take_out(&mut said, &["pointer", "with"])
        | take_out(&mut said, &["mouse", "with"])
        | take_out(&mut said, &["mouse", "pointer", "with"]);
    // "बिना pointer के" and "pointer के बिना". A picture has none unless somebody wants it.
    let _ = take_out(&mut said, &["without", "pointer"])
        || take_out(&mut said, &["without", "mouse"])
        || take_out(&mut said, &["pointer", "without"])
        || take_out(&mut said, &["mouse", "without"]);
    // "This page whole" and "this whole page" are the same.
    if let Some(at) = said.iter().position(|it| *it == "whole") {
        let whole = said.remove(at);
        let begin = said.iter().take_while(|it| matches!(**it, "this" | "a"));
        said.insert(begin.count(), whole);
    }
    let thing = match &said[..] {
        [] => String::new(),
        said => format!(" {} {}", verb.before, said.join(" ")),
    };
    if thing.is_empty() && verb.needs_a_thing {
        return None;
    }
    let pointer = if with_pointer { " with pointer" } else { "" };
    let wait = seconds.map_or(String::new(), |it| format!(" in {it} seconds"));
    Some(format!("{}{thing}{pointer}{wait}{then}", verb.english))
}

fn named(word: &str) -> Option<&'static (&'static str, &'static [&'static str])> {
    WORDS.iter().find(|(_, of)| is(of, word))
}

/// "படம் எடுத்து சேவ் பண்ணு" and "फोटो लेकर कॉपी करो": the words before that, and what happens with the picture.
fn without_then<'a, 'b>(words: &'b [&'a str]) -> (&'b [&'a str], &'static str) {
    let end = words.iter().rposition(|word| !does(word));
    let Some((verb, before)) = end.and_then(|end| words[..=end].split_last()) else {
        return (words, "");
    };
    let before = match before {
        [before @ .., and] if pictures::is_and(and) => before,
        before => before,
    };
    let is_taken = before.iter().rfind(|word| !does(word));
    match is_taken.is_some_and(|word| is(TAKES, word)) {
        true if is(SAVE, verb) => (before, " and save it"),
        true if is(COPY, verb) => (before, " and copy it"),
        _ => (words, ""),
    }
}

struct Verb {
    english: &'static str,
    /// Between it and the thing.
    before: &'static str,
    needs_a_thing: bool,
}

/// What stands before the words at the end that say what to do. Nothing if there is any other word among them, such as "not".
fn asked_for<'a, 'b>(words: &'b [&'a str]) -> Option<(&'b [&'a str], Verb)> {
    let picture = words.iter().rposition(|word| is(PICTURE, word));
    if let Some(at) = picture
        && let verbs = &words[at + 1..]
        && verbs.iter().any(|word| is(TAKES, word))
        && verbs.iter().all(|word| is(TAKES, word) || does(word))
    {
        let verb = Verb {
            english: "take a picture",
            before: "of",
            needs_a_thing: false,
        };
        return Some((&words[..at], verb));
    }
    let at = words.iter().rposition(|word| is(COPY, word))?;
    let does_it = !words[at + 1..].is_empty() && words[at + 1..].iter().all(|word| does(word));
    let end = words[..at].iter().rposition(|word| is(TEXT, word))?;
    let between = &words[end + 1..at];
    let is_small = |word: &&str| WORDS[WORDS.len() - 1].1.contains(word);
    let verb = Verb {
        english: "copy text",
        before: "in",
        needs_a_thing: true,
    };
    (does_it && between.iter().all(is_small)).then_some((&words[..end], verb))
}

/// The seconds to wait, if the sentence begins with them.
fn without_seconds<'a, 'b>(words: &'b [&'a str]) -> (Option<u32>, &'b [&'a str]) {
    if let [count, second, after, rest @ ..] = words
        && is(SECOND, second)
        && let Some(count) = number(count)
    {
        let rest = if is(AFTER, after) { rest } else { &words[2..] };
        let more = rest.iter().take_while(|word| is(AFTER, word)).count();
        return (Some(count), &rest[more..]);
    }
    (None, words)
}

pub(crate) fn number(word: &str) -> Option<u32> {
    let word = without_marks(word);
    let known = NUMBERS.iter().find(|(_, words)| is(words, word));
    // Every Indian script has its own digits, and people write Latin ones.
    known
        .map(|(number, _)| *number)
        .or_else(|| word.parse().ok())
}

fn take_out(words: &mut Vec<&str>, part: &[&str]) -> bool {
    let at = words.windows(part.len()).position(|it| it == part);
    if let Some(at) = at {
        words.drain(at..at + part.len());
    }
    at.is_some()
}
