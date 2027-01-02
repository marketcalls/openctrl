//! A number on the screen for something that nobody clicks, such as one of several buttons that a picture is wanted of.

use super::{how, nth, said};
use crate::sum;

/// The place in a list of `count` things of the one that the person means: "7", "number 7", "the one with number 7", "take 7".
pub fn read_one_of(text: &str, count: usize) -> Option<usize> {
    (!sum::parts_digits(text)).then_some(())?;
    let words = said(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let words = match &words[..] {
        ["take" | "use" | "i", "mean", rest @ ..] | ["take" | "use", rest @ ..] => rest,
        words => how(words).map_or(words, |(_, rest)| rest),
    };
    let words = match words {
        ["a", "picture", "of", rest @ ..] => rest,
        words => words,
    };
    let words = match words {
        ["one", "with", "number", rest @ ..] => rest,
        words => words,
    };
    let places: Vec<_> = (0..count).collect();
    nth(words, &places).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::touch::number;

    #[test]
    fn a_number_means_the_thing_that_bears_it() {
        for text in [
            "3",
            "three",
            "Number three.",
            "the one with number 3",
            "take 3",
            "I mean number 3",
            "take a picture of number three",
            "click 3",
            "Please take the 3",
        ] {
            assert_eq!(read_one_of(text, 4), Some(2), "{text}");
        }
        assert_eq!(read_one_of("5", 4), None, "there are only four");
        for text in [
            "save it",
            "take a picture of this window",
            "",
            "three notes",
        ] {
            assert_eq!(read_one_of(text, 4), None, "{text}");
        }
    }

    /// Without its signs, "1 + 1" would be the 11.
    #[test]
    fn a_sum_is_no_number_on_the_screen() {
        for text in [
            "1 + 1",
            "1+1",
            "2 * 4",
            "2 - 4",
            "1 + 2 = ?",
            "8/2",
            "3.5",
            "take 2 + 3",
            "one plus one",
            "add 1 and 2",
        ] {
            assert_eq!(read_one_of(text, 60), None, "{text}");
        }
        for (text, place) in [
            ("3.", 2),
            ("2 3", 22),
            ("number 3, please.", 2),
            ("1, 2", 11),
        ] {
            assert_eq!(read_one_of(text, 60), Some(place), "{text}");
        }
    }

    /// "Fifty" sounds like "fifteen", so nothing bears the 50.
    #[test]
    fn it_counts_as_the_screen_does() {
        for place in [0, 14, 28, 29, 40] {
            let said = number(place).to_string();
            assert_eq!(read_one_of(&said, 41), Some(place), "{said}");
        }
        assert_eq!(read_one_of("fifty", 41), Some(14));
    }
}
