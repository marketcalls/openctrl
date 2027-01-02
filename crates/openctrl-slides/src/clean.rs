//! Texts as they can stand in the file. A single sign that the format does not allow makes the app say that the file is damaged.

use openctrl_core::slides::{Column, Number, Presentation, Slide};

/// The same presentation with clean texts, and without points, columns and tables that say nothing.
pub fn presentation(presentation: &Presentation) -> Presentation {
    Presentation {
        name: text(&presentation.name).replace('\n', " "),
        look: presentation.look,
        slides: presentation.slides.iter().cloned().map(slide).collect(),
        private: presentation.private.clone(),
    }
}

fn slide(mut slide: Slide) -> Slide {
    for words in slide.texts() {
        *words = text(words);
    }
    slide.points.retain(|point| !point.is_empty());
    for column in &mut slide.columns {
        column.points.retain(|point| !point.is_empty());
    }
    let says_something = |it: &Number| !(it.value.is_empty() && it.about.is_empty());
    slide.number = slide.number.filter(says_something);
    let is_empty = |column: &Column| column.title.is_empty() && column.points.is_empty();
    if slide.columns.iter().all(is_empty) {
        slide.columns.clear();
    }
    // Every row of a table in the file has the same number of cells.
    let cells = slide.table.iter().map(Vec::len).max().unwrap_or(0);
    for row in &mut slide.table {
        row.resize(cells, String::new());
    }
    if slide.table.iter().flatten().all(String::is_empty) {
        slide.table.clear();
    }
    slide
}

/// Every kind of new line becomes the same one, a tab becomes a blank, and what nobody can see goes. Signs that only say how the
/// letters beside them are written stay, but not alone.
pub fn text(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let letters = text.chars().filter_map(|letter| match letter {
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some('\n'),
        '\t' => Some(' '),
        letter if letter.is_control() || is_no_letter(letter) => None,
        letter => Some(letter),
    });
    let text: String = letters.collect();
    if text.chars().all(shows_nothing) {
        return String::new();
    }
    text.trim().to_owned()
}

/// Blanks of every width, and signs that join letters, part them or say from which side they are read.
fn shows_nothing(letter: char) -> bool {
    letter.is_whitespace()
        || matches!(letter, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180b}'..='\u{180e}'
            | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}' | '\u{ffa0}')
}

/// Codes that will never stand for anything, and the mark at the beginning of some files.
fn is_no_letter(letter: char) -> bool {
    let code = letter as u32;
    code & 0xFFFE == 0xFFFE || (0xFDD0..=0xFDEF).contains(&code) || letter == '\u{feff}'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_format_forbids_goes_and_everything_else_stays() {
        assert_eq!(
            text("a\u{0}b\u{7}\u{1b}c\u{fffe}\u{ffff}\u{1ffff}\u{fdd0}"),
            "abc"
        );
        assert_eq!(
            text(" one\ttwo\r\nthree\rfour\u{2028}five\u{b}six "),
            "one two\nthree\nfour\nfive\nsix"
        );
        // Joins letters in Hindi, in Persian and in an emoji, and says from where a text is read.
        let needed = "क्\u{200d}ष می\u{200c}خواهم \u{1f469}\u{200d}\u{1f4bb} \u{200f}abc\u{200e}";
        assert_eq!(text(needed), needed);
        assert_eq!(text("\u{200b}\u{200d}\u{2060} \u{3164}\u{fe0f}"), "");
        let marks = "<a> & \"b\" 'c' ]]> %";
        assert_eq!(text(marks), marks);
    }

    #[test]
    fn what_says_nothing_is_left_out() {
        let points = vec!["one".to_owned(), " \u{7} ".into(), "two".into()];
        let before = Slide {
            points: points.clone(),
            columns: vec![Column {
                title: "a\u{1}".into(),
                points,
            }],
            number: Some(Number {
                value: "\u{2}".into(),
                about: " ".into(),
            }),
            table: vec![vec!["a".into(), "b".into()], vec!["c".into()]],
            ..Slide::default()
        };
        let after = slide(before);
        assert_eq!(after.points, ["one", "two"]);
        assert_eq!(after.columns[0].title, "a");
        assert_eq!(after.columns[0].points, ["one", "two"]);
        assert!(after.number.is_none());
        assert_eq!(after.table, [["a", "b"], ["c", ""]]);
    }
}
