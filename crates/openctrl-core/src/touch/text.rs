//! "Type hello world" writes just that. "Type a reply to Sam" is for the AI, which has to think of one first.

use super::typed::only_sends;
use super::{keys, spelled};
use crate::address::is_site_ending;
use crate::indian;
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
    let text = indian::after_do(text.trim());
    // "Type in hello", but not "type in the search field hello".
    let text = match first_words(text)[..] {
        ["in" | "into", "the" | "my" | "this"] => return None,
        ["in", _] => text.split_once(char::is_whitespace)?.1.trim_start(),
        _ => text,
    };
    let spelled = as_spelled(text);
    let text = spelled.as_deref().unwrap_or(text);
    if is_to_be_written(text) || ends_with_an_order(text) {
        return None;
    }
    let (text, field) = match in_field(text) {
        Some((text, field)) => (text, Some(field)),
        None => (text, None),
    };
    let text = without_quotes(without_the_dot(text));
    (!plain_words(text).is_empty()).then(|| (text.into(), field))
}

/// "Type spelled S A R A". Without that word, letters stay letters.
fn as_spelled(text: &str) -> Option<String> {
    let (first, letters) = text.split_once(char::is_whitespace)?;
    let says_so = ["spelled", "spelt"].contains(&plain_words(first).first()?.as_str());
    spelled::joined(letters).filter(|_| says_so)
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
pub(crate) fn is_to_be_written(text: &str) -> bool {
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
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let first = &words[..words.len().min(5)];
    if keys::new_line(first).is_some() {
        return true;
    }
    match first {
        ["something" | "it" | "this" | "that" | "what"] | ["something", "about" | "like", ..] => {
            true
        }
        [one, rest @ ..] => {
            let kind = rest.iter().position(|it| KINDS.contains(it));
            let is_kind = |word: &&&str| KINDS.contains(*word);
            kind.is_some_and(|at| {
                let behind = words[at + 1..].iter().skip_while(is_kind);
                ONE.contains(one) && !tells(one, &behind.copied().collect::<Vec<_>>())
            })
        }
        [] => true,
    }
}

/// "My name is Sam", "the list was wrong", "my number 98765": the person says it themselves. `behind` is what follows the kind of
/// text. "The message can you come" is something else.
fn tells(first: &str, behind: &[&str]) -> bool {
    const VERBS: [&str; 8] = ["is", "are", "was", "were", "has", "have", "will", "can"];
    const ASKED: [&str; 7] = ["you", "i", "we", "they", "he", "she", "it"];
    match behind {
        [verb, rest @ ..] if VERBS.contains(verb) => {
            let asks = rest.first().is_some_and(|word| ASKED.contains(word));
            ["my", "the"].contains(&first) && !asks
        }
        // "The number 5" is only the 5.
        [number, ..] => first == "my" && number.starts_with(|c: char| c.is_ascii_digit()),
        [] => false,
    }
}

/// "… and press enter", "… and send it": there may be more to do than writing.
pub(super) fn goes_on(text: &str) -> bool {
    !perhaps_orders(&plain_words(text)).is_empty()
}

/// For somebody who does not want to be asked where the text ends. "And send it to Sam" can still belong to it, but the AI sees
/// the screen and gets the whole sentence.
pub fn is_for_the_ai(text: &str) -> bool {
    let words = plain_words(text);
    perhaps_orders(&words).iter().any(|words| {
        matches!(
            words[..],
            ["press" | "hit" | "click" | "submit", ..]
                | ["send", "it" | "this" | "that", "to", _, ..]
        )
    })
}

/// There is more to do than writing, and it can be nothing else. "And send it back" can be a part of the text.
fn ends_with_an_order(text: &str) -> bool {
    let words = plain_words(text);
    let orders = perhaps_orders(&words);
    !orders.is_empty() && orders.iter().all(|words| is_order(words))
}

/// What stands behind "and" or "then" and begins with something that openctrl can do.
fn perhaps_orders(words: &[String]) -> Vec<Vec<&str>> {
    const NEXT: [&str; 9] = [
        "press", "hit", "send", "click", "save", "search", "submit", "open", "go",
    ];
    // Only near the end. A long text can have such words in the middle.
    let words = words[words.len().saturating_sub(6)..].iter();
    let words: Vec<_> = words.map(String::as_str).collect();
    let mut parts = words.split(|word| ["and", "then"].contains(word));
    parts.next(); // the text itself
    let parts = parts.filter(|part| part.first().is_some_and(|word| NEXT.contains(word)));
    parts.map(<[&str]>::to_vec).collect()
}

fn is_order(words: &[&str]) -> bool {
    const POINTS: [&str; 6] = ["it", "this", "that", "now", "please", "the"];
    let is_known = keys::read(words).is_some() || only_sends(&words.join(" "));
    match words {
        _ if is_known => true,
        ["press" | "hit" | "click", name @ ..] => {
            let name: Vec<_> = name
                .iter()
                .filter(|it| !["on", "the"].contains(it))
                .collect();
            name.len() == 1 || name.last() == Some(&&"button")
        }
        [_, what @ ..] => what.iter().all(|word| POINTS.contains(word)),
        [] => false,
    }
}

/// "Hello in the search field", and "hello into search", which has no other meaning.
fn in_field(text: &str) -> Option<(&str, String)> {
    let (into_search, name) = place(text, &[" into the ", " into "]).unzip();
    if let (Some(text), Some("search")) = (into_search, name.as_deref()) {
        return Some((text, "search field".into()));
    }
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
            ("Type S A R A", "S A R A"),
            ("Type It is late. I will go.", "It is late. I will go."),
            (
                "Type the dog ran over to my note.",
                "the dog ran over to my note",
            ),
            // No field has so long a name.
            (
                "Type we met in the small dark room behind the bar.",
                "we met in the small dark room behind the bar",
            ),
            ("type type", "type"),
            ("okay, type press enter", "press enter"),
            ("type I want to go", "I want to go"),
            ("Type spelled S A R A.", "Sara"),
            ("type spelled S A R A Miller", "Sara Miller"),
            ("type spelled correctly", "spelled correctly"),
            ("type into search", "into search"),
            ("type look into search engines", "look into search engines"),
            ("Type example.com.", "example.com"),
            ("type 1.50.", "1.50"),
            (
                "type \u{1f600} İstanbul in the end",
                "\u{1f600} İstanbul in the end",
            ),
        ] {
            assert_eq!(read(said), Some((text.into(), None)), "{said}");
        }
        assert_eq!(without_asking("justice for all"), "justice for all");
    }

    /// Most letters have such sentences.
    #[test]
    fn a_whole_sentence_is_written_and_no_request_for_a_text() {
        for text in [
            "My name is Priya",
            "My number is 98765 43210",
            "My number 98765 43210",
            "My email address has changed",
            "The time is fine for me",
            "The list is attached",
            "The date was wrong",
        ] {
            assert_eq!(
                read(&format!("Type {text}.")),
                Some((text.into(), None)),
                "{text}"
            );
        }
        for said in [
            "a message saying I will be late",
            "a note that I am late",
            "a list of what I have to do",
            "a letter is what I need",
            "my name",
            "my address in capital letters",
            "the date of today",
            "the number 5",
            "the message can you come",
            "the text my name is Sam",
        ] {
            assert_eq!(read(&format!("type {said}")), None, "{said}");
        }
    }

    /// Nobody but the person knows where such a text ends.
    #[test]
    fn words_after_and_can_be_a_part_of_the_text() {
        let can_be_both = |said: &str| {
            let (text, _) = read(&format!("Type {said}"))?;
            goes_on(&text).then_some(text)
        };
        for said in [
            "I will sign the contract and send it back",
            "We meet at the station and go together",
            "hello and send it to Sam",
            "I come home and open the door",
            "we sign it and send it and go home",
            "hello and click the second one",
        ] {
            assert_eq!(can_be_both(said).as_deref(), Some(said));
        }
        // An order stands at the end.
        let long = "we came home and open doors were all that we could see there";
        assert_eq!(can_be_both(long), None);
        for said in [
            "hello and send it",
            "hello and send the message now",
            "hello and press enter twice",
            "hello then click save",
            "hello and click on the send button",
            "shoes and search",
            "hello and press enter and go back",
            "the plan and save it",
        ] {
            assert_eq!(read(&format!("type {said}")), None, "{said}");
        }
    }

    #[test]
    fn without_a_question_the_ai_gets_what_can_be_an_order() {
        for text in [
            "hello and send it to Sam",
            "hello and press the big red one",
            "hello then hit the green arrow",
            "hello and click the second one",
        ] {
            assert!(is_for_the_ai(text), "{text}");
        }
        for text in [
            "I will sign it and send it back",
            "we meet and go together",
            "send it to Sam",
            "I come home and open the door",
        ] {
            assert!(!is_for_the_ai(text), "{text}");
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
            ("type cats into search", "cats", "search field"),
            (
                "Type black cats into the search.",
                "black cats",
                "search field",
            ),
            (
                "type tea on the table in the title field",
                "tea on the table",
                "title field",
            ),
        ] {
            assert_eq!(
                read(said),
                Some((text.into(), Some(field.into()))),
                "{said}"
            );
        }
    }

    #[test]
    fn an_address_begins_with_a_name() {
        let address = with_address("Sam at example.com").unwrap();
        assert_eq!(address.split_once('@'), Some(("sam", "example.com")));
        assert_eq!(with_address("(sam) at example.com"), None);
        assert_eq!(with_address("sam or kim at example.com"), None);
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
