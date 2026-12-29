//! "Type hello world" writes just that. "Type a reply to Sam" is for the AI, which has to think of one first.

use super::keys;
use crate::address::is_site_ending;
use crate::spoken::plain_words;

/// Whether they begin with "type". Then it is an order, also if somebody has to think of the text first.
pub(super) fn says_type(words: &str) -> bool {
    let first = without_asking(words.trim()).split_whitespace().next();
    first.is_some_and(|word| plain_words(word) == ["type"])
}

/// What to write, and the name of the field if the person said one.
pub(super) fn read(text: &str) -> Option<(String, Option<String>)> {
    let text = without_asking(text.trim());
    let (verb, text) = text.split_once(char::is_whitespace)?;
    if plain_words(verb) != ["type"] {
        return None;
    }
    let text = text.trim();
    // "Type in hello", but not "type in the search field hello".
    let text = match first_words(text)[..] {
        ["in" | "into", "the" | "my" | "this"] => return None,
        ["in", _] => text.split_once(char::is_whitespace)?.1.trim_start(),
        _ => text,
    };
    if is_to_be_written(text) || goes_on(text) {
        return None;
    }
    let (text, field) = match in_field(text) {
        Some((text, field)) => (text, Some(field)),
        None => (text, None),
    };
    let text = without_quotes(without_the_dot(text));
    (!plain_words(text).is_empty()).then(|| (text.into(), field))
}

fn first_words(text: &str) -> Vec<&'static str> {
    const KNOWN: [&str; 5] = ["in", "into", "the", "my", "this"];
    let words = text.split_whitespace().take(2);
    let known = words.map(|word| {
        let is_it = |known: &&&str| known.eq_ignore_ascii_case(word);
        KNOWN.iter().find(is_it).copied().unwrap_or("")
    });
    known.collect()
}

/// "Please type", "can you type".
pub(super) fn without_asking(mut text: &str) -> &str {
    const ASKING: [&str; 8] = [
        "please",
        "now",
        "then",
        "okay",
        "ok",
        "can you",
        "could you",
        "just",
    ];
    loop {
        let begins = |asking: &&&str| {
            let begin = text.get(..asking.len());
            begin.is_some_and(|begin| begin.eq_ignore_ascii_case(asking))
                && text[asking.len()..].starts_with([' ', ','])
        };
        match ASKING.iter().find(begins) {
            Some(asking) => text = text[asking.len()..].trim_start_matches([' ', ',']),
            None => return text,
        }
    }
}

/// The person only says what kind of text they want.
fn is_to_be_written(text: &str) -> bool {
    const ONE: [&str; 8] = [
        "a",
        "an",
        "my",
        "some",
        "another",
        "the",
        "something",
        "todays",
    ];
    const KINDS: [&str; 27] = [
        "message",
        "messages",
        "reply",
        "answer",
        "response",
        "email",
        "mail",
        "letter",
        "note",
        "text",
        "paragraph",
        "sentence",
        "sentences",
        "poem",
        "story",
        "summary",
        "essay",
        "list",
        "comment",
        "caption",
        "address",
        "name",
        "number",
        "date",
        "time",
        "same",
        "translation",
    ];
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).take(5).collect();
    if keys::new_line(&words).is_some() {
        return true;
    }
    match words[..] {
        ["something" | "it" | "this" | "that" | "what"] | ["something", "about" | "like", ..] => {
            true
        }
        [one, ref rest @ ..] => ONE.contains(&one) && rest.iter().any(|it| KINDS.contains(it)),
        [] => true,
    }
}

/// "… and press enter", "… and send it": there is more to do than writing.
pub(super) fn goes_on(text: &str) -> bool {
    const NEXT: [&str; 9] = [
        "press", "hit", "send", "click", "save", "search", "submit", "open", "go",
    ];
    let words = plain_words(text);
    let is_next = |two: &[String]| {
        ["and", "then"].contains(&two[0].as_str()) && NEXT.contains(&two[1].as_str())
    };
    // Only near the end. A long text can have such words in the middle.
    words[words.len().saturating_sub(6)..]
        .windows(2)
        .any(is_next)
}

/// "Hello in the search field".
fn in_field(text: &str) -> Option<(&str, String)> {
    let (text, name) = place(text, &[" into the ", " in the ", " on the "])?;
    let kinds = ["field", "box", "bar", "area", "line"];
    let is_field = kinds.contains(&name.split(' ').next_back()?);
    is_field.then_some((text, name))
}

/// "Hello in the subject". Whether something is called so shows only on the screen.
pub(super) fn perhaps_in_field(text: &str) -> Option<(&str, String)> {
    let (text, name) = place(text, &[" into the ", " in the "])?;
    Some((without_quotes(text), name))
}

