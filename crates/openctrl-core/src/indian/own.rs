//! What is said about openctrl itself in Hindi and Tamil, as the English sentence that means the same: "बार को ऊपर ले जाओ", "உன் செட்டிங்ஸ்
//! திற". Every word of it has to be known here. Anything else is for an app.

use super::spots::side;
use super::{DO, LEADS, OPEN, command, is, without_endings};

/// What can be moved.
const BAR: &[&str] = &["bar", "बार", "baar", "பார்", "பாரை", "பார"];
const SIGN: &[&str] = &["sign", "साइन", "சைன்", "சைனை"];
const OPENCTRL: &[&str] = &["openctrl", "ओपनकंट्रोल", "ஓபன்கண்ட்ரோல்"];
const RECORDING: &[&str] = &["recording", "रिकॉर्डिंग", "ரெக்கார்டிங்"];

const MOVES: &[&str] = &[
    "move",
    "shift",
    "मूव",
    "शिफ्ट",
    "ले",
    "le",
    "रखो",
    "रख",
    "rakho",
    "rakh",
    "खिसकाओ",
    "खिसका",
    "khiskao",
    "हटाओ",
    "हटा",
    "hatao",
    "भेजो",
    "भेज",
    "bhejo",
    "लाओ",
    "lao",
    "நகர்த்து",
    "நகர்த்துங்க",
    "நகர்த்தவும்",
    "nagarthu",
    "வை",
    "வைங்க",
    "vai",
    "கொண்டு",
    "கொண்டுபோ",
    "kondu",
    "போ",
    "po",
    "தள்ளு",
    "thallu",
    "அனுப்பு",
    "anuppu",
    "போடு",
    "podu",
    "மூவ்",
];
const BACK: &[&str] = &[
    "back",
    "वापस",
    "वापिस",
    "wapas",
    "vapas",
    "திரும்ப",
    "திருப்பி",
    "thirumba",
    "thiruppi",
];
const OTHER: &[&str] = &[
    "other",
    "दूसरी",
    "दूसरे",
    "अगली",
    "अगले",
    "dusri",
    "dusre",
    "அடுத்த",
    "மற்ற",
    "வேற",
    "இன்னொரு",
    "adutha",
    "vera",
];
const SCREEN: &[&str] = &[
    "screen",
    "display",
    "monitor",
    "स्क्रीन",
    "डिस्प्ले",
    "मॉनिटर",
    "ஸ்கிரீன்",
    "ஸ்க்ரீன்",
    "ஸ்கிரீனுக்கு",
    "ஸ்க்ரீனுக்கு",
    "திரைக்கு",
    "மானிட்டர்",
    "மானிட்டருக்கு",
];
/// Around the names and the places
const BETWEEN: &[&str] = &[
    "को",
    "ko",
    "पर",
    "par",
    "में",
    "mein",
    "me",
    "के",
    "ke",
    "का",
    "की",
    "ki",
    "तरफ",
    "taraf",
    "ओर",
    "side",
    "साइड",
    "कोने",
    "kone",
    "थोड़ा",
    "थोडा",
    "thoda",
    "और",
    "से",
    "se",
    "लो",
    "बिल्कुल",
    "ah",
    "la",
    "ku",
    "பக்கம்",
    "பக்கமா",
    "பக்கத்துக்கு",
    "pakkam",
    "கொஞ்சம்",
    "konjam",
    "மூலைல",
    "மூலையில்",
    "இன்னும்",
];

const YOUR: &[&str] = &[
    "your",
    "अपनी",
    "अपना",
    "तुम्हारी",
    "तुम्हारे",
    "आपकी",
    "तेरी",
    "apni",
    "tumhari",
    "aapki",
    "உன்",
    "உன்னோட",
    "உன்னுடைய",
    "உங்க",
    "உங்கள்",
    "un",
    "unnoda",
    "unga",
];
const SETTINGS: &[&str] = &[
    "settings",
    "setting",
    "सेटिंग्स",
    "सेटिंग",
    "सेटिंग्ज",
    "செட்டிங்ஸ்",
    "செட்டிங்ஸை",
    "செட்டிங்",
    "அமைப்புகள்",
    "அமைப்புகளை",
    "அமைப்பை",
];
const SHOWS: &[&str] = &[
    "show",
    "दिखाओ",
    "दिखा",
    "dikhao",
    "காட்டு",
    "காட்டுங்க",
    "kaattu",
    "kattu",
];

/// It covers what they want to see.
const IN_THE_WAY: &str = "रास्ते से हटो|रास्ते से हट जाओ|सामने से हटो|सामने से हट जाओ|बीच में मत आओ|साइड हो जाओ|साइड में हो जाओ|तुम रास्ते में हो|\
    तुम बीच में हो|raste se hato|raste se hat jao|samne se hato|side ho jao|side mein ho jao|tum raste mein ho|\
    வழியை விடு|வழி விடு|வழியில இருக்க|நீ வழியில இருக்க|நீ மறைக்கற|நீ மறைக்கிற|குறுக்க நிக்காத|குறுக்கே நிற்காதே|தள்ளி போ|ஓரமா போ|\
    vazhiya vidu|vazhi vidu|nee maraikkara|nee maraikira|thalli po|orama po";

/// Nothing if it is about something else.
pub fn in_english(text: &str) -> Option<String> {
    let text = without_endings(&text.replace('-', " ").to_lowercase());
    let words = words(&text);
    // "You" is said before many orders, and is gone by now.
    if IN_THE_WAY.split('|').any(|it| command(it) == words) {
        return Some("you are in the way".into());
    }
    opens_settings(&words).or_else(|| moves(&words))
}

