//! Words in Hindi and Tamil for what is heard or played: "what are they saying", "listen to this". The English ones among them, such
//! as "video", are read as in English.

use super::orders::{DO_NOT, NOT, NOT_NEEDED};
use super::{is, without_marks};

/// What can play, also the English words in the letters of the language. The longer forms are what it is called as the object.
const PLAYED: &[&str] = &[
    // Hindi and Marathi
    "गाना",
    "गाने",
    "गाणं",
    "गाणे",
    "गाणी",
    "संगीत",
    "म्यूजिक",
    "म्यूज़िक",
    "वीडियो",
    "फिल्म",
    "फ़िल्म",
    "gaana",
    "gana",
    "gaane",
    // Tamil
    "பாட்டு",
    "பாட்டை",
    "மியூசிக்",
    "மியூசிக்கை",
    "வீடியோ",
    "வீடியோவை",
    "paattu",
    "paatu",
    "pattu",
    // Telugu, Kannada and Malayalam
    "పాట",
    "మ్యూజిక్",
    "వీడియో",
    "ಹಾಡು",
    "ಹಾಡನ್ನು",
    "ವಿಡಿಯೋ",
    "പാട്ട്",
    "വീഡിയോ",
    // Bengali, Gujarati, Punjabi, Odia and Urdu
    "গান",
    "গানটা",
    "ভিডিও",
    "ગીત",
    "વીડિયો",
    "ਗਾਣਾ",
    "ਵੀਡੀਓ",
    "ଗୀତ",
    "گانا",
    "ویڈیو",
    // And what people only listen to.
    "क्लिप",
    "पॉडकास्ट",
    "एपिसोड",
    "लेक्चर",
    "ऑडियो",
    "रिकॉर्डिंग",
    "इंटरव्यू",
    "भाषण",
    "bhashan",
    "ஆடியோ",
    "எபிசோட்",
    "பேச்சு",
];
/// The same in Tamil, where the word grows at its end: "in the video".
const PLAYED_BEGUN: &[&str] = &["வீடியோ", "பாட்ட", "கிளிப்", "பாட்காஸ்ட்", "ரெக்கார்டிங்"];
/// "Video call"
const CALLS: &[&str] = &["call", "कॉल", "கால்"];

const LISTEN: &[&str] = &[
    "सुनो",
    "सुनकर",
    "सुनिए",
    "सुनें",
    "सुनना",
    "suno",
    "sunkar",
    "suniye",
    "sunna",
    "கேளு",
    "கேளுங்க",
    "கேளுங்கள்",
    "கேட்க",
    "kelu",
    "kelunga",
    "kekka",
    "ketka",
];
/// The beginning of "don't listen" in one word.
const LISTEN_BEGUN: &[&str] = &["கேட்க", "kekk", "ketk"];

/// "Say", "tell" and "explain", before "are they doing"
const SAY: &[&str] = &[
    "बोल",
    "कह",
    "बता",
    "समझा",
    "bol",
    "keh",
    "kah",
    "bata",
    "samjha",
];
const ARE_DOING: &[&str] = &["रहा", "रही", "रहे", "raha", "rahi", "rahe"];
/// "They say", "he explains". With other ends it is "I say".
const SAYS: &[&str] = &[
    "சொல்ற",
    "சொல்கிற",
    "பேசுற",
    "பேசுகிற",
    "விளக்குற",
    "விளக்குகிற",
    "solra",
    "solraa",
    "pesura",
    "pesuraa",
    "vilakkura",
];
const I_DO: &[&str] = &["ேன்", "ren", "raen"];

/// Whether it is about something that is heard or played. No if it says not to listen.
pub fn is_about_sound(text: &str) -> Option<bool> {
    let words: Vec<_> = text.split_whitespace().map(without_marks).collect();
    let word = |at: usize| words.get(at).copied().unwrap_or_default();
    let begins = |of: &[&str], word: &str| of.iter().any(|it| word.to_lowercase().starts_with(it));
    let ends = |of: &[&str], word: &str| of.iter().any(|it| word.to_lowercase().ends_with(it));
    let is_no = |word: &str| is(NOT, word) || is(NOT_NEEDED, word);
    let is_kept = |at: usize| {
        let before = at.checked_sub(1).map_or("", word);
        is(LISTEN, word(at)) && (is_no(before) || is_no(word(at + 1)))
            || begins(LISTEN_BEGUN, word(at)) && ends(DO_NOT, word(at))
    };
    let is_heard = |at: usize| {
        let now = word(at);
        let is_played = is(PLAYED, now) || begins(PLAYED_BEGUN, now);
        let is_said =
            is(SAY, now) && is(ARE_DOING, word(at + 1)) || begins(SAYS, now) && !ends(I_DO, now);
        is_played && !begins(CALLS, word(at + 1)) || is_said || is(LISTEN, now)
    };
    match (0..words.len()).any(is_kept) {
        true => Some(false),
        false => (0..words.len()).any(is_heard).then_some(true),
    }
}
