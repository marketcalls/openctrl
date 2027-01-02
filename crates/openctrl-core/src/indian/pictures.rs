//! The words of Hindi and Tamil for the editor of pictures, in their own letters and in Latin ones. People mix them with the English
//! names of the tools: "Save पर एक लाल arrow लगाओ", "Save-ல ஒரு arrow போடு".

use super::orders::{DELETE, GIVE};
use super::{
    ADDED, AT_THE_END, CLOSED, DO, DOES, DOING, THAT_ONE, THIS, WRITE, is, is_turned_by_na,
};

/// What an English word is called. The first list that has a word counts.
type Words = &'static [(&'static str, &'static [&'static str])];

const COLORS: Words = &[
    (
        "red",
        &[
            "लाल",
            "laal",
            "lal",
            "रेड",
            "சிவப்பு",
            "சிவப்பா",
            "சிவப்பாக",
            "சிகப்பு",
            "சிகப்பா",
            "ரெட்",
            "sivappu",
            "sivappa",
            "sigappu",
            "sigappa",
        ],
    ),
    (
        "blue",
        &[
            "नीला",
            "नीली",
            "नीले",
            "neela",
            "neeli",
            "nila",
            "ब्लू",
            "நீலம்",
            "நீல",
            "நீலமா",
            "நீலமாக",
            "ப்ளூ",
            "புளூ",
            "neelam",
            "neelama",
        ],
    ),
    (
        "green",
        &[
            "हरा",
            "हरी",
            "हरे",
            "hara",
            "ग्रीन",
            "பச்சை",
            "பச்சையா",
            "பச்சையாக",
            "கிரீன்",
            "pachai",
            "pachaiya",
            "pacha",
        ],
    ),
    (
        "yellow",
        &[
            "पीला",
            "पीली",
            "पीले",
            "peela",
            "peeli",
            "pila",
            "மஞ்சள்",
            "மஞ்சளா",
            "manjal",
            "manjala",
        ],
    ),
    (
        "black",
        &[
            "काला",
            "काली",
            "काले",
            "kaala",
            "kala",
            "kaali",
            "கருப்பு",
            "கறுப்பு",
            "கருப்பா",
            "karuppu",
            "karuppa",
        ],
    ),
    (
        "white",
        &[
            "सफेद",
            "सफ\u{93c}ेद",
            "safed",
            "safaid",
            "வெள்ளை",
            "வெள்ளையா",
            "vellai",
            "vellaiya",
        ],
    ),
    ("orange", &["नारंगी", "narangi", "ஆரஞ்சு"]),
    ("pink", &["गुलाबी", "gulabi"]),
];

const THINGS: Words = &[
    (
        "arrow",
        &[
            "तीर",
            "teer",
            "tir",
            "एरो",
            "ऐरो",
            "ஏரோ",
            "அம்பு",
            "அம்புக்குறி",
            "ambu",
            "ambukuri",
        ],
    ),
    (
        "box",
        &[
            "बॉक्स",
            "डिब्बा",
            "dabba",
            "பாக்ஸ்",
            "பெட்டி",
            "petti",
            "கட்டம்",
            "kattam",
        ],
    ),
    (
        "circle",
        &[
            "गोला",
            "gola",
            "घेरा",
            "ghera",
            "सर्कल",
            "வட்டம்",
            "vattam",
            "சர்க்கிள்",
        ],
    ),
    ("line", &["लाइन", "रेखा", "rekha", "லைன்", "கோடு", "kodu"]),
    ("check", &["சரிகுறி", "टिक"]),
    ("text", &["टेक्स्ट", "டெக்ஸ்ட்"]),
    ("number", &["नंबर", "नम्बर", "நம்பர்", "எண்", "nambar"]),
    (
        "first",
        &[
            "पहला",
            "पहले",
            "पहली",
            "pehla",
            "pehle",
            "முதல்",
            "முதலாவது",
            "mudhal",
            "muthal",
        ],
    ),
    (
        "second",
        &[
            "दूसरा",
            "दूसरे",
            "दूसरी",
            "doosra",
            "dusra",
            "doosre",
            "இரண்டாவது",
            "ரெண்டாவது",
            "rendavadhu",
            "irandavadhu",
        ],
    ),
    (
        "third",
        &[
            "तीसरा",
            "तीसरे",
            "teesra",
            "tisra",
            "மூணாவது",
            "மூன்றாவது",
            "moonavadhu",
        ],
    ),
    (
        "last",
        &[
            "आखिरी",
            "आख़िरी",
            "aakhri",
            "akhri",
            "aakhiri",
            "கடைசி",
            "kadaisi",
        ],
    ),
    ("a", &["एक", "ek", "ஒரு", "oru"]),
    (
        "the picture",
        &[
            "तस्वीर",
            "tasveer",
            "फोटो",
            "चित्र",
            "படம்",
            "படத்தை",
            "padam",
            "padatha",
        ],
    ),
    (
        "everything",
        &[
            "सब",
            "sab",
            "सबको",
            "sabko",
            "सबकुछ",
            "எல்லாம்",
            "எல்லாத்தையும்",
            "ellam",
            "ellathaiyum",
        ],
    ),
    ("dashed", &["टूटी"]),
    (
        "small",
        &["छोटा", "छोटी", "chhota", "chota", "சின்ன", "chinna"],
    ),
    ("big", &["बड़ा", "बड़ी", "bada", "badi", "பெரிய", "periya"]),
    ("thick", &["मोटा", "मोटी", "mota", "moti"]),
    ("thin", &["पतला", "पतली", "patla", "patli"]),
];

