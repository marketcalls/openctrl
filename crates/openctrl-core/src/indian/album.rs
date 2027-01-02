//! What people say in Hindi and Tamil about the pictures that openctrl took, as the English sentence that means the same. So there
//! is one place only that understands such a sentence.

use super::{
    DOES, ENGLISH_OPEN, GO, LEADS, OBJECT, ONLY, OPEN, SCREENSHOT, TAKE, THAT_ONE, is,
    without_marks,
};

const SHOW: &[&str] = &[
    "show",
    "दिखाओ",
    "दिखाइए",
    "दिखाएं",
    "दिखाना",
    "दिखा",
    "dikhao",
    "dikhaiye",
    "dikhana",
    "dikha",
    "காட்டு",
    "காட்டுங்க",
    "காட்டுங்கள்",
    "காமி",
    "kaattu",
    "kattu",
    "kaami",
];
const FIND: &[&str] = &[
    "find",
    "search",
    "ढूंढो",
    "ढूँढो",
    "ढूंढ",
    "ढूंढिए",
    "खोजो",
    "खोजिए",
    "dhoondo",
    "dhundo",
    "dhoondho",
    "dhundho",
    "khojo",
    "தேடு",
    "தேடுங்க",
    "தேடுங்கள்",
    "கண்டுபிடி",
    "thedu",
    "kandupidi",
];
const DELETE: &[&str] = &[
    "delete",
    "remove",
    "हटाओ",
    "हटाइए",
    "हटा",
    "मिटाओ",
    "मिटाइए",
    "मिटा",
    "डिलीट",
    "डिलिट",
    "hatao",
    "hata",
    "mitao",
    "mita",
    "நீக்கு",
    "நீக்குங்க",
    "நீக்கிடு",
    "அழி",
    "அழிச்சிடு",
    "டெலிட்",
    "டிலீட்",
    "neekku",
    "neekkidu",
    "azhichidu",
];
const ADD: &[&str] = &[
    "add",
    "जोड़ो",
    "जोड\u{93c}ो",
    "जोड़",
    "जोड\u{93c}",
    "जोड़िए",
    "ऐड",
    "jodo",
    "jod",
    "சேர்",
    "சேருங்க",
    "சேர்த்திடு",
    "ஆட்",
    "ser",
    "serunga",
];
const COPY: &[&str] = &["copy", "कॉपी", "காப்பி"];
const PRINT: &[&str] = &["print", "प्रिंट", "பிரிண்ட்"];
/// For a video that is not open yet. What is cut out of one that is open stands in `film`.
const CUT: &[&str] = &[
    "cut",
    "trim",
    "काटो",
    "काटिए",
    "काट",
    "कट",
    "kaato",
    "kato",
    "kaat",
    "வெட்டு",
    "வெட்டுங்க",
    "வெட்டிடு",
    "கட்",
    "vettu",
    "vettidu",
];
const EDIT: &[&str] = &["edit", "एडिट", "எடிட்"];

const PICTURE: &[&str] = &[
    "picture",
    "तस्वीर",
    "चित्र",
    "पिक्चर",
    "tasveer",
    "tasvir",
    "படம்",
    "படத்தை",
    "படத்த",
    "படத்தில்",
    "படத்துல",
    "padam",
    "padatha",
    "padathai",
    "padathula",
];
const PICTURES: &[&str] = &[
    "pictures",
    "तस्वीरें",
    "तस्वीरों",
    "पिक्चर्स",
    "tasveerein",
    "tasveeren",
    "tasvirein",
    "படங்கள்",
    "படங்களை",
    "படங்கள",
    "padangal",
    "padangalai",
];
const SCREENSHOTS: &[&str] = &[
    "screenshots",
    "स्क्रीनशॉट्स",
    "ஸ்கிரீன்ஷாட்கள்",
    "ஸ்கிரீன்ஷாட்களை",
    "ஸ்க்ரீன்ஷாட்கள்",
    "ஸ்க்ரீன்ஷாட்களை",
];
const PHOTO: &[&str] = &[
    "photo",
    "photos",
    "फोटो",
    "फ\u{93c}ोटो",
    "போட்டோ",
    "போட்டோவை",
    "ஃபோட்டோ",
];
const VIDEO: &[&str] = &["video", "वीडियो", "விடியோ", "வீடியோ", "வீடியோவை"];
const VIDEOS: &[&str] = &["videos", "वीडियोज", "வீடியோக்கள்", "வீடியோக்களை", "வீடியோஸ்"];

