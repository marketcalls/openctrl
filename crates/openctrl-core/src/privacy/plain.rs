//! The text as a person reads it: no invisible characters, and only one kind of digit, space and dash.

use std::borrow::Cow;
use std::ops::Range;

pub struct Plain<'a> {
    written: &'a str,
    text: Cow<'a, str>,
    /// For every byte of `text`, where its character begins in `written`. Empty if both are the same.
    places: Vec<usize>,
}

impl<'a> Plain<'a> {
    pub fn new(written: &'a str) -> Plain<'a> {
        let same = |b: u8| matches!(b, b' '..=b'~' | b'\n' | b'\r' | b'\t');
        if written.bytes().all(same) {
            return Plain {
                written,
                text: Cow::Borrowed(written),
                places: Vec::new(),
            };
        }
        let mut text = String::with_capacity(written.len());
        let mut places = Vec::with_capacity(written.len());
        for (place, c) in written.char_indices() {
            if let Some(c) = simple(c) {
                text.push(c);
                places.resize(text.len(), place);
            }
        }
        Plain {
            written,
            text: Cow::Owned(text),
            places,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The same part as it was written, always whole characters.
    pub fn as_written(&self, part: &Range<usize>) -> Range<usize> {
        if self.places.is_empty() || part.is_empty() {
            return part.clone();
        }
        let last = self.places[part.end - 1];
        let length = self.written[last..]
            .chars()
            .next()
            .map_or(0, char::len_utf8);
        self.places[part.start]..last + length
    }
}

/// Nothing if it cannot be seen.
fn simple(c: char) -> Option<char> {
    Some(match c {
        ' '..='~' | '\n' | '\r' | '\t' => c,
        '\u{85}' | '\u{2028}' | '\u{2029}' => '\n',
        '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' => {
            ' '
        }
        '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{fe58}' | '\u{fe63}' => '-',
        '\u{201c}'..='\u{201f}' | '\u{ab}' | '\u{bb}' => '"',
        '\u{2018}'..='\u{201b}' => '\'',
        // The wide forms of ASCII.
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0)?,
        _ if is_invisible(c) => return None,
        _ => digit(c).unwrap_or(c),
    })
}

fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{20e3}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}')
}

/// The zeros of the scripts that people write numbers in. Nine more digits follow each.
const ZEROS: [u32; 18] = [
    0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6, 0x0d66,
    0x0de6, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x17e0,
];

/// "4" for "४". Nothing for any other sign, and for the usual digits themselves.
pub(crate) fn digit(c: char) -> Option<char> {
    let code = c as u32;
    let value = match code {
        // Bold, double-struck and other digits from mathematics.
        0x1d7ce..=0x1d7ff => (code - 0x1d7ce) % 10,
        _ => ZEROS
            .iter()
            .find_map(|zero| code.checked_sub(*zero).filter(|value| *value < 10))?,
    };
    char::from_digit(value, 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_leads_back_to_whole_characters_of_the_original() {
        let written = "a\u{200b}\u{ff14}\u{ad}१é\u{a0}z";
        let plain = Plain::new(written);
        assert_eq!(plain.text(), "a41é z");
        let back = |part: Range<usize>| &written[plain.as_written(&part)];
        assert_eq!(back(1..3), "\u{ff14}\u{ad}१");
        assert_eq!(back(3..5), "é");
        // Half a character is taken as a whole one.
        assert_eq!(back(4..6), "é\u{a0}");
        assert_eq!(back(6..7), "z");
    }
}
