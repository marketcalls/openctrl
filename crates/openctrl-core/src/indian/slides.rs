//! Whether somebody orders slides in Hindi or Tamil, or in one of their neighbours: "पानी पर एक प्रेजेंटेशन बनाओ", "ஒரு ppt பண்ணு". The
//! English words are written in the letters of the language or in Latin ones, and in Tamil they grow at their end.

use super::orders::{DELETE, DO_NOT, GIVE, NOT, NOT_NEEDED, wants_a_change};
use super::{DOES, ONE, WRITE, is, without_endings};
use crate::spoken::plain_words;

/// "Presentation" is spelled in many ways, and all of them begin and go on like this. Without the dot below, see [`plain`].
const PRESENTATION: &[(&str, &[&str])] = &[
    ("प्र", &["टेश", "टेसन"]),
    ("பிர", &["டேஷ", "டேச"]),
    ("ப்ர", &["டேஷ", "டேச"]),
    ("ప్ర", &["టేష"]),
    ("ಪ್ರ", &["ಟೇಶ", "ಟೇಷ"]),
    ("പ്ര", &["ന്റേഷ", "ൻ്റേഷ"]),
    ("প্র", &["টেশ"]),
    ("પ્ર", &["ટેશ"]),
    ("ਪ੍ਰ", &["ਟੇਸ"]),
    ("پریز", &["ٹیشن"]),
    ("presentation", &[""]),
    ("ppt", &[""]),
];
/// The beginnings of the words of the languages themselves, and of "PPT" as it is spoken.
const WHOLE: &[&str] = &[
    "प्रस्तुति",
    "सादरीकरण",
    "पीपीटी",
    "விளக்கக்காட்சி",
    "பிபிடி",
    "பிபிட்டி",
];
/// The beginnings of "slide"
const SLIDE: &[&str] = &[
    "स्लाइड",
    "स्लाईड",
    "ஸ்லைட",
    "స్లైడ",
    "ಸ್ಲೈಡ",
    "സ്ലൈഡ",
    "স্লাইড",
    "સ્લાઇડ",
    "સ્લાઈડ",
    "ਸਲਾਈਡ",
    "سلائیڈ",
];
const LATIN_SLIDE: &[&str] = &["slide", "slides", "slideshow", "deck"];

/// "Make", said as an order
const MAKE: &[&str] = &[
    "बनाओ",
    "बनाइए",
    "बनाइये",
    "बनाएं",
    "बनाएँ",
    "बनाना",
    "बनवा",
    "banao",
    "banaiye",
    "banaiyega",
    "banva",
    "உருவாக்கு",
    "உருவாக்குங்க",
    "உருவாக்குங்கள்",
    "உருவாக்கவும்",
    "உருவாக்கிடு",
    "uruvakku",
    "uruvaakku",
    "uruvakkunga",
    "தயாரி",
    "தயாரிக்கவும்",
    "thayari",
    "ഉണ്ടാക്കൂ",
    "ഉണ്ടാക്കുക",
    "ഉണ്ടാക്ക്",
    "തയ്യാറാക്കൂ",
    "বানাও",
    "বানান",
    "બનાવો",
    "ਬਣਾਓ",
    "بناؤ",
    "بنائیں",
];
/// "Do", where it is the usual word for "make"
const DO_IS_MAKE: &[&str] = &[
    "பண்ணு",
    "பண்ணுங்க",
    "பண்ணுங்கள்",
    "பண்ணவும்",
    "பண்ணிடு",
    "செய்",
    "செய்யுங்கள்",
    "செய்யவும்",
    "pannu",
    "pannunga",
    "pannidu",
    "sei",
    "seyyunga",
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
];
/// With "do" behind them
const READY: &[&str] = &[
    "तैयार",
    "तयार",
    "रेडी",
    "क्रिएट",
    "जनरेट",
    "डिजाइन",
    "मेक",
    "taiyar",
    "taiyaar",
    "tayyar",
    "tayar",
    "தயார்",
    "ரெடி",
    "கிரியேட்",
    "உருவாக்கம்",
    "thayar",
    "thayaar",
    "ready",
    "create",
    "make",
    "generate",
    "design",
    "prepare",
    "తయారు",
    "ತಯಾರು",
    "തയ്യാർ",
    "তৈরি",
    "তৈরী",
    "તૈયાર",
    "ਤਿਆਰ",
    "تیار",
];
/// With "give" or "can you" behind them
const BEGUN: &[&str] = &[
    "बना",
    "बनाकर",
    "बनाके",
    "bana",
    "banakar",
    "banake",
    "பண்ணி",
    "பண்ண",
    "செய்து",
    "செஞ்சு",
    "செய்ய",
    "உருவாக்கி",
    "உருவாக்க",
    "தயாரித்து",
    "panni",
    "panna",
    "senju",
    "seyya",
    "uruvakki",
];
const GIVES: &[&str] = &[
    "दे",
    "दोगे",
    "देंगे",
    "सकते",
    "सकती",
    "de",
    "doge",
    "denge",
    "sakte",
    "sakti",
    "கொடு",
    "கொடுங்க",
    "கொடுங்கள்",
    "குடு",
    "குடுங்க",
    "தா",
    "தாங்க",
    "தாருங்கள்",
    "தர",
    "முடியுமா",
    "kodu",
    "kodunga",
    "kudu",
    "kudunga",
    "thaa",
    "tha",
    "thaanga",
    "mudiyuma",
];
/// Both in one word
const BEGUN_AND_GIVES: &[&str] = &[
    "பண்ணிக்கொடு",
    "பண்ணிக்குடு",
    "பண்ணித்தா",
    "செய்துகொடு",
    "உருவாக்கிக்கொடு",
    "உருவாக்கித்தா",
    "banado",
];

