//! Questions of the AI in Hindi and Tamil. "Shall I send it?" wants a yes, "what shall I write?" does not.

use super::{SHORT, STOP, is, orders};
use crate::short::Short;

const WHAT: &[&str] = &[
    "कौन",
    "कौनसा",
    "कौनसी",
    "कब",
    "कहाँ",
    "कहां",
    "कितना",
    "कितने",
    "कितनी",
    "कैसे",
    "कैसा",
    "किस",
    "किसे",
    "किसको",
    "किसका",
    "किसके",
    "किसकी",
    "किससे",
    "किसमें",
    "किसपर",
    "किन",
    "किनको",
    "किन्हें",
    "किधर",
    "कौनसे",
    "क्यों",
    "kaun",
    "kaunsa",
    "kaunsi",
    "kab",
    "kahan",
    "kitna",
    "kitne",
    "kitni",
    "kaise",
    "kis",
    "kise",
    "kisko",
    "kiska",
    "kiske",
    "kiski",
    "kisse",
    "kismein",
    "kin",
    "kinko",
    "kinhe",
    "kidhar",
    "kaunse",
    "kyon",
    "என்ன",
    "எது",
    "எதை",
    "எந்த",
    "யார்",
    "யாரை",
    "யாருக்கு",
    "யாரோட",
    "யாரிடம்",
    "யார்கிட்ட",
    "எப்போ",
    "எப்போது",
    "எப்படி",
    "எங்க",
    "எங்கே",
    "எவ்வளவு",
    "எத்தனை",
    "ஏன்",
    "enna",
    "edhu",
    "endha",
    "yaar",
    "yaarukku",
    "yaaroda",
    "yaarkitta",
    "eppo",
    "eppadi",
    "enga",
    "evlo",
    "evvalavu",
    "ethana",
];
const OR: &[&str] = &["या", "ya", "அல்லது", "இல்ல", "alladhu", "illa"];
/// "What", or only the sign of a question: "क्या मैं …" is "shall I …".
const KYA: &[&str] = &["क्या", "kya"];
const ME: &[&str] = &["मैं", "हम", "main", "mai", "hum"];
/// "Shall I do it" at the end, in Latin letters
const SHALL_I: &[&str] = &["doon", "dun", "du", "karun", "karoon", "bhejun", "bhejoon"];

/// Whether they ask for something that only the person knows.
pub fn asks_for_something(words: &[&str]) -> bool {
    let is_what = |(at, word): (usize, &&str)| {
        let is_sign = at == 0 && words.get(1).is_some_and(|next| is(ME, next));
        is(WHAT, word) || is(KYA, word) && !is_sign
    };
    words.iter().enumerate().any(is_what)
}

/// Whether the words of this question only ask for a yes: "क्या मैं भेज दूँ", "அனுப்பட்டுமா".
pub fn wants_a_yes(words: &[&str]) -> bool {
    // "Or not"
    let words = match words {
        [rest @ .., or, not] if is(OR, or) && is(&["नहीं", "nahi", "nahin"], not) => rest,
        [rest @ .., "வேண்டாமா" | "vendama" | "vendaama"] => rest,
        words => words,
    };
    // Behind the verb, "क्या" is only a sign as well.
    let words = match words {
        [rest @ .., verb, kya] if is(KYA, kya) && shall_i(verb) => &words[..=rest.len()],
        words => words,
    };
    let [.., last] = words else {
        return false;
    };
    if asks_for_something(words) || words.iter().any(|word| is(OR, word)) {
        return false;
    }
    let begins = matches!(words, [kya, me, ..] if is(KYA, kya) && is(ME, me));
    begins || shall_i(last) || is_needed(words)
}