/// How something becomes, before "make" or "do".
const BECOMES: Words = &[
    (
        "bigger",
        &[
            "बड़ा",
            "बड़ी",
            "बडा",
            "बड\u{93c}ा",
            "bada",
            "badi",
            "bara",
            "பெருசா",
            "பெருசு",
            "பெரிசா",
            "பெரிதா",
            "பெரிதாக",
            "perusa",
            "perusu",
            "perisa",
            "peridha",
        ],
    ),
    (
        "smaller",
        &[
            "छोटा",
            "छोटी",
            "chhota",
            "chota",
            "choti",
            "chhoti",
            "சின்னதா",
            "சின்னது",
            "சிறுசா",
            "சிறிதா",
            "சிறிதாக",
            "chinnadha",
            "chinnadhu",
            "chinnatha",
            "sirusa",
            "siridha",
        ],
    ),
    (
        "thicker",
        &["मोटा", "मोटी", "mota", "moti", "தடிமனா", "தடியா", "thadiya"],
    ),
    (
        "thinner",
        &["पतला", "पतली", "patla", "patli", "மெல்லிசா", "mellisa"],
    ),
];

/// One word for all of it in Tamil.
const MADE: Words = &[
    (
        "bigger",
        &[
            "பெருசாக்கு",
            "பெரிசாக்கு",
            "பெரிதாக்கு",
            "perusaakku",
            "perusakku",
            "perithakku",
        ],
    ),
    (
        "smaller",
        &[
            "சின்னதாக்கு",
            "சிறுசாக்கு",
            "சிறிதாக்கு",
            "chinnathakku",
            "chinnadhakku",
            "sirusakku",
        ],
    ),
    (
        "red",
        &["சிவப்பாக்கு", "சிகப்பாக்கு", "sivappakku", "sivappaakku"],
    ),
    ("blue", &["நீலமாக்கு", "neelamakku", "neelamaakku"]),
    ("green", &["பச்சையாக்கு", "pachaiyakku", "pachaiyaakku"]),
    ("yellow", &["மஞ்சளாக்கு", "manjalakku", "manjalaakku"]),
];

const LITTLE: &[&str] = &[
    "थोड़ा",
    "थोड़ी",
    "थोडा",
    "थोड\u{93c}ा",
    "thoda",
    "thodi",
    "thora",
    "ज़रा",
    "जरा",
    "zara",
    "கொஞ்சம்",
    "konjam",
    "koncham",
];

