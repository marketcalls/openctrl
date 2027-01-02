//! The most common orders in Hindi and Tamil, as the same orders in English. There the verb stands at the end, and "on" behind the
//! name: "Save पर एक लाल arrow लगाओ".

use super::words::{Mark, Word, words};
use crate::indian::spots::{spot, spot_behind};
use crate::indian::{self, pictures, pictures::Verb};

/// All of the sentence in English. Nothing if one of its orders is not known.
pub(super) fn in_english(text: &str) -> Option<String> {
    let text = indian::without_endings(text);
    let words = words(&text);
    let mut rest = &words[..];
    let mut all = Vec::new();
    while !rest.is_empty() {
        let clause = Clause::first(&text, rest).or_else(|| Clause::without_verb(&text, rest));
        let (order, length) = clause?.in_english()?;
        all.push(order);
        rest = &rest[length..];
        let ands = rest.iter().take_while(|word| pictures::is_and(&word.plain));
        rest = &rest[ands.count()..];
    }
    (!all.is_empty()).then(|| all.join(". "))
}

/// Whether the verb stands at the end, so that nobody reads "hide karo" as English.
pub(super) fn is_it(words: &[Word]) -> bool {
    let last = words.last();
    words.len() > 1
        && last.is_some_and(|word| !word.is_quoted() && pictures::is_a_verb(&word.plain))
}

/// One order: what it is about, its verb, and sometimes a place behind that.
struct Clause<'a> {
    text: &'a str,
    before: &'a [Word],
    verb: Verb,
    behind: &'a [Word],
    length: usize,
}