const MY: &[&str] = &[
    "my",
    "मेरी",
    "मेरा",
    "मेरे",
    "अपनी",
    "अपने",
    "meri",
    "mera",
    "mere",
    "apni",
    "apne",
    "என்",
    "என்னோட",
    "எனது",
    "en",
    "ennoda",
];
/// "Last", also before "week", and "this" before it.
const LAST: &[&str] = &[
    "last",
    "latest",
    "पिछला",
    "पिछली",
    "पिछले",
    "आखिरी",
    "आख़िरी",
    "आख\u{93c}िरी",
    "pichla",
    "pichli",
    "pichle",
    "aakhri",
    "akhri",
    "aakhiri",
    "கடைசி",
    "கடைசியா",
    "கடைசியாக",
    "போன",
    "கடந்த",
    "kadaisi",
    "kadaisiya",
    "pona",
];
const THIS: &[&str] = &[
    "this",
    "it",
    "इस",
    "इसे",
    "इसको",
    "यह",
    "ये",
    "is",
    "ise",
    "isko",
    "yeh",
    "இந்த",
    "இது",
    "இதை",
    "இத",
    "intha",
    "indha",
    "idhai",
    "itha",
    "idha",
];
/// "All", alone and before what they are.
const ALL: &[&str] = &[
    "सब",
    "सबको",
    "सभी",
    "सारा",
    "सारे",
    "सारी",
    "सबकुछ",
    "sab",
    "sabko",
    "sabhi",
    "saare",
    "saari",
    "எல்லா",
    "எல்லாம்",
    "எல்லாமே",
    "எல்லாத்தையும்",
    "எல்லாவற்றையும்",
    "அனைத்து",
    "அனைத்தும்",
    "அனைத்தையும்",
    "ella",
    "ellam",
    "ellathaiyum",
    "anaithum",
];
/// "In it" and "to it".
const IN_IT: &[&str] = &[
    "इसमें",
    "इसमे",
    "isme",
    "ismein",
    "இதில்",
    "இதுல",
    "இதுக்கு",
    "idhula",
    "ithula",
    "idhukku",
];