/// Behind the thing that it belongs to. "के" and "க்கு" may stand between.
const PLACES: Words = &[
    (
        "next to",
        &[
            "पास",
            "पास में",
            "बगल में",
            "बगल",
            "साथ में",
            "paas",
            "paas mein",
            "pas",
            "bagal mein",
            "bagal me",
            "bagal",
            "பக்கத்துல",
            "பக்கத்தில",
            "பக்கத்தில்",
            "பக்கத்திலே",
            "அருகில்",
            "pakkathula",
            "pakkathil",
            "pakkathile",
            "arugil",
        ],
    ),
    (
        "below",
        &[
            "नीचे",
            "neeche",
            "niche",
            "கீழ",
            "கீழே",
            "keezha",
            "keezhe",
            "kizhe",
            "kila",
            "keela",
        ],
    ),
    ("above", &["ऊपर", "upar", "oopar"]),
    (
        "around",
        &[
            "चारों ओर",
            "चारों तरफ",
            "आस पास",
            "charon taraf",
            "charo taraf",
            "charon or",
            "aas paas",
            "சுத்தி",
            "சுற்றி",
            "suthi",
            "sutri",
            "suththi",
        ],
    ),
    (
        "on",
        &[
            "पर",
            "पे",
            "par",
            "pe",
            "ல",
            "ல்",
            "இல்",
            "la",
            "மேல",
            "மேலே",
            "மேல்",
            "mela",
            "mele",
            "mel",
        ],
    ),
];
const OF: &[&str] = &[
    "के",
    "की",
    "का",
    "ke",
    "ki",
    "ka",
    "க்கு",
    "ku",
    "kku",
    "ukku",
    "உக்கு",
];

const IT: &[&str] = &[
    "इस",
    "इसको",
    "is",
    "isko",
    "isse",
    "usse",
    "இத",
    "இது",
    "idha",
    "idhai",
    "itha",
    "ithai",
    "idhu",
    "இதுக்கு",
    "idhukku",
    "ithukku",
];
/// "Its", before the word for the place.
const ITS: &[&str] = &["इसके", "इसकी", "iske", "uske", "उसके"];

const OBJECT: &[&str] = &[
    "a", "को", "ko", "ஐ", "யை", "வை", "வ", "ai", "ah", "va", "yai",
];
/// "That", behind what somebody says, and the end of a word that says how something becomes.
const SAID: &[&str] = &["nu", "ன்னு", "னு", "என்று", "என", "endru", "enru", "कि", "ki"];
const BECOMING: &[&str] = &[
    "ஆ",
    "ஆக",
    "aa",
    "ah",
    "aaga",
    "aga",
    "का",
    "ka",
    "color",
    "colour",
    "रंग",
    "rang",
    "कलर",
    "கலர்",
];

const PUT: &[&str] = &[
    "लगाओ",
    "लगाइए",
    "लगाना",
    "डालो",
    "डालिए",
    "रखो",
    "रखिए",
    "बनाओ",
    "बनाइए",
    "खींचो",
    "खीचो",
    "lagao",
    "lagaiye",
    "lagana",
    "daalo",
    "dalo",
    "rakho",
    "banao",
    "banaiye",
    "kheencho",
    "khincho",
    "போடு",
    "போடுங்க",
    "போட்டுடு",
    "போட்டுவிடு",
    "வை",
    "வைங்க",
    "வரை",
    "வரைங்க",
    "podu",
    "podunga",
    "vechu",
    "vechidu",
    "vechudu",
    "வெச்சிடு",
    "போட்டுடுங்க",
    "pottudu",
    "vai",
    "vainga",
    "varai",
];
const PUT_BEGUN: &[&str] = &[
    "लगा",
    "डाल",
    "रख",
    "बना",
    "खींच",
    "laga",
    "daal",
    "dal",
    "rakh",
    "bana",
    "kheench",
];
const HIDE: &[&str] = &[
    "छुपाओ",
    "छिपाओ",
    "छुपाइए",
    "छिपाइए",
    "छुपाना",
    "chhupao",
    "chupao",
    "chhipao",
    "chipao",
    "மறை",
    "மறைச்சிடு",
    "மறைச்சுடு",
    "மறைத்துவிடு",
    "மறைங்க",
    "marai",
    "maraichidu",
    "maraichudu",
    "marachidu",
    "maraichidunga",
    "maraichudunga",
    "maraichirunga",
    "மறைச்சிடுங்க",
    "மறைச்சுடுங்க",
];
const HIDE_BEGUN: &[&str] = &["छुपा", "छिपा", "chhupa", "chupa", "chhipa", "chipa"];
const DELETE_BEGUN: &[&str] = &["हटा", "मिटा", "hata", "mita"];
const WRITES: &[&str] = &[
    "ezhudhu",
    "ezhuthidu",
    "எழுதிடு",
    "eludhu",
    "likhiye",
    "likhna",
    "लिखना",
];
const WRITE_BEGUN: &[&str] = &["लिख", "likh"];
/// "Make it", as in "red ஆ மாத்து".
const MAKE: &[&str] = &[
    "बनाओ",
    "banao",
    "மாத்து",
    "மாத்துங்க",
    "மாற்று",
    "maathu",
    "maathunga",
    "mathu",
    "maatru",
    "ஆக்கு",
    "aakku",
    "akku",
];
const BACK: &[&str] = &["वापस", "wapas", "vapas", "waapas", "வாபஸ்"];
const TAKE: &[&str] = &["लो", "ले", "lo", "le", "எடு", "edu"];
/// English verbs that people say with "do" behind them: "delete करो", "save பண்ணு".
const WITH_DO: &[(&str, &[&str])] = &[
    ("delete", &["delete", "remove", "डिलीट", "டெலிட்"]),
    ("hide", &["hide", "हाइड", "ஹைட்"]),
    ("blur", &["blur", "ब्लर"]),
    ("write", &["write", "type", "टाइप", "டைப்"]),
    ("put", &["add", "put", "draw", "ऐड", "ஆட்"]),
    ("copy", &["copy", "कॉपी", "காப்பி"]),
    ("save", &["save", "सेव", "சேவ்"]),
    ("undo", &["undo", "अनडू", "அன்டூ"]),
    ("redo", &["redo"]),
    ("print", &["print", "प्रिंट", "பிரிண்ட்"]),
    ("close", &["close"]),
    ("highlight", &["highlight", "mark", "हाइलाइट"]),
    ("underline", &["underline"]),
    ("circle", &["circle"]),
];

