//! "इसे वापस लो" and "இதை திரும்ப கொண்டு வா", right after openctrl has made or changed a presentation. A sentence counts only if all of
//! its words belong to it, as in [`slides::back`](crate::slides).

use super::super::orders::GIVE;
use super::super::{ADDED, DOES, is};
use super::words::{IT, ME, THIS, THIS_ONE};
use super::{is_slides, plain};
use crate::spoken::plain_words;

const UNDO: &[&str] = &[
    "undo",
    "undu",
    "अनडू",
    "अनडु",
    "अंडू",
    "अंडु",
    "अन्डू",
    "அன்டூ",
    "அண்டூ",
    "அன்டு",
    "அண்டு",
];
const REDO: &[&str] = &["redo", "रीडू", "रिडू", "रीडु", "ரீடூ", "ரிடூ", "ரீடு"];
/// "Back", with a verb behind it that says which way
const BACK: &[&str] = &[
    "वापस",
    "वापिस",
    "wapas",
    "wapis",
    "vapas",
    "vapis",
    "waapas",
    "திரும்ப",
    "திரும்பி",
    "திருப்பி",
    "வாபஸ்",
    "thirumba",
    "thirumbi",
    "thiruppi",
    "vaapas",
    "vabas",
];
const AGAIN: &[&str] = &[
    "फिर",
    "से",
    "दोबारा",
    "दुबारा",
    "phir",
    "fir",
    "se",
    "dobara",
    "dubara",
    "மறுபடி",
    "மறுபடியும்",
    "திரும்பவும்",
    "மீண்டும்",
    "marubadi",
    "marupadi",
    "marupadiyum",
    "thirumbavum",
    "meendum",
];
const TAKE: &[&str] = &[
    "लो",
    "ले",
    "लेना",
    "लें",
    "लीजिए",
    "लीजिये",
    "lo",
    "le",
    "lena",
    "lijiye",
    "எடு",
    "எடுங்க",
    "எடுங்கள்",
    "எடுத்துக்கோ",
    "எடுத்துடு",
    "எடுத்துக்கோங்க",
    "எடுத்திடு",
    "வாங்கு",
    "வாங்கிக்கோ",
    "edu",
    "edunga",
    "eduthuko",
    "eduthudu",
    "vaangu",
    "vangu",
];
const BRING: &[&str] = &[
    "लाओ",
    "ला",
    "लाना",
    "लाइए",
    "लाइये",
    "लाएं",
    "आओ",
    "चाहिए",
    "lao",
    "laao",
    "la",
    "lana",
    "laiye",
    "aao",
    "chahiye",
    "கொண்டு",
    "கொண்டுவா",
    "கொண்டா",
    "கொண்டாங்க",
    "வா",
    "வாங்க",
    "வாங்கள்",
    "வேணும்",
    "வேண்டும்",
    "குடு",
    "கொடு",
    "தா",
    "kondu",
    "konduvaa",
    "konduva",
    "vaa",
    "va",
    "vaanga",
    "venum",
    "vendum",
    "kudu",
];
/// Besides those that stand for "do" everywhere
const DO: &[&str] = &[
    "कर",
    "करना",
    "kar",
    "karna",
    "karen",
    "செய்",
    "செய்யுங்க",
    "செய்யுங்கள்",
    "செய்யவும்",
    "sei",
    "seyyunga",
    "பண்ணிடுங்க",
    "பண்ணிடுங்கள்",
    "பண்ணி",
    "விடு",
    "விடுங்க",
    "pannidunga",
    "panni",
    "vidu",
];
const TURN: &[&str] = &[
    "बना",
    "बनाओ",
    "बदलो",
    "bana",
    "banao",
    "badlo",
    "மாத்து",
    "மாத்துங்க",
    "மாத்திடு",
    "மாற்று",
    "மாற்றுங்கள்",
    "ஆக்கு",
    "maathu",
    "maatru",
    "aakku",
];
const OLD: &[&str] = &[
    "पहले",
    "पहली",
    "पुराना",
    "पुरानी",
    "पुराने",
    "pehle",
    "pahle",
    "purana",
    "purani",
    "purane",
    "பழையபடி",
    "பழைய",
    "பழசு",
    "பழசா",
    "முன்ன",
    "முன்னாடி",
    "முன்பு",
    "முன்",
    "pazhayapadi",
    "pazhaya",
    "palaya",
    "pazhasu",
    "munna",
    "munnadi",
];
/// "Like", "the one", "the last change" and the small words around them
const ABOUT_IT: &[&str] = &[
    "जैसा",
    "जैसी",
    "जैसे",
    "की",
    "का",
    "के",
    "को",
    "तरह",
    "वाला",
    "वाली",
    "वाले",
    "वर्जन",
    "वर्शन",
    "आखिरी",
    "पिछला",
    "पिछली",
    "पिछले",
    "लास्ट",
    "बदलाव",
    "चेंज",
    "सब",
    "सारा",
    "सारे",
    "जो",
    "किया",
    "उस",
    "उसको",
    "वही",
    "वे",
    "जरा",
    "प्लीज",
    "कृपया",
    "अब",
    "हां",
    "फाइल",
    "jaisa",
    "jaisi",
    "ki",
    "ka",
    "ke",
    "ko",
    "tarah",
    "wala",
    "wali",
    "wale",
    "version",
    "aakhri",
    "akhri",
    "pichla",
    "last",
    "badlav",
    "change",
    "changes",
    "sab",
    "jo",
    "kiya",
    "us",
    "usko",
    "usse",
    "wo",
    "vo",
    "zara",
    "please",
    "ab",
    "file",
    "the",
    "it",
    "that",
    "மாதிரி",
    "போல",
    "படி",
    "கடைசி",
    "கடைசியா",
    "மாற்றம்",
    "மாற்றத்தை",
    "சேஞ்ச்",
    "சேஞ்ச",
    "பண்ணின",
    "பண்ணுன",
    "செஞ்ச",
    "செய்த",
    "அத",
    "அது",
    "இது",
    "அந்த",
    "எல்லாம்",
    "எல்லாத்தையும்",
    "ப்ளீஸ்",
    "பிளீஸ்",
    "கொஞ்சம்",
    "ஃபைல்",
    "பைல்",
    "வெர்ஷன்",
    "maadiri",
    "madhiri",
    "mathiri",
    "pola",
    "kadaisi",
    "adha",
    "atha",
    "adhu",
    "athu",
    "idhu",
    "ithu",
    "andha",
    "antha",
    "ellam",
    "konjam",
];