/// A day without more words.
const DAYS: [(&str, &[&str]); 10] = [
    (
        "today",
        &[
            "today",
            "आज",
            "aaj",
            "இன்று",
            "இன்னைக்கு",
            "இன்னிக்கு",
            "innaiku",
            "innikku",
        ],
    ),
    // Both languages are about the past here: nobody has pictures from tomorrow.
    (
        "yesterday",
        &[
            "yesterday",
            "कल",
            "kal",
            "நேற்று",
            "நேத்து",
            "நேத்திக்கு",
            "nethu",
            "netru",
            "nettru",
        ],
    ),
    (
        "day before yesterday",
        &[
            "परसों",
            "परसो",
            "parson",
            "parso",
            "முந்தாநாள்",
            "முந்தாநேத்து",
            "mundhanaal",
        ],
    ),
    (
        "monday",
        &[
            "सोमवार",
            "somvar",
            "somwar",
            "திங்கள்",
            "திங்கட்கிழமை",
            "thingal",
        ],
    ),
    (
        "tuesday",
        &[
            "मंगलवार",
            "mangalvar",
            "mangalwar",
            "செவ்வாய்",
            "செவ்வாய்க்கிழமை",
            "sevvai",
        ],
    ),
    (
        "wednesday",
        &["बुधवार", "budhvar", "budhwar", "புதன்", "புதன்கிழமை", "budhan"],
    ),
    (
        "thursday",
        &[
            "गुरुवार",
            "guruvar",
            "guruwar",
            "வியாழன்",
            "வியாழக்கிழமை",
            "viyazhan",
        ],
    ),
    (
        "friday",
        &[
            "शुक्रवार",
            "shukravar",
            "shukrawar",
            "வெள்ளி",
            "வெள்ளிக்கிழமை",
            "velli",
        ],
    ),
    (
        "saturday",
        &["शनिवार", "shanivar", "shaniwar", "சனி", "சனிக்கிழமை", "sani"],
    ),
    (
        "sunday",
        &[
            "रविवार",
            "इतवार",
            "ravivar",
            "raviwar",
            "itwar",
            "ஞாயிறு",
            "ஞாயிற்றுக்கிழமை",
            "nyayiru",
        ],
    ),
];
/// With "last" or "this" before it.
const SPANS: [(&str, &[&str]); 3] = [
    (
        "week",
        &[
            "week",
            "हफ्ते",
            "हफ़्ते",
            "हफ\u{93c}्ते",
            "हफ्ता",
            "सप्ताह",
            "hafte",
            "hafta",
            "saptah",
            "வாரம்",
            "வாரத்து",
            "vaaram",
            "varam",
        ],
    ),
    (
        "month",
        &[
            "month",
            "महीने",
            "महीना",
            "माह",
            "mahine",
            "mahina",
            "மாதம்",
            "மாசம்",
            "maasam",
            "masam",
        ],
    ),
    (
        "year",
        &[
            "year",
            "साल",
            "वर्ष",
            "saal",
            "வருடம்",
            "வருஷம்",
            "ஆண்டு",
            "varusham",
            "varudam",
        ],
    ),
];
const PLACES: [(&str, &[&str]); 6] = [
    (
        "first",
        &[
            "first",
            "पहला",
            "पहली",
            "पहले",
            "pehla",
            "pehli",
            "pehle",
            "முதல்",
            "முதலாவது",
            "முதலாவதை",
            "mudhal",
            "muthal",
        ],
    ),
    (
        "second",
        &[
            "second",
            "दूसरा",
            "दूसरी",
            "दूसरे",
            "dusra",
            "dusri",
            "doosra",
            "doosri",
            "இரண்டாவது",
            "இரண்டாவதை",
            "ரெண்டாவது",
            "ரெண்டாவதை",
            "rendavadhu",
            "rendaavathu",
            "irandavathu",
        ],
    ),
    (
        "third",
        &[
            "third",
            "तीसरा",
            "तीसरी",
            "तीसरे",
            "teesra",
            "teesri",
            "tisra",
            "tisri",
            "மூன்றாவது",
            "மூன்றாவதை",
            "மூணாவது",
            "மூணாவதை",
            "moonavadhu",
            "moonavathu",
        ],
    ),
    (
        "fourth",
        &[
            "fourth",
            "चौथा",
            "चौथी",
            "चौथे",
            "chautha",
            "chauthi",
            "நான்காவது",
            "நான்காவதை",
            "நாலாவது",
            "நாலாவதை",
            "naalavadhu",
            "naalavathu",
        ],
    ),
    (
        "fifth",
        &[
            "fifth",
            "पाँचवां",
            "पांचवां",
            "पाँचवीं",
            "पांचवीं",
            "paanchva",
            "paanchvi",
            "ஐந்தாவது",
            "ஐந்தாவதை",
            "அஞ்சாவது",
            "அஞ்சாவதை",
            "anjavadhu",
            "anjavathu",
        ],
    ),
    (
        "sixth",
        &[
            "sixth",
            "छठा",
            "छठी",
            "chhatha",
            "chhathi",
            "ஆறாவது",
            "ஆறாவதை",
            "aaravadhu",
            "aaravathu",
        ],
    ),
];