/// "Even bigger" is one step, and "much bigger" is two.
const EVEN: &[&str] = &["और", "aur", "இன்னும்", "innum"];
const MUCH: &[&str] = &["बहुत", "bahut", "bohot", "ரொம்ப", "romba", "நிறைய", "niraya"];
/// "Save it and then", in one word.
const HAVING_DONE: &[&str] = &["करके", "karke", "கேட்டு"];
/// "Do it" in Tamil, as people say it to somebody whom they know well.
const DO_IT: &[&str] = &[
    "pannidu",
    "pannidunga",
    "pannudu",
    "பண்ணிடு",
    "பண்ணிடுங்க",
    "பண்ணிரு",
    "panniru",
];

/// What is to be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verb {
    Put,
    Hide,
    Write,
    Delete,
    /// Something becomes different: "laal karo".
    Make,
    /// The same, with what it becomes in English.
    Made(&'static str),
    /// An English verb that stands before its object.
    English(&'static str),
}

fn english(of: Words, word: &str) -> Option<&'static str> {
    let found = of.iter().find(|(_, all)| is(all, word));
    found.map(|(english, _)| *english)
}

fn does_it(word: &str) -> bool {
    [DO, DOES, DOING, DO_IT, HAVING_DONE]
        .iter()
        .any(|all| is(all, word))
}

/// How many words from here on only say to do it, such as "कर दो".
fn doing(words: &[&str]) -> usize {
    let is_one =
        |word: &&&str| does_it(word) || [ADDED, GIVE, TAKE].iter().any(|all| is(all, word));
    words.iter().take_while(is_one).count()
}

/// The verb that begins here, and how many words it has with everything that only belongs to it.
pub(crate) fn verb(words: &[&str]) -> Option<(Verb, usize)> {
    let (first, rest) = words.split_first()?;
    let gives = rest
        .first()
        .is_some_and(|word| is(GIVE, word) || is(&["दे", "de"], word));
    let (verb, length) = if is(HIDE, first) {
        (Verb::Hide, 1)
    } else if is(DELETE, first) {
        (Verb::Delete, 1)
    } else if is(WRITES, first) || is(WRITE, first) {
        (Verb::Write, 1)
    } else if let Some(made) = english(MADE, first) {
        (Verb::Made(made), 1)
    } else if gives && is(HIDE_BEGUN, first) {
        (Verb::Hide, 2)
    } else if gives && is(DELETE_BEGUN, first) {
        (Verb::Delete, 2)
    } else if gives && is(WRITE_BEGUN, first) {
        (Verb::Write, 2)
    } else if gives && is(PUT_BEGUN, first) || is(PUT, first) {
        (Verb::Put, if is(PUT, first) { 1 } else { 2 })
    } else if is(MAKE, first) {
        (Verb::Make, 1)
    } else {
        with_do(first, rest)?
    };
    if words.len() > length && is_turned_by_na(&words[..=length]) {
        return None;
    }
    // "Na", "da" and "please" say nothing more.
    let small = words[length..].iter();
    let small = small.take_while(|word| {
        is(AT_THE_END, word) || is(ADDED, word) || is(&["please", "प्लीज़"], word)
    });
    Some((verb, length + small.count()))
}

