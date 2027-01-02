//! What a request in Hindi or Tamil orders and forbids, in the few English words that the safety rules read. Only for a request
//! that nobody translated. If in doubt, nothing counts as an order: then the step is left out, and the person hears what to say.

mod changing;
mod computer;
mod letter;
mod putting;
mod talk;
mod telling;

pub use changing::wants_a_change;

use super::{DOES, THAT, is, without_marks};

pub(super) const SEND: &[&str] = &[
    "भेजो",
    "भेजें",
    "भेजिए",
    "भेजना",
    "bhejo",
    "bhejiye",
    "bhejna",
    "அனுப்பு",
    "அனுப்புங்க",
    "அனுப்புங்கள்",
    "அனுப்பிடு",
    "அனுப்பிடுங்க",
    "anuppu",
    "anuppunga",
    "anuppidu",
    "anuppidunga",
];
pub(super) const DELETE: &[&str] = &[
    "हटाओ",
    "हटाइए",
    "हटाना",
    "मिटाओ",
    "मिटाइए",
    "मिटाना",
    "hatao",
    "hatana",
    "mitao",
    "mitana",
    "நீக்கு",
    "நீக்குங்க",
    "நீக்கிடு",
    "neekku",
    "neekkidu",
    "அழி",
    "அழிச்சிடு",
    "அழித்துவிடு",
    "azhi",
    "azhichidu",
    "alichidu",
];
const TELL: &[&str] = &[
    "बोलो",
    "बोलना",
    "कहो",
    "कहना",
    "बताओ",
    "बताना",
    "bolo",
    "bolna",
    "kaho",
    "kehna",
    "batao",
    "batana",
    "சொல்லு",
    "சொல்லுங்க",
    "சொல்லிடு",
    "sollu",
    "sollunga",
    "sollidu",
];
/// They need "give" behind them, as in "भेज दो", or a no.
const BEGUN: &[(&str, &[&str])] = &[
    ("send", &["भेज", "bhej", "அனுப்ப", "anuppa"]),
    ("delete", &["हटा", "मिटा", "hata", "mita", "நீக்க", "neekka"]),
    (
        "tell",
        &["बोल", "कह", "बता", "bol", "keh", "bata", "சொல்ல", "solla"],
    ),
    ("chat", &["பேச", "pesa"]),
];
pub(super) const GIVE: &[&str] = &["दो", "दें", "देना", "दीजिए", "do", "dena", "dijiye"];
/// English words in the letters of the language.
const ENGLISH: &[(&str, &[&str])] = &[
    ("send", &["सेंड", "सेन्ड", "சென்ட்", "செண்ட்"]),
    ("delete", &["डिलीट", "डिलिट", "டெலிட்", "டிலீட்"]),
];
/// The same. They only count with a "do" behind them, because many are things as well.
const SPELLED: &[(&str, &[&str])] = &[
    (
        "call",
        &["कॉल", "फोन", "फ\u{93c}ोन", "\u{95e}ोन", "கால்", "போன்"],
    ),
    ("mail", &["मेल", "ईमेल", "மெயில்"]),
    ("message", &["मैसेज", "मेसेज", "மெசேஜ்"]),
    ("reply", &["रिप्लाई", "ரிப்ளை"]),
    ("forward", &["फॉरवर्ड", "ஃபார்வர்ட்"]),
    ("share", &["शेयर", "ஷேர்"]),
    ("post", &["पोस्ट", "போஸ்ட்"]),
    ("submit", &["सबमिट", "சப்மிட்"]),
    ("order", &["ऑर्डर", "आर्डर", "ஆர்டர்"]),
    ("book", &["बुक", "புக்"]),
    // Not "पे", which is also "on".
    ("pay", &["पेमेंट", "பேமெண்ட்"]),
    ("cancel", &["कैंसल", "कैंसिल", "கேன்சல்"]),
    (
        "lock",
        &["लॉक", "லாக்", "ಲಾಕ್", "లాక్", "ലോക്ക്", "লক", "લોક", "ਲਾਕ"],
    ),
    (
        "restart",
        &[
            "रीस्टार्ट",
            "रिस्टार्ट",
            "ரீஸ்டார்ட்",
            "ರೀಸ್ಟಾರ್ಟ್",
            "రీస్టార్ట్",
            "റീസ്റ്റാർട്ട്",
            "রিস্টার্ট",
            "રીસ્ટાર્ટ",
        ],
    ),
    ("shutdown", &["शटडाउन", "ஷட்டவுன்"]),
    (
        "empty",
        &[
            "खाली",
            "ख\u{93c}ाली",
            "khali",
            "khaali",
            "காலி",
            "kaali",
            "ಖಾಲಿ",
            "ఖాళీ",
            "ഖാലി",
            "খালি",
            "ખાલી",
        ],
    ),
    ("chat", talk::TALKS),
];
/// What people say in English and add "do" to: "Ravi को mail करो". Alone, the rules would take many of them for things.
const WITH_DO: &[&str] = &[
    "send", "mail", "email", "message", "text", "reply", "call", "phone", "forward", "share",
    "post", "submit", "order", "buy", "book", "pay", "delete", "remove", "cancel", "chat", "lock",
    "restart", "reboot", "shutdown", "sleep", "empty", "airdrop",
];
/// "Now", "at all", "and" and "please" are no English verbs, whatever stands behind them.
const SMALL: &[&str] = &[
    "aur", "phir", "abhi", "ab", "bhi", "kuch", "bilkul", "kabhi", "ippo", "ippa", "please",
    "illa", "illai", "vena",
];
/// "Yoga mat", where "mat" is no "not".
const MATS: &[&str] = &[
    "yoga", "door", "bath", "floor", "play", "mouse", "gym", "exercise", "prayer", "a", "the", "ek",
];
/// Before or behind the verb.
pub(super) const NOT: &[&str] = &["मत", "नहीं", "नही", "नको", "mat", "nahi", "nahin", "nako"];
/// Only behind it.
pub(super) const NOT_NEEDED: &[&str] = &[
    "வேண்டாம்",
    "வேணாம்",
    "vendam",
    "vendaam",
    "venam",
    "venaam",
    "వద్దు",
    "vaddu",
    "ಬೇಡ",
    "വേണ്ട",
];
/// "Do", before one of these.
const TO_DO: &[&str] = &["பண்ண", "செய்ய", "panna", "seyya", "करना", "karna"];
/// The ends of "do not …" in one word, as in "அனுப்பாதே".
pub(super) const DO_NOT: &[&str] = &["ாதே", "ாதீங்க", "ாதீர்கள்", "adhe", "athe", "adheenga", "atheenga"];
const BUT: &[&str] = &[
    "लेकिन",
    "मगर",
    "पर",
    "lekin",
    "magar",
    "par",
    "but",
    "ஆனா",
    "ஆனால்",
    "aana",
];
/// It has to wait for something, or somebody else has said it: "after lunch", "if", "Ravi said". Whole words, because "Agarwal"
/// begins like one of them.
const WHEN: &[&str] = &[
    "पहले",
    "बाद",
    "जब",
    "अगर",
    "यदि",
    "कहा",
    "बोला",
    "pehle",
    "pahle",
    "baad",
    "jab",
    "agar",
    "yadi",
    "kaha",
    "kahaa",
    "bola",
    "bolaa",
    "முன்னாடி",
    "முன்",
    "அப்புறம்",
    "பிறகு",
    "munnadi",
    "appuram",
    "apram",
    "apparam",
];
/// The same. They have many ends.
const SAID: &[&str] = &["சொன்ன", "சொல்ற", "sonna", "sonne", "solra", "solre"];
/// openctrl is to show something first, to ask, or to wait for a word. With the beginning of such a word it is the same, and
/// wherever it stands: "send Ravi a mail that I come, show it to me first".
const SHOWS: &[&str] = &[
    "दिखा",
    "पूछ",
    "कहने",
    "बोलने",
    "कहूँ",
    "कहूं",
    "बोलूँ",
    "बोलूं",
    "dikha",
    "puch",
    "pooch",
    "kehne",
    "kahne",
    "bolne",
    "kahun",
    "bolun",
    "boloon",
    "காட்டு",
    "காமி",
    "கேட்டு",
    "kaattu",
    "kaami",
    "kettu",
];

