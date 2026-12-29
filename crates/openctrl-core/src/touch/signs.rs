//! Signs and new lines by the names that people have for them: "Dear Sam comma new line thank you".

use super::keys::{self, Wanted};
use crate::safety::Told;
use crate::spoken::plain_words;

/// How a sign stands between the words around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stands {
    /// Right behind a word, and only one of them: a comma, a full stop.
    Ends,
    /// Right behind a word: a bracket that closes.
    Closes,
    /// Right in front of a word: a bracket that opens.
    Opens,
    /// Without any space: "and/or".
    Joins,
}

/// The keyboard has only one kind of quotes. These two say which one is meant, until it is written.
const OPEN_QUOTE: &str = "\u{201c}";
const CLOSE_QUOTE: &str = "\u{201d}";

/// In a sentence, these are hardly ever meant as words.
fn in_a_text(words: &[&str]) -> Option<&'static str> {
    Some(match words {
        ["comma"] => ",",
        ["full", "stop"] => ".",
        ["question", "mark"] => "?",
        ["exclamation", "mark" | "point"] => "!",
        ["open", "bracket"] => "(",
        ["close", "bracket"] => ")",
        ["open", "quote" | "quotes"] => OPEN_QUOTE,
        ["close", "quote" | "quotes"] => CLOSE_QUOTE,
        _ => return None,
    })
}

/// Where only a sign can be meant, as in "insert a dash after Kim".
pub(super) fn sign(words: &[&str]) -> Option<&'static str> {
    Some(match words {
        ["period"] => ".",
        ["colon"] => ":",
        ["semicolon"] | ["semi", "colon"] => ";",
        ["dash"] => "-",
        ["at", "sign"] => "@",
        ["slash"] => "/",
        ["underscore"] => "_",
        _ => return in_a_text(words),
    })
}

/// Nothing for a word, and for a sign that has a space on both sides.
pub(super) fn stands(sign: &str) -> Option<Stands> {
    Some(match sign {
        "," | "." | "?" | "!" | ":" | ";" => Stands::Ends,
        ")" | CLOSE_QUOTE => Stands::Closes,
        "(" | OPEN_QUOTE => Stands::Opens,
        "@" | "/" | "_" => Stands::Joins,
        _ => return None,
    })
}

pub(super) fn as_typed(sign: &str) -> &str {
    match sign {
        OPEN_QUOTE | CLOSE_QUOTE => "\"",
        sign => sign,
    }
}

/// What a dictated text consists of.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Text(String),
    /// Never a part of the text: there it would be Return, and that can send.
    Line,
}

impl Piece {
    pub(super) fn text(&self) -> &str {
        match self {
            Piece::Text(text) => text,
            Piece::Line => "\n",
        }
    }
}

/// Unchanged if there is no name of a sign in it, or if the person had a keyboard for the signs.
pub(super) fn dictated(text: &str, told: &Told) -> Vec<Piece> {
    match told.spoken {
        true => pieces(text),
        false => vec![Piece::Text(text.into())],
    }
}

fn pieces(said: &str) -> Vec<Piece> {
    let words: Vec<_> = said.split_whitespace().collect();
    let mut all = Vec::new();
    let mut line = Line::default();
    let mut has_names = false;
    let mut at = 0;
    while at < words.len() {
        let Some((name, length)) = name(&words, at) else {
            line.add(words[at]);
            at += 1;
            continue;
        };
        has_names = true;
        at += length;
        match name {
            Name::Sign(sign) => line.add_sign(sign),
            Name::Lines(lines) => {
                all.extend(std::mem::take(&mut line).end());
                all.extend((0..lines).map(|_| Piece::Line));
            }
        }
    }
    if !has_names {
        return vec![Piece::Text(said.into())];
    }
    all.extend((!line.text.is_empty()).then_some(Piece::Text(line.text)));
    all
}