/// "I need". Only with "one", a number or what it is about, because "I need the presentation" looks for one.
const NEEDS: &[&str] = &[
    "चाहिए",
    "चाहिये",
    "पाहिजे",
    "chahiye",
    "chaiye",
    "chahie",
    "வேணும்",
    "வேண்டும்",
    "venum",
    "vendum",
    "కావాలి",
    "kavali",
    "ಬೇಕು",
    "beku",
    "വേണം",
    "venam",
    "চাই",
    "লাগবে",
    "જોઈએ",
    "ਚਾਹੀਦੀ",
    "چاہیے",
];
const ABOUT: &[&str] = &[
    "पर",
    "बारे",
    "par",
    "pe",
    "baare",
    "bare",
    "பற்றி",
    "பத்தி",
    "குறித்து",
    "patri",
    "pathi",
    "paththi",
    "గురించి",
    "ಬಗ್ಗೆ",
    "নিয়ে",
    "વિશે",
    "ਬਾਰੇ",
    "پر",
    "بارے",
];

/// They may stand between the slides and the verb. Anything else there is what is made, such as a mail about them.
const LITTLE: &[&str] = &[
    "को",
    "मुझे",
    "मेरे",
    "लिए",
    "हमारे",
    "भी",
    "अभी",
    "जल्दी",
    "और",
    "अच्छी",
    "अच्छा",
    "नई",
    "फाइल",
    "शो",
    "की",
    "ko",
    "mujhe",
    "mere",
    "liye",
    "bhi",
    "abhi",
    "jaldi",
    "aur",
    "achhi",
    "acchi",
    "nayi",
    "file",
    "show",
    "ஒண்ணு",
    "ஒன்று",
    "எனக்கு",
    "நல்ல",
    "நல்லா",
    "சீக்கிரம்",
    "இப்போ",
    "ஐ",
    "ஆ",
    "ஆக",
    "அ",
    "ஃபைல்",
    "ஷோ",
    "onnu",
    "onnai",
    "enakku",
    "nalla",
    "seekiram",
    "ippo",
    "please",
    "ah",
    "aa",
    "ai",
    "ಒಂದು",
    "ഒരു",
    "একটা",
];
const MOST_BETWEEN: usize = 4;