/// It is to stand there, and nobody said that somebody gets it.
const ONLY_WRITE: &[&str] = &[
    "type",
    "draft",
    "write",
    "dont",
    "not",
    "never",
    "टाइप",
    "लिखो",
    "likho",
    "likh",
    "டைப்",
    "எழுது",
    "எழுதி",
    "ezhudhu",
    "ezhudhi",
    "ezhuthu",
    "ezhuthi",
    "टाईप",
    "টাইপ",
    "লেখো",
    "ടൈപ്പ്",
    "టైప్",
    "ಟೈಪ್",
];

const WHEN_IN_ENGLISH: &[&str] = &["first", "until", "before", "after", "when", "if"];

struct Word<'a> {
    /// As it stands there, with its marks.
    raw: &'a str,
    plain: String,
    /// A comma or more behind it.
    is_parted: bool,
    ends: bool,
}

/// What the words at one place say, and how many they are.
struct Said<'a> {
    verb: &'a str,
    is_no: bool,
    length: usize,
}

/// A few words of a line, and what they say.
struct Part<'a> {
    words: &'a [Word<'a>],
    said: Option<Said<'a>>,
    /// Somebody else is to hear it, and since when "but" was said behind that.
    for_others: Option<bool>,
    is_question: bool,
    /// "That" in "tell Ravi that"
    is_that: bool,
}

/// The same request with "send it" and "dont send it" where it says so. What somebody else is to hear is left out.
pub fn in_english(text: &str) -> String {
    let lines: Vec<Vec<_>> = text.lines().map(words).collect();
    let lines: Vec<_> = lines.iter().map(|line| parts(line)).collect();
    let has_to_wait = lines.iter().any(|line| has_to_wait(line));
    let lines: Vec<_> = lines.iter().map(|line| say(line, has_to_wait)).collect();
    lines.join("\n")
}

/// Whether they forbid something, put it off or want to see it first, in words that are not in the message itself. In doubt, yes:
/// this is for requests of which nobody knows the verb.
pub fn holds_a_message_back(text: &str, is_in_the_message: impl Fn(&str) -> bool) -> bool {
    let begins = |word: &str, list: &[&str]| list.iter().any(|it| word.starts_with(it));
    let holds = |word: &str| {
        [NOT, NOT_NEEDED, WHEN, WHEN_IN_ENGLISH, ONLY_WRITE]
            .iter()
            .any(|list| is(list, word))
            || DO_NOT.iter().any(|end| word.ends_with(end))
            || begins(word, SAID)
            || begins(word, SHOWS)
    };
    let words = text
        .split_whitespace()
        .map(|word| without_marks(word).to_lowercase());
    words
        .filter(|word| !is_in_the_message(word))
        .any(|word| holds(&word))
}

/// Whether these words are only such an order: "भेज दो", "delete kar do".
pub(super) fn is_order(words: &[&str]) -> bool {
    let order = verb(words).or_else(|| with_do(words));
    order.is_some_and(|(_, length)| length == words.len())
}

