//! A place on the picture that no name is needed for: "ऊपर", "बीच में", "கீழே". In front of the text or behind it, such a word says where
//! the text goes, and is no part of it.

use super::is;

const TOP: &[&str] = &["ऊपर", "upar", "oopar", "மேலே", "மேல", "மேல்", "mele", "mela"];
const BOTTOM: &[&str] = &[
    "नीचे",
    "neeche",
    "niche",
    "கீழே",
    "கீழ",
    "keezhe",
    "keela",
    "kizhe",
];
const LEFT: &[&str] = &[
    "बाएँ",
    "बाएं",
    "बायें",
    "बाईं",
    "बायीं",
    "baaye",
    "baayen",
    "baen",
    "இடது",
    "idathu",
    "idadhu",
];
const RIGHT: &[&str] = &[
    "दाएँ",
    "दाएं",
    "दायें",
    "दाईं",
    "दायीं",
    "daaye",
    "daayen",
    "daen",
    "வலது",
    "valathu",
    "valadhu",
];
const MIDDLE: &[&str] = &[
    "बीच",
    "beech",
    "நடுவுல",
    "நடுவில்",
    "நடுவே",
    "naduvula",
    "naduvil",
];
/// "Side", "corner", "in" and "the most" around it
const AROUND: &[&str] = &[
    "सबसे",
    "sabse",
    "की",
    "ki",
    "तरफ",
    "taraf",
    "ओर",
    "में",
    "mein",
    "me",
    "कोने",
    "kone",
    "वाले",
    "பக்கம்",
    "பக்கத்துல",
    "பக்கத்தில்",
    "மூலையில்",
    "மூலைல",
    "மூலையில",
    "pakkam",
    "pakkathula",
    "moolaiyil",
];

/// One word for a side, also in English.
pub(super) fn side(word: &str) -> Option<&'static str> {
    let all = [
        ("top", TOP, &["top", "up", "टॉप", "டாப்"][..]),
        ("bottom", BOTTOM, &["bottom", "down", "बॉटम"]),
        ("left", LEFT, &["left", "लेफ्ट", "लेफ़्ट", "லெஃப்ட்", "லெப்ட்"]),
        ("right", RIGHT, &["right", "राइट", "ரைட்"]),
        ("middle", MIDDLE, &["middle", "मिडिल", "மிடில்"]),
    ];
    let found = all
        .iter()
        .find(|(_, own, english)| is(own, word) || is(english, word));
    found.map(|(side, ..)| *side)
}

/// What an English sentence says for it, and how many of the words say it. They stand at the beginning.
pub(crate) fn spot(words: &[&str]) -> Option<(&'static str, usize)> {
    let lists = [TOP, BOTTOM, LEFT, RIGHT, MIDDLE];
    let of = |word: &&&str| lists.iter().any(|list| is(list, word)) || is(AROUND, word);
    let length = words.iter().take_while(of).count();
    let has = |list: &[&str]| words[..length].iter().any(|word| is(list, word));
    let english = match (has(TOP), has(BOTTOM), has(LEFT), has(RIGHT), has(MIDDLE)) {
        (true, false, false, false, false) => "at the top",
        (false, true, false, false, false) => "at the bottom",
        (false, false, true, false, false) => "on the left",
        (false, false, false, true, false) => "on the right",
        (true, false, true, false, false) => "in the top left corner",
        (true, false, false, true, false) => "in the top right corner",
        (false, true, true, false, false) => "in the bottom left corner",
        (false, true, false, true, false) => "in the bottom right corner",
        (false, false, false, false, true) => "in the middle",
        _ => return None,
    };
    Some((english, length))
}

/// The same at the end of the words. "In" before it belongs to the word in front of it: "notes me neeche", "click me neeche".
pub(crate) fn spot_behind(words: &[&str]) -> Option<(&'static str, usize)> {
    const BELONGS_BEFORE: &[&str] = &["की", "ki", "में", "mein", "me"];
    let mut begins = (0..words.len()).filter(|at| !is(BELONGS_BEFORE, words[*at]));
    let all = begins.find_map(|at| {
        let (english, length) = spot(&words[at..])?;
        (at + length == words.len()).then_some((english, length))
    });
    all.filter(|(_, length)| *length < words.len())
}
