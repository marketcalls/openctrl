//! How "presentation" arrives when somebody says or types it quickly: speech to text cuts "PPT" into its letters and hears "present
//! station", and a letter is missing here and there. Whoever orders one that way would otherwise hear that they ordered none.

use std::borrow::Cow;

const PPT: &str = "ppt";
const ONE: &str = "presentation";
const SEVERAL: &str = "presentations";
/// "PPT" letter by letter, in one piece. Every language has its own names for these letters.
const LETTERS: [&str; 15] = [
    PPT,
    "peepeetee",
    "peepeetea",
    "पीपीटी",
    "பிபிடி",
    "பீபீடீ",
    "பிபிட்டி",
    "పిపిటి",
    "పీపీటీ",
    "ಪಿಪಿಟಿ",
    "പിപിടി",
    "পিপিটি",
    "પીપીટી",
    "ਪੀਪੀਟੀ",
    "پیپیٹی",
];
const MOST_LETTERS: usize = 3;
/// "Present station", in two parts
const BEGINS: [&str; 4] = ["present", "presents", "presence", "presen"];
const ENDS: [&str; 4] = ["station", "stations", "tation", "tations"];
/// So many letters may be wrong.
const MOST_WRONG: usize = 2;
/// Written nearly like it, and something else.
const OTHERS: [&str; 3] = ["presentational", "preservation", "preservations"];
const MARKS: [char; 9] = [',', '.', '!', '?', ';', ':', '।', '…', '"'];
const PARTS: [char; 5] = [',', '!', '?', ';', ':'];

/// The same words with "ppt" and "presentation" as they are written.
pub(super) fn as_meant(words: &str) -> Cow<'_, str> {
    let all: Vec<_> = words.split_whitespace().collect();
    let has_slides = all.iter().any(|word| bare(word) == "slides");
    if (0..all.len()).all(|at| meant(&all[at..], has_slides).is_none()) {
        return Cow::Borrowed(words);
    }
    let line = |line: &str| {
        let all: Vec<_> = line.split_whitespace().collect();
        let (mut said, mut at) = (Vec::new(), 0);
        while at < all.len() {
            let (word, parts) = match meant(&all[at..], has_slides) {
                Some((word, parts)) => {
                    let end = all[at + parts - 1];
                    let mark = &end[end.trim_end_matches(MARKS).len()..];
                    (format!("{word}{mark}"), parts)
                }
                None => (all[at].to_owned(), 1),
            };
            said.push(word);
            at += parts;
        }
        said.join(" ")
    };
    let lines: Vec<_> = words.lines().map(line).collect();
    Cow::Owned(lines.join("\n"))
}

/// What these words begin with, and how many of them are that. Nothing if it is no presentation, or written as it should be.
fn meant(words: &[&str], has_slides: bool) -> Option<(&'static str, usize)> {
    let first = bare(words.first()?);
    if words[0].trim_matches(MARKS).to_lowercase() == PPT || first == ONE || first == SEVERAL {
        return None;
    }
    let in_letters = |parts: &usize| {
        let parts = &words[..*parts];
        let is_one = !parts[..parts.len() - 1]
            .iter()
            .any(|it| it.ends_with(PARTS));
        let said: String = parts.iter().map(|it| bare(it)).collect();
        is_one && LETTERS.contains(&said.as_str())
    };
    if let Some(parts) = (1..=MOST_LETTERS.min(words.len())).find(in_letters) {
        return Some((PPT, parts));
    }
    let next = words.get(1).map(|word| bare(word)).unwrap_or_default();
    let is_one = !words[0].ends_with(PARTS);
    if is_one && BEGINS.contains(&first.as_str()) && ENDS.contains(&next.as_str()) {
        return Some((if next.ends_with('s') { SEVERAL } else { ONE }, 2));
    }
    // "Make a representation about rivers with eight slides"
    if first == "representation" && has_slides {
        return Some((ONE, 1));
    }
    let may_be = first.starts_with('p') && !OTHERS.contains(&first.as_str());
    let found = [ONE, SEVERAL].into_iter().filter(|_| may_be);
    let found = found.map(|word| (wrong_letters(&first, word), word)).min();
    found
        .filter(|(wrong, _)| *wrong <= MOST_WRONG)
        .map(|(_, word)| (word, 1))
}

/// In small letters, without marks around it and between its letters: "P.P.T.," is "ppt".
fn bare(word: &str) -> String {
    let word = word.trim_matches(MARKS).to_lowercase();
    word.chars().filter(|it| !matches!(it, '.' | '-')).collect()
}

/// How many letters are missing, too many or others.
fn wrong_letters(said: &str, word: &str) -> usize {
    let word: Vec<_> = word.chars().collect();
    let (many, most) = (said.chars().count(), word.len());
    if many.abs_diff(most) > MOST_WRONG {
        return usize::MAX;
    }
    // The row of a table: so many changes make the beginning of `said` that was read into the first letters of the word.
    let mut row: Vec<_> = (0..=most).collect();
    for letter in said.chars() {
        let mut before = row[0];
        row[0] += 1;
        for (at, other) in word.iter().enumerate() {
            let instead = before + usize::from(letter != *other);
            before = row[at + 1];
            row[at + 1] = instead.min(before + 1).min(row[at] + 1);
        }
    }
    row[most]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_was_heard_wrong_is_the_one_that_was_meant() {
        for (heard, meant) in [
            ("make a p p t about water", "make a ppt about water"),
            ("Make a P.P.T. about water", "Make a ppt. about water"),
            ("make a pp t, please", "make a ppt, please"),
            ("make a pee pee tee about tea", "make a ppt about tea"),
            ("पानी पर एक पी पी टी बना दो।", "पानी पर एक ppt बना दो।"),
            ("தண்ணீர் பத்தி ஒரு பி பி டி பண்ணு", "தண்ணீர் பத்தி ஒரு ppt பண்ணு"),
            (
                "make a present station about water",
                "make a presentation about water",
            ),
            ("two present stations", "two presentations"),
            ("make a presentaion", "make a presentation"),
            ("make a persentation", "make a presentation"),
            ("several presentaions", "several presentations"),
            (
                "make representation about rivers with eight slides",
                "make presentation about rivers with eight slides",
            ),
            (
                "first line\nmy  presantation",
                "first line\nmy presentation",
            ),
        ] {
            assert_eq!(as_meant(heard), meant);
        }
    }

    #[test]
    fn other_words_stay_as_they_are() {
        for words in [
            "make a ppt about water",
            "make a presentation, please",
            "the preservation of food",
            "a representation of the numbers",
            "go to the next station",
            "present the numbers",
            "a present, station master",
            "precipitation in June",
            "the letters p, p, t",
            "मुझे पानी दो",
            "",
        ] {
            assert!(
                matches!(as_meant(words), Cow::Borrowed(it) if it == words),
                "{words}"
            );
        }
    }
}
