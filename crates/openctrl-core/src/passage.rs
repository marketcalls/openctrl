//! Where some words stand in a text, so that only these can be changed.

use crate::screen::Trouble;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOne {
    Nowhere,
    /// Nobody can tell which of them is meant.
    Several,
}

impl From<NotOne> for Trouble {
    fn from(why: NotOne) -> Trouble {
        let why = match why {
            NotOne::Nowhere => "These words are not in this field.",
            NotOne::Several => {
                "The field has these words more than once. Take some of the words around them too."
            }
        };
        Trouble::Failed(why.into())
    }
}

/// The one place where these words stand, in bytes. Whole words count before parts of words. An AI got the text in one line and
/// writes plain quotes, so spaces, line breaks and quotes may differ if nothing fits exactly.
pub fn only_place(text: &str, words: &str) -> Result<Range<usize>, NotOne> {
    if words.trim().is_empty() {
        return Err(NotOne::Nowhere);
    }
    // A space at one end is meant: without it, two would stay when a word is taken out.
    let exact = text.match_indices(words);
    let exact: Vec<_> = exact.map(|(at, it)| at..at + it.len()).collect();
    if !exact.is_empty() {
        return one_of(text, exact);
    }
    let (plain_text, places) = plain(text);
    let (plain_words, _) = plain(words.trim());
    let found = plain_text.match_indices(&plain_words);
    one_of(
        text,
        found
            .map(|(at, it)| places[at]..places[at + it.len()])
            .collect(),
    )
}

/// The text after these words were replaced. Nothing if it is not clear where they stand.
pub fn replaced(text: &str, words: &str, new: &str) -> Option<String> {
    let place = only_place(text, words).ok()?;
    Some([&text[..place.start], new, &text[place.end..]].concat())
}

/// Where the caret belongs after words were replaced: beside the same letters as before. `words` is where they stood, `length` how
/// long the text was, and `now` how long it is. All counted from the start, in what the system counts. Nothing if that is not certain.
pub fn caret_after(caret: usize, words: Range<usize>, length: usize, now: usize) -> Option<usize> {
    if caret <= words.start {
        return Some(caret);
    }
    let behind = length.checked_sub(caret.max(words.end))?;
    now.checked_sub(behind)
}

fn one_of(text: &str, mut places: Vec<Range<usize>>) -> Result<Range<usize>, NotOne> {
    if places.len() > 1 {
        let is_whole = |place: &Range<usize>| is_whole(text, place);
        let mut whole = places.iter().filter(|it| is_whole(it));
        return match (whole.next(), whole.next()) {
            (Some(place), None) => Ok(place.clone()),
            _ => Err(NotOne::Several),
        };
    }
    places.pop().ok_or(NotOne::Nowhere)
}

/// Whether it neither begins nor ends in the middle of a word.
fn is_whole(text: &str, place: &Range<usize>) -> bool {
    let is_split = |at: usize| {
        let (before, after) = (text[..at].chars().next_back(), text[at..].chars().next());
        before.is_some_and(is_in_a_word) && after.is_some_and(is_in_a_word)
    };
    !is_split(place.start) && !is_split(place.end)
}

/// Many scripts write a part of a letter as a character of its own, and that is no letter for itself.
fn is_in_a_word(c: char) -> bool {
    let is_sign = c.is_ascii_punctuation()
        || "\u{201c}\u{201d}\u{2018}\u{2019}\u{2026}\u{2013}\u{2014}\u{964}".contains(c);
    !c.is_whitespace() && !is_sign
}

/// With one space for every gap and with straight quotes. For each byte, and for the end, where that stands in the text itself.
fn plain(text: &str) -> (String, Vec<usize>) {
    let (mut plain, mut places) = (String::new(), Vec::new());
    let mut in_a_gap = false;
    for (at, c) in text.char_indices() {
        let c = match c {
            c if c.is_whitespace() && in_a_gap => continue,
            c if c.is_whitespace() => ' ',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2018}' | '\u{2019}' => '\'',
            c => c,
        };
        in_a_gap = c == ' ';
        plain.push(c);
        places.resize(plain.len(), at);
    }
    places.push(text.len());
    (plain, places)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(text: &'a str, words: &str) -> Result<&'a str, NotOne> {
        only_place(text, words).map(|place| &text[place])
    }

    #[test]
    fn words_are_found_where_they_stand_once() {
        let text = "Dear Kim, see you at five. Best, Sam";
        assert_eq!(only_place(text, "Kim"), Ok(5..8));
        assert_eq!(found(text, " at five."), Ok(" at five."));
        assert_eq!(found(text, "at five.\n"), Ok("at five."));
        assert_eq!(found(text, "Alex"), Err(NotOne::Nowhere));
        assert_eq!(found(text, "kim"), Err(NotOne::Nowhere));
        assert_eq!(found(text, " "), Err(NotOne::Nowhere));
        assert_eq!(found("", "Kim"), Err(NotOne::Nowhere));
        assert_eq!(found("yes, yes", "yes"), Err(NotOne::Several));
    }

    #[test]
    fn a_whole_word_counts_before_a_part_of_one() {
        let text = "The category of the cat";
        assert_eq!(only_place(text, "cat"), Ok(20..23));
        assert_eq!(only_place("a bobcat and a cat", "cat"), Ok(15..18));
        assert_eq!(found(text, "categ"), Ok("categ"), "only there");
        assert_eq!(found("cats and catalogs", "cat"), Err(NotOne::Several));
        assert_eq!(found("\u{201c}cat\u{201d} or category", "cat"), Ok("cat"));
        // The sign at the end makes another letter of the last one.
        let text = "\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd} \u{ba4}\u{bae}\u{bbf}\u{bb4}";
        let word = "\u{ba4}\u{bae}\u{bbf}\u{bb4}";
        assert_eq!(
            only_place(text, word),
            Ok(text.len() - word.len()..text.len())
        );
    }

    #[test]
    fn line_breaks_and_quotes_may_differ() {
        let text = "Hi Kim,\r\n\r\nit\u{2019}s \u{201c}done\u{201d}\u{a0}now \u{1f600} ok";
        assert_eq!(found(text, "Kim, it's"), Ok("Kim,\r\n\r\nit\u{2019}s"));
        assert_eq!(
            found(text, "\"done\" now \u{1f600}"),
            Ok("\u{201c}done\u{201d}\u{a0}now \u{1f600}")
        );
        assert_eq!(found("a  b, a\nb", "a b"), Err(NotOne::Several));
        // What fits exactly is meant.
        assert_eq!(only_place("a  b, a b", "a b"), Ok(6..9));
    }

    /// "See you at five today": the words "five" stand from 11 to 15, and "fourteen" is four longer.
    #[test]
    fn the_caret_stays_where_it_was_in_the_text_around_the_words() {
        for (caret, then) in [(0, 0), (11, 11), (12, 19), (15, 19), (21, 25)] {
            assert_eq!(caret_after(caret, 11..15, 21, 25), Some(then), "{caret}");
        }
        // The field changed in another way too.
        assert_eq!(caret_after(15, 11..15, 21, 3), None);
        assert_eq!(caret_after(22, 11..15, 21, 25), None);
    }

    #[test]
    fn only_these_words_are_replaced() {
        let text = "See you at five";
        assert_eq!(replaced(text, "five", "six").unwrap(), "See you at six");
        assert_eq!(replaced(text, " at five", "").unwrap(), "See you");
        assert_eq!(replaced(text, "four", "six"), None);
    }
}
