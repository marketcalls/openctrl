//! How much room a text needs. The app only makes a text smaller once somebody has clicked into it, so everything has to fit before.

use crate::script::Script;
use crate::writing::stands_higher;
use openctrl_core::editor::Tool;
use openctrl_core::slides::look;
use openctrl_picture::{Letters, Lines, Style};
use std::cell::RefCell;
use std::collections::HashMap;

/// Only so much of a width is used. The computer that shows the file can have another font in place of one of ours, and its letters
/// can be a little wider.
const WIDTH_TO_USE: f32 = 0.95;
/// The same for Indian scripts, Arabic and others. Every system has fonts of its own for them, so there it is certain.
const WIDTH_TO_USE_FOR_OTHERS: f32 = 0.9;

/// What letters are written with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Face {
    pub is_of_titles: bool,
    pub is_bold: bool,
}

pub struct Measure {
    letters: Letters,
    style: Style,
    /// The same text is asked for many times until it has its place, and setting it in lines takes the most time of all.
    known: RefCell<HashMap<Question, Lines>>,
}

/// A text with its font, its size and the width of its box, both in thousandths.
type Question = (String, Face, i64, Option<i64>);

impl Face {
    pub fn font(self) -> &'static str {
        if self.is_of_titles {
            look::TITLE_FONT
        } else {
            look::TEXT_FONT
        }
    }
}

impl Measure {
    pub fn new(letters: &Letters) -> Measure {
        Measure {
            letters: letters.clone(),
            style: Style::of(Tool::Text),
            known: RefCell::default(),
        }
    }

    /// Into how many lines a text breaks in a box of this width.
    pub fn lines(&self, text: &str, face: Face, size: f32, width: f32) -> usize {
        let width = width * share_to_use(text);
        let found = self.set(text.to_owned(), face, size, Some(width));
        found.count.max(1)
    }

    /// Without a break, and without regard to any spacing between its letters.
    pub fn width(&self, text: &str, face: Face, size: f32) -> f32 {
        self.set(text.to_owned(), face, size, None).longest
    }

    /// Whether every word stays in one piece in a box of this width.
    pub fn keeps_words(&self, text: &str, face: Face, size: f32, width: f32) -> bool {
        self.width_for_words(text, face, size) <= width
    }

    /// How wide a box has to be for that.
    pub fn width_for_words(&self, text: &str, face: Face, size: f32) -> f32 {
        self.longest_word(text, face, size) / share_to_use(text)
    }

    /// How wide a box has to be for the whole text in one line, or in as many as it has new lines.
    pub fn width_for_one_line(&self, text: &str, face: Face, size: f32) -> f32 {
        // Without the little more, rounding could break the last word off.
        self.width(text, face, size) / share_to_use(text) + 0.01
    }

    /// Whether a text has room in one line of this width, if it is so wide itself.
    pub fn is_narrower(&self, text: &str, own: f32, width: f32) -> bool {
        own <= width * share_to_use(text)
    }

    /// How wide the widest word is. A script without blanks has none that could be torn.
    fn longest_word(&self, text: &str, face: Face, size: f32) -> f32 {
        let has_no_blanks = |letter| Script::of(letter).is_some_and(Script::has_no_blanks);
        // A line can end behind a hyphen, too.
        let words = text.split_inclusive(|letter: char| letter.is_whitespace() || letter == '-');
        let words: Vec<&str> = words
            .map(str::trim)
            .filter(|word| !word.contains(has_no_blanks))
            .collect();
        self.width(&words.join("\n"), face, size)
    }

    fn set(&self, words: String, face: Face, size: f32, width: Option<f32>) -> Lines {
        let exact = |length: f32| (length * 1000.0).round() as i64;
        let question = (words, face, exact(size), width.map(exact));
        if let Some(lines) = self.known.borrow().get(&question) {
            return *lines;
        }
        let style = Style {
            words: question.0.clone(),
            font: Some(face.font().to_owned()),
            bold: face.is_bold,
            size,
            ..self.style.clone()
        };
        let lines = self.letters.lines(&style, width);
        self.known.borrow_mut().insert(question, lines);
        lines
    }
}

fn share_to_use(text: &str) -> f32 {
    if stands_higher(text) {
        WIDTH_TO_USE_FOR_OTHERS
    } else {
        WIDTH_TO_USE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: Face = Face {
        is_of_titles: false,
        is_bold: false,
    };

    #[test]
    fn a_long_word_is_noticed_before_it_is_torn() {
        // Every letter is 0.55 of the size here, on every computer.
        let measure = Measure::new(&Letters::none());
        let word = |text| measure.longest_word(text, TEXT, 10.0).round();
        assert_eq!(word("one three two"), 28.0);
        assert_eq!(word("ground-water line\nx"), 39.0);
        assert_eq!(word("水質汚染の原因 ab"), 11.0);
        assert_eq!(word(""), 0.0);
        assert!(measure.keeps_words("one three", TEXT, 10.0, 30.0));
        assert!(!measure.keeps_words("one three", TEXT, 10.0, 28.0));
        // Of a script for which every system has another font, more has to stay free.
        assert!(measure.keeps_words("abcde", TEXT, 10.0, 29.5));
        assert!(!measure.keeps_words("ماءءء", TEXT, 10.0, 29.5));
        assert_eq!(measure.lines("one three", TEXT, 10.0, 30.0), 2);
        assert_eq!(measure.lines("", TEXT, 10.0, 30.0), 1);
    }
}