/// "Add" for a slide
const ADDS: &[&str] = &[
    "जोड़ो",
    "जोडो",
    "डालो",
    "लगाओ",
    "jodo",
    "daalo",
    "dalo",
    "lagao",
    "சேர்",
    "சேர்க்கவும்",
    "சேர்த்துடு",
    "சேருங்க",
    "போடு",
    "போடுங்க",
    "ser",
    "serthudu",
    "podu",
    "podunga",
];
const ADDS_WITH_DO: &[&str] = &["add", "insert", "ऐड", "एड", "ஆட்"];
/// What makes something else of it: "इसे प्रेजेंटेशन में बदल दो"
const TURNS: &[&str] = &[
    "बदल",
    "बदलो",
    "badal",
    "badlo",
    "convert",
    "மாத்து",
    "மாற்று",
    "மாத்துங்க",
    "maathu",
    "maatru",
];
const INTO: &[&str] = &["में", "mein", "me", "ஆ", "ஆக", "ah", "aa", "aaga"];

/// Which slide: "तीसरी स्लाइड", "ஸ்லைடு 3"
const WHICH: &[&str] = &[
    "पहली",
    "दूसरी",
    "तीसरी",
    "चौथी",
    "पाँचवीं",
    "पांचवीं",
    "छठी",
    "सातवीं",
    "आठवीं",
    "आखिरी",
    "आख़िरी",
    "pehli",
    "pahli",
    "doosri",
    "dusri",
    "teesri",
    "tisri",
    "chauthi",
    "aakhri",
    "aakhiri",
    "கடைசி",
    "முதல்",
    "kadaisi",
    "mudhal",
];
const NUMBERS: &[&str] = &[
    "दो",
    "तीन",
    "चार",
    "पाँच",
    "पांच",
    "छह",
    "सात",
    "आठ",
    "नौ",
    "दस",
    "बीस",
    "teen",
    "chaar",
    "char",
    "paanch",
    "panch",
    "saat",
    "aath",
    "das",
    "bees",
    "ரெண்டு",
    "இரண்டு",
    "மூணு",
    "மூன்று",
    "நாலு",
    "நான்கு",
    "அஞ்சு",
    "ஐந்து",
    "ஆறு",
    "ஏழு",
    "எட்டு",
    "பத்து",
    "இருபது",
    "rendu",
    "moonu",
    "naalu",
    "anju",
    "aaru",
    "ettu",
    "pathu",
];
/// The ends of "third" in Tamil
const WHICH_ENDS: &[&str] = &["ாவது", "வது", "aavadhu", "avadhu", "aavathu"];
/// The ends of "make it larger" in one word
const MAKES_IT: &[&str] = &["ாக்கு", "ாக்குங்க", "ாக்கவும்", "aakku", "aakkunga"];

/// Nothing changes on a slide that is opened or shown, and in a question nobody orders anything.
const SOMETHING_ELSE: &[&str] = &[
    "open",
    "close",
    "start",
    "show",
    "play",
    "stop",
    "share",
    "send",
    "print",
    "save",
    "बंद",
    "शुरू",
    "चालू",
    "ओपन",
    "क्लोज",
    "स्टार्ट",
    "प्ले",
    "शेयर",
    "सेंड",
    "प्रिंट",
    "सेव",
    "band",
    "bandh",
    "shuru",
    "chalu",
    "ஓபன்",
    "க்ளோஸ்",
    "ஸ்டார்ட்",
    "ஷேர்",
    "சென்ட்",
    "பிரிண்ட்",
    "சேவ்",
    "ப்ளே",
];
const HOW: &[&str] = &[
    "कैसे",
    "कब",
    "क्यों",
    "kaise",
    "kab",
    "kyon",
    "எப்படி",
    "எப்போ",
    "ஏன்",
    "eppadi",
    "eppo",
];
/// Somebody else is to do it, or it is only to be noted: "राम को बोलो कि …"
const TELLS: &[&str] = &[
    "बोलो",
    "कहो",
    "बताओ",
    "पूछो",
    "दिलाओ",
    "दिलाना",
    "bolo",
    "kaho",
    "batao",
    "pucho",
    "dilao",
    "dilana",
    "சொல்லு",
    "சொல்லுங்க",
    "சொல்",
    "கேளு",
    "sollu",
    "sollunga",
    "kelu",
];