enum Name {
    Sign(&'static str),
    Lines(u8),
}

/// The name that begins here, and how many words it has.
fn name(words: &[&str], at: usize) -> Option<(Name, usize)> {
    let is_word = is_named_as_a_word(words, at);
    [2, 1].into_iter().find_map(|length| {
        let (last, before) = words.get(at..at + length)?.split_last()?;
        // Between the two words is no sign, and behind them the model often writes one.
        let last = last.trim_end_matches([',', '.', '?', '!', ':', ';']);
        let plain: Vec<_> = before
            .iter()
            .chain([&last])
            .map(|it| it.to_lowercase())
            .collect();
        let plain: Vec<_> = plain.iter().map(String::as_str).collect();
        if let Some(sign) = in_a_text(&plain).filter(|_| !is_word) {
            return Some((Name::Sign(sign), length));
        }
        // "Our new line of shoes".
        let is_thing = is_word || is_owned(words, at) || words.get(at + length) == Some(&"of");
        let lines = match plain[..] {
            [_, _] if is_thing => return None,
            [_, _] => match keys::new_line(&plain)? {
                Wanted::NewParagraph => 2,
                _ => 1,
            },
            _ => return None,
        };
        Some((Name::Lines(lines), length))
    })
}

/// "A comma", "the full stop", "the word comma".
fn is_named_as_a_word(words: &[&str], at: usize) -> bool {
    let before = |back: usize| at.checked_sub(back).map(|at| words[at]);
    let is = |back: usize, it: &str| before(back).is_some_and(|word| word.eq_ignore_ascii_case(it));
    // "Vitamin A comma".
    let begins = before(2).is_none_or(|word| word.ends_with(['.', '!', '?']));
    let is_letter = before(1) == Some("A") && !begins;
    let is_article = ["a", "an", "the", "this"].iter().any(|it| is(1, it));
    is_article && !is_letter || is(1, "word") && is(2, "the")
}

fn is_owned(words: &[&str], at: usize) -> bool {
    const OWNERS: [&str; 7] = ["my", "your", "our", "his", "her", "their", "its"];
    let before = at.checked_sub(1).map(|at| plain_words(words[at]));
    before.is_some_and(|it| matches!(&it[..], [word] if OWNERS.contains(&word.as_str())))
}

/// One line, as far as it was read.
#[derive(Default)]
struct Line {
    text: String,
    /// So much of it ends with a sign that the person has named. What the model writes itself comes behind that.
    named: usize,
    /// The next word follows without a space.
    is_open: bool,
}

impl Line {
    fn add(&mut self, word: &str) {
        if !self.text.is_empty() && !self.is_open {
            self.text.push(' ');
        }
        self.text.push_str(word);
        self.is_open = false;
    }

    fn add_sign(&mut self, sign: &str) {
        let typed = as_typed(sign);
        if stands(sign) == Some(Stands::Opens) {
            self.drop_the_sign_of_the_model(",");
            self.add(typed);
            self.is_open = true;
        } else {
            self.drop_the_sign_of_the_model(&format!(",.{sign}"));
            self.text.push_str(typed);
            self.is_open = false;
        }
        self.named = self.text.len();
    }

    /// A full stop stays if it ends a whole sentence.
    fn end(mut self) -> Option<Piece> {
        let is_sentence = plain_words(&self.text).len() > 2;
        self.drop_the_sign_of_the_model(if is_sentence { "," } else { ",." });
        (!self.text.is_empty()).then_some(Piece::Text(self.text))
    }

    fn drop_the_sign_of_the_model(&mut self, signs: &str) {
        let rest = self.text[self.named..].trim_end_matches(|it| signs.contains(it));
        self.text.truncate(self.named + rest.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With "|" for each new line.
    fn written(said: &str) -> String {
        let pieces = pieces(said).into_iter();
        let all = pieces.map(|piece| match piece {
            Piece::Text(text) => {
                assert!(!text.contains('\n'), "{text}");
                text
            }
            Piece::Line => "|".into(),
        });
        all.collect()
    }

    #[test]
    fn a_dictated_text_gets_its_signs_and_lines() {
        for (said, text) in [
            (
                "Dear Sam comma new line thank you for your letter full stop",
                "Dear Sam,|thank you for your letter.",
            ),
            (
                "New paragraph thank you for your letter",
                "||thank you for your letter",
            ),
            ("are you there question mark", "are you there?"),
            ("wait exclamation mark not yet", "wait! not yet"),
            (
                "Kim open bracket my brother close bracket comma",
                "Kim (my brother),",
            ),
            (
                "he said open quote hello close quote and left",
                "he said \"hello\" and left",
            ),
            ("comma but not today", ", but not today"),
            ("new line new line Bye", "||Bye"),
            ("Bye new line", "Bye|"),
            ("மணி comma வணக்கம்", "மணி, வணக்கம்"),
        ] {
            assert_eq!(written(said), text, "{said}");
        }
    }

    /// It writes one wherever the person takes a breath.
    #[test]
    fn the_signs_of_the_model_beside_a_name_are_dropped() {
        for (said, text) in [
            (
                "Dear Sam, comma, new line. Thank you for your letter. Full stop.",
                "Dear Sam,|Thank you for your letter.",
            ),
            ("Milk, new line, eggs. New line. Bread", "Milk|eggs|Bread"),
            ("Is it true? Question mark.", "Is it true?"),
            (
                "Kim, open bracket, my brother. Close bracket, is here",
                "Kim (my brother) is here",
            ),
            (
                "He said, open quote, hello, close quote.",
                "He said \"hello\"",
            ),
            // This one ends a sentence.
            (
                "I have read the contract. New paragraph. It is wrong.",
                "I have read the contract.||It is wrong.",
            ),
        ] {
            assert_eq!(written(said), text, "{said}");
        }
    }

    #[test]
    fn words_that_are_meant_as_words_stay() {
        for said in [
            "a new line of code",
            "We open the new line on Monday",
            "our new line of shoes",
            "Our new line opens on Monday",
            "This comma is wrong",
            "the word comma is short",
            "It came to a full stop",
            "A comma is missing. A question mark too",
            "in this period of time",
            "a dash of salt",
            "the colon and the slash",
            "period dash colon slash underscore",
            "new lines and commas",
            "comma-separated",
            "He made a full, stop",
            "Write  two   spaces",
        ] {
            assert_eq!(written(said), said);
        }
        assert_eq!(
            written("we need vitamin A comma B and C"),
            "we need vitamin A, B and C"
        );
    }
}