impl<'a> Clause<'a> {
    /// Up to the first verb behind which an order can end. In "click करो लिखो" the first one is a part of the text.
    fn first(text: &'a str, words: &'a [Word]) -> Option<Clause<'a>> {
        let plain = plain(words);
        (0..words.len()).find_map(|at| {
            let (verb, length) = pictures::verb(&plain[at..])?;
            let end = at + length;
            let is_end = |at: usize| {
                let is_and = plain.get(at).is_none_or(|word| pictures::is_and(word));
                let before = &words[at - 1];
                is_and || before.mark != Mark::Nothing || pictures::goes_on(&before.plain)
            };
            // "Click here likho Save ke paas".
            let more = match is_end(end) {
                true => 0,
                false if verb == Verb::Write => {
                    (end + 1..=words.len()).find(|at| is_end(*at))? - end
                }
                false => return None,
            };
            Some(Clause {
                text,
                before: &words[..at],
                verb,
                behind: &words[end..end + more],
                length: end + more,
            })
        })
    }

    /// "Laal" and "thoda chhota" alone, as people answer.
    fn without_verb(text: &'a str, words: &'a [Word]) -> Option<Clause<'a>> {
        let (last, before) = words.split_last()?;
        let is_small =
            |word: &Word| pictures::is_it(&word.plain) || pictures::how_much(&word.plain).is_some();
        let is_look = pictures::look(&last.plain).is_some() && before.iter().all(is_small);
        is_look.then_some(Clause {
            text,
            before: words,
            verb: Verb::Make,
            behind: &[],
            length: words.len(),
        })
    }

    fn in_english(&self) -> Option<(String, usize)> {
        let english = match self.verb {
            Verb::Put => self.make().or_else(|| self.put())?,
            Verb::Make => self.make()?,
            Verb::Made(look) => format!("make {} {look}", self.object(self.before)?),
            Verb::Write => self.write()?,
            Verb::Hide => format!("hide {}", self.name(self.before)?),
            Verb::Delete => format!("delete {}", self.object(self.before)?),
            Verb::English(verb @ ("blur" | "highlight" | "underline" | "circle")) => {
                let name = self.name(self.before)?;
                format!("{verb} {}{name}", if name == "it" { "" } else { "the " })
            }
            Verb::English(verb) => {
                let about = self.object(self.before)?;
                let is_whole = ["it", "the picture"].contains(&about.as_str());
                is_whole.then(|| verb.to_string())?
            }
        };
        Some((english, self.length))
    }

    fn said(&self, words: &[Word]) -> Option<&'a str> {
        let (first, last) = (words.first()?, words.last()?);
        self.text.get(first.place.start..last.place.end)
    }

    /// Something in the picture, as it was said.
    fn name(&self, words: &[Word]) -> Option<String> {
        let words = without_object(words);
        match words {
            [] => None,
            [it] if pictures::is_it(&it.plain) => Some("it".into()),
            words if pictures::is_private(&plain(words)) => Some("everything private".into()),
            _ => Some(self.said(words)?.into()),
        }
    }

    /// A mark: "arrow ko", "number 3", "doosra arrow". Without any word it is the one that is chosen.
    fn object(&self, words: &[Word]) -> Option<String> {
        let words = without_object(words);
        match words {
            [] => Some("it".into()),
            [it] if pictures::is_it(&it.plain) => Some("it".into()),
            words => {
                let all: Vec<_> = words.iter().map(|word| self.noun(word)).collect();
                let all = all.join(" ");
                let begins = |known: &str| all.starts_with(known);
                let has_article = begins("the ") || begins("number ") || begins("everything");
                Some(if has_article {
                    all
                } else {
                    format!("the {all}")
                })
            }
        }
    }

    fn noun(&self, word: &Word) -> String {
        let said = self.text.get(word.place.clone()).unwrap_or_default();
        pictures::noun(&word.plain).unwrap_or(said).into()
    }

    /// "Save par ek laal arrow lagao", "ek laal arrow Save par lagao".
    fn put(&self) -> Option<String> {
        let words = without_object(self.before);
        if let Some((spot, length)) = spot(&plain(words))
            && let thing = &words[length..]
            && thing.iter().any(|word| is_tool(&self.noun(word)))
        {
            let thing: Vec<_> = thing.iter().map(|word| self.noun(word)).collect();
            return Some(format!("put {} {spot}", thing.join(" ")));
        }
        let Some((name, place, length)) = place(words) else {
            let all: Vec<_> = words.iter().map(|word| self.noun(word)).collect();
            return (!all.is_empty()).then(|| format!("put {}", all.join(" ")));
        };
        // What is put stands before the name or behind the place.
        let behind = &words[name.len() + length..];
        let (thing, name) = match behind {
            [] => {
                let is_thing = |word: &Word| is_tool(&self.noun(word));
                let end = name.iter().rposition(is_thing)? + 1;
                name.split_at(end)
            }
            behind => (behind, name),
        };
        let thing: Vec<_> = thing.iter().map(|word| self.noun(word)).collect();
        // "Ke upar" says both, and an arrow above something does not show it.
        let place = if place == "above" { "on" } else { place };
        let name = self.name(name)?;
        Some(format!("put {} {place} {name}", thing.join(" ")))
    }

    /// "Save ke paas click here likho", "click here likho Save ke paas".
    fn write(&self) -> Option<String> {
        let words = match self.before {
            [rest @ .., last] if pictures::ends_a_text(&last.plain) => rest,
            words => words,
        };
        let quoted = |text: &str| {
            let text = text.replace(['\u{201c}', '\u{201d}'], "");
            // In Tamil letters, "that" is a part of the last word.
            let text = text
                .trim()
                .strip_suffix("\u{0ba9}\u{0bc1}")
                .unwrap_or(&text);
            (!text.trim().is_empty()).then(|| format!("write \u{201c}{}\u{201d}", text.trim()))
        };
        let (spot, words) = match self.behind {
            [] => at_a_spot(words),
            _ => (None, words),
        };
        let first = words.first()?;
        // "Write this letter more politely" says nothing that could be written. In "notes me neeche likho", the place is in the notes.
        let all = plain(words);
        let is_about_it = pictures::is_it(&first.plain)
            || pictures::is_for_somebody(&all)
            || pictures::is_in_something(&all);
        if !first.is_quoted() && is_about_it {
            return None;
        }
        if let Some(spot) = spot {
            return Some(format!("{} {spot}", quoted(self.said(words)?)?));
        }
        if !self.behind.is_empty() {
            let (name, place, length) = place(self.behind)?;
            let is_all = name.len() + length == self.behind.len();
            let text = quoted(self.said(words)?)?;
            return is_all.then(|| Some(format!("{text} {place} {}", self.name(name)?)))?;
        }
        let Some((name, place, length)) = place(words) else {
            return quoted(self.said(words)?);
        };
        let text = &words[name.len() + length..];
        // "Mere paas aao" is a text as a whole. A name from the screen has a capital letter.
        let is_name = name.iter().any(|word| {
            let said = self.text.get(word.place.clone()).unwrap_or_default();
            word.is_quoted() || said.starts_with(char::is_uppercase)
        });
        let is_it = matches!(name, [it] if pictures::is_it(&it.plain));
        if !is_name && !is_it || text.is_empty() {
            return None;
        }
        Some(format!(
            "{} {place} {}",
            quoted(self.said(text)?)?,
            self.name(name)?
        ))
    }

    /// "Isko thoda bada karo", "arrow ko neela karo", "red ah maathu".
    fn make(&self) -> Option<String> {
        let mut words = self.before;
        while let [rest @ .., last] = words
            && pictures::ends_a_look(&last.plain)
        {
            words = rest;
        }
        let [rest @ .., last] = words else {
            return None;
        };
        const ENGLISH: [&str; 14] = [
            "red", "blue", "green", "yellow", "black", "white", "orange", "pink", "amber",
            "bigger", "smaller", "thicker", "thinner", "bold",
        ];
        let known = ENGLISH.iter().find(|word| **word == last.plain);
        let look = pictures::look(&last.plain).or(known.copied())?;
        let (rest, much) = match rest {
            [rest @ .., before] if pictures::how_much(&before.plain).is_some() => {
                (rest, pictures::how_much(&before.plain))
            }
            [first, rest @ ..] if pictures::how_much(&first.plain).is_some() => {
                (rest, pictures::how_much(&first.plain))
            }
            rest => (rest, None),
        };
        let rest = &rest[..rest.len() - pictures::is_its_color(&plain(rest))];
        let object = self.object(rest)?;
        let much = much.unwrap_or_default();
        Some(format!("make {object} {much}{look}"))
    }
}