fn with_do(first: &str, rest: &[&str]) -> Option<(Verb, usize)> {
    let behind = doing(rest);
    let does = rest.first().is_some_and(|word| does_it(word));
    if is(BACK, first) && (does || rest.first().is_some_and(|word| is(TAKE, word))) {
        return Some((Verb::English("undo"), 1 + behind.max(1)));
    }
    if is(CLOSED, first) && does {
        return Some((Verb::English("close"), 1 + behind));
    }
    if let Some((verb, _)) = WITH_DO
        .iter()
        .find(|(_, all)| is(all, first))
        .filter(|_| does)
    {
        let verb = match *verb {
            "put" => Verb::Put,
            "hide" => Verb::Hide,
            "write" => Verb::Write,
            "delete" => Verb::Delete,
            verb => Verb::English(verb),
        };
        return Some((verb, 1 + behind));
    }
    // "Do" alone is an English word, and "two" in Hindi.
    let is_make = is(DOES, first) || is(&["कर", "kar"], first) && doing(rest) > 0;
    is_make.then(|| (Verb::Make, 1 + behind))
}

/// A verb of these languages. Behind it, "hide karo" hides nothing that is called "karo". "Do" is an English word, too.
pub(crate) fn is_a_verb(word: &str) -> bool {
    let all = [PUT, HIDE, DELETE, WRITE, WRITES, MAKE];
    word != "do" && (does_it(word) || all.iter().any(|all| is(all, word)))
}

/// "Ravi ko mail likho" and "Sam ku ... type pannu" are for somebody, and not for the picture.
pub(crate) fn is_for_somebody(words: &[&str]) -> bool {
    const TO: &[&str] = &[
        "ko",
        "को",
        "ku",
        "kku",
        "ukku",
        "க்கு",
        "உக்கு",
        "kitta",
        "கிட்ட",
    ];
    // "மீராவுக்கு … எழுது", and not "Save-க்கு பக்கத்துல …".
    let has_ending = |word: &&str| word.ends_with("க்கு") || word.ends_with("கிட்ட");
    let is_whom = words.first().is_some_and(has_ending) && place(&words[1..]).is_none();
    let mut others = words.get(1).into_iter().chain(words.last());
    is_whom || others.any(|word| is(TO, word))
}

/// "Notes me likho" is for an app. "Click me" can stand on a button, so the English "me" needs such a word before it.
pub(crate) fn is_in_something(words: &[&str]) -> bool {
    const IN: &[&str] = &["में", "मे", "mein", "ல", "ல்", "உள்ள", "la", "ulla"];
    const PLACES: &[&str] = &[
        "note", "notes", "document", "doc", "file", "sheet", "mail", "email", "chat", "message",
        "browser", "search", "diary", "calendar",
    ];
    match words {
        [.., place, "me"] => is(PLACES, place),
        [_, .., last] => is(IN, last),
        _ => false,
    }
}

/// Whether another order comes, although nobody has said "and".
pub(crate) fn goes_on(word: &str) -> bool {
    is(HAVING_DONE, word)
}

/// The English word for where something is, and how many words say it here: "ke paas" and "पर".
pub(crate) fn place(words: &[&str]) -> Option<(&'static str, usize)> {
    let of = usize::from(words.first().is_some_and(|word| is(OF, word)));
    let rest = &words[of..];
    let length = |known: &str| {
        let mut count = 0;
        let mut all = known.split(' ');
        let fits = all.all(|known| {
            count += 1;
            rest.get(count - 1).is_some_and(|word| *word == known)
        });
        fits.then_some(count)
    };
    let fitting = |(english, all): &(&'static str, &[&str])| {
        let longest = all.iter().filter_map(|known| length(known)).max()?;
        Some((*english, of + longest))
    };
    PLACES
        .iter()
        .filter_map(fitting)
        .max_by_key(|(_, length)| *length)
}