/// "भेजूँ", "அனுப்பட்டுமா" and "அனுப்பலாமா"
fn shall_i(word: &str) -> bool {
    const HINDI: [&str; 4] = ["ूँ", "ूं", "ऊँ", "ऊं"];
    const TAMIL: [&str; 6] = ["ட்டுமா", "லாமா", "ttuma", "ttumaa", "laama", "laamaa"];
    let ends = |all: &[&str]| all.iter().any(|end| word.ends_with(end));
    let am = ["हूँ", "हूं"].contains(&word);
    is(SHALL_I, word) || ends(&TAMIL) || ends(&HINDI) && !am
}

/// "அனுப்ப வேண்டுமா" is "should I send it", but "உதவி வேண்டுமா" is "do you need help".
fn is_needed(words: &[&str]) -> bool {
    let is_verb = |word: &&str| word.ends_with(|c| ('\u{b95}'..='\u{bb9}').contains(&c));
    match words {
        [.., before, "வேண்டுமா"] => is_verb(before),
        [.., "வேண்டுமா" | "வேணுமா"] => false,
        [.., last] => last.ends_with("ணுமா"),
        [] => false,
    }
}

/// Whether a choice says nothing but yes or no: "हाँ", "இல்லை, வேண்டாம்".
pub fn says_yes_or_no(choice: &[&str]) -> bool {
    /// They are also things to choose: a bus, and a dress.
    const THINGS: &[&str] = &["बस", "bas", "sari", "sare", "seri"];
    let says = |short: Short, words: &[&str]| {
        let all = words.join(" ");
        let mut lists = SHORT.iter().filter(|(it, _)| *it == short);
        !is(THINGS, &all) && lists.any(|(_, phrases)| phrases.contains(&all.as_str()))
    };
    let [first, rest @ ..] = choice else {
        return false;
    };
    // "हाँ, भेज दो", but not "yes, to Sam"
    let agrees = says(Short::Yes, &[first]) && orders::is_order(rest);
    let stops = is(STOP, first) && !is(THINGS, first);
    let refuses = says(Short::No, &[first]) || says(Short::No, choice);
    says(Short::Yes, choice) || agrees || refuses || stops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_in_hindi_or_tamil_wants_a_yes_or_an_answer() {
        let is = |text: &str| {
            let words = crate::spoken::plain_words(text);
            wants_a_yes(&words.iter().map(String::as_str).collect::<Vec<_>>())
        };
        for question in [
            "क्या मैं इसे भेज दूँ?",
            "Kya main ise bhej doon?",
            "क्या मैं इसे भेज सकता हूँ?",
            "मेल भेज दूँ?",
            "किसी को मेल भेज दूँ?",
            "इसे भेजूँ या नहीं?",
            "मेल भेज दूँ क्या?",
            "அனுப்பட்டுமா?",
            "Mail anuppattuma?",
            "இதை அனுப்பலாமா?",
            "இதை அனுப்பணுமா?",
            "இதை அனுப்ப வேண்டுமா?",
            "அனுப்பட்டுமா வேண்டாமா?",
        ] {
            assert!(is(question), "{question}");
        }
        for question in [
            "क्या लिखूँ?",
            "क्या नाम रखूँ?",
            "Subject क्या रखूँ?",
            "किस Sam को भेजूँ?",
            "टिकट किसके नाम पर बुक करूँ?",
            "Ticket kiske naam par book karun?",
            "किससे पूछूँ?",
            "Kiski file bhejun?",
            "किनको भेजूँ?",
            "यह कौनसे folder में रखूँ?",
            "யாரோட பேர்ல புக் பண்ணட்டுமா?",
            "क्या मैं Sam को भेजूँ या Kim को?",
            "Subject என்ன போடட்டுமா?",
            "யாருக்கு அனுப்பட்டுமா?",
            "Samக்கு அனுப்பட்டுமா அல்லது Kimக்கு அனுப்பட்டுமா?",
            "உங்களுக்கு உதவி வேண்டுமா?",
            "உதவி வேணுமா?",
            "मैं तैयार हूँ",
            "The bus?",
            "",
        ] {
            assert!(!is(question), "{question}");
        }
    }
}