/// Whether these words order slides or a change of some. What was said last counts.
pub(crate) fn orders_slides(text: &str) -> bool {
    const PARTS: [char; 10] = [',', '.', '!', '?', ';', ':', '।', '۔', '؟', '،'];
    let parts = text
        .lines()
        .flat_map(|line| for_openctrl(line).split(PARTS));
    let mut parts = parts.filter_map(|part| {
        let words = plain_words(&plain(&without_endings(part)));
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        says(&words)
    });
    parts.next_back() == Some(true)
}

/// A line without what somebody else is to read: "राम को लिखो: एक प्रेजेंटेशन बनाओ".
fn for_openctrl(line: &str) -> &str {
    let writes = |words: &str| {
        let words = plain_words(words);
        words.iter().any(|word| is(WRITE, word) || is(TELLS, word))
    };
    match line.split_once(':') {
        Some((before, _)) if writes(before) => before,
        _ => line,
    }
}

/// Nothing if this part of a sentence does not speak of making or changing slides.
fn says(words: &[&str]) -> Option<bool> {
    let has = |list: &[&str]| words.iter().any(|word| is(list, word));
    if has(HOW) || has(TELLS) {
        return None;
    }
    let make = (0..words.len()).find_map(|at| Some((at, makes(&words[at..])?)));
    if let Some((at, length)) = make
        && denies(words, at, at + length)
    {
        // "Don't make it long" says nothing against it.
        return (words.len() <= length + 1 || words.iter().any(|word| is_slides(word)))
            .then_some(false);
    }
    let orders = make.is_some_and(|(at, length)| is_made(words, at, at + length))
        || needs_one(words)
        || adds_a_slide(words)
        || turns_into_slides(words)
        || !has(SOMETHING_ELSE) && changes_one(words);
    orders.then_some(true)
}

/// How many of these words say to make something.
fn makes(words: &[&str]) -> Option<usize> {
    match words {
        [ready, rest @ ..] if is(READY, ready) => does(rest).map(|length| length + 1),
        [begun, gives, ..] if is(BEGUN, begun) && (is(GIVES, gives) || is(GIVE, gives)) => Some(2),
        [make, ..]
            if [MAKE, DO_IS_MAKE, BEGUN_AND_GIVES]
                .iter()
                .any(|list| is(list, make)) =>
        {
            Some(1)
        }
        _ => None,
    }
}

/// How many of these words are "do", as in "करो" and "कर दो".
fn does(words: &[&str]) -> Option<usize> {
    match words {
        [does, ..]
            if is(DOES, does)
                || is(DO_IS_MAKE, does)
                || is(&["करा", "करना", "কর", "kara", "karna"], does) =>
        {
            Some(1)
        }
        [having, gives, ..]
            if is(&["कर", "kar"], having) && (is(GIVE, gives) || is(GIVES, gives)) =>
        {
            Some(2)
        }
        _ => None,
    }
}

/// "मत बनाओ", "बनाओ मत"
fn denies(words: &[&str], from: usize, to: usize) -> bool {
    let is_no =
        |word: Option<&&str>| word.is_some_and(|word| is(NOT, word) || is(NOT_NEEDED, word));
    is_no(from.checked_sub(1).and_then(|before| words.get(before))) || is_no(words.get(to))
}

/// Whether slides are what is made there: right before the verb, as these languages say it, or right behind it.
fn is_made(words: &[&str], from: usize, to: usize) -> bool {
    let is_little = |word: &&str| is(LITTLE, word) || is(ONE, word);
    let counts = |word: Option<&&str>| word.is_some_and(|word| is_slides(word));
    let mut before = words[..from].iter().rev().take(MOST_BETWEEN + 1);
    let mut behind = words[to..].iter().take(MOST_BETWEEN + 1);
    // "चाय बनाओ presentation के लिए" makes tea.
    counts(before.find(|word| !is_little(word)))
        || words[..from].iter().all(is_little) && counts(behind.find(|word| !is_little(word)))
}