fn words_of(text: &str) -> Vec<String> {
    plain_words(&plain(text))
}

/// Whether every word is in one of these, or is one that stands around all of them.
fn only(words: &[String], lists: &[&[&str]]) -> bool {
    let around = [ABOUT_IT, IT, THIS, THIS_ONE, ME, DOES, DO, GIVE, ADDED];
    words.iter().all(|word| {
        let is_in = |lists: &[&[&str]]| lists.iter().any(|list| is(list, word));
        is_in(lists) || is_in(&around) || is_slides(word)
    })
}

fn has(words: &[String], lists: &[&[&str]]) -> bool {
    let is_in = |word: &String| lists.iter().any(|list| is(list, word));
    words.iter().any(is_in)
}

/// "इसे वापस लो" and "undo பண்ணு". "वापस कर दो" can also mean to put something back.
pub(crate) fn surely_goes_back(text: &str) -> bool {
    let words = words_of(text);
    let undoes = has(&words, &[UNDO]) && has(&words, &[DOES, DO]) && only(&words, &[UNDO]);
    let is_taken = has(&words, &[BACK]) && has(&words, &[TAKE]) && !has(&words, &[BRING]);
    undoes || is_taken && only(&words, &[BACK, TAKE])
}

/// The same, and "पहले जैसा कर दो". "वापस कर दो" says it, too, as long as nothing was taken back.
pub(crate) fn goes_back(text: &str) -> bool {
    let words = words_of(text);
    let does = has(&words, &[DOES, DO]);
    let is_put = does && has(&words, &[BACK]) && only(&words, &[BACK, TAKE]);
    let is_old = has(&words, &[OLD])
        && (does || has(&words, &[TURN, BRING]))
        && only(&words, &[OLD, TURN, BRING, BACK, TAKE]);
    surely_goes_back(text) || is_put || is_old
}

/// "इसे वापस लाओ", "दोबारा करो", "திரும்ப கொண்டு வா", "redo பண்ணு"
pub(crate) fn comes_back(text: &str) -> bool {
    let words = words_of(text);
    let does = has(&words, &[DOES, DO]);
    let redoes = has(&words, &[REDO]) && does && only(&words, &[REDO]);
    let is_brought = has(&words, &[BACK, AGAIN])
        && has(&words, &[BRING])
        && !has(&words, &[OLD])
        && only(&words, &[BACK, AGAIN, BRING, TAKE]);
    let is_put = has(&words, &[BACK, AGAIN])
        && (does || has(&words, &[TURN]))
        && only(&words, &[BACK, AGAIN, TURN]);
    redoes || is_brought || is_put
}
