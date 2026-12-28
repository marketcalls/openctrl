//! What a person says to a question on the screen, so that nobody needs a hand to answer one.

use crate::scene::{Choice, Weight};
use crate::spoken::plain_words;

/// How a yes can be spoken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ByVoice {
    /// Not at all, because whoever asks runs on this computer and could speak as well.
    #[default]
    Never,
    /// With the number that only the question shows. A video that plays in the room could say yes, but it cannot see that.
    WithNumber,
    /// It decides nothing that saying it as a command would not do as well.
    Plainly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Choice(usize),
    /// A yes that lacks the number.
    NumberMissing,
    NumberWrong,
    /// A yes to something that is never answered by voice.
    HandMissing,
    /// Not an answer, so perhaps the person wants something else.
    Other,
}

const YES: [&str; 18] = [
    "yes",
    "yeah",
    "yep",
    "yup",
    "sure",
    "ok",
    "okay",
    "right",
    "correct",
    "confirm",
    "confirmed",
    "fine",
    "absolutely",
    "definitely",
    "agreed",
    "allow",
    "accept",
    "approve",
];
const NO: [&str; 9] = [
    "no", "nope", "not", "dont", "never", "cancel", "skip", "neither", "none",
];
/// They change nothing about a yes or a no.
const AROUND: [&str; 24] = [
    "please", "it", "that", "this", "now", "do", "go", "ahead", "thanks", "thank", "you", "the",
    "a", "is", "i", "mind", "um", "uh", "number", "of", "them", "want", "and", "to",
];
/// Around the name of a choice.
const PICKS: [&str; 14] = [
    "the", "a", "please", "one", "option", "number", "choose", "pick", "take", "select", "use",
    "open", "app", "yes",
];
const PLACES: [[&str; 3]; 5] = [
    ["first", "1st", "1"],
    ["second", "2nd", "2"],
    ["third", "3rd", "3"],
    ["fourth", "4th", "4"],
    ["fifth", "5th", "5"],
];

/// `number` is the one that the question shows now.
pub fn answer(words: &str, choices: &[Choice], yes: ByVoice, number: u8) -> Said {
    let words = plain_words(words);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    if words.is_empty() {
        return Said::Other;
    }
    if let Some(place) = picked(&words, choices) {
        return Said::Choice(place);
    }
    let of = |weights: &[Weight]| choices.iter().position(|c| weights.contains(&c.weight));
    let label =
        |place: Option<usize>| place.map_or_else(Vec::new, |at| plain_words(&choices[at].label));
    let (no, main) = (of(&[Weight::No]), of(&[Weight::Main, Weight::Danger]));
    let (no_label, yes_label) = (label(no), label(main));
    let is_label = |word: &str| yes_label.iter().chain(&no_label).any(|it| it == word);

    let (said, rest) = numbers(&words);
    let is_known = |word: &&str| {
        YES.contains(word) || NO.contains(word) || AROUND.contains(word) || is_label(word)
    };
    if !rest.iter().all(is_known) {
        return Said::Other;
    }
    if rest.iter().any(|word| NO.contains(word)) {
        return no.map_or(Said::Other, Said::Choice);
    }
    let Some(main) = main else {
        return Said::Other;
    };
    let is_yes = |word: &&str| YES.contains(word) || yes_label.iter().any(|it| it == word);
    let means_yes = rest.iter().any(is_yes)
        || rest
            .windows(2)
            .any(|two| matches!(two, ["go", "ahead"] | ["do", "it" | "that"]));
    match (yes, &said[..]) {
        (ByVoice::Never, _) if means_yes => Said::HandMissing,
        (ByVoice::WithNumber, [said]) if *said == u32::from(number) => Said::Choice(main),
        (ByVoice::WithNumber, [_, ..]) => Said::NumberWrong,
        (_, [_, ..]) => Said::Other,
        _ if !means_yes => Said::Other,
        (ByVoice::Plainly, []) => Said::Choice(main),
        (ByVoice::WithNumber | ByVoice::Never, []) => Said::NumberMissing,
    }
}

