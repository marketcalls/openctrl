//! The few words of Indian languages that openctrl knows without any AI, all in one place, so that people who speak them can
//! correct them. A service for speech writes them in their own letters or in Latin ones, so both are here.

pub(crate) mod album;
mod answers;
pub mod asks;
pub(crate) mod choosing;
pub(crate) mod deciding;
pub(crate) mod everyday;
pub(crate) mod film;
pub mod hearing;
pub(crate) mod itself;
pub mod language;
pub mod library;
pub mod orders;
pub(crate) mod pictures;
pub(crate) mod slides;
pub(crate) mod sums;
pub(crate) mod taking;
pub(crate) mod writing;

pub use answers::{AGAIN, AROUND_STOP, ENOUGH, MOMENT, NOT_NEEDED, ONE, POLITE, SHORT, STOP, WAIT};

/// "Closed", as in "Chrome बंद करो".
pub const CLOSED: &[&str] = &["बंद", "বন্ধ", "બંધ", "ਬੰਦ", "ବନ୍ଦ", "بند", "bandh", "band"];

/// "Do", as in "Chrome open பண்ணு", and "give" and "go", which some add to it.
pub const DO: &[&str] = &[
    "करो",
    "करें",
    "कीजिए",
    "दीजिए",
    "जाइए",
    "करा",
    "कर",
    "दो",
    "जाओ",
    "karo",
    "kijiye",
    "kar",
    "do",
    "dijiye",
    "jao",
    "பண்ணு",
    "பண்ணுங்க",
    "பண்ணுங்கள்",
    "செய்",
    "pannu",
    "pannunga",
    "చెయ్",
    "చెయ్యి",
    "చేయి",
    "చేయండి",
    "chey",
    "cheyyi",
    "cheyandi",
    "ಮಾಡು",
    "ಮಾಡಿ",
    "maadu",
    "maadi",
    "madu",
    "madi",
    "ചെയ്യൂ",
    "ചെയ്യുക",
    "cheyyu",
    "করো",
    "করুন",
    "কর",
    "কৰক",
    "koro",
    "કરો",
    "ਕਰੋ",
    "କର",
    "କରନ୍ତୁ",
    "کرو",
];

/// "Write", also before "give" as in "लिख दो".
const WRITE: &[&str] = &[
    "लिखो",
    "लिखें",
    "लिखिए",
    "लिख",
    "लिहा",
    "likho",
    "likh",
    "எழுது",
    "எழுதுங்க",
    "எழுதுங்கள்",
    "ezhuthu",
    "eluthu",
    "రాయి",
    "రాయండి",
    "ಬರೆ",
    "ಬರೆಯಿರಿ",
    "എഴുതൂ",
    "എഴുതുക",
    "লেখো",
    "লিখো",
    "লিখুন",
    "લખો",
    "ਲਿਖੋ",
    "لکھو",
];

const THIS: &[&str] = &[
    "यह",
    "ये",
    "इसे",
    "हे",
    "yeh",
    "ye",
    "ise",
    "இதை",
    "దీన్ని",
    "ಇದನ್ನು",
    "ഇത്",
    "এটা",
    "આ",
    "ਇਹ",
    "یہ",
];

/// "Open" in one word. It comes last, as in "Chrome खोलो".
pub const OPEN: &[&str] = &[
    "खोलो",
    "खोलें",
    "खोलिए",
    "खोल",
    "खोलना",
    "खोलिये",
    "उघडा",
    "उघड",
    "kholo",
    "khol",
    "kholna",
    "kholiye",
    "திற",
    "திறங்க",
    "தெற",
    "தெறங்க",
    "திறக்கவும்",
    "thira",
    "thera",
    "thora",
    "thiranga",
    "తెరువు",
    "తెరవండి",
    "teruvu",
    "ತೆರೆ",
    "ತೆರೆಯಿರಿ",
    "തുറക്കൂ",
    "തുറക്കുക",
    "খোলো",
    "খুলুন",
    "খোল",
    "ખોલો",
    "ਖੋਲ੍ਹੋ",
    "ଖୋଲ",
    "کھولو",
];

/// The English "open" in the letters of the language.
const ENGLISH_OPEN: &[&str] = &[
    "open",
    "ओपन",
    "ஓபன்",
    "ఓపెన్",
    "ಓಪನ್",
    "ഓപ്പൺ",
    "ওপেন",
    "ઓપન",
    "ਓਪਨ",
];

const ENGLISH_CLOSE: &[&str] = &["close", "क्लोज", "क्लोज़", "க்ளோஸ்", "கிளோஸ்"];

