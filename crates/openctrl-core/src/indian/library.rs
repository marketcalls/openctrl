//! What people say in Hindi and Tamil to the window with their pictures while it is in front of them, as the English sentence that means
//! the same. What is about the pictures themselves stands in `album`.

use super::{
    CLOSE, CLOSED, ENGLISH_CLOSE, OBJECT, THAT_ONE, album, command, does, is, without_endings,
};

/// The whole sentence without "do it" and "this".
const WHOLE: [(&str, &str); 10] = [
    (
        "undo",
        "undo|वापस लो|वापस ले लो|wapas lo|வாபஸ் எடு|வாபஸ் வாங்கு|वापस लाओ|वापस ला|वापस ले आओ|वापस|wapas lao|vapas lao|wapas le aao|wapas|திரும்ப கொண்டு வா|திருப்பி கொண்டு வா|\
         திரும்ப கொண்டுவா|திரும்ப எடு|thirumba kondu va|thirumba konduva",
    ),
    (
        "next page",
        "next page|अगला पेज|अगला पेज दिखाओ|अगला पन्ना|अगले पेज पर|और दिखाओ|आगे|agla page|agla page dikhao|agle page par|aur dikhao|aage|\
         அடுத்த பக்கம்|அடுத்த பக்கத்தை காட்டு|அடுத்த பேஜ்|இன்னும் காட்டு|adutha pakkam|aduttha pakkam|innum kaattu",
    ),
    (
        "previous page",
        "previous page|पिछला पेज|पिछला पेज दिखाओ|पिछला पन्ना|पिछले पेज पर|पीछे|pichla page|pichla page dikhao|pichle page par|peeche|\
         முந்தைய பக்கம்|முந்தின பக்கம்|முன் பக்கம்|முந்தைய பக்கத்தை காட்டு|munthaiya pakkam|mundhina pakkam",
    ),
    (
        "first page",
        "पहला पेज|सबसे ऊपर|pehla page|sabse upar|முதல் பக்கம்|muthal pakkam|mudhal pakkam",
    ),
    (
        "last page",
        "आखिरी पेज|आख़िरी पेज|सबसे नीचे|aakhri page|sabse neeche|கடைசி பக்கம்|kadaisi pakkam",
    ),
    (
        "scroll down",
        "scroll down|नीचे|नीचे स्क्रॉल|neeche|niche|neeche scroll|கீழே|கீழ|கீழே போ|கீழ போ|கீழே ஸ்க்ரோல்|keezhe po|keela po",
    ),
    (
        "scroll up",
        "scroll up|ऊपर|ऊपर स्क्रॉल|upar|upar scroll|மேலே|மேல|மேலே போ|மேல போ|மேலே ஸ்க்ரோல்|mele po|mela po",
    ),
    (
        "open a file",
        "फाइल खोलो|फ़ाइल खोलो|कोई फाइल खोलो|file खोलो|file kholo|koi file kholo|கோப்பை திற|ஒரு கோப்பை திற|ஃபைல் திற|ஃபைலை திற|file திற|\
         file ah திற|file thira",
    ),
    (
        "select all",
        "सब चुनो|सभी चुनो|सबको चुनो|सारे चुनो|sab chuno|sabhi chuno|எல்லாத்தையும் தேர்ந்தெடு|எல்லாவற்றையும் தேர்ந்தெடு|அனைத்தையும் தேர்ந்தெடு|\
         ellathaiyum therndhedu",
    ),
    (
        "select nothing",
        "कुछ मत चुनो|kuch mat chuno|எதையும் தேர்ந்தெடுக்காதே",
    ),
];