/// "बार" alone stands before a command in "एक बार", where it means "once". So it is looked for before that is taken away.
fn words(text: &str) -> Vec<&str> {
    const ONCE: &[&str] = &["एक", "ek"];
    let all: Vec<&str> = text.split_whitespace().collect();
    let is_bar = |at: &usize| {
        let is_once = *at > 0 && is(ONCE, all[at - 1]);
        ["बार", "baar"].contains(&all[*at]) && !is_once
    };
    let Some(at) = (0..all.len()).find(is_bar) else {
        return command(text);
    };
    let before = all[..at].iter().filter(|word| !is(LEADS, word));
    let behind = text.split_once(all[at]).map_or("", |(_, behind)| behind);
    before
        .chain([&all[at]])
        .copied()
        .chain(command(behind))
        .collect()
}

fn opens_settings(words: &[&str]) -> Option<String> {
    let has = |list: &[&str]| words.iter().any(|word| is(list, word));
    let is_known = |word: &&str| {
        let all = [YOUR, OPENCTRL, SETTINGS, OPEN, SHOWS, DO, BETWEEN];
        all.iter().any(|list| is(list, word))
    };
    // Without "your", they are those of the computer.
    let is_it = has(SETTINGS)
        && (has(YOUR) || has(OPENCTRL))
        && (has(OPEN) || has(SHOWS))
        && words.iter().all(is_known);
    is_it.then(|| "open your settings".into())
}

fn moves(words: &[&str]) -> Option<String> {
    let has = |list: &[&str]| words.iter().any(|word| is(list, word));
    let is_known = |word: &&str| {
        let all = [
            BAR, SIGN, OPENCTRL, RECORDING, MOVES, BACK, OTHER, SCREEN, BETWEEN, DO,
        ];
        side(word).is_some() || all.iter().any(|list| is(list, word))
    };
    let what = match () {
        () if has(SIGN) => "sign",
        () if has(BAR) => "bar",
        () if has(OPENCTRL) && !has(RECORDING) => "openctrl",
        () => return None,
    };
    if !(has(MOVES) || has(DO)) || !words.iter().all(is_known) {
        return None;
    }
    let mut sides: Vec<&str> = words.iter().filter_map(|word| side(word)).collect();
    sides.dedup();
    if has(SCREEN) && has(OTHER) && sides.is_empty() {
        return Some(format!("move the {what} to the other screen"));
    }
    if has(OTHER) {
        return None;
    }
    match sides[..] {
        [] if has(BACK) => Some(format!("move the {what} back")),
        [] if has(MOVES) => Some(format!("move the {what} away")),
        [] => None,
        _ => Some(format!("move the {what} to the {}", sides.join(" "))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_and_the_sign_are_sent_in_everyday_words() {
        for (english, all) in [
            (
                "move the bar to the top",
                "बार को ऊपर ले जाओ|बार ऊपर करो|bar ko upar le jao|பாரை மேலே நகர்த்து|பாரை மேல கொண்டு போ|bar ah mela nagarthu",
            ),
            (
                "move the bar to the bottom",
                "बार को नीचे कर दो|बार नीचे रखो|bar ko neeche karo|பாரை கீழே வை|பாரை கீழ தள்ளு|bar ah keela vai",
            ),
            (
                "move the bar to the left",
                "बार को बाईं तरफ ले जाओ|बार को लेफ्ट में करो|பாரை இடது பக்கம் நகர்த்து",
            ),
            (
                "move the bar to the top right",
                "बार को ऊपर दाएँ कोने में ले जाओ|பாரை மேல வலது மூலைல வை",
            ),
            (
                "move the bar to the middle",
                "बार को बीच में रखो|பாரை நடுவுல வை",
            ),
            ("move the bar back", "बार को वापस ले जाओ|பாரை திரும்ப கொண்டு போ"),
            (
                "move the bar to the other screen",
                "बार को दूसरी स्क्रीन पर ले जाओ|பாரை அடுத்த ஸ்கிரீனுக்கு நகர்த்து",
            ),
            ("move the bar away", "बार को हटाओ|பாரை நகர்த்து"),
            (
                "move the sign to the left",
                "साइन को बाएँ ले जाओ|रिकॉर्डिंग साइन को बाएं करो|சைனை இடது பக்கம் நகர்த்து",
            ),
            (
                "open your settings",
                "अपनी सेटिंग्स खोलो|तुम्हारी सेटिंग्स दिखाओ|openctrl की सेटिंग्स खोलो|உன் செட்டிங்ஸ் திற|உன்னோட செட்டிங்ஸை காட்டு|apni settings kholo",
            ),
            (
                "you are in the way",
                "रास्ते से हटो|तुम रास्ते में हो|நீ வழியில இருக்க|வழியை விடு|தள்ளி போ",
            ),
        ] {
            for text in all.split('|') {
                assert_eq!(in_english(text).as_deref(), Some(english), "{text}");
            }
        }
    }

    #[test]
    fn what_is_about_an_app_stays_with_it() {
        for text in [
            "सेटिंग्स खोलो",
            "செட்டிங்ஸ் திற",
            "बार चार्ट को नीचे ले जाओ",
            "விண்டோவை கீழே நகர்த்து",
            "खिड़की को नीचे ले जाओ",
            "बार में मिलो",
            "बार बार करो",
            "ऊपर जाओ",
            "தள்ளி வை",
            "एक बार ऊपर देखो",
            "move the bar down",
            "",
        ] {
            assert_eq!(in_english(text), None, "{text}");
        }
    }
}