/// "Close" in one word, as in "Mail மூடு".
const CLOSE: &[&str] = &["மூடு", "மூடுங்க", "moodu", "moodunga"];

/// More forms of [`DO`], as in "Mail open kar do" and "Mail open panna mudiyuma". None of them says "do not".
const DOING: &[&str] = &[
    "kar",
    "kardo",
    "karna",
    "kariye",
    "करना",
    "करिए",
    "करिये",
    "panna",
    "பண்ண",
    "பண்ணுடா",
    "பண்ணவும்",
    "செய்யவும்",
];

/// Only "do", without the words that also begin a text, such as "give".
const DOES: &[&str] = &[
    "करो",
    "करें",
    "कीजिए",
    "करिए",
    "करिये",
    "karo",
    "kijiye",
    "kariye",
    "kardo",
    "பண்ணு",
    "பண்ணுங்க",
    "பண்ணுங்கள்",
    "பண்ணிடு",
    "pannu",
    "pannunga",
    "pannidu",
    "చెయ్",
    "చెయ్యి",
    "చేయి",
    "చేయండి",
    "cheyyi",
    "cheyandi",
    "ಮಾಡು",
    "ಮಾಡಿ",
    "maadu",
    "maadi",
    "ചെയ്യൂ",
    "ചെയ്യുക",
    "cheyyu",
    "করো",
    "করুন",
    "koro",
    "કરો",
    "ਕਰੋ",
    "کرو",
];
const THAT: &[&str] = &["कि", "ki"];

/// What people add to such a verb: "give", "can you" and "I have to". It says nothing without one.
const ADDED: &[&str] = &[
    "do",
    "de",
    "दे",
    "दीजिए",
    "दीजिये",
    "dijiye",
    "है",
    "hai",
    "सकते",
    "sakte",
    "हो",
    "ho",
    "क्या",
    "kya",
    "முடியுமா",
    "mudiyuma",
];

/// Before a verb, "na" says "do not". At the end it is only a "please", but not behind [`TURNED_BY_NA`].
const AT_THE_END: &[&str] = &["na", "naa", "ना", "न", "da", "டா"];

/// Verbs of Bengali in Latin letters. With "na" behind them, they say not to do it.
const TURNED_BY_NA: &[&str] = &[
    "koro", "korun", "koren", "kore", "dao", "barao", "komao", "bondho", "bondo", "jao", "thamao",
    "nao", "tolo",
];

/// "Koro na".
fn is_turned_by_na(words: &[impl AsRef<str>]) -> bool {
    let [.., verb, na] = words else {
        return false;
    };
    is(TURNED_BY_NA, verb.as_ref()) && is(AT_THE_END, na.as_ref())
}

/// Whether the last word is only a "please".
fn ends_with_please(words: &[impl AsRef<str>]) -> bool {
    let has_it = words.len() > 1 && words.last().is_some_and(|it| is(AT_THE_END, it.as_ref()));
    has_it && !is_turned_by_na(words)
}

/// "Kya calculator band karna hai" asks whether it has to be closed. "Calculator band karna hai" wants it, and so does "kya tum
/// calculator band kar sakte ho".
fn asks_whether(words: &[impl AsRef<str>]) -> bool {
    const WHETHER: &[&str] = &["क्या", "kya"];
    const TO_DO: &[&str] = &["करना", "karna", "खोलना", "kholna"];
    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
    let rest = match &words[..] {
        [first, rest @ ..] if is(WHETHER, first) => rest,
        [rest @ .., last] if is(WHETHER, last) => rest,
        _ => return false,
    };
    matches!(rest, [.., to_do, has] if is(TO_DO, to_do) && is(&["है", "hai"], has))
}

/// "Please", "now", "hey", "then", "I" and "you", with which a command begins or ends.
pub const LEADS: &[&str] = &[
    "please",
    "now",
    "ok",
    "okay",
    "कृपया",
    "अभी",
    "abhi",
    "अब",
    "ab",
    "ज़रा",
    "जरा",
    "zara",
    "jara",
    "एक",
    "ek",
    "बार",
    "baar",
    "भाई",
    "bhai",
    "यार",
    "yaar",
    "अरे",
    "arre",
    "अच्छा",
    "accha",
    "acha",
    "हाँ",
    "हां",
    "haan",
    "और",
    "aur",
    "फिर",
    "phir",
    "तो",
    "toh",
    "मुझे",
    "mujhe",
    "क्या",
    "kya",
    "तुम",
    "tum",
    "आप",
    "aap",
    "இப்போ",
    "இப்ப",
    "ippo",
    "ippa",
    "கொஞ்சம்",
    "konjam",
    "சரி",
    "seri",
    "sari",
    "எனக்கு",
    "enakku",
    "நீ",
    "nee",
    "நீங்க",
    "neenga",
    "அப்புறம்",
    "அப்பறம்",
    "appuram",
    "apuram",
    "apram",
    "దయచేసి",
];

