//! How a word leads to the value next to it.

use super::reader::{Reader, is_digit, is_space};

#[derive(Clone, Copy)]
pub struct Link {
    pub value: usize,
    /// With a colon, an equals sign or "is".
    pub said: bool,
    /// Not with "is".
    pub signs: bool,
    /// `name=value`, without a space.
    pub equals: bool,
    /// The quote right before the value.
    pub quote: Option<u8>,
    pub next_line: bool,
}

const IS: [&str; 6] = ["is", "ist", "es", "est", "è", "है"];

/// Words between a label and its value that say nothing.
const FILLERS: &str = "no nos number num nr value field text input box id card here again confirm confirmation new current was \
    as to be will code";

/// Whether a list has this word, in small letters or not.
pub fn has(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace()
        .any(|one| one.eq_ignore_ascii_case(word))
}

/// From the end of a label to where its value begins.
pub fn link(r: Reader, from: usize) -> Option<Link> {
    let equals = r.at(from) == b'=';
    let mut link = Link {
        value: from,
        said: false,
        signs: false,
        equals,
        quote: None,
        next_line: false,
    };
    let end = from + 80;
    let mut line = from;
    // The 2 of "CVV2".
    let mut at = if is_digit(&r, from) && r.ends_word(from + 1) {
        from + 1
    } else {
        from
    };
    while at < end {
        let b = r.at(at);
        let before = r.before(at);
        match b {
            0 => return None,
            // `password::Reader` in a program, and "password-protected".
            b':' if r.at(at + 1) == b':' => return None,
            b'-' if at == from && r.at(at + 1).is_ascii_alphabetic() => return None,
            b' ' | b'\t' | b'\r' => {}
            // Empty lines do not count.
            b'\n' if link.next_line && !r.part(line, at).trim().is_empty() => return None,
            b'\n' => (link.next_line, line) = (true, at),
            // Quotes inside of quotes, as in data that programs exchange.
            b'\\' if matches!(r.at(at + 1), b'"' | b'\'') => {}
            b':' | b'=' if !link.signs || matches!(before, b':' | b'=') => {
                (link.said, link.signs) = (true, true)
            }
            // `<password>hunter2</password>`
            b'>' if at == from => (link.said, link.signs) = (true, true),
            b'>' if matches!(before, b'=' | b'-') => {}
            b'*' if r.at(at + 1) == b'*' || before == b'*' => {}
            b'"' | b'\'' | b'`' if link.quote.is_none() => {
                (link.quote, link.value) = (Some(b), at + 1);
                at += 1;
                // Right after the label it only closes the quotes around that.
                if link.signs || is_space(&r, at - 2) {
                    return Some(link);
                }
                link.quote = None;
                continue;
            }
            b'(' if !link.signs => at = closing(r, at)?,
            b'#' | b'.' | b'-' | b']' | b')' | b'}' | b'|' | b'"' | b'\'' if !link.signs => {}
            _ if !link.signs && (b.is_ascii_alphabetic() || b >= 0x80) => {
                let word_end = r.run(at, 40, |r, at| {
                    r.at(at).is_ascii_alphabetic() || r.at(at) >= 0x80
                });
                let word = r.part(at, word_end).to_lowercase();
                let whole = !is_digit(&r, word_end) && r.at(word_end) != b'_';
                if whole && IS.contains(&word.as_str()) {
                    link.said = true;
                } else if !whole || link.said || !has(FILLERS, &word) {
                    link.value = at;
                    return Some(link);
                }
                at = word_end;
                continue;
            }
            // The name goes on, and says something about the value instead of holding it.
            b'_' if at == from => return None,
            _ => {
                link.value = at;
                return Some(link);
            }
        }
        at += 1;
    }
    None
}

/// The end of a short remark in parentheses.
fn closing(r: Reader, at: usize) -> Option<usize> {
    let end = r.run(at, 40, |r, at| !matches!(r.at(at), b')' | b'\n'));
    (r.at(end) == b')').then_some(end)
}

/// "The password for the guest wifi is ..." and "The PIN for the blue card: ...": every such place in the same sentence.
pub fn far_links(r: Reader, from: usize) -> impl Iterator<Item = Link> {
    let end = r.run(from, 120, |r, at| {
        let sentence_ends = matches!(r.at(at), b'.' | b'?' | b'!') && is_space(r, at + 1);
        let next = r.at(r.run(at + 1, 3, is_space));
        r.at(at) != b'\n' && !(sentence_ends && next.is_ascii_uppercase())
    });
    let sentence = r.part(from, end);
    let is = sentence
        .match_indices(" is")
        .filter(|(at, _)| sentence[at + 3..].starts_with([' ', ':']));
    let mut places: Vec<_> = is
        .chain(sentence.match_indices(": "))
        .map(|(at, sign)| from + at + sign.len())
        .collect();
    places.sort_unstable();
    let links = places
        .into_iter()
        .take(4)
        .filter_map(move |place| link(r, place));
    links.map(|link| Link {
        said: true,
        equals: false,
        ..link
    })
}
