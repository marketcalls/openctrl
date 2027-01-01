//! The words of a sentence. Each keeps its place in it, so that a name or a text can be taken out exactly as it was said.

use crate::spoken::words_with_places;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Word {
    /// In small letters and without signs. What stands in quotes is one word, and this is [`QUOTED`].
    pub plain: String,
    pub place: Range<usize>,
    /// What stands behind it.
    pub mark: Mark,
}

/// No person says this, so nothing that stands in quotes is taken for a part of an order.
const QUOTED: &str = "\u{201c}\u{201d}";

/// As others compare it.
impl AsRef<str> for Word {
    fn as_ref(&self) -> &str {
        &self.plain
    }
}

impl Word {
    pub fn is_quoted(&self) -> bool {
        self.plain == QUOTED
    }
}

/// The signs of a sentence. Speech sets them where somebody takes a breath, so they are only a hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Mark {
    Nothing,
    Comma,
    Stop,
}

const COMMAS: &str = ",:\u{2013}\u{2014}";
const STOPS: &str = ".!?;\u{2026}\u{964}\u{6d4}\u{61f}";
/// They say nothing at all.
const FILLERS: [&str; 5] = ["um", "uh", "uhm", "erm", "hmm"];

pub(super) fn words(text: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut at = 0;
    while let Some(next) = text[at..].chars().next() {
        if next.is_whitespace() {
            if let Some(last) = words.last_mut().filter(|_| next == '\n') {
                last.mark = Mark::Stop;
            }
            at += next.len_utf8();
        } else if let Some((inside, end)) = quoted(&text[at..]) {
            words.push(Word {
                plain: QUOTED.into(),
                place: at + inside.start..at + inside.end,
                mark: Mark::Nothing,
            });
            at += end;
        } else {
            let length = text[at..].find(char::is_whitespace);
            let end = at + length.unwrap_or(text.len() - at);
            add(&mut words, text, at..end);
            at = end;
        }
    }
    words.retain(|word| !FILLERS.contains(&word.plain.as_str()));
    with_spoken_quotes(words)
}

/// What stands in the quotes that open here, and where they end. "The boys' room" has none.
fn quoted(text: &str) -> Option<(Range<usize>, usize)> {
    const PAIRS: [(char, &[char]); 6] = [
        ('"', &['"']),
        ('\u{201c}', &['\u{201d}', '"']),
        ('\u{201e}', &['\u{201c}', '\u{201d}']),
        ('\u{ab}', &['\u{bb}']),
        ('\u{2018}', &['\u{2019}']),
        ('\'', &['\'']),
    ];
    let open = text.chars().next()?;
    let (_, closing) = PAIRS.iter().find(|(known, _)| *known == open)?;
    let begin = open.len_utf8();
    let closes = |(at, sign): &(usize, char)| {
        let behind = text[at + sign.len_utf8()..].chars().next();
        *at > begin && closing.contains(sign) && !behind.is_some_and(char::is_alphanumeric)
    };
    let (end, sign) = text.char_indices().skip(1).find(closes)?;
    let all = &text[begin..end];
    // Some set the comma of the sentence inside.
    let inside = all.trim().trim_end_matches(',');
    let start = begin + (all.len() - all.trim_start().len());
    (!inside.is_empty()).then(|| (start..start + inside.len(), end + sign.len_utf8()))
}

/// Not every other character, because the letters of Indian languages have parts that are no letters by themselves.
fn is_sign(c: char) -> bool {
    c != '%' && (c.is_ascii_punctuation() || COMMAS.contains(c) || STOPS.contains(c))
        || "\u{201c}\u{201d}\u{2018}\u{2019}\u{ab}\u{bb}".contains(c)
}

/// The words of what stands between two spaces.
fn add(words: &mut Vec<Word>, text: &str, place: Range<usize>) {
    let piece = &text[place.clone()];
    let signs = piece.trim_end_matches(is_sign);
    let has = |known: &str| piece[signs.len()..].contains(|c| known.contains(c));
    let mark = match () {
        () if has(STOPS) => Mark::Stop,
        () if has(COMMAS) => Mark::Comma,
        () => Mark::Nothing,
    };
    if signs.contains(char::is_numeric) {
        add_number(words, signs, place.start);
    } else if piece == "&" {
        words.push(word("and", place));
    } else {
        let found = words_with_places(signs).into_iter();
        words.extend(found.map(|(at, plain)| {
            let at = place.start + at.start..place.start + at.end;
            word(&plain, at)
        }));
    }
    // A sign can also stand alone: a dash between two words, or the comma behind something in quotes.
    if let Some(last) = words.last_mut() {
        last.mark = last.mark.max(mark);
    }
}

fn word(plain: &str, place: Range<usize>) -> Word {
    Word {
        plain: plain.into(),
        place,
        mark: Mark::Nothing,
    }
}