fn is_tool(word: &str) -> bool {
    [
        "arrow",
        "arrows",
        "box",
        "circle",
        "line",
        "bubble",
        "check",
        "star",
        "heart",
        "text",
        "magnifier",
        "triangle",
        "cross",
    ]
    .contains(&word.to_lowercase().as_str())
}

fn plain(words: &[Word]) -> Vec<&str> {
    words.iter().map(|word| word.plain.as_str()).collect()
}

/// Without "ko" and the like behind it.
fn without_object(words: &[Word]) -> &[Word] {
    match words {
        [rest @ .., last] if !rest.is_empty() && pictures::is_object(&last.plain) => rest,
        words => words,
    }
}

/// "ऊपर नमस्ते लिखो", "வணக்கம் கீழே எழுது": the place needs no name there. Gives back the place and the other words.
fn at_a_spot(words: &[Word]) -> (Option<&'static str>, &[Word]) {
    let all = plain(words);
    match (spot(&all), spot_behind(&all)) {
        (Some((spot, length)), _) => (Some(spot), &words[length..]),
        (None, Some((spot, length))) => (Some(spot), &words[..words.len() - length]),
        (None, None) => (None, words),
    }
}

/// The name before the first word for a place, that word, and how long it is.
fn place(words: &[Word]) -> Option<(&[Word], &'static str, usize)> {
    let plain = plain(words);
    (1..words.len()).find_map(|at| {
        let (place, length) = pictures::place(&plain[at..])?;
        Some((&words[..at], place, length))
    })
}