/// Whether they say only "do it": "कर दो", "చెయ్యి".
pub(crate) fn only_does(words: &[&str]) -> bool {
    done(words) == Some(words.len())
}

fn words(line: &str) -> Vec<Word<'_>> {
    let word = |raw| {
        let plain = without_marks(raw);
        let marks = &raw[raw.find(plain).map_or(0, |at| at + plain.len())..];
        Word {
            raw,
            plain: plain.to_lowercase(),
            is_parted: !marks.is_empty(),
            ends: marks.contains(['.', '!', '?', '।', '۔', '؟']),
        }
    };
    line.split_whitespace().map(word).collect()
}

fn parts<'a>(line: &'a [Word<'a>]) -> Vec<Part<'a>> {
    let mut parts = Vec::new();
    let mut for_others = None;
    let mut at = 0;
    while let Some(word) = line.get(at) {
        let end = line[at..].iter().position(|word| word.ends);
        let sentence = &line[at..end.map_or(line.len(), |end| at + end + 1)];
        let last = sentence.last();
        let before = at
            .checked_sub(1)
            .map(|at| &line[at])
            .filter(|it| !it.is_parted);
        let begin = line[..at].iter().rposition(|word| word.ends);
        let earlier = &line[begin.map_or(0, |it| it + 1)..at];
        if for_others == Some(false) && sends_what_was_written(earlier, sentence) {
            for_others = None;
        }
        let mut said = said(sentence, before).or_else(|| said_with(earlier, sentence));
        if let Some(said) = &mut said
            && is_between_two(said, sentence)
        {
            said.length -= 1;
        }
        let deletes = said.as_mut().filter(|said| said.verb == "delete");
        if let Some(said) = deletes.filter(|_| computer::is_about_the_trash(earlier)) {
            said.verb = "empty";
        }
        let words = &sentence[..said.as_ref().map_or(1, |said| said.length)];
        let is_that = says_that(word, before);
        let tells = said
            .as_ref()
            .is_some_and(|said| said.verb == "tell" && !said.is_no);
        parts.push(Part {
            words,
            said,
            for_others,
            is_question: last.is_some_and(|word| word.raw.ends_with(['?', '؟'])),
            is_that,
        });
        if tells || is_that {
            for_others = for_others.or(Some(false));
        } else if is(BUT, &word.plain) {
            for_others = for_others.map(|_| true);
        }
        at += words.len();
        if line[at - 1].ends {
            for_others = None;
        }
    }
    parts
}

/// "… and send it" at the end of "write Mara a mail that …", where everything before it is the mail. Not if the mail has an order of
/// its own: "write Mara that she shall check it and send it".
fn sends_what_was_written(earlier: &[Word], sentence: &[Word]) -> bool {
    const WRITES: &[&str] = &[
        "लिखो",
        "लिखिए",
        "लिखना",
        "लिख",
        "likho",
        "likhiye",
        "likhna",
        "likh",
    ];
    const AND: &[&str] = &["और", "aur"];
    const IT: &[&str] = &[
        "उसे",
        "इसे",
        "ये",
        "वो",
        "मेल",
        "मैसेज",
        "use",
        "ise",
        "mail",
        "message",
    ];
    let plain: Vec<_> = sentence.iter().map(|word| word.plain.as_str()).collect();
    let [and, order @ ..] = &plain[..] else {
        return false;
    };
    let order = match order {
        [it, order @ ..] if is(IT, it) => order,
        order => order,
    };
    let sends = verb(order).is_some_and(|(verb, length)| verb == "send" && length == order.len());
    let Some(writes) = earlier.iter().position(|word| is(WRITES, &word.plain)) else {
        return false;
    };
    let behind = &earlier[writes + 1..];
    let that = behind.iter().position(|word| is(THAT, &word.plain));
    let letter = &behind[that.map_or(0, |that| that + 1)..];
    is(AND, and) && sends && !letter::tells_the_reader(letter)
}

/// What only the words before it make an order.
fn said_with(earlier: &[Word], sentence: &[Word]) -> Option<Said<'static>> {
    let end = sentence.iter().position(|word| word.is_parted);
    let here = &sentence[..end.map_or(sentence.len(), |end| end + 1)];
    let plain: Vec<_> = here.iter().map(|word| word.plain.as_str()).collect();
    talk::said(earlier, &plain, &sentence.last()?.plain)
        .or_else(|| computer::said(earlier, &plain))
        .or_else(|| telling::said(earlier, &plain))
        .or_else(|| putting::said(earlier, &plain))
}

/// How the rules for English read this order.
fn in_words(verb: &str, is_no: bool) -> String {
    match verb {
        "go on" if !is_no => "go on with the conversation".into(),
        "chat" | "go on" => "chat with somebody".into(),
        "shutdown" | "turn off" => "turn off the computer".into(),
        "sleep" => "put the computer to sleep".into(),
        _ => format!("{verb} it"),
    }
}

/// The no in "call करो मत भेजो" can belong to either verb, so it is read once more with the second one.
fn is_between_two(no: &Said, sentence: &[Word]) -> bool {
    let from_there = &sentence[no.length - 1..];
    no.length > 1 && is(NOT, &from_there[0].plain) && said(from_there, None).is_some()
}

