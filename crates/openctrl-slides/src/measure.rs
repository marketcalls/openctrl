//! How much room a text needs. The app only makes a text smaller once somebody has clicked into it, so everything has to fit before.

use crate::script::Script;
use crate::writing::stands_higher;
use openctrl_core::editor::Tool;
use openctrl_core::slides::look;
use openctrl_picture::{Letters, Shaped, Style};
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
    /// The same text is asked for many times until it has its place, and finding its letters in the fonts takes the most time of all.
    known: RefCell<HashMap<Face, HashMap<String, Known>>>,
}

/// What is known about one text.
struct Known {
    letters: Shaped,
    /// How wide it is without a break, and how wide its widest word is, both as a share of the size.
    width: f32,
    widest_word: f32,
    /// For a size and the width of a box, both in thousandths.
    lines: HashMap<(i64, i64), usize>,
}

/// At this size a text is measured once, and every other size is a share of it.
const SIZE: f32 = 100.0;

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

    /// Whoever goes on with other texts needs no longer what is known about these. Of 200 full slides it would be very much.
    pub fn forget(&self) {
        self.known.borrow_mut().clear();
    }

    /// Into how many lines a text breaks in a box of this width.
    pub fn lines(&self, text: &str, face: Face, size: f32, width: f32) -> usize {
        let width = width * share_to_use(text);
        let exact = |length: f32| (length * 1000.0).round() as i64;
        let question = (exact(size), exact(width));
        self.about(text, face, |known| {
            let count = || known.letters.lines(size, Some(width)).count.max(1);
            *known.lines.entry(question).or_insert_with(count)
        })
    }

    /// Without a break, and without regard to any spacing between its letters.
    pub fn width(&self, text: &str, face: Face, size: f32) -> f32 {
        self.about(text, face, |known| known.width * size)
    }

    /// Whether every word stays in one piece in a box of this width.
    pub fn keeps_words(&self, text: &str, face: Face, size: f32, width: f32) -> bool {
        self.width_for_words(text, face, size) <= width
    }

    /// How wide a box has to be for that.
    pub fn width_for_words(&self, text: &str, face: Face, size: f32) -> f32 {
        self.widest_word(text, face, size) / share_to_use(text)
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

    fn widest_word(&self, text: &str, face: Face, size: f32) -> f32 {
        self.about(text, face, |known| known.widest_word * size)
    }

    fn about<T>(&self, text: &str, face: Face, tell: impl FnOnce(&mut Known) -> T) -> T {
        let mut known = self.known.borrow_mut();
        let known = known.entry(face).or_default();
        if let Some(known) = known.get_mut(text) {
            return tell(known);
        }
        let letters = self.shaped(apart(text), face);
        let width = |letters: &Shaped| letters.lines(SIZE, None).longest / SIZE;
        let about = Known {
            width: width(&letters),
            widest_word: width(&self.shaped(apart(&words(text)), face)),
            letters,
            lines: HashMap::new(),
        };
        tell(known.entry(text.to_owned()).or_insert(about))
    }

    fn shaped(&self, words: String, face: Face) -> Shaped {
        self.letters.shaped(&Style {
            words,
            font: Some(face.font().to_owned()),
            bold: face.is_bold,
            ..self.style.clone()
        })
    }
}

/// Each word on a line of its own. A script without blanks has none that could be torn.
fn words(text: &str) -> String {
    let has_no_blanks = |letter| Script::of(letter).is_some_and(Script::has_no_blanks);
    // A line can end behind a hyphen, too.
    let words = text.split_inclusive(|letter: char| letter.is_whitespace() || letter == '-');
    let words = words
        .map(str::trim)
        .filter(|word| !word.contains(has_no_blanks));
    words.collect::<Vec<_>>().join("\n")
}