/// "No" and "wait". It can also turn a command around, as in "Mail नहीं खोलना", so only an address may begin after it.
pub const NO: &[&str] = &["नहीं", "nahi", "nahin", "இல்ல", "illa"];

/// Behind the name of what is opened, as in "Chrome को खोलो".
const OBJECT: &[&str] = &["को", "ko", "ஐ", "ah"];
/// "To", as in "example.com पर जाओ" and "example.com ku po", and "go".
const ONTO: &[&str] = &["पर", "par", "pe", "ku", "க்கு"];
const GO: &[&str] = &[
    "जाओ",
    "जाइए",
    "jao",
    "jaao",
    "jaiye",
    "போ",
    "போங்க",
    "po",
    "ponga",
];

/// "Screenshot" is the English word everywhere, in the letters of the language.
const SCREENSHOT: &[&str] = &[
    "screenshot",
    "स्क्रीनशॉट",
    "ஸ்கிரீன்ஷாட்",
    "ஸ்க்ரீன்ஷாட்",
    "ஸ்கிரீன்ஷாட்டை",
    "ஸ்க்ரீன்ஷாட்டை",
    "స్క్రీన్\u{200c}షాట్",
    "స్క్రీన్షాట్",
    "ಸ್ಕ್ರೀನ್\u{200c}ಶಾಟ್",
    "ಸ್ಕ್ರೀನ್ಶಾಟ್",
    "സ്ക്രീൻഷോട്ട്",
    "স্ক্রিনশট",
    "স্ক্ৰীণশ্বট",
    "સ્ક્રીનશોટ",
    "ਸਕਰੀਨਸ਼ਾਟ",
    "ਸਕ੍ਰੀਨਸ਼ਾਟ",
    "ସ୍କ୍ରିନସଟ୍",
];

/// "Take", as in "screenshot எடு".
const TAKE: &[&str] = &[
    "लो",
    "लें",
    "लीजिए",
    "ले",
    "घ्या",
    "घे",
    "lo",
    "lijiye",
    "எடு",
    "எடுங்க",
    "எடுங்கள்",
    "edu",
    "edunga",
    "తీసుకో",
    "తీసుకోండి",
    "తీయి",
    "teesuko",
    "ತೆಗೆ",
    "ತೆಗೆಯಿರಿ",
    "ತೆಗೆದುಕೊ",
    "ತೆಗೆದುಕೊಳ್ಳಿ",
    "tege",
    "എടുക്കൂ",
    "എടുക്കുക",
    "എടുക്ക്",
    "edukku",
    "নাও",
    "নিন",
    "তোলো",
    "nao",
    "લો",
    "ਲਓ",
    "ਲਵੋ",
    "ନିଅ",
    "ନିଅନ୍ତୁ",
    "لو",
];

/// "Of", as in "Mail का screenshot लो". Some of them are written as a word of their own.
const OF: &[&str] = &[
    "का",
    "की",
    "के",
    "ka",
    "ki",
    "ke",
    "चा",
    "cha",
    "oda",
    "odaiya",
    "ஓட",
    "உடைய",
    "yokka",
    "యొక్క",
    "ನ",
    "nte",
    "ന്റെ",
    "er",
    "এর",
    "nu",
    "નું",
    "નો",
    "da",
    "ਦਾ",
    "کا",
];

/// "Only", as in "Mail மட்டும் screenshot எடு".
const ONLY: &[&str] = &[
    "only",
    "just",
    "सिर्फ",
    "sirf",
    "केवल",
    "फक्त",
    "மட்டும்",
    "mattum",
    "మాత్రమే",
    "matrame",
    "ಮಾತ್ರ",
    "matra",
    "മാത്രം",
    "mathram",
    "শুধু",
    "shudhu",
    "ફક્ત",
    "ਸਿਰਫ਼",
    "صرف",
];