/// Behind what is in the picture: "the one with", as in "invoice वाली तस्वीर".
const WITH: &[&str] = &[
    "वाली",
    "वाला",
    "वाले",
    "wali",
    "wala",
    "wale",
    "waali",
    "waala",
    "waale",
    "இருக்கிற",
    "இருக்குற",
    "உள்ள",
    "irukkira",
    "irukura",
    "ulla",
];
/// "Of" behind an app, or behind a day, where it says nothing.
const OF: &[&str] = &[
    "का",
    "की",
    "के",
    "ka",
    "ki",
    "ke",
    "ஓட",
    "உடைய",
    "oda",
    "odaiya",
];
/// "The word" before or behind it.
const WORD: &[&str] = &[
    "word",
    "शब्द",
    "shabd",
    "வார்த்தை",
    "வார்த்தையை",
    "சொல்லை",
    "vaarthai",
    "varthai",
];
/// The picture as it was taken, which can be deleted alone.
const ORIGINAL: &[&str] = &[
    "original",
    "originals",
    "ओरिजिनल",
    "मूल",
    "ஒரிஜினல்",
    "ஒரிஜினலை",
    "அசலை",
];
/// They say nothing here: "one", "that I took", "was", "from", "give", "called".
const NOTHING: &[&str] = &[
    "वह",
    "वो",
    "जो",
    "मैंने",
    "ली",
    "लिया",
    "लिए",
    "थी",
    "था",
    "थे",
    "से",
    "में",
    "दो",
    "दे",
    "दीजिए",
    "कर",
    "woh",
    "wo",
    "jo",
    "maine",
    "li",
    "liya",
    "thi",
    "tha",
    "the",
    "se",
    "mein",
    "do",
    "de",
    "dijiye",
    "kar",
    "நான்",
    "எடுத்த",
    "அந்த",
    "என்ற",
    "என்று",
    "ங்கிற",
    "naan",
    "edutha",
    "eduththa",
    "antha",
    "andha",
    "endra",
];