/// An emoji can be made of several ones, such as a family, a flag or a hand with a color. A font that does not have it shows all of
/// them beside each other. So each part takes its own room here, and nothing between them lets a line end there.
fn apart(text: &str) -> String {
    const JOINS: char = '\u{200d}';
    /// It cannot be seen, and no line ends there.
    const HOLDS: char = '\u{2060}';
    /// Wide, and in every font with emojis.
    const PART: char = '\u{1f535}';
    let mut apart = String::with_capacity(text.len());
    let mut before = None;
    for letter in text.chars() {
        // In Hindi and others the same sign joins letters, and there it belongs to the word.
        let joins_signs = letter == JOINS && before.is_none_or(|it| Script::of(it).is_none());
        match letter {
            _ if joins_signs => apart.push(HOLDS),
            '\u{1f1e6}'..='\u{1f1ff}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{20e3}' => {
                let is_part = before.is_some_and(|it: char| !it.is_whitespace());
                apart.extend(is_part.then_some(HOLDS));
                apart.push(PART);
            }
            letter => apart.push(letter),
        }
        before = Some(letter);
    }
    apart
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
    fn how_wide_signs_are() {
        let measure = Measure::new(&Letters::new());
        for face in [
            TEXT,
            Face {
                is_bold: true,
                ..TEXT
            },
            Face {
                is_of_titles: true,
                ..TEXT
            },
        ] {
            let drawn =
                |text: &str| measure.shaped(text.into(), face).lines(SIZE, None).longest / 10.0;
            for (name, text) in [
                ("woman", "\u{1f469}"),
                ("man", "\u{1f468}"),
                ("girl", "\u{1f467}"),
                ("boy", "\u{1f466}"),
                ("circle", "\u{1f535}"),
                ("thumb", "\u{1f44d}"),
                ("skin", "\u{1f3fd}"),
                ("I", "\u{1f1ee}"),
                ("N", "\u{1f1f3}"),
                ("IN", "\u{1f1ee}\u{1f1f3}"),
                ("1", "1"),
                ("key", "\u{20e3}"),
                ("1 key", "1\u{fe0f}\u{20e3}"),
                ("1 color", "1\u{fe0f}"),
                ("thumb skin", "\u{1f44d}\u{1f3fd}"),
                ("holds", "\u{2060}"),
                ("woman holds", "\u{1f469}\u{2060}"),
                (
                    "family",
                    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}",
                ),
            ] {
                println!(
                    "TRY {face:?} {name}: drawn {} measured {}",
                    drawn(text),
                    measure.width(text, face, 10.0)
                );
            }
        }
    }

    /// A font without the joined picture shows its parts beside each other, and that is wider.
    #[test]
    fn joined_signs_are_as_wide_as_their_parts() {
        for letters in [Letters::none(), Letters::new()] {
            let measure = Measure::new(&letters);
            let width = |text| measure.width(text, TEXT, 10.0);
            let one = width("\u{1f469}");
            assert!(one > 0.0);
            for (joined, many) in [
                (
                    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}",
                    4.0,
                ),
                ("\u{1f44d}\u{1f3fd}", 2.0),
                ("\u{1f1ee}\u{1f1f3}", 2.0),
                ("1\u{fe0f}\u{20e3}", 1.5),
            ] {
                let found = width(joined);
                assert!(found >= many * one * 0.99, "{joined}: {found} and {one}");
            }
        }
        assert_eq!(
            apart("a \u{1f468}\u{200d}\u{1f469}"),
            "a \u{1f468}\u{2060}\u{1f469}"
        );
        assert_eq!(
            apart("a \u{1f1ee}\u{1f1f3}"),
            "a \u{1f535}\u{2060}\u{1f535}"
        );
        // In Hindi the same sign says how two letters are joined, and there it stays.
        for needed in ["क्\u{200d}ष", "می\u{200c}خواهم"] {
            assert_eq!(apart(needed), needed);
        }
    }

    #[test]
    fn a_long_word_is_noticed_before_it_is_torn() {
        // Every letter is 0.55 of the size here, on every computer.
        let measure = Measure::new(&Letters::none());
        let word = |text| measure.widest_word(text, TEXT, 10.0).round();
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
