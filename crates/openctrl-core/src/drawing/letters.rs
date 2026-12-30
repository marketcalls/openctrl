//! Letters made of single lines, for a pen. An app that only has a brush has no other way to get a name onto a board.

use super::{Drawing, Spot};

/// Some words on a drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub text: String,
    pub middle: Spot,
    /// How high a capital letter is, in points.
    pub size: f32,
    /// They stay within it: first in several lines, then with smaller letters.
    pub width: Option<f32>,
}

/// All letters are written for this height, and small ones begin at 4.
const HEIGHT: f32 = 10.0;
const BETWEEN: f32 = 2.2;
const SPACE: f32 = 4.0;
/// From one line of text to the next.
const LINE: f32 = 17.0;

impl Words {
    /// Nothing if one of the letters is not known here.
    pub(super) fn lines(&self) -> Option<Vec<Vec<Spot>>> {
        let text = plain(&self.text);
        let mut size = self.size / HEIGHT;
        let mut rows: Vec<String> = text.lines().map(|row| row.trim().to_owned()).collect();
        rows.retain(|row| !row.is_empty());
        if let Some(width) = self.width {
            rows = rows
                .iter()
                .map(|row| broken(row, width / size))
                .collect::<Option<Vec<_>>>()?
                .concat();
            let widths = rows.iter().map(|row| length(row));
            let widest = widths.collect::<Option<Vec<_>>>()?;
            let widest = widest.into_iter().fold(0.0, f32::max);
            size = size.min(width / widest.max(1.0));
        }
        let high = HEIGHT + LINE * (rows.len().max(1) - 1) as f32;
        let top = self.middle.1 - high / 2.0 * size;
        let mut lines = vec![];
        for (at, row) in rows.iter().enumerate() {
            let mut x = self.middle.0 - length(row)? / 2.0 * size;
            let y = top + LINE * at as f32 * size;
            for sign in row.chars() {
                if sign == ' ' {
                    x += (SPACE + BETWEEN) * size;
                    continue;
                }
                let letter = letter(sign)?;
                let place = |(a, b): &Spot| (x + a * size, y + b * size);
                let placed = letter.lines.iter().map(|it| it.iter().map(place).collect());
                lines.extend(placed);
                x += (letter.width + BETWEEN) * size;
            }
        }
        Some(lines)
    }
}

/// The signs that a computer puts in by itself, as they are on a keyboard.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    for sign in text.chars() {
        match sign {
            '’' | '‘' | '`' => plain.push('\''),
            '“' | '”' | '„' => plain.push('"'),
            '–' | '—' | '‑' => plain.push('-'),
            '…' => plain.push_str("..."),
            '\u{a0}' | '\u{202f}' | '\t' => plain.push(' '),
            _ => plain.push(sign),
        }
    }
    plain
}

/// In as many rows as this width needs. A single long word stays whole.
fn broken(row: &str, width: f32) -> Option<Vec<String>> {
    let mut rows: Vec<String> = vec![];
    for word in row.split_whitespace() {
        let longer = rows.last().map(|last| format!("{last} {word}"));
        match longer {
            Some(longer) if length(&longer)? <= width => *rows.last_mut()? = longer,
            _ => rows.push(word.to_owned()),
        }
    }
    Some(rows)
}

fn length(row: &str) -> Option<f32> {
    let one = |sign| match sign {
        ' ' => Some(SPACE + BETWEEN),
        _ => Some(letter(sign)?.width + BETWEEN),
    };
    let all: Option<Vec<f32>> = row.chars().map(one).collect();
    Some(all?.iter().sum::<f32>() - BETWEEN)
}

struct Letter {
    width: f32,
    lines: Vec<Vec<Spot>>,
}

fn letter(sign: char) -> Option<Letter> {
    let mark = MARKS.iter().find_map(|(mark, with, without)| {
        let at = with.chars().position(|it| it == sign)?;
        Some((*mark, without.chars().nth(at)?))
    });
    let Some((mark, bare)) = mark else {
        return known(sign);
    };
    // A small i loses its dot under a mark.
    let mut letter = known(if bare == 'i' { 'ı' } else { bare })?;
    let up = if bare.is_uppercase() { -4.0 } else { 0.0 };
    let up = if mark == '¸' { 0.0 } else { up };
    let mark = known(mark)?;
    let right = (letter.width - mark.width) / 2.0;
    let place = |(x, y): Spot| (x + right, y + up);
    let lines = mark.lines.into_iter();
    letter
        .lines
        .extend(lines.map(|line| line.into_iter().map(place).collect()));
    Some(letter)
}