/// The text, and what stands behind the last one of these.
fn place<'a>(text: &'a str, ways: &[&str]) -> Option<(&'a str, String)> {
    let lower = text.to_ascii_lowercase();
    let ways = ways
        .iter()
        .filter_map(|way| Some((lower.rfind(way)?, way.len())));
    let (at, length) = ways.max()?;
    let mut name = plain_words(&text[at + length..]);
    name.pop_if(|word| word == "please");
    let text = text[..at].trim_end();
    ((1..=5).contains(&name.len()) && !text.is_empty()).then(|| (text, name.join(" ")))
}

/// Many windows have such a field, and not all of them tell its name.
pub(super) fn is_often_a_field(name: &str) -> bool {
    ["subject", "title", "message", "chat"].contains(&name)
}

/// For a field that takes mail addresses: "sam at example.com" with its sign, and any other text as it is. Nothing if there is
/// an address in it, but nobody can say where it begins.
pub(super) fn with_address(text: &str) -> Option<String> {
    let is_name = |word: &str| {
        word.chars()
            .all(|c| c.is_alphanumeric() || "._-+".contains(c))
    };
    let is_site = |word: &str| {
        let ending = word.rsplit_once('.').map(|(_, ending)| ending);
        is_name(word) && ending.is_some_and(is_site_ending)
    };
    let words: Vec<_> = text.trim_end_matches('.').split_whitespace().collect();
    match words[..] {
        [name, at, site] if at.eq_ignore_ascii_case("at") && is_name(name) && is_site(site) => {
            Some(format!("{name}@{site}").to_lowercase())
        }
        [.., _, at, site] if at.eq_ignore_ascii_case("at") && is_site(site) => None,
        _ => Some(text.into()),
    }
}

/// The model that hears ends every sentence with one, and most people want a word in a field without it.
fn without_the_dot(text: &str) -> &str {
    let Some(text_before) = text.strip_suffix(['.', '\u{964}']) else {
        return text;
    };
    // Not the dot of an address or a price.
    let has_sentences =
        text_before.contains([',', '!', '?', ';', ':', '\u{964}']) || text_before.contains(". ");
    if has_sentences { text } else { text_before }
}

fn without_quotes(text: &str) -> &str {
    for (begin, end) in [
        ('"', '"'),
        ('\u{201c}', '\u{201d}'),
        ('\'', '\''),
        ('\u{2018}', '\u{2019}'),
    ] {
        let inside = text.strip_prefix(begin).and_then(|it| it.strip_suffix(end));
        if let Some(inside) = inside {
            return without_the_dot(inside);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_writes_what_was_said_with_its_capitals_and_signs() {
        for (said, text) in [
            ("type hello", "hello"),
            ("Type Hello world.", "Hello world"),
            ("Please type Hello, Sam.", "Hello, Sam."),
            ("can you type shoes in size 42", "shoes in size 42"),
            ("Type in climate change.", "climate change"),
            ("Type, the quick brown fox.", "the quick brown fox"),
            ("type \u{201c}Hello.\u{201d}", "Hello"),
            ("type வணக்கம்", "வணக்கம்"),
            ("Type a b c", "a b c"),
            ("type type", "type"),
            ("okay, type press enter", "press enter"),
            ("type I want to go", "I want to go"),
            ("Type example.com.", "example.com"),
            ("type 1.50.", "1.50"),
            (
                "type \u{1f600} İstanbul in the end",
                "\u{1f600} İstanbul in the end",
            ),
        ] {
            assert_eq!(read(said), Some((text.into(), None)), "{said}");
        }
    }

    #[test]
    fn a_field_can_be_named() {
        for (said, text, field) in [
            ("type shoes in the search field", "shoes", "search field"),
            ("Type Shoes into the search box.", "Shoes", "search box"),
            (
                "type milk in the tea in the title field",
                "milk in the tea",
                "title field",
            ),
            (
                "Type Invoice for May in the subject line.",
                "Invoice for May",
                "subject line",
            ),
            ("type shoes on the search bar", "shoes", "search bar"),
        ] {
            assert_eq!(
                read(said),
                Some((text.into(), Some(field.into()))),
                "{said}"
            );
        }
    }

    #[test]
    fn whatever_has_to_be_thought_of_or_goes_on_is_for_the_ai() {
        for said in [
            "type",
            "type.",
            "type a reply to Sam",
            "type a short friendly message to the team",
            "type my address",
            "type the date",
            "type something",
            "type something about cats",
            "type it",
            "type hello and press enter",
            "type hello and send it",
            "type hello then click save",
            "type in the search field hello",
            "type in my search field hello",
            "what type of file is this",
            "typed hello",
        ] {
            assert_eq!(read(said), None, "{said}");
        }
    }
}