/// "16:9" is "16 by 9", "50%" is "50 percent", and "8px" is "8 pixels".
fn add_number(words: &mut Vec<Word>, piece: &str, start: usize) {
    const UNITS: [(&str, &str); 9] = [
        ("%", "percent"),
        ("\u{b0}", "degrees"),
        ("px", "pixels"),
        ("pt", "points"),
        ("x", "times"),
        ("st", "st"),
        ("nd", "nd"),
        ("rd", "rd"),
        ("th", "th"),
    ];
    let lead = piece.len() - piece.trim_start_matches(|c: char| "([{*".contains(c)).len();
    let (piece, start) = (&piece[lead..], start + lead);
    // Only these letters, because others can be longer as small ones, and then the places are wrong.
    let lower = piece.to_ascii_lowercase();
    // A color as people write it for a web page.
    if is_color(&lower) {
        words.push(word(&lower, start..start + piece.len()));
        return;
    }
    let (number, lead) = match lower.strip_prefix('#') {
        Some(rest) => {
            words.push(word("number", start..start + 1));
            (rest, 1)
        }
        None => (lower.as_str(), 0),
    };
    let start = start + lead;
    let is_number = |text: &str| text.parse::<f32>().is_ok_and(f32::is_finite);
    let unit = UNITS.iter().find_map(|(sign, name)| {
        let bare = number.strip_suffix(sign)?;
        is_number(bare).then_some((bare, *name))
    });
    let sides = [":", "x", "\u{d7}"].iter().find_map(|sign| {
        let (one, other) = number.split_once(sign)?;
        (is_number(one) && is_number(other)).then_some((one, sign.len(), other))
    });
    let end = start + number.len();
    if let Some((bare, name)) = unit {
        let middle = start + bare.len();
        // "2nd" is one word.
        match name.len() {
            2 => words.push(word(number, start..end)),
            _ => words.extend([word(bare, start..middle), word(name, middle..end)]),
        }
    } else if let Some((one, sign, other)) = sides {
        let middle = start + one.len();
        words.extend([
            word(one, start..middle),
            word("by", middle..middle + sign),
            word(other, middle + sign..end),
        ]);
    } else if is_number(number) || is_number(&number.replace(',', "")) {
        words.push(word(&number.replace(',', ""), start..end));
    } else {
        let found = words_with_places(number).into_iter();
        words.extend(found.map(|(at, plain)| word(&plain, start + at.start..start + at.end)));
    }
}

fn is_color(text: &str) -> bool {
    let digits = text.strip_prefix('#').unwrap_or_default();
    digits.len() == 6 && digits.bytes().all(|it| it.is_ascii_hexdigit())
}

/// "Quote click here unquote", for everybody who wants to be sure.
fn with_spoken_quotes(words: Vec<Word>) -> Vec<Word> {
    let is_end = |at: usize| match words.get(at).map(|word| word.plain.as_str()) {
        Some("unquote" | "endquote") => 1,
        Some("end" | "close") if words.get(at + 1).is_some_and(|it| it.plain == "quote") => 2,
        _ => 0,
    };
    let Some(begin) = words.iter().position(|word| word.plain == "quote") else {
        return words;
    };
    let Some(end) = (begin + 2..words.len()).find(|at| is_end(*at) > 0) else {
        return words;
    };
    let after = end + is_end(end);
    let quoted = Word {
        plain: QUOTED.into(),
        place: words[begin + 1].place.start..words[end - 1].place.end,
        mark: words[after - 1].mark,
    };
    let rest = with_spoken_quotes(words[after..].to_vec());
    let begun = words[..begin].iter().cloned();
    begun.chain([quoted]).chain(rest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> Vec<String> {
        words(text).into_iter().map(|word| word.plain).collect()
    }

    #[test]
    fn a_word_knows_where_it_stands() {
        let text = "Hide  the E-Mail, please.";
        let words = words(text);
        let said: Vec<_> = words.iter().map(|word| &text[word.place.clone()]).collect();
        assert_eq!(said, ["Hide", "the", "E", "Mail", "please"]);
        assert_eq!(
            (words[3].mark, words[4].mark, words[0].mark),
            (Mark::Comma, Mark::Stop, Mark::Nothing)
        );
    }

    #[test]
    fn what_stands_in_quotes_is_one_word() {
        for (text, inside) in [
            ("Write 'click here' now", "click here"),
            ("Write \"click here,\" now", "click here"),
            ("Write \u{201c}Don't do it!\u{201d} now", "Don't do it!"),
            ("Write \u{2018}it\u{2019}s\u{2019} now", "it\u{2019}s"),
            ("Write quote click here unquote now", "click here"),
            ("Write quote click here end quote now", "click here"),
        ] {
            let words = words(text);
            assert_eq!(words.len(), 3, "{text}");
            assert!(words[1].is_quoted(), "{text}");
            assert_eq!(&text[words[1].place.clone()], inside);
        }
        assert_eq!(plain("The boys' room"), ["the", "boys", "room"]);
        assert_eq!(
            plain("a 'quote without end"),
            ["a", "quote", "without", "end"]
        );
        assert_eq!(plain("''"), Vec::<String>::new());
    }

    #[test]
    fn numbers_keep_their_signs() {
        for (text, expected) in [
            ("16:9", "16 by 9"),
            ("800x600", "800 by 600"),
            ("50%", "50 percent"),
            ("12px", "12 pixels"),
            ("1.5", "1.5"),
            ("-10", "-10"),
            ("1,200", "1200"),
            ("#5", "number 5"),
            ("#E0362C", "#e0362c"),
            ("2nd", "2nd"),
            ("3x", "3 times"),
            ("30\u{b0}.", "30 degrees"),
            ("10.30am", "10 30am"),
        ] {
            assert_eq!(plain(text).join(" "), expected);
        }
    }

    #[test]
    fn odd_input_is_no_problem() {
        for text in [
            "",
            " ",
            "...",
            "\u{201c}",
            "'",
            "-",
            "#",
            "%",
            "\u{2014} x",
            "nan inf 1e9",
        ] {
            let _ = words(text);
        }
        assert_eq!(words("a \u{2014} b")[0].mark, Mark::Comma);
        assert_eq!(words("'a', b")[0].mark, Mark::Comma);
        assert_eq!(words("a\nb")[0].mark, Mark::Stop);
    }
}
