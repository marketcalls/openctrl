//! An answer that repeats the question: "yes, send the message to Mara" to "Send this message to Mara?".

use crate::indian::replies;
use crate::scene::Choice;
use crate::spoken::plain_words;

/// They change what was asked, also where the question holds the same word: "yes, tomorrow" to "Delete “Meeting tomorrow”?"
const CHANGES: &[&str] = &[
    "yes",
    "no",
    "not",
    "dont",
    "never",
    "without",
    "but",
    "if",
    "when",
    "then",
    "first",
    "before",
    "after",
    "until",
    "later",
    "next",
    "again",
    "only",
    "except",
    "instead",
    "other",
    "another",
    "wait",
    "change",
    "edit",
    "add",
    "today",
    "tonight",
    "tomorrow",
    "morning",
    "evening",
    "week",
    "month",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "कल",
    "बाद",
    "पहले",
    "लेकिन",
    "kal",
    "baad",
    "pehle",
    "lekin",
    "நாளைக்கு",
    "அப்புறம்",
    "ஆனா",
];
/// Whoever gets it, without the name.
const WHOM: [&str; 2] = ["him", "her"];

/// The answer without what only repeats the question. Nothing if nothing does, or if it names only some of those who would get it:
/// then the others may not be meant.
pub fn without_the_question(words: &str, question: &str, choices: &[Choice]) -> Option<String> {
    let asked = plain_words(question);
    let said = plain_words(words);
    let labels: Vec<_> = choices
        .iter()
        .flat_map(|it| plain_words(&it.label))
        .collect();
    let is_number = |word: &&String| word.bytes().all(|it| it.is_ascii_digit());
    // One number alone can also be the one on the card.
    let repeats_numbers = said
        .iter()
        .filter(is_number)
        .eq(asked.iter().filter(is_number));
    let asks_about_a_message = asked.iter().any(|it| it == "message");
    let repeats = |word: &String| match word.as_str() {
        _ if is_number(&word) => repeats_numbers,
        _ if labels.contains(word) || CHANGES.contains(&word.as_str()) => false,
        word if WHOM.contains(&word) || replies::IT.contains(&word) => true,
        word if replies::MESSAGE.contains(&word) => asks_about_a_message,
        _ => asked.contains(word),
    };
    let mut left: Vec<&str> = Vec::with_capacity(said.len());
    let mut repeated: Vec<&String> = Vec::new();
    let mut is_behind_one = false;
    for word in &said {
        // "Mara को" and "to Mara" are the same.
        if repeats(word) {
            repeated.push(word);
            is_behind_one = true;
        } else if !(is_behind_one && replies::TO.contains(&word.as_str())) {
            left.push(word);
            is_behind_one = false;
        }
    }
    let whoever_gets_it = several(question);
    let names_some = whoever_gets_it.iter().any(|it| repeated.contains(&it));
    let names_all = whoever_gets_it.iter().all(|it| repeated.contains(&it));
    (!repeated.is_empty() && (names_all || !names_some)).then(|| left.join(" "))
}

/// The names in "Send this message to Mara, Sam and 2 more?". Nothing if it is only one.
fn several(question: &str) -> Vec<String> {
    let behind = |word: &str| question.rfind(word).map(|at| &question[at + word.len()..]);
    let names = behind(" to ").or_else(|| behind(" with "));
    let names = names.filter(|it| it.contains(',') || it.contains(" and "));
    let mut names = plain_words(names.unwrap_or_default());
    names.retain(|it| it != "and");
    names
}

#[cfg(test)]
mod tests {
    use super::super::{ByVoice, Said, answer};
    use super::*;
    use crate::scene::Weight;

    fn said(words: &str, question: &str, yes: &str) -> Said {
        let choices = [(yes, Weight::Main), ("Don\u{2019}t", Weight::No)];
        let choices = choices.map(|(label, weight)| Choice {
            label: label.into(),
            weight,
        });
        let words = without_the_question(words, question, &choices);
        answer(&words.unwrap_or_default(), &choices, ByVoice::Clearly, 47)
    }

    #[test]
    fn a_yes_can_repeat_the_thing_and_whoever_gets_it() {
        for (words, question, yes) in [
            (
                "yes, send the message",
                "Send this message to Mara?",
                "Send",
            ),
            (
                "Yes, send it to Mara.",
                "Send this message to Mara?",
                "Send",
            ),
            ("yes send it to her", "Send this message to Mara?", "Send"),
            (
                "send the message to Mara",
                "Send this message to Mara?",
                "Send",
            ),
            (
                "okay, send the message",
                "Send this message to Mara?",
                "Send",
            ),
            ("हाँ, Mara को भेज दो", "Send this message to Mara?", "Send"),
            ("हाँ, मैसेज भेज दो", "Send this message to Mara?", "Send"),
            ("ஆமா, மெசேஜ் அனுப்பு", "Send this message to Mara?", "Send"),
            ("అవును, మెసేజ్ పంపు", "Send this message to Mara?", "Send"),
            (
                "yes, send it to Mara and Sam",
                "Send this message to Mara and Sam?",
                "Send",
            ),
            (
                "yes, send the message",
                "Send this message to Mara and Sam?",
                "Send",
            ),
            ("yes, pay 24.90", "Pay $24.90 on shop.example.com?", "Pay"),
            (
                "yes, delete the report",
                "Delete \u{201c}Report May\u{201d}?",
                "Delete",
            ),
            ("yes, sign out of the mail", "Sign out of Mail?", "Sign out"),
        ] {
            assert_eq!(said(words, question, yes), Said::Choice(0), "{words}");
        }
        for words in [
            "no, don't send it to Mara",
            "no, not to Mara",
            "नहीं, Mara को नहीं",
        ] {
            let said = said(words, "Send this message to Mara?", "Send");
            assert_eq!(said, Said::Choice(1), "{words}");
        }
    }

    #[test]
    fn what_changes_the_order_is_no_yes() {
        for (words, question, yes) in [
            ("yes, send it to Sam", "Send this message to Mara?", "Send"),
            (
                "yes, send it to Mara",
                "Send this message to Mara and Sam?",
                "Send",
            ),
            (
                "yes, send it to Mara and Sam",
                "Send this message to Mara, Sam and 2 more?",
                "Send",
            ),
            (
                "yes, send it to Mara tomorrow",
                "Send this message to Mara?",
                "Send",
            ),
            ("yes, but not to Mara", "Send this message to Mara?", "Send"),
            (
                "yes, send another message to Mara",
                "Send this message to Mara?",
                "Send",
            ),
            ("हाँ, Mara को कल भेज दो", "Send this message to Mara?", "Send"),
            (
                "yes, tomorrow",
                "Delete \u{201c}Meeting tomorrow\u{201d}?",
                "Delete",
            ),
            ("yes, pay 20", "Pay $24.90 on shop.example.com?", "Pay"),
            ("the message", "Send this message to Mara?", "Send"),
            ("write to Mara", "Send this message to Mara?", "Send"),
        ] {
            assert_ne!(said(words, question, yes), Said::Choice(0), "{words}");
        }
    }
}