/// The speaker will go on: "and", "then", "or", "but", "to" and "of", and "having done", as in "Chrome open பண்ணி".
const GOES_ON: &[&str] = &[
    "को",
    "में",
    "पर",
    "से",
    "का",
    "की",
    "के",
    "ko",
    "mein",
    "ke",
    "ki",
    "मुझे",
    "mujhe",
    "बाद",
    "baad",
    "लेकिन",
    "lekin",
    "मगर",
    "magar",
    "par",
    "కానీ",
    "కాని",
    "kaani",
    "ಆದರೆ",
    "aadre",
    "പക്ഷേ",
    "പക്ഷെ",
    "pakshe",
    "কিন্তু",
    "kintu",
    "पण",
    "પણ",
    "ਪਰ",
    "ਨੂੰ",
    "لیکن",
    "مگر",
    "तो",
    "toh",
    "कि",
    "अगर",
    "agar",
    "मतलब",
    "matlab",
    "ku",
    "kitta",
    "ஆனா",
    "ஆனால்",
    "aana",
    "அதாவது",
    "அப்பறம்",
    "apram",
    "apuram",
    "pannitu",
    "pannittu",
    "திறந்து",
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

/// They end like "to Sam", but an order or a question ends with them: "is there", "delete", "make", "multiply", "explain", "shorten",
/// "sort", "lower", "lift", "larger", "smaller" and "wider". And in Hindi "do it".
const ENDS_IT: &[&str] = &[
    "कर",
    "இருக்கு",
    "irukku",
    "நீக்கு",
    "neekku",
    "உருவாக்கு",
    "uruvaakku",
    "uruvakku",
    "பெருக்கு",
    "perukku",
    "விளக்கு",
    "vilakku",
    "சுருக்கு",
    "surukku",
    "அடுக்கு",
    "adukku",
    "இறக்கு",
    "irakku",
    "தூக்கு",
    "thookku",
    "பெருசாக்கு",
    "பெரிசாக்கு",
    "பெரிதாக்கு",
    "perusaakku",
    "perusakku",
    "சின்னதாக்கு",
    "சிறுசாக்கு",
    "சிறிதாக்கு",
    "அகலமாக்கு",
];

/// Whether the speaker will go on after this word.
pub fn goes_on(word: &str) -> bool {
    // "To Sam" is one word in Tamil, and so is "having done" there and in Hindi.
    let ends = ["க்கு", "கிட்ட", "ிட்டு", "कर", "kku", "kitta"]
        .iter()
        .any(|end| word.ends_with(end));
    is(GOES_ON, word) || ends && !is(ENDS_IT, word)
}

/// A text without the "do" before it: "type करो hello" and "type kar do ki hello". "Type कर विभाग" is about taxes.
pub fn after_do(text: &str) -> &str {
    let (first, rest) = first_word(text);
    let (second, after) = first_word(rest);
    let gives = is(&["दो", "दे", "दीजिए", "do", "de", "dijiye"], second);
    let rest = if is(DOES, first) {
        rest
    } else if is(&["कर", "kar"], first) && gives {
        after
    } else {
        return text;
    };
    match first_word(rest) {
        (that, text) if is(THAT, that) => text,
        _ => rest,
    }
}

/// Without its marks, and what stands behind it.
fn first_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    (without_marks(&text[..end]), text[end..].trim_start())
}

/// With a space where a name in Latin letters ends and an Indian ending begins, as in "Samக்கு".
pub fn without_endings(text: &str) -> String {
    let mut apart = String::with_capacity(text.len());
    for c in text.chars() {
        let is_indian = ('\u{900}'..='\u{d7f}').contains(&c);
        if is_indian && apart.ends_with(|c: char| c.is_ascii_alphanumeric()) {
            apart.push(' ');
        }
        apart.push(c);
    }
    apart
}

fn without_marks(word: &str) -> &str {
    word.trim_matches(|c: char| c.is_ascii_punctuation() || "।۔؟“”‘’…".contains(c))
}

fn is(of: &[&str], word: &str) -> bool {
    of.contains(&word.to_lowercase().as_str())
}

fn does(word: &str) -> bool {
    is(DO, word) || is(DOING, word)
}

/// Whether the words after an address say to open it, as in "example.com ko kholo".
pub fn opens(after: &[&str]) -> bool {
    match after {
        [onto, go, ..] if is(ONTO, onto) && is(GO, go) => true,
        [object, rest @ ..] if is(OBJECT, object) => opens(rest),
        [open, verb, ..] if is(ENGLISH_OPEN, open) => does(verb),
        [open] if is(ENGLISH_OPEN, open) => true,
        [open, ..] => is(OPEN, open),
        [] => false,
    }
}

