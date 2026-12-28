//! Small steps through a text. Every one of them looks at a limited piece, so no text can make the whole search slow.

#[derive(Clone, Copy)]
pub struct Reader<'a> {
    pub text: &'a str,
    pub bytes: &'a [u8],
}

/// Whether the byte at a place belongs to what is being read.
pub type Fits = fn(&Reader, usize) -> bool;

impl<'a> Reader<'a> {
    pub fn new(text: &'a str) -> Reader<'a> {
        Reader {
            text,
            bytes: text.as_bytes(),
        }
    }

    /// Zero after the end. The text itself holds no zeros.
    pub fn at(&self, place: usize) -> u8 {
        self.bytes.get(place).copied().unwrap_or(0)
    }

    pub fn before(&self, place: usize) -> u8 {
        place.checked_sub(1).map_or(0, |before| self.at(before))
    }

    pub fn part(&self, from: usize, to: usize) -> &'a str {
        let from = self.text.floor_char_boundary(from);
        &self.text[from..self.text.ceil_char_boundary(to).max(from)]
    }

    /// The end of what fits from here on, at most `limit` bytes.
    pub fn run(&self, from: usize, limit: usize, fits: Fits) -> usize {
        let end = from.saturating_add(limit).min(self.bytes.len());
        (from..end)
            .find(|at| !fits(self, *at))
            .unwrap_or(end.max(from))
    }

    /// Also after `\n` that is written out, as in data that programs exchange.
    pub fn begins_word(&self, at: usize) -> bool {
        !self.before(at).is_ascii_alphanumeric()
            || (at > 1 && self.begins_written_out_break(at - 1))
    }

    /// Whether the n of a `\n` is here.
    pub fn begins_written_out_break(&self, at: usize) -> bool {
        self.before(at) == b'\\' && matches!(self.at(at), b'n' | b'r' | b't')
    }

    pub fn ends_word(&self, at: usize) -> bool {
        !self.at(at).is_ascii_alphanumeric()
    }

    /// Where the other half begins, if one line break or two spaces at most cut something in two here.
    pub fn after_cut(&self, at: usize) -> Option<usize> {
        let mut next = self.run(at, 4, is_space);
        if self.at(next) == b'\n' {
            next = self.run(next + 1, 16, is_space);
        } else if next == at || next > at + 2 {
            return None;
        }
        Some(next)
    }
}

/// Within a line.
pub fn is_space(r: &Reader, at: usize) -> bool {
    matches!(r.at(at), b' ' | b'\t' | b'\r')
}

pub fn is_digit(r: &Reader, at: usize) -> bool {
    r.at(at).is_ascii_digit()
}

pub fn is_letter_or_digit(r: &Reader, at: usize) -> bool {
    r.at(at).is_ascii_alphanumeric()
}

/// Whether a text is made of words and small numbers, like a name in a program or in an address, and not of random characters.
pub fn is_wordy(text: &str) -> bool {
    let parts = text.as_bytes().split(|b| !b.is_ascii_alphanumeric());
    parts.into_iter().all(|part| {
        let letters = part.iter().take_while(|b| b.is_ascii_alphabetic()).count();
        let (letters, digits) = part.split_at(letters);
        let lower = letters
            .iter()
            .skip(1)
            .filter(|b| b.is_ascii_lowercase())
            .count();
        let one_case =
            lower + 1 >= letters.len() || (lower == 0 && letters[0].is_ascii_uppercase());
        let small = if letters.is_empty() { 8 } else { 2 };
        letters.len() <= 15
            && one_case
            && digits.len() <= small
            && digits.iter().all(u8::is_ascii_digit)
    })
}

/// Whether a text has both letters and digits.
pub fn is_mixed(text: &str) -> bool {
    text.bytes().any(|b| b.is_ascii_digit()) && text.bytes().any(|b| b.is_ascii_alphabetic())
}