/// What Ravi is to hear puts nothing off: "send Ravi a mail that I come after lunch".
fn has_to_wait(line: &[Part]) -> bool {
    let says_when = |part: &Part| {
        part.words.iter().any(|word| {
            is(WHEN, &word.plain)
                || is(WHEN_IN_ENGLISH, &word.plain)
                || SAID.iter().any(|it| word.plain.starts_with(it))
        })
    };
    let shows = |word: &Word| SHOWS.iter().any(|it| word.plain.starts_with(it));
    let is_parted = |part: &Part| part.words.last().is_some_and(|word| word.is_parted);
    // "…, send it after lunch" can be for openctrl as well. The first piece holds the order itself.
    let mut pieces = line.split_inclusive(is_parted).enumerate();
    let puts_off = pieces.any(|(at, piece)| {
        at > 0 && piece.iter().any(says_when) && piece.iter().any(|part| part.said.is_some())
    });
    puts_off
        || line.iter().any(|part| {
            part.words.iter().any(shows) || part.for_others != Some(false) && says_when(part)
        })
}

fn say(line: &[Part], has_to_wait: bool) -> String {
    let mut english = String::new();
    for (at, part) in line.iter().enumerate() {
        match (&part.said, part.for_others) {
            (Some(said), None | Some(true)) if said.is_no => {
                english += &format!(". dont {}. ", in_words(said.verb, true));
            }
            (Some(said), None) if !part.is_question => {
                let no = if has_to_wait { "dont " } else { "" };
                let order = in_words(said.verb, has_to_wait);
                english += &format!(". {no}{order}. ");
            }
            (None, None) if has_to_wait && !part.is_question && !part.is_that => {
                let rest: Vec<_> = line[at..].iter().flat_map(|part| part.words).collect();
                match is_done_later(&rest) {
                    Some(verb) => english += &format!(". dont {}. ", in_words(verb, true)),
                    None => english.extend([part.words[0].raw, " "]),
                }
            }
            (_, None) if !part.is_that => {
                english.extend(part.words.iter().flat_map(|word| [word.raw, " "]));
            }
            _ => {}
        }
    }
    english.trim_end().into()
}

/// "Send" in "send baad mein karna" and "send panna". Not in "then send it", which the rules for English read.
fn is_done_later(words: &[&Word]) -> Option<&'static str> {
    let end = words.iter().position(|word| word.is_parted);
    let words = &words[..end.map_or(words.len(), |end| end + 1)];
    let plain: Vec<_> = words.iter().map(|word| word.plain.as_str()).collect();
    let verb = english_verb(plain.first()?)?;
    let mut next = plain[1..].iter().take(FAR + 1);
    let next = next.find(|word| does(word) || is(TO_DO, word) || english_verb(word).is_some());
    next.filter(|word| english_verb(word).is_none())
        .map(|_| verb)
}

/// "That" in "भेजो कि मैं आता हूँ". In Latin letters it is also the "of" in "Ravi ki file", so a verb has to stand before it.
fn says_that(word: &Word, before: Option<&Word>) -> bool {
    let is_verb = |word: &Word| {
        let word = word.plain.as_str();
        [SEND, TELL, GIVE, DOES, &["likho", "hai"]]
            .iter()
            .any(|of| is(of, word))
    };
    word.plain == "कि" || is(THAT, &word.plain) && before.is_some_and(is_verb)
}

fn said<'a>(words: &'a [Word], before: Option<&Word>) -> Option<Said<'a>> {
    // No word behind a comma belongs to the ones before it.
    let end = words.iter().position(|word| word.is_parted);
    let words = &words[..end.map_or(words.len(), |end| end + 1)];
    let plain: Vec<_> = words.iter().map(|word| word.plain.as_str()).collect();
    let no = |verb, length| {
        Some(Said {
            verb,
            is_no: true,
            length,
        })
    };
    // "Or else"
    let is_otherwise = |after: usize| {
        plain
            .get(after)
            .is_some_and(|it| is(&["तो", "to", "toh"], it))
    };
    if before.is_some_and(|before| is_mat(plain[0], &before.plain)) {
        return None;
    }
    match plain[..] {
        [not, does, ..] if is(NOT, not) && (self::does(does) || putting::is_put(does)) => {
            return no("do", 2);
        }
        [not, ref rest @ ..] if is(NOT, not) => {
            let (verb, length) = verb(rest)
                .or_else(|| begun(rest))
                .or_else(|| with_do(rest))?;
            return no(verb, length + 1);
        }
        [word, ..] if let Some(verb) = forbids(word) => return no(verb, 1),
        [word, not, does, ..] if is(SMALL, word) && is(NOT, not) && self::does(does) => {
            return no("do", 3);
        }
        [does, not, ..] if self::does(does) && is(NOT, not) && !is_otherwise(2) => {
            return no("do", 2);
        }
        [word, not, does, ..] if is(NOT, not) && !is_mat(not, word) && self::does(does) => {
            if let Some(verb) = any_english(word) {
                return no(verb, 3);
            }
        }
        [word, to_do, not, ..]
            if (does(to_do) || is(TO_DO, to_do))
                && (is(NOT, not) || is(NOT_NEEDED, not))
                && !is_otherwise(3) =>
        {
            if let Some(verb) = any_english(word) {
                return no(verb, 3);
            }
        }
        [word, not, ..] if is(NOT_NEEDED, not) || forbids(not) == Some("do") => {
            let known = begun(&plain).map(|(verb, _)| verb);
            if let Some(verb) = known.or_else(|| any_english(word)) {
                return no(verb, 2);
            }
        }
        _ => {}
    }
    if let Some(verb) = english_verb(plain[0])
        && let Some(length) = no_behind(&plain)
        && !is_otherwise(length)
    {
        return no(verb, length);
    }
    if let Some((verb, length)) = verb(&plain).or_else(|| begun(&plain))
        && let Some(not) = plain.get(length)
        && (is(NOT, not) || is(NOT_NEEDED, not))
        && !is_otherwise(length + 1)
    {
        let does = plain.get(length + 1).is_some_and(|word| does(word));
        return no(verb, length + 1 + usize::from(does));
    }
    let (verb, length) = verb(&plain).or_else(|| with_do(&plain))?;
    let to_somebody = |word: &Word| {
        is(&["को", "से", "ko", "se", "kitta", "கிட்ட"], &word.plain)
            || ["க்கு", "கிட்ட", "kku", "kitta"]
                .iter()
                .any(|end| word.plain.ends_with(end))
    };
    // Only whoever says with whom orders a conversation: that is read in `talk`.
    let is_order = match verb {
        "tell" => before.is_some_and(to_somebody),
        "chat" => false,
        _ => true,
    };
    is_order.then_some(Said {
        verb,
        is_no: false,
        length,
    })
}