fn known(sign: char) -> Option<Letter> {
    let (_, width, path) = LETTERS.iter().find(|(it, ..)| *it == sign)?;
    Some(Letter {
        width: *width,
        lines: Drawing::read(path)?.0,
    })
}

/// A mark, the letters that have it, and the same letters without it.
const MARKS: [(char, &str, &str); 7] = [
    ('´', "áéíóúýÁÉÍÓÚÝ", "aeiouyAEIOUY"),
    ('ˋ', "àèìòùÀÈÌÒÙ", "aeiouAEIOU"),
    ('ˆ', "âêîôûÂÊÎÔÛ", "aeiouAEIOU"),
    ('¨', "äëïöüÿÄËÏÖÜ", "aeiouyAEIOU"),
    ('˜', "ãñõÃÑÕ", "anoANO"),
    ('˚', "åÅ", "aA"),
    ('¸', "çÇ", "cC"),
];

/// Each with its width. The path is an SVG path.
const LETTERS: [(char, f32, &str); 110] = [
    ('A', 7.0, "M 0 10 L 3.5 0 L 7 10 M 1.2 6.6 H 5.8"),
    (
        'B',
        6.0,
        "M 0 0 V 10 H 3.4 C 6.9 10 6.9 4.8 3.4 4.8 H 0 M 0 0 H 3 C 6 0 6 4.8 3 4.8",
    ),
    (
        'C',
        6.5,
        "M 6.5 1.7 C 4.5 -0.8 0 -0.4 0 5 C 0 10.4 4.5 10.8 6.5 8.3",
    ),
    ('D', 6.8, "M 0 0 V 10 H 2.4 C 8.3 10 8.3 0 2.4 0 Z"),
    ('E', 5.8, "M 5.8 0 H 0 V 10 H 5.8 M 0 4.9 H 4.8"),
    ('F', 5.6, "M 5.6 0 H 0 V 10 M 0 4.9 H 4.6"),
    (
        'G',
        6.8,
        "M 6.5 1.7 C 4.5 -0.8 0 -0.4 0 5 C 0 11 6.8 11 6.8 5.6 H 4",
    ),
    ('H', 6.4, "M 0 0 V 10 M 6.4 0 V 10 M 0 4.9 H 6.4"),
    ('I', 3.0, "M 1.5 0 V 10 M 0 0 H 3 M 0 10 H 3"),
    ('J', 4.4, "M 4.4 0 V 7 C 4.4 11 0 11 0 7.4"),
    ('K', 6.2, "M 0 0 V 10 M 6 0 L 0 6 M 2 4 L 6.2 10"),
    ('L', 5.4, "M 0 0 V 10 H 5.4"),
    ('M', 7.8, "M 0 10 V 0 L 3.9 6 L 7.8 0 V 10"),
    ('N', 6.4, "M 0 10 V 0 L 6.4 10 V 0"),
    (
        'O',
        7.4,
        "M 3.7 0 C -1.2 0 -1.2 10 3.7 10 C 8.6 10 8.6 0 3.7 0 Z",
    ),
    ('P', 6.0, "M 0 10 V 0 H 3.4 C 6.9 0 6.9 5.4 3.4 5.4 H 0"),
    (
        'Q',
        7.4,
        "M 3.7 0 C -1.2 0 -1.2 10 3.7 10 C 8.6 10 8.6 0 3.7 0 Z M 4.6 7 L 7.4 10.8",
    ),
    (
        'R',
        6.2,
        "M 0 10 V 0 H 3.4 C 6.9 0 6.9 5.4 3.4 5.4 H 0 M 3 5.4 L 6.2 10",
    ),
    (
        'S',
        6.0,
        "M 5.6 1.5 C 4.4 -0.6 0.2 -0.5 0.2 2.5 C 0.2 5.6 6 4.4 6 7.4 C 6 10.7 1.4 10.7 0 8.3",
    ),
    ('T', 6.8, "M 0 0 H 6.8 M 3.4 0 V 10"),
    ('U', 6.4, "M 0 0 V 6.5 C 0 11.2 6.4 11.2 6.4 6.5 V 0"),
    ('V', 6.8, "M 0 0 L 3.4 10 L 6.8 0"),
    ('W', 9.6, "M 0 0 L 2.4 10 L 4.8 2.5 L 7.2 10 L 9.6 0"),
    ('X', 6.2, "M 0 0 L 6.2 10 M 6.2 0 L 0 10"),
    ('Y', 6.6, "M 0 0 L 3.3 5 L 6.6 0 M 3.3 5 V 10"),
    ('Z', 6.2, "M 0 0 H 6.2 L 0 10 H 6.2"),
    (
        'a',
        5.0,
        "M 5 5.6 C 4 3.4 0 3.4 0 7 C 0 10.6 4 10.6 5 8.4 M 5 4 V 10",
    ),
    (
        'b',
        5.0,
        "M 0 0 V 10 M 0 5.6 C 1 3.4 5 3.4 5 7 C 5 10.6 1 10.6 0 8.4",
    ),
    (
        'c',
        4.7,
        "M 4.7 5.1 C 3.3 3.4 0 3.5 0 7 C 0 10.5 3.3 10.6 4.7 8.9",
    ),
    (
        'd',
        5.0,
        "M 5 0 V 10 M 5 5.6 C 4 3.4 0 3.4 0 7 C 0 10.6 4 10.6 5 8.4",
    ),
    (
        'e',
        5.0,
        "M 0 7 H 5 C 5 3 0 3 0 7 C 0 10.7 3.6 10.7 4.8 8.8",
    ),
    (
        'f',
        3.8,
        "M 3.8 0.5 C 2.4 -0.4 1.4 0.6 1.4 2.4 V 10 M 0 4 H 3.4",
    ),
    (
        'g',
        5.0,
        "M 5 5.6 C 4 3.4 0 3.4 0 7 C 0 10.6 4 10.6 5 8.4 M 5 4 V 11 C 5 14 1.2 14 0.2 12.4",
    ),
    ('h', 4.8, "M 0 0 V 10 M 0 6.4 C 0.8 3.6 4.8 3 4.8 6.6 V 10"),
    ('i', 0.8, "M 0.4 4 V 10 M 0.4 1.2 V 1.9"),
    ('ı', 0.8, "M 0.4 4 V 10"),
    (
        'j',
        2.2,
        "M 1.8 4 V 11.4 C 1.8 13.4 0.8 13.6 0 13 M 1.8 1.2 V 1.9",
    ),
    ('k', 4.6, "M 0 0 V 10 M 4.4 4 L 0 7.6 M 1.6 6.3 L 4.6 10"),
    ('l', 2.0, "M 0.4 0 V 8.5 C 0.4 10 1.2 10 2 10"),
    (
        'm',
        7.6,
        "M 0 4 V 10 M 0 6.2 C 0.6 3.6 3.8 3.2 3.8 6.4 V 10 M 3.8 6.2 C 4.4 3.6 7.6 3.2 7.6 6.4 V 10",
    ),
    ('n', 4.8, "M 0 4 V 10 M 0 6.4 C 0.8 3.6 4.8 3 4.8 6.6 V 10"),
    (
        'o',
        5.2,
        "M 2.6 4 C -0.9 4 -0.9 10 2.6 10 C 6.1 10 6.1 4 2.6 4 Z",
    ),
    (
        'p',
        5.0,
        "M 0 4 V 13.4 M 0 5.6 C 1 3.4 5 3.4 5 7 C 5 10.6 1 10.6 0 8.4",
    ),
    (
        'q',
        5.0,
        "M 5 4 V 13.4 M 5 5.6 C 4 3.4 0 3.4 0 7 C 0 10.6 4 10.6 5 8.4",
    ),
    ('r', 3.4, "M 0 4 V 10 M 0 6.6 C 0.5 4.6 1.8 3.8 3.4 4.2"),
    (
        's',
        4.6,
        "M 4.3 5 C 3.2 3.5 0.2 3.6 0.2 5.5 C 0.2 7.5 4.6 6.5 4.6 8.4 C 4.6 10.5 1 10.5 0 9",
    ),
    (
        't',
        3.8,
        "M 1.4 1.4 V 8.2 C 1.4 10 2.6 10.3 3.8 9.6 M 0 4 H 3.6",
    ),
    ('u', 4.8, "M 0 4 V 7.4 C 0 11 4 10.4 4.8 7.6 M 4.8 4 V 10"),
    ('v', 4.8, "M 0 4 L 2.4 10 L 4.8 4"),
    ('w', 7.2, "M 0 4 L 1.8 10 L 3.6 5 L 5.4 10 L 7.2 4"),
    ('x', 4.6, "M 0 4 L 4.6 10 M 4.6 4 L 0 10"),
    ('y', 5.0, "M 0 4 L 2.6 9.9 M 5 4 L 1.2 13.4"),
    ('z', 4.4, "M 0 4 H 4.4 L 0 10 H 4.4"),
    (
        'ß',
        5.0,
        "M 0 10 V 2.6 C 0 -0.9 4.2 -0.9 4.2 2 C 4.2 3.7 2.2 3.7 2.2 5 C 2.2 6.4 5 6.2 5 8.2 C 5 10.2 2.8 10.4 1.8 9.6",
    ),
    ('0', 6.0, "M 3 0 C -1 0 -1 10 3 10 C 7 10 7 0 3 0 Z"),
    ('1', 3.0, "M 0.4 2.2 L 3 0 V 10"),
    (
        '2',
        6.0,
        "M 0.2 2.4 C 0.6 -0.8 5.8 -0.9 5.8 2.7 C 5.8 5.4 2.4 6.8 0 10 H 6",
    ),
    (
        '3',
        6.0,
        "M 0.2 1.4 C 1.8 -0.7 5.6 -0.3 5.6 2.4 C 5.6 4.4 4 4.9 2.4 4.9 C 4.2 4.9 6 5.5 6 7.4 C 6 10.5 1.8 10.8 0 8.6",
    ),
    ('4', 6.0, "M 4.5 10 V 0 L 0 7 H 6"),
    (
        '5',
        6.0,
        "M 5.4 0 H 0.8 L 0.4 4.6 C 2 3.4 6 3.6 6 6.8 C 6 10.6 1.6 10.8 0 8.8",
    ),
    (
        '6',
        6.0,
        "M 5.2 0.7 C 2.4 -0.6 0 2.4 0 6.8 C 0 11 6 11 6 6.9 C 6 3.2 1 3.2 0.1 6.2",
    ),
    ('7', 6.0, "M 0 0 H 6 L 2 10"),
    (
        '8',
        6.0,
        "M 3 4.8 C -0.6 4.8 -0.6 0 3 0 C 6.6 0 6.6 4.8 3 4.8 C -1 4.8 -1 10 3 10 C 7 10 7 4.8 3 4.8 Z",
    ),
    (
        '9',
        6.0,
        "M 5.9 3.8 C 5 6.8 0 6.8 0 3.1 C 0 -1 6 -1 6 3.2 C 6 7.6 3.6 10.6 0.8 9.3",
    ),
    ('.', 0.8, "M 0.4 9.4 V 10"),
    (',', 1.2, "M 1 9.4 L 0.2 11.6"),
    (':', 0.8, "M 0.4 4.6 V 5.2 M 0.4 9.4 V 10"),
    (';', 1.2, "M 1 4.6 V 5.2 M 1 9.4 L 0.2 11.6"),
    ('!', 0.8, "M 0.4 0 V 7 M 0.4 9.4 V 10"),
    (
        '?',
        5.0,
        "M 0 1.8 C 0.6 -0.7 5 -0.7 5 2.4 C 5 4.8 2.5 4.8 2.5 7 M 2.5 9.4 V 10",
    ),
    ('-', 3.6, "M 0 6 H 3.6"),
    ('_', 6.0, "M 0 11 H 6"),
    ('+', 5.6, "M 0 6 H 5.6 M 2.8 3.2 V 8.8"),
    ('=', 5.6, "M 0 4.6 H 5.6 M 0 7.4 H 5.6"),
    ('/', 4.0, "M 0 11 L 4 0"),
    ('\\', 4.0, "M 0 0 L 4 11"),
    ('|', 0.8, "M 0.4 0 V 11.4"),
    ('(', 2.2, "M 2.2 0 C -0.7 3 -0.7 8.4 2.2 11.4"),
    (')', 2.2, "M 0 0 C 2.9 3 2.9 8.4 0 11.4"),
    ('[', 2.0, "M 2 0 H 0 V 11.4 H 2"),
    (']', 2.0, "M 0 0 H 2 V 11.4 H 0"),
    (
        '{',
        3.0,
        "M 3 0 C 0.8 0 1.6 2 1.6 4 C 1.6 5.2 1 5.7 0 5.7 C 1 5.7 1.6 6.2 1.6 7.4 C 1.6 9.4 0.8 11.4 3 11.4",
    ),
    (
        '}',
        3.0,
        "M 0 0 C 2.2 0 1.4 2 1.4 4 C 1.4 5.2 2 5.7 3 5.7 C 2 5.7 1.4 6.2 1.4 7.4 C 1.4 9.4 2.2 11.4 0 11.4",
    ),
    ('<', 5.0, "M 5 3 L 0 6 L 5 9"),
    ('>', 5.0, "M 0 3 L 5 6 L 0 9"),
    ('\'', 0.8, "M 0.4 0 V 2.6"),
    ('"', 2.4, "M 0.2 0 V 2.6 M 2.2 0 V 2.6"),
    ('*', 4.4, "M 2.2 1 V 6 M 0 2.2 L 4.4 4.8 M 4.4 2.2 L 0 4.8"),
    (
        '#',
        6.4,
        "M 2 1 L 1 9.6 M 5.4 1 L 4.4 9.6 M 0.4 3.8 H 6.4 M 0 6.8 H 6",
    ),
    (
        '%',
        7.0,
        "M 6.4 0 L 0.6 10 M 1.7 0.4 C -0.5 0.4 -0.5 4.2 1.7 4.2 C 3.9 4.2 3.9 0.4 1.7 0.4 Z M 5.3 5.8 C 3.1 5.8 3.1 9.6 5.3 9.6 C 7.5 9.6 7.5 5.8 5.3 5.8 Z",
    ),
    (
        '&',
        7.0,
        "M 7 10 L 1.6 3.4 C 0.4 1.6 1.4 0 3 0 C 4.8 0 5.4 2 4 3.4 C 2.6 4.6 0 5 0 7.4 C 0 10.8 4.8 10.8 6.6 6",
    ),
    (
        '@',
        9.0,
        "M 6.4 5 C 6.4 2.6 3 2.6 2.6 5.4 C 2.4 8 5.8 8 6.4 5 V 6.6 C 6.4 8 9 8 9 5 C 9 -1.4 0 -1.4 0 5.4 C 0 11.2 5 11 7.4 9.6",
    ),
    ('^', 4.0, "M 0 3 L 2 0 L 4 3"),
    (
        '~',
        6.0,
        "M 0 6.6 C 1.2 4.6 2.4 5.2 3 6 C 3.8 7 5 7.2 6 5.4",
    ),
    (
        '$',
        6.0,
        "M 5.6 1.9 C 4.4 -0.2 0.2 -0.1 0.2 2.7 C 0.2 5.6 6 4.4 6 7.4 C 6 10.3 1.4 10.3 0 8 M 3.1 -0.6 V 10.8",
    ),
    (
        '€',
        6.0,
        "M 6 1.6 C 4 -0.8 1 0 1 5 C 1 10 4 10.8 6 8.4 M 0 4 H 4.4 M 0 6 H 4",
    ),
    (
        '£',
        6.0,
        "M 5.6 1.5 C 4.4 -0.7 1.6 0 1.6 2.6 C 1.6 5 2.6 7.6 0 10 H 6 M 0.2 5.4 H 4.4",
    ),
    (
        '₹',
        6.0,
        "M 0 0 H 6 M 0 2.8 H 6 M 0 0 H 1.8 C 5.6 0 5.6 5.6 1.8 5.6 H 0 L 5 10",
    ),
    (
        '°',
        2.8,
        "M 1.4 0 C -0.4 0 -0.4 3 1.4 3 C 3.2 3 3.2 0 1.4 0 Z",
    ),
    ('·', 0.8, "M 0.4 5.7 V 6.3"),
    ('×', 4.6, "M 0 3.6 L 4.6 8.4 M 4.6 3.6 L 0 8.4"),
    ('→', 8.0, "M 0 6 H 8 M 5.6 3.8 L 8 6 L 5.6 8.2"),
    ('←', 8.0, "M 8 6 H 0 M 2.4 3.8 L 0 6 L 2.4 8.2"),
    // The marks, as they stand over a small letter.
    ('´', 1.4, "M 0 2.6 L 1.4 0.8"),
    ('ˋ', 1.4, "M 0 0.8 L 1.4 2.6"),
    ('ˆ', 2.8, "M 0 2.6 L 1.4 0.8 L 2.8 2.6"),
    ('¨', 2.4, "M 0 1.2 V 1.9 M 2.4 1.2 V 1.9"),
    (
        '˜',
        3.4,
        "M 0 2.2 C 0.8 0.8 1.4 1.2 1.8 1.6 C 2.2 2 2.8 2.2 3.4 1",
    ),
    (
        '˚',
        1.8,
        "M 0.9 0.4 C -0.3 0.4 -0.3 2.4 0.9 2.4 C 2.1 2.4 2.1 0.4 0.9 0.4 Z",
    ),
    ('¸', 1.4, "M 0.9 10.2 L 0.6 11 C 1.8 11 1.6 12.8 0 12.4"),
];
