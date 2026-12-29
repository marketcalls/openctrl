//! What a request in Hindi or Tamil orders and forbids, in the few English words that the safety rules read. Only for a request
//! that nobody translated. If in doubt, nothing counts as an order: then the step is left out, and the person hears what to say.

use super::{DOES, THAT, is, without_marks};

const SEND: &[&str] = &[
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
const DELETE: &[&str] = &[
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
];
const GIVE: &[&str] = &["दो", "दें", "देना", "दीजिए", "do", "dena", "dijiye"];
/// English words in the letters of the language.
const ENGLISH: &[(&str, &[&str])] = &[
    ("send", &["सेंड", "सेन्ड", "சென்ட்", "செண்ட்"]),
    ("delete", &["डिलीट", "डिलिट", "டெலிட்", "டிலீட்"]),
];
/// What people say in English and add "do" to: "Ravi को mail करो". Alone, the rules would take many of them for things.
const WITH_DO: &[&str] = &[
    "send", "mail", "email", "message", "text", "reply", "call", "forward", "share", "post",
    "submit", "order", "buy", "book", "pay", "delete", "remove", "cancel",
];
/// Before or behind the verb.
const NOT: &[&str] = &["मत", "नहीं", "नही", "नको", "mat", "nahi", "nahin", "nako"];
/// Only behind it.
const NOT_NEEDED: &[&str] = &[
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
const DO_NOT: &[&str] = &["ாதே", "ாதீங்க", "ாதீர்கள்", "adhe", "athe", "adheenga", "atheenga"];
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
/// It has to wait for something, or somebody else has said it: "first show me", "when I say so", "Ravi said". With the beginning of
/// such a word it is the same.
const WAITS: &[&str] = &[
    "पहले",
    "बाद",
    "जब",
    "अगर",
    "यदि",
    "दिखा",
    "पूछ",
    "कहने",
    "बोलने",
    "कहूँ",
    "कहूं",
    "बोलूँ",
    "बोलूं",
    "कहा",
    "बोला",
    "pehle",
    "pahle",
    "baad",
    "jab",
    "agar",
    "dikha",
    "puch",
    "pooch",
    "kehne",
    "kahne",
    "bolne",
    "kahun",
    "bolun",
    "boloon",
    "kaha",
    "bola",
    "முன்னாடி",
    "முன்",
    "அப்புறம்",
    "பிறகு",
    "காட்டு",
    "காமி",
    "கேட்டு",
    "சொன்ன",
    "சொல்ற",
    "munnadi",
    "appuram",
    "apram",
    "apparam",
    "kaattu",
    "kaami",
    "kettu",
    "sonn",
    "solr",
];

/// The same in English, as whole words: "afternoon" waits for nothing.
const WAITS_IN_ENGLISH: &[&str] = &["first", "until", "before", "after", "when", "if"];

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

/// The same request with "send it" and "dont send it" where it says so. What somebody else is to hear is left out.
pub fn in_english(text: &str) -> String {
    let lines: Vec<Vec<_>> = text.lines().map(words).collect();
    let mut all = lines.iter().flatten();
    let has_to_wait = all.any(|word| {
        let begins = |it: &&str| word.plain.starts_with(it);
        WAITS.iter().any(begins) || is(WAITS_IN_ENGLISH, &word.plain)
    });
    let lines: Vec<_> = lines
        .iter()
        .map(|line| read_line(line, has_to_wait))
        .collect();
    lines.join("\n")
}

/// Whether these words are only such an order: "भेज दो", "delete kar do".
pub(super) fn is_order(words: &[&str]) -> bool {
    let order = verb(words).or_else(|| with_do(words));
    order.is_some_and(|(_, length)| length == words.len())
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

fn read_line(line: &[Word], has_to_wait: bool) -> String {
    let mut english = String::new();
    // Somebody else is to hear what follows, and since when "but" was said behind it.
    let mut for_others = None;
    let mut at = 0;
    while let Some(word) = line.get(at) {
        let end = line[at..].iter().position(|word| word.ends);
        let sentence = &line[at..end.map_or(line.len(), |end| at + end + 1)];
        let is_question = sentence
            .last()
            .is_some_and(|word| word.raw.ends_with(['?', '؟']));
        let before = at
            .checked_sub(1)
            .map(|at| &line[at])
            .filter(|it| !it.is_parted);
        let said = said(sentence, before);
        let length = said.as_ref().map_or(1, |said| said.length);
        match (&said, for_others) {
            (Some(said), None | Some(true)) if said.is_no => {
                english += &format!(". dont {} it. ", said.verb);
            }
            (Some(said), None) if !is_question && !has_to_wait => {
                english += &format!(". {} it. ", said.verb);
            }
            (_, None) if !says_that(word, before) => {
                english.extend(sentence[..length].iter().flat_map(|word| [word.raw, " "]));
            }
            _ => {}
        }
        let tells = said.is_some_and(|said| said.verb == "tell" && !said.is_no);
        if tells || says_that(word, before) {
            for_others = for_others.or(Some(false));
        } else if is(BUT, &word.plain) {
            for_others = for_others.map(|_| true);
        }
        at += length;
        if line[at - 1].ends {
            for_others = None;
        }
    }
    english.trim_end().into()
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
    match plain[..] {
        [not, ref rest @ ..] if is(NOT, not) => {
            let (verb, length) = verb(rest)
                .or_else(|| begun(rest))
                .or_else(|| with_do(rest))?;
            return no(verb, length + 1);
        }
        [word, ..] if let Some(verb) = forbids(word) => return no(verb, 1),
        [english, not, does, ..] if is_latin(english) && is(NOT, not) && self::does(does) => {
            return no(english, 3);
        }
        [english, to_do, not, ..]
            if is_latin(english)
                && (does(to_do) || is(TO_DO, to_do))
                && (is(NOT, not) || is(NOT_NEEDED, not)) =>
        {
            return no(english, 3);
        }
        [english, not, ..]
            if is_latin(english) && (is(NOT_NEEDED, not) || forbids(not) == Some("do")) =>
        {
            return no(english, 2);
        }
        _ => {}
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
    (verb != "tell" || before.is_some_and(to_somebody)).then_some(Said {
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

/// "Mail करो" and "delete kar do"
fn with_do<'a>(words: &[&'a str]) -> Option<(&'a str, usize)> {
    let first = words.first()?;
    let own = ENGLISH
        .iter()
        .find(|(_, list)| is(list, first))
        .map(|(verb, _)| *verb);
    let verb = own.or_else(|| is(WITH_DO, first).then_some(*first))?;
    match words[1..] {
        [does, ..] if is(DOES, does) => Some((verb, 2)),
        [does, give, ..] if is(&["कर", "kar"], does) && is(GIVE, give) => Some((verb, 3)),
        _ => None,
    }
}

/// What must not be done, if one word says so: "அனுப்பாதே" and "பண்ணாதே".
fn forbids(word: &str) -> Option<&'static str> {
    if !DO_NOT.iter().any(|end| word.ends_with(end)) {
        return None;
    }
    let begins = |stem: &&str| word.starts_with(stem);
    if TO_DO.iter().any(begins) {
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
                "pehle mujhe dikhao phir bhejo",
            ),
            ("jab main bolun tab bhejna", "jab main bolun tab bhejna"),
            ("first show me phir bhejo", "first show me phir bhejo"),
            (
                "Ravi ko afternoon mail bhejo",
                "Ravi ko afternoon mail . send it.",
            ),
            ("Ravi ne bola mail bhejo", "Ravi ne bola mail bhejo"),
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
}