/// One of the answers that are as good as each other, by its name or its place.
fn picked(words: &[&str], choices: &[Choice]) -> Option<usize> {
    let quiet = || {
        let choices = choices.iter().enumerate();
        choices.filter(|(_, choice)| choice.weight == Weight::Quiet)
    };
    let only = |is: &dyn Fn(&[String]) -> bool| {
        let mut found = quiet().filter(|(_, choice)| is(&plain_words(&choice.label)));
        let first = found.next()?.0;
        found.next().is_none().then_some(first)
    };
    let short: Vec<_> = words
        .iter()
        .copied()
        .filter(|word| !PICKS.contains(word))
        .collect();
    for words in [words, &short] {
        if words.is_empty() {
            continue;
        }
        let same = |label: &[String]| label == words;
        let part = |label: &[String]| words.iter().all(|word| label.iter().any(|it| it == word));
        if let Some(place) = only(&same).or_else(|| only(&part)) {
            return Some(place);
        }
    }
    let place = match short[..] {
        [] if words.contains(&"one") => 0,
        ["last"] => quiet().count().checked_sub(1)?,
        [word] => {
            let word = digit(word).map_or_else(|| word.to_owned(), |digit| digit.to_string());
            PLACES
                .iter()
                .position(|names| names.contains(&word.as_str()))?
        }
        _ => return None,
    };
    quiet().nth(place).map(|(at, _)| at)
}

/// Nothing if there is more in the words than one number, or none.
pub(crate) fn only_number(words: &[&str]) -> Option<u32> {
    const TEENS: [&str; 10] = [
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    let words = match words {
        ["number", words @ ..] => words,
        words => words,
    };
    if let [word] = words {
        let teen = TEENS.iter().position(|teen| teen == word);
        let teen = teen.and_then(|teen| u32::try_from(teen + 10).ok());
        if let Some(number) = teen.or_else(|| sounds_like(word)) {
            return Some(number);
        }
    }
    match (numbers(words), words) {
        ((found, rest), _) if rest.is_empty() && found.len() == 1 => found.first().copied(),
        _ => None,
    }
}

/// The numbers among the words, whether as digits or spoken, and the words that are left.
fn numbers<'a>(words: &[&'a str]) -> (Vec<u32>, Vec<&'a str>) {
    let (mut numbers, mut rest) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < words.len() {
        let next = words
            .get(at + 1)
            .and_then(|word| digit(word).or_else(|| sounds_like(word)));
        let found = if let Some(tens) = tens(words[at]) {
            Some(next.map_or((tens, 1), |one| (tens + one, 2)))
        } else if let Some(first) = digit(words[at]) {
            Some(next.map_or((first, 1), |second| (first * 10 + second, 2)))
        } else if let (Some(first), Some(second)) = (
            sounds_like(words[at]),
            words.get(at + 1).and_then(|word| digit(word)),
        ) {
            Some((first * 10 + second, 2))
        } else {
            whole(words[at]).map(|number| (number, 1))
        };
        match found {
            Some((number, length)) => {
                numbers.push(number);
                at += length;
            }
            None => {
                rest.push(words[at]);
                at += 1;
            }
        }
    }
    (numbers, rest)
}

/// Written in the digits of any language of India.
fn whole(word: &str) -> Option<u32> {
    let digits = word.chars().map(|c| {
        c.to_digit(10).or_else(|| {
            let zeros = [
                0x0660, 0x06f0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6,
                0x0d66,
            ];
            let from = |zero: &u32| u32::from(c).checked_sub(*zero).filter(|digit| *digit < 10);
            zeros.iter().find_map(from)
        })
    });
    let digits: Vec<_> = digits.collect::<Option<_>>()?;
    let is_short = (1..=4).contains(&digits.len());
    is_short.then(|| digits.iter().fold(0, |all, digit| all * 10 + digit))
}

fn digit(word: &str) -> Option<u32> {
    const DIGITS: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    let spoken = DIGITS.iter().position(|digit| *digit == word);
    spoken
        .and_then(|digit| u32::try_from(digit).ok())
        .or_else(|| whole(word).filter(|_| word.chars().count() == 1))
}

/// Only beside another digit.
fn sounds_like(word: &str) -> Option<u32> {
    match word {
        "to" | "too" => Some(2),
        "tree" => Some(3),
        "for" => Some(4),
        "ate" => Some(8),
        _ => None,
    }
}