/// "मुझे बारिश पर एक प्रेजेंटेशन चाहिए"
fn needs_one(words: &[&str]) -> bool {
    let needs = |at: &usize| is(NEEDS, words[*at]) && *at > 0 && is_slides(words[at - 1]);
    (0..words.len()).find(needs).is_some_and(|at| {
        let mut others = words[..at].iter().chain(&words[at + 1..]);
        others.any(|word| is(ONE, word) || is(ABOUT, word) || is_number(word))
    })
}

/// "एक स्लाइड और जोड़ो", "ஒரு ஸ்லைடு add பண்ணு"
fn adds_a_slide(words: &[&str]) -> bool {
    (0..words.len()).any(|at| {
        let adds =
            is(ADDS, words[at]) || is(ADDS_WITH_DO, words[at]) && does(&words[at + 1..]).is_some();
        let mut before = words[..at]
            .iter()
            .rev()
            .skip_while(|word| is(LITTLE, word) || is(ONE, word));
        adds && before.next().is_some_and(|word| is_a_slide(word)) && !denies(words, at, at + 1)
    })
}

/// "इसे प्रेजेंटेशन में बदल दो", "இதை ஒரு presentation-ஆ மாத்து"
fn turns_into_slides(words: &[&str]) -> bool {
    let turns = |it: &[&str]| is_slides(it[0]) && is(INTO, it[1]) && is(TURNS, it[2]);
    words.windows(3).any(turns)
}

/// "स्लाइड 3 का शीर्षक बड़ा करो", "மூணாவது ஸ்லைடை நீக்கு"
fn changes_one(words: &[&str]) -> bool {
    let is_which = |at: Option<usize>| {
        let word = at.and_then(|at| words.get(at));
        word.is_some_and(|word| {
            is_number(word) || is(WHICH, word) || WHICH_ENDS.iter().any(|end| word.ends_with(end))
        })
    };
    let names_one = (0..words.len())
        .any(|at| is_a_slide(words[at]) && (is_which(at.checked_sub(1)) || is_which(Some(at + 1))));
    let changes = |(at, word): (usize, &&str)| {
        let begun = is(&["हटा", "मिटा", "बदल", "hata", "mita"], word)
            && words.get(at + 1).is_some_and(|it| is(GIVE, it));
        begun
            || [ADDS, DELETE, DOES, DO_IS_MAKE, MAKE, WRITE]
                .iter()
                .any(|list| is(list, word))
            || MAKES_IT.iter().any(|end| word.ends_with(end))
    };
    let says_no = |word: &&str| {
        is(NOT, word) || is(NOT_NEEDED, word) || DO_NOT.iter().any(|end| word.ends_with(end))
    };
    names_one
        && !words.iter().any(says_no)
        && (words.iter().enumerate().any(changes) || wants_a_change(&words.join(" ")))
}

fn is_slides(word: &str) -> bool {
    let begins = |(begin, parts): &(&str, &[&str])| {
        let rest = word.strip_prefix(begin);
        rest.is_some_and(|rest| parts.iter().any(|part| rest.contains(part)))
    };
    is_a_slide(word)
        || PRESENTATION.iter().any(begins)
        || WHOLE.iter().any(|begin| word.starts_with(begin))
}

fn is_a_slide(word: &str) -> bool {
    is(LATIN_SLIDE, word) || SLIDE.iter().any(|begin| word.starts_with(begin))
}

fn is_number(word: &str) -> bool {
    word.starts_with(char::is_numeric) || is(NUMBERS, word)
}

/// Without the dot below a letter, because half of all people leave it out: "प्रेज़ेंटेशन" and "प्रेजेंटेशन".
fn plain(text: &str) -> String {
    let text = text.replace('\u{95b}', "ज").replace('\u{95c}', "ड");
    text.replace('\u{a36}', "ਸ").replace('\u{93c}', "")
}