/// Without what people put around a command. Nothing is left of a question, and of what can only be done to somebody.
fn command(text: &str) -> Vec<&str> {
    let sign = |c: char| ".,!?।۔؟".contains(c);
    let words = text.split_whitespace();
    let words = words.map(|word| word.trim_end_matches(sign));
    let mut words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    if asks_whether(&words) || everyday::is_about_the_person(&words) {
        return Vec::new();
    }
    if ends_with_please(&words) {
        words.pop();
    }
    let is_lead = |word: &&str| is(LEADS, word);
    let begin = words.iter().take_while(|word| is_lead(word)).count();
    let end = words.iter().rposition(|word| !is_lead(word));
    words.truncate(end.map_or(0, |end| end + 1));
    words.drain(..begin.min(words.len()));
    words
}

/// "Scroll down" for "scroll down करो". Nothing if no such verb is at the end.
pub fn without_do(text: &str) -> Option<String> {
    let words = command(text);
    let end = verbs(&words)?;
    (end < words.len() && does(words[end])).then(|| words[..end].join(" "))
}

/// Where the words begin that only say to do it.
fn verbs(words: &[&str]) -> Option<usize> {
    let last = words
        .iter()
        .rposition(|word| !does(word) && !is(ADDED, word));
    last.map(|last| last + 1)
}

/// "Write" for "यह लिखो" and "do" for "कर दो". Nothing if there is more in the words.
pub fn write_or_do(words: &[&str]) -> Option<&'static str> {
    let words = match words {
        [this, rest @ ..] if is(THIS, this) => rest,
        words => words,
    };
    match words {
        [write] if is(WRITE, write) => Some("write"),
        [write, give] if is(WRITE, write) && does(give) => Some("write"),
        [_, ..] if words.iter().all(|word| does(word)) => Some("do"),
        _ => None,
    }
}

/// Whether they only say to stop what plays, as in "गाना बंद करो" and "music stop பண்ணு".
pub fn stops_what_plays(text: &str) -> bool {
    everyday::stops_what_plays(text)
}

/// Whether they only want to see something, as in "आखिरी चैट दिखाओ" and "Tom ka chat dikhao".
pub fn shows(text: &str) -> bool {
    everyday::shows(text)
}

/// The same command as in English, if the words that say what to do are at the end: "Chrome खोलो" is "open Chrome".
pub fn in_english(text: &str) -> Option<String> {
    let words = command(text);
    let one = words
        .first()
        .is_some_and(|word| is(&["ek", "एक", "oru", "ஒரு"], word));
    if let [name, verbs @ ..] = &words[usize::from(one)..]
        && is(SCREENSHOT, name)
        && !verbs.is_empty()
        && verbs.iter().all(|word| is(TAKE, word) || is(DO, word))
    {
        return Some("take a screenshot".into());
    }
    if let Some(at) = words.iter().position(|word| is(SCREENSHOT, word))
        && let (name, [_, verbs @ ..]) = words.split_at(at)
        && !verbs.is_empty()
        && verbs.iter().all(|word| is(TAKE, word) || is(DO, word))
    {
        let name = name.iter().filter(|word| !is(ONLY, word) && !is(OF, word));
        let name: Vec<_> = name.copied().collect();
        return (!name.is_empty()).then(|| format!("take a screenshot of {}", name.join(" ")));
    }
    let end = verbs(&words)?;
    if let [name @ .., onto, go] = &words[..]
        && is(ONTO, onto)
        && is(GO, go)
    {
        return Some(format!("go to {}", name.join(" ")));
    }
    let (what, mut name) = words[..end].split_last()?;
    let said = &words[end..];
    // "Mail open है" only says or asks how it is.
    let is_done = said.first().is_some_and(|word| does(word));
    let verb = match said {
        _ if is(OPEN, what) => "open",
        // Some keep this order in English: "Calculator open."
        _ if is(ENGLISH_OPEN, what) && (said.is_empty() || is_done) => "open",
        _ if is(ENGLISH_CLOSE, what) && (said.is_empty() || is_done) => "close",
        _ if is(CLOSE, what) || is_done && is(CLOSED, what) => "close",
        _ => return None,
    };
    while let [rest @ .., last] = name
        && (is(OBJECT, last) || is(LEADS, last))
    {
        name = rest;
    }
    let name = name.join(" ");
    let name = name.trim_end_matches("-ஐ").trim_end_matches('ஐ');
    if verb == "open" && is(SCREENSHOT, name) {
        return Some("open the screenshot".into());
    }
    Some(format!("{verb} {name}"))
}
