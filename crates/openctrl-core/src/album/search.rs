//! Finds pictures by everything that is known about them. Quick enough to do it again with every letter that is typed.

use super::day::{Time, When};
use super::{Album, Entry, Id, Kind, Shelf};
use crate::spoken::plain_words;
use crate::spoken::usual::sounds_like;

/// What somebody looks for. All of it has to fit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Search {
    pub kind: Option<Kind>,
    pub when: Option<When>,
    /// The name of an app, or a part of it. If there are no pictures of such an app, it is looked for like the other words.
    pub app: Option<String>,
    /// Only among the own words of the person.
    pub own_word: Option<String>,
    /// In the picture, in the title of its window, in the names of its app and its file, or among the own words.
    pub words: Vec<String>,
    /// Only so many, and the newest of them.
    pub most: Option<usize>,
}

impl Search {
    /// What is shown now, and in addition what the other one says.
    pub fn narrowed(&self, by: &Search) -> Search {
        let by = by.clone();
        let mut words = self.words.clone();
        words.extend(by.words);
        words.dedup();
        Search {
            kind: by.kind.or(self.kind),
            when: by.when.or(self.when),
            app: by.app.or_else(|| self.app.clone()),
            own_word: by.own_word.or_else(|| self.own_word.clone()),
            words,
            most: by.most.or(self.most),
        }
    }

    /// Whether it leaves nothing out.
    pub fn is_everything(&self) -> bool {
        *self == Search::default()
    }
}

impl Album {
    /// The newest first. `now` is what the clock of the person shows.
    ///
    /// A word counts as soon as another one begins with it. Only where no picture has such a word, one that sounds almost the same
    /// counts, too. So a mistake never pushes aside what was meant.
    pub fn search(&self, search: &Search, now: Time) -> Vec<(&Id, &Entry)> {
        let span = search.when.map(|when| when.span(now));
        let is_then = |taken: Time| span.is_none_or(|(from, to)| from <= taken && taken < to);
        let is_kind = |kind: Kind| search.kind.is_none_or(|it| it == kind);
        let all = self.all.iter();
        let mut found: Vec<&Shelf> = all
            .filter(|it| is_kind(it.entry.kind) && is_then(it.entry.taken))
            .collect();
        let mut words: Vec<String> = search.words.iter().flat_map(|it| plain_words(it)).collect();
        if let Some(app) = &search.app {
            match self.apps_called(app) {
                apps if apps.is_empty() => words.extend(plain_words(app)),
                apps => found.retain(|it| apps.contains(&it.entry.app)),
            }
        }
        if let Some(own) = &search.own_word {
            narrow(&mut found, &plain_words(own), |shelf| {
                text_of(shelf.entry.own_words.iter().map(String::as_str)).into()
            });
        }
        narrow(&mut found, &words, |shelf| Text::Kept(&shelf.text));
        found.truncate(search.most.unwrap_or(usize::MAX));
        let found = found.into_iter();
        found.map(|shelf| (&shelf.id, &shelf.entry)).collect()
    }

    /// The apps with pictures that can be meant by it.
    fn apps_called(&self, name: &str) -> Vec<String> {
        let words = plain_words(name);
        let apps = self.apps().into_iter().map(|(app, _)| app);
        let apps: Vec<_> = apps
            .map(|app| (text_of([app.as_str()].into_iter()), app))
            .collect();
        let called = |fits: &dyn Fn(&str, &str) -> bool| -> Vec<String> {
            let is_it = |text: &str| !words.is_empty() && words.iter().all(|word| fits(text, word));
            let apps = apps.iter().filter(|(text, _)| is_it(text));
            apps.map(|(_, app)| app.clone()).collect()
        };
        let exactly = called(&|text, word| has(text, word));
        match exactly.is_empty() {
            true => called(&|text, word| Heard::new(word).is_some_and(|it| it.is_in(text))),
            false => exactly,
        }
    }
}

enum Text<'a> {
    Kept(&'a str),
    Made(String),
}

impl From<String> for Text<'_> {
    fn from(text: String) -> Self {
        Text::Made(text)
    }
}

impl AsRef<str> for Text<'_> {
    fn as_ref(&self) -> &str {
        match self {
            Text::Kept(text) => text,
            Text::Made(text) => text,
        }
    }
}

/// One word after the other, so the next one is looked for only among what is left.
fn narrow<'a>(found: &mut Vec<&'a Shelf>, words: &[String], text: impl Fn(&'a Shelf) -> Text<'a>) {
    for word in words {
        let with_it = |fits: &dyn Fn(&str) -> bool| -> Vec<&'a Shelf> {
            let found = found.iter().copied();
            found.filter(|it| fits(text(it).as_ref())).collect()
        };
        let mut left = with_it(&|text| has(text, word));
        if left.is_empty()
            && let Some(heard) = Heard::new(word)
        {
            left = with_it(&|text| heard.is_in(text));
        }
        *found = left;
    }
}

/// All words of an entry, each with a space before it.
pub(super) fn text(entry: &Entry) -> String {
    let file = entry
        .file
        .as_ref()
        .and_then(|file| file.file_stem()?.to_str());
    let names = [entry.app.as_str(), entry.title.as_str()].into_iter();
    let own = entry.own_words.iter().map(String::as_str);
    text_of(names.chain(file).chain(own).chain([entry.words.as_str()]))
}

fn text_of<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    let mut text = String::new();
    for part in parts {
        for word in plain_words(part) {
            text.push(' ');
            text.push_str(&word);
        }
    }
    text
}

/// Whether one of the words begins with this one.
fn has(text: &str, word: &str) -> bool {
    let mut places = text.match_indices(word);
    places.any(|(at, _)| text[..at].ends_with(' '))
}

/// A word that was heard or typed, and may be a little wrong.
struct Heard<'a> {
    word: &'a str,
    length: usize,
    letters: u32,
}

impl Heard<'_> {
    /// Nothing for what has to be right. Another number is another thing, and of a short word not enough is left.
    fn new(word: &str) -> Option<Heard<'_>> {
        const SHORTEST: usize = 4;
        let length = word.chars().count();
        let is_number = word.contains(char::is_numeric);
        (length >= SHORTEST && !is_number).then(|| Heard {
            word,
            length,
            letters: letters(word),
        })
    }

    fn is_in(&self, text: &str) -> bool {
        text.split(' ').any(|other| self.is_near(other))
    }

    /// Comparing the sound takes long, so whatever is clearly something else is passed over before.
    fn is_near(&self, other: &str) -> bool {
        const LONGER: usize = 2;
        /// In one of the two and not in the other.
        const DIFFERENT: u32 = 4;
        // No letter needs more than four bytes.
        let may_be =
            other.len() + LONGER >= self.length && other.len() <= (self.length + LONGER) * 4;
        may_be
            && (letters(other) ^ self.letters).count_ones() <= DIFFERENT
            && other.chars().count().abs_diff(self.length) <= LONGER
            && !other.contains(char::is_numeric)
            && sounds_like(self.word, other).is_some()
    }
}

/// Which letters there are, as one bit for each.
fn letters(word: &str) -> u32 {
    let bits = word.chars().map(|c| 1 << (u32::from(c) % 32));
    bits.fold(0, |all: u32, bit: u32| all | bit)
}