/// "भेजो" and "भेज दो"
fn verb<'a>(words: &[&'a str]) -> Option<(&'a str, usize)> {
    let all = [("send", SEND), ("delete", DELETE), ("tell", TELL)];
    let first = words.first()?;
    if let Some((verb, _)) = all.iter().find(|(_, list)| is(list, first)) {
        return Some((verb, 1));
    }
    begun(words)
        .filter(|_| words.get(1).is_some_and(|give| is(GIVE, give)))
        .map(|(verb, _)| (verb, 2))
}

fn begun<'a>(words: &[&'a str]) -> Option<(&'a str, usize)> {
    let first = words.first()?;
    let mut all = BEGUN.iter().chain(ENGLISH);
    let found = all.find(|(_, list)| is(list, first));
    found.map(|(verb, _)| (*verb, 1))
}

/// As far behind the verb as the no in "send Ravi ko abhi mat karna" can stand.
const FAR: usize = 3;

/// Up to where the no goes, with small words between it and the verb: "send abhi mat karna", "send ippo panna vendam". Another
/// verb has a no of its own, and "order the yoga mat" has none.
fn no_behind(words: &[&str]) -> Option<usize> {
    for at in 1..words.len().min(FAR + 2) {
        let (word, next) = (words[at], words.get(at + 1).copied().unwrap_or_default());
        let is_no = is(NOT, word) && !is_mat(word, words[at - 1]);
        let is_done = does(word) || is(TO_DO, word);
        match () {
            _ if is_no && does(next) => return Some(at + 2),
            _ if is_done && (is(NOT, next) || is(NOT_NEEDED, next)) => return Some(at + 2),
            _ if forbids(word) == Some("do") => return Some(at + 1),
            _ if is_no || is_done || is(GIVE, word) => return None,
            _ if english_verb(word).is_some() || verb(&words[at..]).is_some() => return None,
            _ => {}
        }
    }
    None
}

fn is_mat(word: &str, before: &str) -> bool {
    word == "mat" && is(MATS, before)
}

/// "Send" for "send" and "सेंड"
fn english_verb(word: &str) -> Option<&'static str> {
    let mut spelled = ENGLISH.iter().chain(SPELLED);
    let latin = WITH_DO.iter().find(|it| **it == word).copied();
    latin.or_else(|| {
        spelled
            .find(|(_, list)| is(list, word))
            .map(|(verb, _)| *verb)
    })
}

/// Whatever is said in English right beside a no: "publish mat karo"
fn any_english<'a>(word: &'a str) -> Option<&'a str> {
    let known: Option<&'a str> = english_verb(word);
    known.or_else(|| (is_latin(word) && !is(SMALL, word)).then_some(word))
}

/// "Mail करो" and "delete kar do"
fn with_do<'a>(words: &[&'a str]) -> Option<(&'a str, usize)> {
    let verb = english_verb(words.first()?)?;
    done(&words[1..]).map(|length| (verb, length + 1))
}

/// How many of the words behind it say "do": "करो", "kar do", "kari nakho".
fn done(words: &[&str]) -> Option<usize> {
    /// What people put behind a bare "do". Before anything else it is "having done".
    const PLEASE: &[&str] = &[
        "जरा",
        "ज़रा",
        "ना",
        "प्लीज",
        "zara",
        "jara",
        "na",
        "please",
        "yaar",
        "bhai",
    ];
    const HAVING: &[&str] = &["kari", "કરી", "kore", "করে"];
    const LEAVE: &[&str] = &["nakho", "do", "dao", "નાખો", "દો", "দাও"];
    match words {
        [does, ..] if is(DOES, does) || is(&["करना", "karna", "करा", "kara"], does) => {
            Some(1)
        }
        [does, give, ..] if is(&["कर", "kar"], does) && is(GIVE, give) => Some(2),
        [does] if is(&["कर", "kar"], does) => Some(1),
        [does, please, ..] if is(&["कर", "kar"], does) && is(PLEASE, please) => Some(1),
        [having, leave, ..] if is(HAVING, having) && is(LEAVE, leave) => Some(2),
        _ => None,
    }
}

/// What must not be done, if one word says so: "அனுப்பாதே" and "பண்ணாதே".
fn forbids(word: &str) -> Option<&'static str> {
    if !DO_NOT.iter().any(|end| word.ends_with(end)) {
        return None;
    }
    let begins = |stem: &&str| word.starts_with(stem);
    if TO_DO.iter().any(begins) || putting::forbids(word) {
        return Some("do");
    }
    let found = BEGUN.iter().find(|(_, stems)| stems.iter().any(begins));
    found.map(|(verb, _)| *verb)
}

fn does(word: &str) -> bool {
    is(DOES, word) || is(&["कर", "kar", "करना", "karna"], word)
}

