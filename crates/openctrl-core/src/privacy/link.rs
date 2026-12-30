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

const IS: [&str; 10] = [
    "is", "ist", "lautet", "es", "est", "è", "é", "है", "hai", "：",
];

/// The same in languages without spaces, where the value follows at once.
const IS_JOINED: [&str; 7] = ["は", "が", "是", "为", "為", "는", "은"];

/// Whose it is. "Your code is" says more than "code is".
pub const WHOSE: &str = "your my the ihr ihre dein deine mein meine das die votre ton mon le la tu su mi il tuo suo o seu आपका आपकी \
    मेरा मेरी உங்கள் என்";

/// Words between a label and its value that say nothing.
const FILLERS: &str = "no nos number num nr value field text input box id card here again confirm confirmation new current was \
    as to be will code";

/// Whether a list has this word, in small letters or not.
pub fn has(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace()
        .any(|one| one.eq_ignore_ascii_case(word))
}

/// Where the word ends that the next one explains: "482913 is your", "482913 ist Ihr", "482913 est votre". `sure`: more words may
/// stand between them, and "482913 आपका" is enough.
pub fn explained(before: &str, sure: bool) -> Option<usize> {
    let joined = ["", "あなたの", "お客様の", "您的", "你的"];
    let joined = joined.iter().find_map(|whose| {
        let before = before.strip_suffix(whose)?;
        IS_JOINED.iter().find_map(|is| before.strip_suffix(is))
    });
    if let Some(before) = joined {
        return Some(before.trim_end().len());
    }
    // "Your", "your Example password reset", "dein Example-"
    let is_whose = |text: &str| {
        const MOST: usize = 3;
        let mut words = text.trim_end_matches([' ', '-']).split(' ');
        let begins = words.next().is_some_and(|word| has(WHOSE, word));
        let is_name = |word: &str| word.chars().all(|it| it.is_alphanumeric() || it == '-');
        let more: Vec<_> = words.collect();
        text.ends_with([' ', '-'])
            && begins
            && more.len() <= MOST
            && more.iter().all(|word| is_name(word))
    };
    let linked = IS.iter().chain(&["as"]).filter_map(|is| {
        let is = format!(" {is} ");
        let at = before.rfind(&is)?;
        let after = &before[at + is.len()..];
        let near = after.is_empty() || is_whose(after);
        (!after.contains(". ") && (sure || near)).then_some(at)
    });
    let whose = || {
        let (rest, last) = before.strip_suffix(' ')?.rsplit_once(' ')?;
        (sure && has(WHOSE, last)).then_some(rest.len())
    };
    linked.max().or_else(whose)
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
            _ if !link.signs && b >= 0x80 && joined(&r, at).is_some() => {
                link.said = true;
                at += joined(&r, at)?;
                continue;
            }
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

/// How long the word for "is" at this place is, if the value begins right behind it: "パスワードはhunter2", "密码是：hunter2".
fn joined(r: &Reader, at: usize) -> Option<usize> {
    let rest = &r.bytes[at..];
    let is = IS_JOINED
        .iter()
        .find(|is| rest.starts_with(is.as_bytes()))?;
    let begins = rest[is.len()..].first().is_none_or(u8::is_ascii);
    begins.then_some(is.len())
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
    let is = IS.iter().flat_map(|is| {
        let all = sentence.match_indices(is).filter(|(at, is)| {
            sentence[..*at].ends_with(' ') && sentence[at + is.len()..].starts_with([' ', ':'])
        });
        all.map(|(at, is)| at + is.len())
    });
    let colons = sentence
        .match_indices(": ")
        .map(|(at, sign)| at + sign.len());
    // "Your password has been reset to ..."
    const SET: [&str; 3] = [" reset to ", " changed to ", " set to "];
    let set = SET.iter().flat_map(|set| sentence.match_indices(set));
    let set = set.map(|(at, set)| at + set.len());
    // "Enter this code to confirm your address:", and the code stands in the next line.
    let is_below = sentence.trim_end().ends_with(':') && r.at(end) == b'\n';
    let below = is_below.then_some(sentence.len());
    let all = is.chain(colons).chain(set).chain(below);
    let mut places: Vec<_> = all.map(|at| from + at).collect();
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
