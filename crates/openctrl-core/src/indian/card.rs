//! What people say in Hindi and Tamil to the end of an order while it stands in the bar, as the words on its buttons.

use super::without_endings;

/// Only as the whole sentence. With more words it is a new order, such as "show my mail".
const WHOLE: [(&str, &str); 3] = [
    (
        "show it",
        "दिखाओ|दिखा दो|दिखाइए|इसे दिखाओ|उसे दिखाओ|वो दिखाओ|मुझे दिखाओ|मुझे दिखा दो|dikhao|dikha do|mujhe dikhao|ise dikhao|use dikhao|\
         காட்டு|காட்டுங்க|அதை காட்டு|அத காட்டு|இதை காட்டு|எனக்கு காட்டு|காமி|அத காமி|kaattu|kaatu|kaami|adha kaattu|athai kaattu",
    ),
    (
        "show steps",
        "स्टेप्स दिखाओ|स्टेप दिखाओ|सारे स्टेप्स दिखाओ|क्या क्या किया|क्या किया|steps दिखाओ|steps dikhao|kya kya kiya|kya kiya|\
         ஸ்டெப்ஸ் காட்டு|ஸ்டெப்ஸ காட்டு|steps காட்டு|என்ன பண்ண|என்னென்ன பண்ண|என்ன செஞ்ச|steps kaattu|enna panna",
    ),
    (
        "hide steps",
        "स्टेप्स छिपाओ|स्टेप्स हटाओ|steps छिपाओ|steps chhipao|steps hatao|ஸ்டெப்ஸ் மறை|steps மறை|steps marai",
    ),
];

/// Nothing if it is about something else.
pub fn in_english(text: &str) -> Option<&'static str> {
    let text = without_endings(&text.to_lowercase());
    let text = text.trim().trim_end_matches(['.', '।', '?', '!']);
    let known = WHOLE
        .iter()
        .find(|(_, all)| all.split('|').any(|it| it == text));
    known.map(|(english, _)| *english)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_at_the_end_are_known_in_hindi_and_tamil() {
        for (words, english) in [
            ("दिखाओ", "show it"),
            ("दिखा दो।", "show it"),
            ("Dikhao", "show it"),
            ("காட்டு", "show it"),
            ("அத காட்டு", "show it"),
            ("स्टेप्स दिखाओ", "show steps"),
            ("steps காட்டு", "show steps"),
            ("स्टेप्स छिपाओ", "hide steps"),
        ] {
            assert_eq!(in_english(words), Some(english), "{words}");
        }
        for words in [
            "",
            "मेरा मेल दिखाओ",
            "show it",
            "கடைசி மெயில் காட்டு",
            "मत दिखाओ",
        ] {
            assert_eq!(in_english(words), None, "{words}");
        }
    }
}