pub(super) const SAVE: &[&str] = &[
    "save",
    "सेव",
    "सहेजो",
    "सहेजें",
    "சேமி",
    "சேமிங்க",
    "சேமிக்கவும்",
    "சேவ்",
    "semi",
    "saemi",
];
const CHOOSE: &[&str] = &[
    "select",
    "choose",
    "चुनो",
    "चुनें",
    "चुनिए",
    "सिलेक्ट",
    "chuno",
    "தேர்ந்தெடு",
    "தேர்ந்தெடுங்க",
    "செலக்ட்",
    "therndhedu",
];
/// It is what stands in front of them.
const THIS: &[&str] = &[
    "इसे",
    "इसको",
    "यह",
    "ये",
    "isko",
    "ise",
    "yeh",
    "இதை",
    "இத",
    "இந்த",
    "idhai",
    "idha",
    "ithai",
    "window",
    "विंडो",
    "विन्डो",
    "லைப்ரரி",
    "விண்டோ",
    "விண்டோவை",
    "library",
    "लाइब्रेरी",
];

/// Nothing if it is about something else.
pub fn in_english(text: &str) -> Option<String> {
    let text = without_endings(&text.replace('-', " ").to_lowercase());
    let mut words = command(&text);
    let all = words.len();
    while words.len() > 1 && words.last().is_some_and(|word| does(word)) {
        words.pop();
    }
    let is_told_to = words.len() < all;
    words.retain(|it| ![THIS, THAT_ONE, OBJECT].iter().any(|list| is(list, it)));
    let whole = words.join(" ");
    let known = |of: &str| of.split('|').any(|it| it == whole);
    if let Some((english, _)) = WHOLE.iter().find(|(_, of)| known(of)) {
        return Some((*english).into());
    }
    let is_indian = is_told_to || !text.is_ascii();
    let (verb, what) = words.split_last()?;
    // In English, a band plays.
    let closes = is(CLOSE, verb) || is_told_to && (is(CLOSED, verb) || is(ENGLISH_CLOSE, verb));
    if closes && what.is_empty() {
        return Some("close it".into());
    }
    let does = match () {
        () if is(SAVE, verb) => "save",
        () if is(CHOOSE, verb) => "select",
        () => return None,
    };
    if what.is_empty() {
        return (is_indian || *verb == "semi").then(|| format!("{does} it"));
    }
    // Which one, they say as for "delete".
    let deletes = album::in_english(&format!("{} हटाओ", what.join(" ")))?;
    Some(format!("{does}{}", deletes.strip_prefix("delete")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_to_the_window_has_one_meaning() {
        for (said, meant) in [
            ("बंद करो", "close it"),
            ("इसे बंद कर दो", "close it"),
            ("band karo", "close it"),
            ("மூடு", "close it"),
            ("இதை மூடு", "close it"),
            ("close பண்ணு", "close it"),
            ("वापस लाओ", "undo"),
            ("இதை திரும்ப கொண்டு வா", "undo"),
            ("अगला पेज", "next page"),
            ("agla page dikhao", "next page"),
            ("அடுத்த பக்கம்", "next page"),
            ("पिछला पेज दिखाओ", "previous page"),
            ("முந்தைய பக்கம்", "previous page"),
            ("नीचे जाओ", "scroll down"),
            ("நீங்க கீழே போ", "scroll down"),
            ("மேலே போ", "scroll up"),
            ("एक फाइल खोलो", "open a file"),
            ("கோப்பை திற", "open a file"),
            ("सब चुनो", "select all"),
            ("वापस लो", "undo"),
            ("இதை வாபஸ் எடு", "undo"),
            ("इसे सेव करो", "save it"),
            ("சேமி", "save it"),
            ("दूसरी वाली चुनो", "select the second one"),
            ("दूसरी वाली सेव करो", "save the second one"),
            ("இரண்டாவதை தேர்ந்தெடு", "select the second one"),
        ] {
            assert_eq!(in_english(said).as_deref(), Some(meant), "{said}");
        }
    }

    #[test]
    fn everything_else_is_none_of_it() {
        for text in [
            "",
            "band",
            "save",
            "close",
            "save the file",
            "select the text",
            "मारा को भेजो",
            "इसे हटाओ",
            "browser बंद करो",
            "நன்றி",
            "the next page of the book",
        ] {
            assert_eq!(in_english(text), None, "{text}");
        }
    }
}