/// What a word stands for.
#[derive(Clone, Copy, PartialEq)]
enum Says {
    Verb(&'static str),
    Noun(&'static str),
    Day(&'static str),
    Span(&'static str),
    Place(&'static str),
    My,
    Only,
    Last,
    This,
    All,
    InIt,
    With,
    Of,
    Word,
    Nothing,
    Other,
}

const MEANINGS: [(Says, &[&str]); 29] = [
    (Says::Verb("show"), SHOW),
    (Says::Verb("find"), FIND),
    (Says::Verb("delete"), DELETE),
    (Says::Verb("add"), ADD),
    (Says::Verb("copy"), COPY),
    (Says::Verb("print"), PRINT),
    (Says::Verb("cut"), CUT),
    (Says::Verb("edit"), EDIT),
    (Says::Verb("open"), OPEN),
    (Says::Verb("open"), ENGLISH_OPEN),
    (Says::Noun("picture"), PICTURE),
    (Says::Noun("pictures"), PICTURES),
    (Says::Noun("screenshot"), SCREENSHOT),
    (Says::Noun("screenshots"), SCREENSHOTS),
    (Says::Noun("photo"), PHOTO),
    (Says::Noun("video"), VIDEO),
    (Says::Noun("videos"), VIDEOS),
    (Says::My, MY),
    (Says::Only, ONLY),
    (Says::Last, LAST),
    (Says::This, THIS),
    (Says::All, ALL),
    (Says::InIt, IN_IT),
    (Says::With, WITH),
    (Says::Of, OF),
    (Says::Word, WORD),
    (Says::Nothing, NOTHING),
    // Behind those, because in "वो फोटो जो मैंने ली" it says nothing.
    (Says::This, THAT_ONE),
    (Says::Nothing, OBJECT),
];

fn says(word: &str) -> Says {
    let of = |(says, words): &(Says, &[&str])| is(words, word).then_some(*says);
    let named = |all: &[(&'static str, &[&str])], says: fn(&'static str) -> Says| {
        let found = all.iter().find(|(_, words)| is(words, word));
        found.map(|(name, _)| says(name))
    };
    MEANINGS
        .iter()
        .find_map(of)
        .or_else(|| named(&DAYS, Says::Day))
        .or_else(|| named(&SPANS, Says::Span))
        .or_else(|| named(&PLACES, Says::Place))
        .or_else(|| (is(DOES, word) || is(LEADS, word)).then_some(Says::Nothing))
        // Behind "all", every word gets one more ending: "எல்லா படத்தையும்".
        .or_else(|| word.strip_suffix("யும்").map(says))
        .unwrap_or(Says::Other)
}

/// Only those that say what to do, because short words mean too many things in other languages.
fn is_indian_in_latin_letters(word: &str) -> bool {
    const ENGLISH: [&str; 11] = [
        "show", "find", "search", "open", "delete", "remove", "add", "only", "just", "cut", "trim",
    ];
    let lists = [DOES, SHOW, FIND, OPEN, DELETE, ADD, CUT, ONLY];
    !is(&ENGLISH, word) && lists.iter().any(|list| is(list, word))
}

/// Nothing if it is no such sentence, or if a word in it is not understood.
pub(crate) fn in_english(text: &str) -> Option<String> {
    let words = text.split_whitespace().map(without_marks);
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    // An English sentence is read as it is, and somebody who takes or goes does not look for anything.
    let is_indian = |word: &&str| !word.is_ascii() || is_indian_in_latin_letters(word);
    let takes = |word: &&str| is(TAKE, word) || is(GO, word);
    if !words.iter().any(is_indian) || words.iter().any(takes) {
        return None;
    }
    let said: Vec<_> = words.iter().map(|word| says(word)).collect();
    // The verb comes last in both languages.
    let verb = said.iter().rev().find_map(|says| match says {
        Says::Verb(verb) => Some(*verb),
        _ => None,
    });
    let phrase = Parts::read(&words, &said)?;
    match verb {
        Some("add") => adds(&words, &said)?.add(phrase),
        Some(verb) => phrase.with(verb),
        None => phrase.only.then(|| phrase.with("show"))?,
    }
}

/// What somebody adds to a picture.
enum Adds {
    /// They call it a word.
    Word,
    /// They say that it goes into what is in front of them: "इसमें", "இந்த படத்துல".
    IntoThis,
}

/// Most of what people add goes on a list, into a calendar, to a sum or into a document. So the sentence has to say that it is for a
/// picture, and nothing may come behind the verb: "250 में 75 जोड़ो और फिर 5 से भाग दो".
fn adds(words: &[&str], said: &[Says]) -> Option<Adds> {
    const IN: &[&str] = &["में", "मे", "mein", "me"];
    let end = said.iter().rposition(|says| *says != Says::Nothing)?;
    let before = &said[..end];
    let does_more = before.iter().any(|says| matches!(says, Says::Verb(_)));
    // "In the list", and not "in this picture".
    let is_elsewhere = (1..end).any(|at| is(IN, words[at]) && said[at - 1] == Says::Other);
    if said[end] != Says::Verb("add") || does_more || is_elsewhere {
        return None;
    }
    let is_this_one = |two: &[Says]| matches!(two, [Says::This, Says::Noun(_)]);
    match () {
        () if before.contains(&Says::Word) => Some(Adds::Word),
        () if before.contains(&Says::InIt) || before.windows(2).any(is_this_one) => {
            Some(Adds::IntoThis)
        }
        () => None,
    }
}

impl Adds {
    /// Nothing if the sentence says more than that.
    fn add(self, parts: Parts) -> Option<String> {
        let only_that = Parts {
            others: parts.others.clone(),
            noun: parts.noun.filter(|_| parts.this),
            place: parts.place,
            this: parts.this,
            ..Parts::default()
        };
        if parts.others.is_empty() || parts != only_that {
            return None;
        }
        let to = match parts.place {
            Some(place) => format!("the {place} one"),
            None => "it".into(),
        };
        let words = parts.others.join(" ");
        Some(match self {
            Adds::Word => format!("add the word {words} to {to}"),
            Adds::IntoThis => format!("add {words} to {to}"),
        })
    }
}

/// Whether these words are about other pictures or videos than the one that somebody has in front of them: "photos", "कल की photo",
/// "நேத்து எடுத்த படம்", "मेरी आखिरी तस्वीर".
pub(crate) fn are_others(words: &[&str]) -> bool {
    const SEVERAL: &[&str] = &["photos", "pics", "images", "फोटोज", "போட்டோக்கள்", "போட்டோஸ்"];
    let said: Vec<_> = words.iter().map(|word| says(word)).collect();
    let is_noun = |says: Option<&Says>| matches!(says, Some(Says::Noun(_)));
    let are_several = |says: &Says| {
        let Says::Noun(noun) = says else { return false };
        ["pictures", "screenshots", "videos"].contains(noun)
    };
    let is_old = |at: usize| {
        let rest = &said[at + 1..];
        let small = |says: &&Says| matches!(says, Says::Of | Says::Nothing);
        let between = rest.iter().take_while(small).count();
        // "Of yesterday" and "taken yesterday". The day alone can also be when to send it, because Hindi has one word for yesterday and
        // tomorrow.
        let is_from_a_day = matches!(said[at], Says::Day(_) | Says::Span(_)) && between > 0;
        (is_from_a_day || said[at] == Says::Last) && is_noun(rest.get(between))
    };
    words.iter().any(|word| is(SEVERAL, word))
        || said.iter().any(are_several)
        || (0..said.len()).any(is_old)
}

/// "My report picture" for "मेरी report picture लो". Nothing if nobody says to take something.
pub(crate) fn what_to_take(text: &str) -> Option<String> {
    let words = text.split_whitespace().map(without_marks);
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    let (take, what) = words.split_last()?;
    let what = match what {
        [my, rest @ ..] if is(MY, my) => rest,
        what => what,
    };
    (is(TAKE, take) && !what.is_empty()).then(|| what.join(" "))
}

/// The sentence in pieces, which stand in another order in English.
#[derive(Default, PartialEq)]
struct Parts<'a> {
    noun: Option<&'static str>,
    place: Option<&'static str>,
    when: Option<String>,
    my: bool,
    only: bool,
    last: bool,
    this: bool,
    all: bool,
    /// In the picture.
    content: Vec<&'a str>,
    app: Vec<&'a str>,
    /// What nothing says anything about yet.
    others: Vec<&'a str>,
}

impl<'a> Parts<'a> {
    fn read(words: &[&'a str], said: &[Says]) -> Option<Parts<'a>> {
        let mut parts = Parts::default();
        for (at, says) in said.iter().enumerate() {
            let before = at.checked_sub(1).map(|at| said[at]);
            match says {
                Says::Noun(noun) => parts.noun = Some(noun),
                Says::Place(place) => parts.place = Some(place),
                Says::Day(day) => parts.when = Some((*day).into()),
                Says::Span(span) => {
                    let which = match before {
                        Some(Says::Last) => "last",
                        Some(Says::This) => "this",
                        _ => return None,
                    };
                    (parts.last, parts.this) = (false, false);
                    parts.when = Some(format!("{which} {span}"));
                }
                Says::My => parts.my = true,
                Says::Only => parts.only = true,
                Says::Last => parts.last = true,
                Says::This | Says::InIt => parts.this = true,
                Says::All => parts.all = true,
                // "सब कुछ" is everything, and "कुछ" alone is something.
                Says::Other if before == Some(Says::All) && is(&["कुछ", "kuch"], words[at]) =>
                    {}
                // "The second one" has the same word behind it.
                Says::With => parts.content.append(&mut parts.others),
                Says::Of => parts.app.append(&mut parts.others),
                Says::Verb(_) | Says::Word | Says::Nothing => {}
                Says::Other => parts.others.push(words[at]),
            }
        }
        Some(parts)
    }

    /// Nobody can take that back, so there may be nothing in the sentence besides.
    fn deletes_original(self) -> Option<String> {
        let only_that = Parts {
            others: self.others.clone(),
            this: self.this,
            ..Parts::default()
        };
        (self == only_that).then(|| "delete the original".into())
    }

    fn with(self, verb: &str) -> Option<String> {
        if let [only] = self.others[..]
            && is(ORIGINAL, only)
            && verb == "delete"
        {
            return self.deletes_original();
        }
        if !self.others.is_empty() {
            return None;
        }
        let Some(noun) = self.noun else {
            let says_more = self.when.is_some() || !self.content.is_empty() || !self.app.is_empty();
            return match self.place {
                _ if says_more => None,
                Some(place) => Some(format!("{verb} the {place} one")),
                None if self.last => Some(format!("{verb} the last one")),
                None if self.all => Some(format!("{verb} all of them")),
                None => self.this.then(|| format!("{verb} it")),
            };
        };
        if let Some(place) = self.place {
            return Some(format!("{verb} the {place} {noun}"));
        }
        let mut english = vec![verb.to_owned()];
        let mut say = |is_so: bool, word: &str| {
            if is_so {
                english.push(word.into());
            }
        };
        say(self.only, "only");
        say(self.all, "all");
        say(self.this, "this");
        say(self.my, "my");
        say(!self.my && !self.only && !self.this && !self.all, "the");
        say(self.last, "last");
        say(true, noun);
        if !self.content.is_empty() {
            say(true, "with");
            say(true, &self.content.join(" "));
        }
        if let Some(when) = &self.when {
            say(true, "from");
            say(true, when);
        }
        if !self.app.is_empty() {
            say(true, "from");
            say(true, &self.app.join(" "));
        }
        Some(english.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hindi_becomes_the_same_in_english() {
        for (said, english) in [
            ("मेरी तस्वीरें दिखाओ", "show my pictures"),
            ("meri tasveerein dikhao", "show my pictures"),
            ("कल की तस्वीर दिखाओ।", "show the picture from yesterday"),
            (
                "पिछले हफ्ते के स्क्रीनशॉट दिखाओ",
                "show the screenshot from last week",
            ),
            (
                "pichle hafte ki invoice wali tasveer dhundo",
                "find the picture with invoice from last week",
            ),
            ("बिल वाली तस्वीर ढूंढो", "find the picture with बिल"),
            ("दूसरी वाली खोलो", "open the second one"),
            ("dusra kholo", "open the second one"),
            ("इसे हटाओ", "delete it"),
            ("ise delete karo", "delete it"),
            ("सिर्फ वीडियो दिखाओ", "show only video"),
            ("sirf videos", "show only videos"),
            ("आखिरी स्क्रीनशॉट खोलो", "open the last screenshot"),
            ("इसमें tax शब्द जोड़ो", "add the word tax to it"),
            ("Mail के screenshots दिखाओ", "show the screenshots from Mail"),
            ("इस तस्वीर में tax शब्द जोड़ दो", "add the word tax to it"),
            ("isme tax shabd jodo", "add the word tax to it"),
            ("tax शब्द जोड़ो", "add the word tax to it"),
            (
                "दूसरी वाली में tax शब्द जोड़ो",
                "add the word tax to the second one",
            ),
            ("इसमें tax जोड़ो", "add tax to it"),
            ("original हटा दो", "delete the original"),
            ("ओरिजिनल को डिलीट करो", "delete the original"),
            ("उसे हटाओ", "delete it"),
            ("सब कुछ हटाओ", "delete all of them"),
            ("सारी तस्वीरें दिखाओ", "show all pictures"),
            (
                "original वाली तस्वीर हटाओ",
                "delete the picture with original",
            ),
        ] {
            assert_eq!(in_english(said).as_deref(), Some(english), "{said}");
        }
    }

    #[test]
    fn tamil_becomes_the_same_in_english() {
        for (said, english) in [
            ("என் படங்களை காட்டு", "show my pictures"),
            ("en padangal kaattu", "show my pictures"),
            ("நேத்து எடுத்த படத்தை காட்டு", "show the picture from yesterday"),
            (
                "போன வாரம் எடுத்த படங்களை காட்டு",
                "show the pictures from last week",
            ),
            (
                "invoice இருக்கிற படத்தை தேடு",
                "find the picture with invoice",
            ),
            ("இரண்டாவதை திற", "open the second one"),
            ("rendavadhu open pannu", "open the second one"),
            ("இதை நீக்கு", "delete it"),
            ("வீடியோ மட்டும் காட்டு", "show only video"),
            ("கடைசி ஸ்கிரீன்ஷாட்டை காட்டு", "show the last screenshot"),
            ("இதில் tax என்ற வார்த்தையை சேர்", "add the word tax to it"),
            ("இந்த படத்துல tax வார்த்தையை சேர்", "add the word tax to it"),
            ("இதுல tax add பண்ணு", "add tax to it"),
            ("ஒரிஜினலை நீக்கு", "delete the original"),
            ("அதை நீக்கு", "delete it"),
            ("எல்லாத்தையும் நீக்கு", "delete all of them"),
            ("எல்லா படங்களையும் காட்டு", "show all pictures"),
        ] {
            assert_eq!(in_english(said).as_deref(), Some(english), "{said}");
        }
    }

    /// Most of what people add goes somewhere else: on a list, into a calendar, to a sum or into a document.
    #[test]
    fn only_words_for_the_picture_are_added_to_it() {
        for said in [
            "शॉपिंग लिस्ट में आलू, प्याज और टमाटर जोड़ दो",
            "shopping list mein doodh jodo",
            "इस लिस्ट में दूध जोड़ो",
            "इस महीने का खर्चा जोड़ के बताओ, दूध 1740, सब्जी 2450, राशन 5200",
            "कैलकुलेटर खोलो, 250 में 75 जोड़ो और फिर 5 से भाग दो",
            "12 और 30 जोड़ो",
            "कल 11 बजे client के साथ meeting है, calendar में add कर दो और 10 मिनट पहले remind करना",
            "contact में नया number जोड़ो",
            "शॉपिंग लिस्ट में दूध शब्द जोड़ो",
            "इसमें tax शब्द जोड़ो और मारा को भेजो",
            "என் resume-ல last job add பண்ணணும், அப்புறம் PDF-ஆ save பண்ணு",
            "என் resume-ல last job add பண்ணு",
            "ஷாப்பிங் லிஸ்ட்ல பால் சேர்",
            "இந்த லிஸ்ட்ல பால் சேர்",
            "50 கூட 20 சேர்",
        ] {
            assert_eq!(in_english(said), None, "{said}");
        }
    }

    #[test]
    fn what_is_about_something_else_stays_as_it_is() {
        for said in [
            "",
            "।",
            "show my pictures",
            "open the second one",
            "स्क्रीनशॉट लो",
            "ஸ்கிரீன்ஷாட் எடு",
            "Calculator खोलो",
            "रवि को तस्वीर भेजो",
            "मौसम दिखाओ",
            "दिल्ली का मौसम दिखाओ",
            "நல்ல படம்",
            "मेरी मूल बिल हटाओ",
            "original दिखाओ",
        ] {
            assert_eq!(in_english(said), None, "{said}");
        }
    }
}