/// "It", and "its" before the word for a place.
pub(crate) fn is_it(word: &str) -> bool {
    [IT, ITS, THIS, THAT_ONE].iter().any(|list| is(list, word))
}

pub(crate) fn is_object(word: &str) -> bool {
    is(OBJECT, word)
}

/// How much of it: "a little", "much", and "even", which says nothing more.
pub(crate) fn how_much(word: &str) -> Option<&'static str> {
    match () {
        () if is(LITTLE, word) => Some("a little "),
        () if is(MUCH, word) => Some("much "),
        () if is(EVEN, word) => Some(""),
        () => None,
    }
}

/// "The color of" an arrow: "ka rang", "color".
pub(crate) fn is_its_color(words: &[&str]) -> usize {
    const COLOR: &[&str] = &[
        "रंग",
        "rang",
        "कलर",
        "கலர்",
        "color",
        "colour",
        "நிறம்",
        "niram",
    ];
    match words {
        [.., of, color] if is(COLOR, color) && is(OF, of) => 2,
        [.., color] if is(COLOR, color) => 1,
        _ => 0,
    }
}

/// "Sab kuch private" is everything private, and no name.
pub(crate) fn is_private(words: &[&str]) -> bool {
    const ALL: &[&str] = &[
        "सब",
        "सबकुछ",
        "कुछ",
        "सारा",
        "सारी",
        "sab",
        "sabkuch",
        "kuch",
        "saara",
        "saari",
        "எல்லா",
        "எல்லாம்",
        "ella",
        "ellam",
        "ellaa",
    ];
    const PRIVATE: &[&str] = &[
        "private",
        "personal",
        "निजी",
        "प्राइवेट",
        "पर्सनल",
        "niji",
        "பிரைவேட்",
        "பர்சனல்",
        "தனிப்பட்ட",
    ];
    words.iter().any(|word| is(PRIVATE, word))
        && words.iter().all(|word| {
            is(PRIVATE, word) || is(ALL, word) || is(&["info", "data", "details"], word)
        })
}

/// What only ends a text or a color, as in "click here nu" and "red ah".
pub(crate) fn ends_a_text(word: &str) -> bool {
    is(SAID, word)
}

pub(crate) fn ends_a_look(word: &str) -> bool {
    is(BECOMING, word)
}

/// A color or a size that something is to have from now on.
pub(crate) fn look(word: &str) -> Option<&'static str> {
    english(BECOMES, word).or_else(|| english(COLORS, word))
}

/// A word that describes what is put, or the thing itself.
pub(crate) fn noun(word: &str) -> Option<&'static str> {
    english(COLORS, word).or_else(|| english(THINGS, word))
}

/// "And" and "then", between two orders.
pub(crate) fn is_and(word: &str) -> bool {
    const AND: &[&str] = &[
        "और",
        "फिर",
        "तो",
        "aur",
        "phir",
        "fir",
        "and",
        "then",
        "மற்றும்",
        "அப்புறம்",
        "அப்பறம்",
        "பிறகு",
        "matrum",
        "appuram",
        "apram",
        "apuram",
        "உடனே",
        "बाद",
        "baad",
        "उसके",
        "uske",
    ];
    is(AND, word)
}

/// Whether somebody wants something of a picture, although nobody here knows exactly what.
pub(crate) fn speaks_of_one(words: &[&str]) -> bool {
    let verbs: Vec<_> = (0..words.len())
        .filter_map(|at| verb(&words[at..]))
        .collect();
    let is_thing = |word: &&str| {
        is_it(word)
            || noun(word).is_some()
            || look(word).is_some()
            || ["arrow", "box", "picture"].contains(word)
    };
    // Only a picture is written on here.
    let is_certain =
        |(verb, _): &(Verb, usize)| matches!(verb, Verb::Write | Verb::Hide | Verb::Delete);
    verbs.iter().any(is_certain) || !verbs.is_empty() && words.iter().any(is_thing)
}