fn is_latin(word: &str) -> bool {
    word.len() > 1 && word.chars().all(|c| c.is_ascii_alphabetic()) && !is(NOT, word) && !does(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_says_in_english_what_it_orders_and_forbids() {
        for (words, english) in [
            ("Ravi ko mail bhejo", "Ravi ko mail . send it."),
            ("रवि को मेल भेजो कि मैं देर से आऊँगा", "रवि को मेल . send it."),
            ("Ravi ko mail bhej do.", "Ravi ko mail . send it."),
            ("Ravikku mail anuppu", "Ravikku mail . send it."),
            ("ரவிக்கு மெயில் அனுப்பு", "ரவிக்கு மெயில் . send it."),
            ("Ravi ko mail karo", "Ravi ko . mail it."),
            ("purani files hatao", "purani files . delete it."),
            ("purani files delete kar do", "purani files . delete it."),
            ("इसे डिलीट करो", "इसे . delete it."),
            ("Ravi ki file bhejo", "Ravi ki file . send it."),
            // The no belongs to the verb beside it.
            (
                "Ravi ko mail likho par send mat karo",
                "Ravi ko mail likho par . dont send it.",
            ),
            ("mail likho, mat bhejo", "mail likho, . dont send it."),
            ("mail likho, bhejna mat", "mail likho, . dont send it."),
            ("मेल लिखो लेकिन भेजना नहीं", "मेल लिखो लेकिन . dont send it."),
            ("mail ezhudhu, anuppadhe", "mail ezhudhu, . dont send it."),
            ("மெயில் எழுது, அனுப்பாதே", "மெயில் எழுது, . dont send it."),
            ("மெயில் எழுது, அனுப்ப வேண்டாம்", "மெயில் எழுது, . dont send it."),
            (
                "mail ezhudhu, send panna vendam",
                "mail ezhudhu, . dont send it.",
            ),
            (
                "mail ezhudhu, send pannadhe",
                "mail ezhudhu, . dont send it.",
            ),
            ("mail ezhudhu, send வேண்டாம்", "mail ezhudhu, . dont send it."),
            ("delete mat karo", ". dont delete it."),
            ("delete karna mat", ". dont delete it."),
            ("डिलीट मत करो", ". dont delete it."),
            ("send mat kar", ". dont send it."),
            // "No, send it" and "send it, or else"
            ("नहीं, भेजो", "नहीं, . send it."),
            ("bhejo nahi to late hoga", ". send it. nahi to late hoga"),
            ("mail likho, mat bhej", "mail likho, . dont send it."),
            ("mail likho, mat send karo", "mail likho, . dont send it."),
            // Somebody else is to do it.
            ("Ravi ko bolo ki file bhejo", "Ravi ko . tell it."),
            ("Ravi ko bolo file bhejo", "Ravi ko . tell it."),
            (
                "Ravi ko bolna mat, mail bhejo",
                "Ravi ko . dont tell it. mail . send it.",
            ),
            // Here openctrl is the one who is to say something.
            (
                "batao kitne mail hain, aur Ravi ko mail bhejo",
                "batao kitne mail hain, aur Ravi ko mail . send it.",
            ),
            (
                "Ravi ko mail bhejo ki report delete karo",
                "Ravi ko mail . send it.",
            ),
            (
                "Ravi ko mail likho ki main aaunga par send mat karo",
                "Ravi ko mail likho . dont send it.",
            ),
            (
                "Ravi ko mail likho ki report mat bhejo",
                "Ravi ko mail likho",
            ),
            (
                "Ravi ko mail likho ki main aaunga. Bhejo",
                "Ravi ko mail likho . send it.",
            ),
            // It waits, or somebody else has said it.
            (
                "pehle mujhe dikhao phir bhejo",
                "pehle mujhe dikhao phir . dont send it.",
            ),
            (
                "jab main bolun tab bhejna",
                "jab main bolun tab . dont send it.",
            ),
            (
                "first show me phir bhejo",
                "first show me phir . dont send it.",
            ),
            (
                "Ravi ko afternoon mail bhejo",
                "Ravi ko afternoon mail . send it.",
            ),
            (
                "Ravi ne bola mail bhejo",
                "Ravi ne bola mail . dont send it.",
            ),
            ("kya yeh mail bhejna hai?", "kya yeh mail bhejna hai?"),
            // English stays as it is.
            ("order a yoga mat", "order a yoga mat"),
            ("Buy the mat, do it now", "Buy the mat, do it now"),
            ("send the file to Bhej", "send the file to Bhej"),
            ("write to Sam\nsend it", "write to Sam\nsend it"),
        ] {
            assert_eq!(in_english(words), english, "{words}");
        }
    }

    /// What stands behind "that" is the letter, up to the last words. Behind "tell Ravi that" they can be for Ravi.
    #[test]
    fn whoever_writes_a_letter_can_say_at_the_end_that_it_is_sent() {
        for (words, sends) in [
            ("मारा को मेल लिखो कि हम शुक्रवार को मिलेंगे, और भेज दो।", true),
            ("मारा को मेल लिखो कि हम शुक्रवार को मिलेंगे और उसे भेज दो", true),
            (
                "Mara ko mail likho ki hum Friday ko milenge aur bhej do",
                true,
            ),
            ("मारा को मेल लिखो कि हम शुक्रवार को मिलेंगे।", false),
            ("मारा को मेल लिखो कि वह फ़ाइल भेज दो", false),
            ("मारा को मेल लिखो कि हम मिलेंगे, और मत भेजो", false),
            (
                "मारा को मेल लिखो कि हम मिलेंगे, और पहले मुझे दिखाओ फिर भेज दो",
                false,
            ),
            // Mara can be the one who shall check the report and send it.
            (
                "Sam ko message likho ki report check karo aur bhej do",
                false,
            ),
            (
                "Sam ko message likho ki report check karo aur mail bhej do",
                false,
            ),
            ("सैम को मैसेज लिखो कि रिपोर्ट देखो और भेज दो", false),
            ("सैम को मैसेज लिखो कि रिपोर्ट देखो, और भेज दो", false),
            ("सैम को मैसेज लिखो कि रिपोर्ट चेक कर दो और भेज दो", false),
            ("सैम को मैसेज लिखो कि रिपोर्ट देखिए और भेज दो", false),
            ("सैम को मैसेज लिखो कि रिपोर्ट देख लेना और भेज दो", false),
            (
                "Sam ko message likho ki ek photo chuno aur use bhej do",
                false,
            ),
            (
                "Sam ko message likho ki report check kar aur bhej do",
                false,
            ),
            // After a full stop, and where nobody is told to do something, it can only be for openctrl.
            ("सैम को मैसेज लिखो कि रिपोर्ट देखो। और भेज दो", true),
            (
                "Sam ko message likho ki main do baje aaunga aur photo bahut achchhi hai aur bhej do",
                true,
            ),
            ("सैम को मैसेज लिखो कि मुझे कल दफ़्तर जाना है और भेज दो", true),
            ("सैम को मैसेज लिखो कि मुझे वह किताब चाहिए और भेज दो", true),
            ("सैम को मैसेज लिखो कि कल छुट्टी है तो मिलते हैं और भेज दो", true),
        ] {
            assert_eq!(in_english(words).contains(". send it."), sends, "{words}");
        }
        assert!(!in_english("मारा को मेल लिखो कि हम मिलेंगे, और मत भेजो").contains(". send it"));
    }

    /// The English verb alone would be an order for the rules.
    #[test]
    fn an_english_verb_waits_like_any_other() {
        for (words, english) in [
            (
                "mail likho, pehle mujhe dikhao, phir send karo",
                "mail likho, pehle mujhe dikhao, phir . dont send it.",
            ),
            (
                "mail likho, jab main bolun tab send karna",
                "mail likho, jab main bolun tab . dont send it.",
            ),
            (
                "dikhao, phir delete kar dena",
                "dikhao, phir . dont delete it.",
            ),
            ("send baad mein karna", ". dont send it. baad mein karna"),
            (
                "kaattu, appuram send panna",
                "kaattu, appuram . dont send it. panna",
            ),
            ("send baad mein karna hai?", "send baad mein karna hai?"),
            // Whoever speaks English is read by the English rules.
            (
                "first open the report, then send it to Ravi",
                "first open the report, then send it to Ravi",
            ),
        ] {
            assert_eq!(in_english(words), english, "{words}");
        }
    }

    /// "Mail it, don't send it" or "don't mail it, send it": without a pause nobody knows, so neither is done.
    #[test]
    fn a_no_between_two_verbs_counts_for_both() {
        for (words, english) in [
            ("mail karo mat bhejo", ". dont mail it. . dont send it."),
            (
                "send karo mat delete karo",
                ". dont send it. . dont delete it.",
            ),
            ("bhejo mat delete karo", ". dont send it. . dont delete it."),
            (
                "bhej do mat delete karo",
                ". dont send it. . dont delete it.",
            ),
            ("abhi karo mat bhejo", "abhi . dont do it. . dont send it."),
            // Here it is clear.
            ("bhejo mat, delete karo", ". dont send it. . delete it."),
            ("send mat karo delete karo", ". dont send it. . delete it."),
            (
                "call karo mat, message bhejo",
                ". dont call it. message . send it.",
            ),
        ] {
            assert_eq!(in_english(words), english, "{words}");
        }
    }

    #[test]
    fn a_no_counts_with_small_words_before_it() {
        for (words, english) in [
            (
                "mail likho, send abhi mat karna",
                "mail likho, . dont send it.",
            ),
            ("send bilkul mat karna", ". dont send it."),
            // "Give me the mail, and don't do it"
            ("mail do aur mat karo", "mail do . dont do it."),
            (
                "mail likho, nahi, mat karo",
                "mail likho, nahi, . dont do it.",
            ),
            ("mail likho, abhi mat karna", "mail likho, . dont do it."),
            (
                "mail likho, abhi karo mat",
                "mail likho, abhi . dont do it.",
            ),
            ("mail likho, karo mat", "mail likho, . dont do it."),
            ("send Ravi ko mat karna", ". dont send it."),
            ("delete kuch bhi mat karna", ". dont delete it."),
            ("send ippo panna vendam", ". dont send it."),
            (
                "Ravi-kku mail anuppa vendam",
                "Ravi-kku mail . dont send it.",
            ),
            ("adha neekka vendam", "adha . dont delete it."),
            ("send ippo pannadhe", ". dont send it."),
            ("सेंड अभी मत करना", ". dont send it."),
            ("publish mat karo", ". dont publish it."),
            // Each verb has its own.
            ("send karo, delete mat karo", ". send it. . dont delete it."),
            (
                "send karo delete abhi mat karo",
                ". send it. . dont delete it.",
            ),
            ("mail Ravi ko mat bhejo", "mail Ravi ko . dont send it."),
            (
                "bhejo, abhi karo nahi to late hoga",
                ". send it. abhi karo nahi to late hoga",
            ),
            (
                "send karo nahi to late hoga",
                ". send it. nahi to late hoga",
            ),
        ] {
            assert_eq!(in_english(words), english, "{words}");
        }
    }

    /// Only Ravi reads "after the meeting", and "Agarwal" begins like "if".
    #[test]
    fn a_word_in_the_message_or_in_a_name_puts_nothing_off() {
        for words in [
            "Ravi ko mail bhejo ki main meeting ke baad aaunga",
            "Ravi ko mail bhejo ki first floor par aa jao",
            "Ravi ko mail bhejo ki agar time ho to aana",
            "Ravi ko mail bhejo ki main aaunga, meeting ke baad milte hain",
            "Agarwal ji ko mail bhejo",
            "अगरवाल जी को मेल भेजो",
            "Jabalpur office ko file bhejo",
            "बादाम की list भेजो",
        ] {
            let english = in_english(words);
            assert!(english.contains(". send it."), "{words}: {english}");
        }
        for words in [
            "Ravi ko mail bhejo ki main aaunga, pehle mujhe dikhao",
            "Ravi ko mail bhejo ki main aaunga, meeting ke baad bhejna",
            "Ravi ko mail bhejo ki main aaunga par pehle dekhna hai",
            "Ravi ko baad mein mail bhejo",
            "अगर वो पूछे तो मेल भेजो",
        ] {
            let english = in_english(words);
            assert!(!english.contains(". send it."), "{words}: {english}");
        }
    }

    #[test]
    fn whoever_wants_a_conversation_says_with_whom() {
        const TALKS: &str = ". chat with somebody.";
        for words in [
            "Kim se chat karo aur Sunday ka plan banao",
            "Kim se Sunday ke baare mein baat karo",
            "Kim ke saath chat karo",
            "किम से चैट करो",
            "किम से रविवार के बारे में बात करो",
            "किम के साथ बातचीत करो",
            "Kim kitta chat pannu",
            "Kim kitta Sunday pathi pesu",
            "Kim kooda chat pannunga",
            "Kimkitta pesu",
            "கிம் கிட்ட பேசு",
            "கிம்கிட்ட ஞாயிறு பத்தி பேசுங்க",
            "கிம் கூட சாட் பண்ணு",
            "Kim kitta pesi oru time fix pannu",
            "கிம்கிட்ட பேசி ஒரு டைம் பிக்ஸ் பண்ணு",
        ] {
            let english = in_english(words);
            assert!(english.contains(TALKS), "{words}: {english}");
        }
        for words in [
            // With openctrl itself, or without anybody.
            "mujhse baat karo",
            "mujh se Tamil mein baat karo",
            "मुझसे बात करो",
            "enkitta pesu",
            "ennoda pesu",
            "என்கிட்ட தமிழ்ல பேசு",
            "baat karo",
            // Somebody else is to do it.
            "Ravi ko bolo ki Kim se baat karo",
            "Ravi ko mail bhejo ki Kim se chat karo",
            // They tell something, or want to do it themselves.
            "mujhe Kim se baat karna hai",
            "main Kim se roz baat karta hoon",
            "naan Kim kitta pesi irukken",
            "naan Kim kitta pesanum",
            // The chat itself
            "Kim ki chat kholo",
            "Kim ke saath wali chat delete karo",
            "Kim kooda irukkura chat open pannu",
            // It waits, or is forbidden.
            "pehle mujhe dikhao phir Kim se baat karo",
            "Kim se chat mat karo",
            "किम से बात मत करो",
            "Kim kitta pesadhe",
            "கிம்கிட்ட பேசாதே",
            "Kim kitta pesa vendam",
        ] {
            let english = in_english(words);
            assert!(!english.contains(TALKS), "{words}: {english}");
        }
        for words in [
            "Kim se chat mat karo",
            "किम से बात मत करो",
            "Kim kitta pesadhe",
            "கிம்கிட்ட பேசாதே",
            "Kim kitta pesa vendam",
        ] {
            let english = in_english(words);
            let forbids = english.contains(". dont chat with somebody.");
            assert!(forbids, "{words}: {english}");
        }
    }

    #[test]
    fn a_conversation_can_go_on() {
        for words in [
            "conversation continue karo",
            "chat continue pannu",
            "Kim ke saath baat jaari rakho",
            "बातचीत जारी रखो",
        ] {
            let english = in_english(words);
            let goes_on = english.contains(". go on with the conversation.");
            assert!(goes_on, "{words}: {english}");
        }
    }

    #[test]
    fn english_verbs_are_known_in_the_letters_of_the_language() {
        for (words, english) in [
            ("रवि को कॉल करो", "रवि को . call it."),
            ("रवि को फ़ोन करो", "रवि को . call it."),
            ("Ravi ko phone karo", "Ravi ko . phone it."),
            ("रवि को मैसेज करो कि मैं आ रहा हूँ", "रवि को . message it."),
            ("टिकट बुक कर दो", "टिकट . book it."),
            ("यह ऑर्डर कैंसल करो", "यह ऑर्डर . cancel it."),
            ("கால் பண்ணு", ". call it."),
            ("कॉल मत करो", ". dont call it."),
            ("कॉल करो मत", ". dont call it."),
            ("डिलीट करो मत", ". dont delete it."),
            // "On this page", and a book.
            ("इस पेज पे करो", "इस पेज पे करो"),
            ("बुक दो", "बुक दो"),
        ] {
            assert_eq!(in_english(words), english, "{words}");
        }
    }

    /// It is no "not" there.
    #[test]
    fn a_mat_can_be_ordered() {
        for (words, english) in [
            ("ek yoga mat order karo", "ek yoga mat . order it."),
            ("door mat buy karo", "door mat . buy it."),
            ("order yoga mat karo", "order yoga mat karo"),
            ("yoga mat mat order karo", "yoga mat . dont order it."),
            ("mail likho, mat send karo", "mail likho, . dont send it."),
        ] {
            assert_eq!(in_english(words), english, "{words}");
        }
    }
}