fn tens(word: &str) -> Option<u32> {
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let place = TENS.iter().position(|tens| *tens == word)?;
    u32::try_from(place).ok().map(|place| (place + 2) * 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(labels: &[(&str, Weight)]) -> Vec<Choice> {
        let choice = |(label, weight): &(&str, Weight)| Choice {
            label: (*label).into(),
            weight: *weight,
        };
        labels.iter().map(choice).collect()
    }

    fn send() -> Vec<Choice> {
        choices(&[("Send", Weight::Main), ("Don’t send", Weight::No)])
    }

    const YES: Said = Said::Choice(0);
    const NO: Said = Said::Choice(1);

    #[test]
    fn a_harmless_question_takes_a_plain_yes() {
        let open = choices(&[("Open", Weight::Main), ("Don’t open", Weight::No)]);
        for words in [
            "Yes.",
            "yes please",
            "Yeah, open it.",
            "Open.",
            "open it please",
            "OK",
            "Sure, go ahead!",
            "Go ahead",
            "Do it.",
            "yes yes",
        ] {
            assert_eq!(answer(words, &open, ByVoice::Plainly, 47), YES, "{words}");
            assert_eq!(
                answer(words, &open, ByVoice::Never, 47),
                Said::HandMissing,
                "{words}"
            );
        }
        for words in [
            "please",
            "it",
            "",
            "...",
            "Open sketch.example.in",
            "yes but the other one",
            "yes to the mail",
        ] {
            assert_eq!(
                answer(words, &open, ByVoice::Plainly, 47),
                Said::Other,
                "{words}"
            );
        }
    }

    #[test]
    fn a_risky_one_takes_a_yes_only_with_its_number() {
        for words in [
            "Yes 47.",
            "yes, forty seven",
            "Forty-seven",
            "send 47",
            "Send it, four seven.",
            "47",
            "yes 4 7",
            "yes for seven",
            "Yes ४७",
            "௪௭",
            "yes number 47",
        ] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                YES,
                "{words}"
            );
        }
        for words in ["Yes.", "send it", "OK go ahead"] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                Said::NumberMissing,
                "{words}"
            );
        }
        for words in [
            "yes 74",
            "yes 48",
            "yes 7",
            "yes forty",
            "47 48",
            "yes 147",
            "yes 46 47",
        ] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                Said::NumberWrong,
                "{words}"
            );
        }
        for words in ["send 47 copies", "add 47 to it", "yes 47 but to Sam"] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                Said::Other,
                "{words}"
            );
        }
        // A dangerous one is no different, and a number helps nobody who runs on this computer.
        let delete = choices(&[("Delete", Weight::Danger), ("Don’t delete", Weight::No)]);
        assert_eq!(answer("delete 47", &delete, ByVoice::WithNumber, 47), YES);
        assert_eq!(
            answer("delete 47", &delete, ByVoice::Never, 47),
            Said::HandMissing
        );
    }

    #[test]
    fn a_no_always_counts() {
        for words in [
            "No.",
            "no no",
            "Nope",
            "Don't.",
            "Don’t send it",
            "do not send",
            "No thanks",
            "never mind",
            "Cancel.",
            "cancel it",
            "no, don't",
        ] {
            for yes in [ByVoice::Never, ByVoice::WithNumber, ByVoice::Plainly] {
                assert_eq!(answer(words, &send(), yes, 47), NO, "{words}");
            }
        }
        // They want something else.
        for words in [
            "No, send it to Sam",
            "not that one, the second mail",
            "don't open the mail",
        ] {
            assert_eq!(
                answer(words, &send(), ByVoice::Plainly, 47),
                Said::Other,
                "{words}"
            );
        }
    }

    #[test]
    fn a_choice_is_taken_by_its_name_or_its_place() {
        let which = choices(&[
            ("Photo Studio", Weight::Quiet),
            ("Sound Studio", Weight::Quiet),
            ("Studio", Weight::Quiet),
            ("Cancel", Weight::No),
        ]);
        for (words, place) in [
            ("Photo Studio.", 0),
            ("the photo one", 0),
            ("open sound studio please", 1),
            ("Studio", 2),
            ("the first one", 0),
            ("one", 0),
            ("number two", 1),
            ("2", 1),
            ("The second.", 1),
            ("the last one", 2),
            ("cancel", 3),
            ("no", 3),
        ] {
            assert_eq!(
                answer(words, &which, ByVoice::Plainly, 47),
                Said::Choice(place),
                "{words}"
            );
        }
        for words in [
            "the fourth one",
            "open the calculator",
            "yes",
            "studio two",
            "photo and sound",
        ] {
            assert_eq!(
                answer(words, &which, ByVoice::Plainly, 47),
                Said::Other,
                "{words}"
            );
        }
        let worked = choices(&[
            ("Yes, it worked", Weight::Quiet),
            ("No, it did not", Weight::Quiet),
            ("Skip", Weight::No),
        ]);
        assert_eq!(
            answer("Yes.", &worked, ByVoice::Plainly, 47),
            Said::Choice(0)
        );
        assert_eq!(
            answer("It worked", &worked, ByVoice::Plainly, 47),
            Said::Choice(0)
        );
        assert_eq!(answer("no", &worked, ByVoice::Plainly, 47), Said::Choice(1));
        assert_eq!(
            answer("skip", &worked, ByVoice::Plainly, 47),
            Said::Choice(2)
        );
    }
}
