//! Finds the address of a page in spoken words, such as "example dot com". A wrong one opens the page of a stranger, or gets
//! into a message to somebody else. So whatever is not certain stays as it was said, for the AI to read.

use super::{is_name, without_mark};
use crate::address::{Address, is_site_ending};
use crate::indian;
use std::ops::Range;

/// What counts as one word.
const PHRASES: [(&[&str], &str); 7] = [
    (&["at", "the", "rate", "of"], "@"),
    (&["at", "the", "rate"], "@"),
    (&["at", "sign"], "@"),
    (&["at", "symbol"], "@"),
    (&["triple", "w"], "www"),
    (&["https", "colon", "slash", "slash"], "https"),
    (&["http", "colon", "slash", "slash"], "http"),
];
const WEB: [&str; 3] = ["www", "https", "http"];
/// With these a person opens a page. Its name comes next.
pub(super) const OPENING: [&[&str]; 24] = [
    &["open"],
    &["open", "up"],
    &["opening"],
    &["reopen"],
    &["load"],
    &["load", "up"],
    &["launch"],
    &["visit"],
    &["visiting"],
    &["bring", "up"],
    &["pull", "up"],
    &["go", "to"],
    &["go", "back", "to"],
    &["go", "over", "to"],
    &["take", "me", "to"],
    &["navigate", "to"],
    &["browse"],
    &["browse", "to"],
    &["head", "to"],
    &["head", "over", "to"],
    &["switch", "to"],
    &["log", "in", "to"],
    &["login", "to"],
    &["sign", "in", "to"],
];
/// Other verbs that an address can follow.
const VERBS: [&str; 15] = [
    "show", "check", "try", "see", "search", "start", "close", "refresh", "reload", "bookmark",
    "share", "add", "copy", "invite", "use",
];
/// What follows these may be meant for somebody else.
pub(super) const TELLING: [&str; 15] = [
    "tell", "message", "write", "send", "type", "say", "saying", "reply", "text", "ask", "post",
    "mail", "email", "forward", "dictate",
];
const IS: [&str; 6] = ["is", "are", "was", "that", "it's", "that's"];
const TO: [&str; 2] = ["to", "me"];
const AT: [&str; 4] = ["on", "at", "from", "@"];
const CALLED: [&str; 2] = ["called", "named"];
/// A new command can begin after them.
const JOINS: [&str; 5] = ["and", "then", "or", "but", "so"];
/// They hold a phrase together, and that can be the name as a whole: "made in example dot com".
const LINKS: [&str; 11] = [
    "in", "for", "with", "about", "into", "of", "by", "using", "via", "dot", "slash",
];
/// What people say in between, and when they correct themselves.
const BETWEEN: [&str; 28] = [
    "please", "now", "again", "also", "just", "quickly", "kindly", "once", "directly", "okay",
    "ok", "hey", "no", "not", "wait", "sorry", "actually", "instead", "i", "mean", "meant", "said",
    "um", "uh", "er", "hmm", "oops", "comma",
];
pub(super) const WHICH: [&str; 13] = [
    "the", "a", "an", "my", "our", "your", "their", "his", "her", "this", "that", "these",
    "another",
];
pub(super) const PAGES: [&str; 10] = [
    "website", "site", "webpage", "page", "homepage", "link", "url", "address", "portal", "domain",
];
/// Where a page opens, as in "in a new tab example dot com".
const PLACES: [&str; 7] = [
    "browser", "window", "tab", "chrome", "firefox", "safari", "edge",
];
const IN: [&str; 5] = ["in", "on", "with", "using", "into"];
/// "In" in Indian languages, which stands after the word. In Latin letters, as some models write it.
const IN_AFTERWARDS: [&str; 10] = [
    "la", "le", "lo", "il", "alli", "me", "mein", "par", "pe", "ma",
];
const DASHES: [&str; 4] = ["dash", "hyphen", "minus", "underscore"];
/// Endings that never begin a name.
const ENDINGS: [&str; 5] = ["com", "org", "net", "gov", "edu"];
/// Where these are the last word of a name, as in "example co dot in", a dot was not heard.
const LOST: [&str; 6] = ["co", "com", "org", "net", "gov", "ac"];
/// Endings that are words as well, as in "the red dot in the corner".
const WORDS: [&str; 45] = [
    "in", "is", "it", "at", "be", "so", "to", "us", "no", "as", "am", "me", "my", "do", "by",
    "academy", "agency", "app", "art", "bank", "blog", "cafe", "cloud", "club", "design", "fun",
    "games", "info", "life", "live", "media", "museum", "news", "one", "online", "page", "pro",
    "shop", "site", "store", "studio", "tech", "tools", "wiki", "work",
];
/// What a dot on the screen is called.
const SPOTS: [&str; 27] = [
    "red", "green", "blue", "yellow", "black", "white", "orange", "pink", "purple", "brown",
    "grey", "gray", "polka", "big", "small", "little", "tiny", "large", "round", "first", "second",
    "third", "last", "next", "same", "other", "every",
];
/// What a command goes on with after an address.
pub(super) const AFTER: [&str; 17] = [
    "and", "then", "or", "but", "slash", "in", "on", "with", "using", "for", "to", "from",
    "please", "now", "again", "quickly", "thanks",
];
/// In one part of an address. More of them are a sentence.
const MOST: usize = 4;

/// An address as a person writes it, and the words that said it.
pub(super) struct Site {
    pub text: String,
    pub said: Range<usize>,
}

pub(super) fn find(said: &[&str]) -> Vec<Site> {
    let words = words(said);
    let mut found = Vec::new();
    let (mut rest, mut look) = (0, 0);
    while let Some(dot) = (look..words.len()).find(|at| words[*at].is_dot()) {
        look = dot + 1;
        if let Some((text, range)) = site(said, &words, rest, dot) {
            (rest, look) = (range.end, range.end);
            let said = words[range.start].said.start..words[range.end - 1].said.end;
            found.push(Site { text, said });
        }
    }
    found.extend(cut_in_two(&words));
    found
}

/// "Visit open example.in" for "openexample.in". Whoever listened took the beginning of the name for a word of its own. Only a second
/// verb that opens cannot be anything else.
fn cut_in_two(words: &[Word]) -> Option<Site> {
    const BEGINS: [&str; 5] = ["open", "visit", "launch", "load", "browse"];
    let dotted = |word: &Word| {
        let (name, ending) = word.key.split_once('.')?;
        (is_name(name) && is_site_ending(ending)).then_some(())
    };
    let at = words.iter().position(|word| dotted(word).is_some())?;
    let begin = at.checked_sub(1)?;
    let is_alone = !words[..begin]
        .iter()
        .any(|word| word.is(&TELLING) || word.is(&["dot"]));
    let is_verb = |from: usize| opening(&words[from..begin]) == Some(begin - from);
    if !is_alone
        || !words[begin].is(&BEGINS)
        || words[..=begin].iter().any(|word| !word.mark.is_empty())
        || !(0..begin).any(is_verb)
    {
        return None;
    }
    let text = format!("{}{}", words[begin].key, words[at].key);
    Address::read(&text)?.ok()?;
    Some(Site {
        text: text + words[at].mark,
        said: words[begin].said.start..words[at].said.end,
    })
}

/// A word, or letters that were said one by one.
struct Word<'a> {
    /// In small letters, without the sign at its end.
    key: String,
    mark: &'a str,
    said: Range<usize>,
}

impl Word<'_> {
    fn is(&self, of: &[&str]) -> bool {
        of.contains(&self.key.as_str())
    }

    fn is_dot(&self) -> bool {
        self.is(&["dot"]) && self.mark.is_empty()
    }

    /// Whether it can stand inside of a name.
    fn is_part(&self) -> bool {
        let lists: [&[&str]; 7] = [&IS, &TO, &AT, &CALLED, &JOINS, &LINKS, &BETWEEN];
        is_name(&self.key) && self.mark.is_empty() && !lists.iter().any(|of| self.is(of))
    }
}

fn words<'a>(said: &[&'a str]) -> Vec<Word<'a>> {
    let mut words = Vec::new();
    let mut at = 0;
    while at < said.len() {
        let (key, count) = next_word(&said[at..]);
        let said_as = at..at + count;
        at += count;
        words.push(Word {
            key,
            mark: without_mark(said[at - 1]).1,
            said: said_as,
        });
    }
    words
}

/// With the number of words that said it.
fn next_word(said: &[&str]) -> (String, usize) {
    let key = |word: &str| without_mark(word).0.to_lowercase().replace('\u{2019}', "'");
    let is_letter = |word: &str| word.len() == 1 && word.chars().all(|c| c.is_ascii_alphanumeric());
    let is_said = |phrase: &[&str]| {
        phrase.len() <= said.len()
            && phrase
                .iter()
                .zip(said)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
    };
    if let Some((phrase, key)) = PHRASES.iter().find(|(phrase, _)| is_said(phrase)) {
        return ((*key).into(), phrase.len());
    }
    let mut letters = said.iter().take_while(|word| is_letter(word)).count();
    // The last one can have a full stop.
    if letters > 0
        && said
            .get(letters)
            .is_some_and(|word| is_letter(without_mark(word).0))
    {
        letters += 1;
    }
    let count = letters.max(1);
    (said[..count].iter().map(|word| key(word)).collect(), count)
}

/// The address around this dot, and its words. Nothing before `rest` belongs to it.
fn site(said: &[&str], words: &[Word], rest: usize, dot: usize) -> Option<(String, Range<usize>)> {
    let (parts, ending) = parts(words, dot)?;
    let after = &words[ending + 1..];
    let mut mark = words[ending].mark;
    let verb_last = mark.is_empty() && opens_afterwards(after);
    let start = Start::find(&words[rest..dot], rest > 0, verb_last)?;
    let mut begin = rest + start.at;
    let name = &words[begin..dot];
    let ends = !mark.is_empty() || verb_last || after.first().is_none_or(|word| word.is(&AFTER));
    let is_page = start.next == Next::Page && words[ending].key.len() == 2;
    let is_spot = parts.is_empty() && name.last()?.is(&SPOTS);
    // In "example dot co in" a dot was not heard.
    let is_lost = words[ending].is(&LOST)
        && matches!(after, [last] if last.key.len() == 2 && is_site_ending(&last.key));
    if is_lost
        || words[ending].is(&WORDS) && (is_spot || !is_page && !ends)
        || start.next == Next::Word && parts.iter().any(|part| part.len() > 1)
    {
        return None;
    }
    let mut text = joined(name);
    for part in parts {
        text = format!("{text}.{}", joined(part));
    }
    text = format!("{text}.{}", words[ending].key);
    Address::read(&text)?.ok()?;
    if begin > rest
        && words[begin - 1].is(&["@"])
        && let Some(at) = mailbox(&words[rest..begin - 1])
    {
        text = format!("{}@{text}", joined(&words[rest + at..begin - 1]));
        begin = rest + at;
    }
    let mut end = ending + 1;
    while mark.is_empty() && words.get(end).is_some_and(|word| word.is(&["slash"])) {
        end += 1;
        if let Some(part) = words.get(end) {
            let path = said[part.said.clone()].concat();
            text = format!("{text}/{}", without_mark(&path).0);
            mark = part.mark;
            end += 1;
        }
    }
    Some((text + mark, begin..end))
}

fn opens_afterwards(words: &[Word]) -> bool {
    let words: Vec<_> = words.iter().map(|word| word.key.as_str()).collect();
    indian::opens(&words)
}

/// What stands between the first dot and the ending, as in "news dot example dot org", and the place of the ending. An address
/// ends there unless another dot follows directly.
fn parts<'a, 'b>(words: &'b [Word<'a>], dot: usize) -> Option<(Vec<&'b [Word<'a>]>, usize)> {
    let mut parts = Vec::new();
    let mut at = dot + 1;
    loop {
        let word = words.get(at)?;
        let mut dots = (at + 1..words.len()).take(MOST);
        let next = dots.find(|at| words[*at].is_dot());
        let part = next.map_or(&[][..], |next| &words[at..next]);
        let is_one = part.len() == 1 && word.mark.is_empty() && is_name(&word.key);
        if !is_one && !(part.len() > 1 && part.iter().all(Word::is_part)) {
            return is_site_ending(&word.key).then_some((parts, at));
        }
        if part.len() > 1 && is_site_ending(&word.key) {
            // "Io example dot com" may be one part, or an ending and another address.
            return word.is(&ENDINGS).then_some((parts, at));
        }
        parts.push(part);
        at += part.len() + 1;
    }
}

/// "My dash example" is "my-example", and "www example" is "www.example".
fn joined(words: &[Word]) -> String {
    let text = |(at, word): (usize, &Word)| {
        let is_last = at + 1 == words.len();
        match word.key.as_str() {
            _ if is_last => word.key.clone(),
            "www" => "www.".into(),
            "http" | "https" => format!("{}://", word.key),
            _ if at == 0 => word.key.clone(),
            "dot" => ".".into(),
            // No page has one in its name, so this is none, but many a mail address does.
            "underscore" => "_".into(),
            _ if word.is(&DASHES) => "-".into(),
            _ => word.key.clone(),
        }
    };
    words.iter().enumerate().map(text).collect()
}

/// Where the name in front of "at the rate" begins, such as "sam dot lee". Nothing if the word before may belong to it as well.
fn mailbox(words: &[Word]) -> Option<usize> {
    let mut at = words.len().checked_sub(1)?;
    while at > 1 && (words[at - 1].is_dot() || words[at - 1].is(&DASHES)) {
        at -= 2;
    }
    let is_before = |word: &Word| {
        let lists: [&[&str]; 4] = [&IS, &TO, &VERBS, &TELLING];
        !word.mark.is_empty() || lists.iter().any(|of| word.is(of))
    };
    let begins = at == 0 || is_before(&words[at - 1]);
    let names = words[at..].iter().step_by(2);
    let is_mine = |word: &Word| word.is_part() && !word.is(&WHICH) && !word.is(&VERBS);
    (begins && names.into_iter().all(is_mine)).then_some(at)
}

/// What can come after a word.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Next {
    /// The name of a page, and nothing else.
    Page,
    /// Probably a name, as after "on" or "the website".
    Name,
    /// Anything. Only a single word is certain to be a name.
    Word,
}

/// Where the name before the first dot begins, going from left to right.
struct Start {
    at: usize,
    next: Next,
    /// Every word since then can only be a part of the name.
    certain: bool,
    /// "The", "my" and the like were said, so "website" is no part of the name.
    pointed: bool,
}

/// What a word says about the name.
enum Says {
    Part,
    /// It may be a part of the name, or not.
    Unclear,
    /// The name begins after so many words.
    After(usize, Next),
}

impl Start {
    /// `later` is after another address. `verb_last` is an Indian sentence, whose verb comes after the address.
    fn find(words: &[Word], later: bool, verb_last: bool) -> Option<Start> {
        let mut sentence = Sentence {
            words,
            later,
            verb_last,
            opened: false,
            tells: false,
        };
        let mut start = Start::at(0, Next::Word);
        let mut at = 0;
        while at < words.len() {
            if words[at].is(&WEB) && words[at].mark.is_empty() {
                start = Start::at(at, Next::Page);
                start.certain = words[at..].iter().all(Word::is_part);
                break;
            }
            if start.next == Next::Page && at > start.at + MOST {
                start.next = Next::Word;
            }
            let mut count = 1;
            match sentence.says(&start, at) {
                Says::Part => {}
                Says::Unclear => start.certain = false,
                Says::After(words, next) => {
                    count = words;
                    start = Start::at(at + words, next);
                }
            }
            start.pointed |= words[at].is(&WHICH) && start.at <= at;
            at += count;
        }
        let name = &words[start.at..];
        let inside = name
            .get(1..name.len().saturating_sub(1))
            .unwrap_or_default();
        let dashes = inside.iter().filter(|word| word.is(&DASHES)).count();
        let count = name.len().saturating_sub(2 * dashes);
        let most = if start.next == Next::Word { 1 } else { MOST };
        let lost = count > 1 && name.last()?.is(&LOST);
        (start.certain && (1..=most).contains(&count) && !lost).then_some(start)
    }

    fn at(at: usize, next: Next) -> Start {
        Start {
            at,
            next,
            certain: true,
            pointed: false,
        }
    }
}

struct Sentence<'a, 'b> {
    words: &'b [Word<'a>],
    later: bool,
    verb_last: bool,
    /// The person said to open something.
    opened: bool,
    /// The person said to tell somebody something.
    tells: bool,
}

impl Sentence<'_, '_> {
    fn says(&mut self, start: &Start, at: usize) -> Says {
        let words = self.words;
        let word = &words[at];
        if !word.mark.is_empty() {
            self.tells &= word.mark.starts_with(',');
            return Says::After(1, Next::Word);
        }
        // Nobody mixes the letters of two languages in one name.
        if words[words.len() - 1].key.is_ascii() != word.key.is_ascii() {
            return match self.verb_last {
                true => Says::After(1, Next::Page),
                false => Says::After(1, Next::Word),
            };
        }
        if let Some(count) = opening(&words[at..]) {
            return self.opens(start, at, count);
        }
        if word.is(&VERBS) || word.is(&TELLING) {
            return self.does(start, at);
        }
        if let Some(says) = self.place(start, at) {
            return says;
        }
        let is_last = at + 1 == words.len();
        let in_name = start.next == Next::Page;
        match () {
            _ if word.is(&CALLED) && !is_last || word.is(&["@"]) => Says::After(1, Next::Name),
            _ if word.is(&PAGES) && !is_last => {
                match start.pointed || self.follows(at, &["new", "web"]) {
                    true => Says::After(1, Next::Name),
                    false => Says::Unclear,
                }
            }
            _ if word.is(&AT) => match in_name && !start.pointed {
                true => Says::Unclear,
                false if self.tells => Says::After(1, Next::Word),
                false => Says::After(1, Next::Name),
            },
            _ if word.is(&IS) || word.is(&TO) => match in_name {
                true => Says::Unclear,
                false => Says::After(1, Next::Word),
            },
            _ => self.small(start, at),
        }
    }

    fn follows(&self, at: usize, of: &[&str]) -> bool {
        let before = at.checked_sub(1).map(|at| &self.words[at]);
        before.is_some_and(|word| word.mark.is_empty() && word.is(of))
    }

    /// A verb where a name comes next, as in "open open field dot in". After "on" it can also be a new command: "hold on open".
    fn in_name(&self, start: &Start, at: usize) -> Option<Says> {
        if at != start.at || start.next == Next::Word {
            return None;
        }
        let is_on = self.follows(at, &AT) && !self.follows(at, &["@"]);
        Some(if is_on { Says::Unclear } else { Says::Part })
    }

    /// "Open" and the like, said with so many words.
    fn opens(&mut self, start: &Start, at: usize, count: usize) -> Says {
        if let Some(says) = self.in_name(start, at) {
            return says;
        }
        let follows = |of: &[&str]| self.follows(at, of);
        // "Tell Sam open field dot in" may be about a page whose name begins so.
        let may_be_name = self.tells && self.words[at].is(&["open"]) && !follows(&JOINS);
        let is_verb = !self.verb_last && !follows(&IS) && !follows(&VERBS) && !follows(&TELLING);
        let is_new = follows(&JOINS) || follows(&BETWEEN) || follows(&PLACES);
        if may_be_name || !is_verb || start.next == Next::Page && !is_new {
            return Says::Unclear;
        }
        self.opened = true;
        Says::After(count, Next::Page)
    }

    fn does(&mut self, start: &Start, at: usize) -> Says {
        if let Some(says) = self.in_name(start, at) {
            return says;
        }
        self.tells |= self.words[at].is(&TELLING);
        let follows = |of: &[&str]| self.follows(at, of);
        match () {
            _ if start.next == Next::Page && !follows(&JOINS) => Says::Part,
            _ if follows(&IS) || follows(&VERBS) || follows(&TELLING) => Says::Unclear,
            _ => Says::After(1, Next::Word),
        }
    }

    /// Anything else.
    fn small(&self, start: &Start, at: usize) -> Says {
        let word = &self.words[at];
        let is_last = at + 1 == self.words.len();
        let in_name = start.next == Next::Page;
        let is_lead = word.is(indian::LEADS) || word.is(indian::NO);
        let is_talk = is_lead || word.is(&BETWEEN);
        let joins = is_talk || word.is(&JOINS) || word.is(&LINKS);
        if is_lead && self.verb_last || joins && self.later && at == start.at && !in_name {
            return Says::After(1, Next::Word);
        }
        // "My dash example" can only be a name, and so can "now" in "open now dot com".
        let is_dashed = self.words.get(at + 1).is_some_and(|next| next.is(&DASHES));
        match is_name(&word.key) {
            true if word.is(&WHICH) && !is_dashed => Says::Unclear,
            true if joins && !(is_talk && is_last && in_name) => Says::Unclear,
            true => Says::Part,
            false => Says::Unclear,
        }
    }

    /// A browser, a window or a tab is where the page opens, unless it is the first word of the name.
    fn place(&self, start: &Start, at: usize) -> Option<Says> {
        let word = &self.words[at];
        if let Some((place, after)) = word.key.split_once('-')
            && PLACES.contains(&place)
            && IN_AFTERWARDS.contains(&after)
        {
            return Some(Says::After(1, Next::Page));
        }
        let left = self.words.len() - at - 1;
        if !word.is(&PLACES) || left == 0 {
            return None;
        }
        if left > 1 && self.words[at + 1].is(&IN_AFTERWARDS) {
            return Some(Says::After(2, Next::Page));
        }
        let is_which = |word: &Word| word.is(&WHICH) || word.is(&["new", "web", "google"]);
        let before = (0..at).rev().find(|at| !is_which(&self.words[*at]));
        if before.is_some_and(|before| self.words[before].is(&IN)) {
            let next = if self.opened { Next::Page } else { Next::Word };
            return Some(Says::After(1, next));
        }
        let is_first = before.is_none_or(|before| before < start.at);
        (start.next != Next::Word && is_first).then_some(Says::Unclear)
    }
}

/// How many of the first words say to open something. A name has to be left after them, if that is possible.
fn opening(words: &[Word]) -> Option<usize> {
    let is_said = |verb: &&&[&str]| {
        verb.len() <= words.len() && verb.iter().zip(words).all(|(verb, word)| word.is(&[verb]))
    };
    let said = OPENING.iter().filter(is_said).map(|verb| verb.len());
    said.max_by_key(|count| (*count < words.len(), *count))
}

#[cfg(test)]
mod tests {
    use crate::spoken::written;
    use crate::{Address, Meaning, understand};

    fn becomes(all: &[(&str, &str)]) {
        for (spoken, expected) in all {
            assert_eq!(written(spoken), *expected);
        }
    }

    fn stays(all: &[&str]) {
        for spoken in all {
            assert_eq!(written(spoken), *spoken);
        }
    }

    /// Every page in what became of the words.
    fn hosts(written: &str) -> Vec<String> {
        let words = written.split_whitespace();
        let word = |word: &str| word.trim_end_matches(['.', ',', '?', '!']).to_string();
        words
            .filter_map(|it| Some(Address::read(&word(it))?.ok()?.host().to_string()))
            .collect()
    }

    /// What a person says before and behind an address. Between them, the name of the page must stay whole.
    const BEFORE: &str = "can you open, could you open, will you open, would you please open, help me open, kindly open, \
        just open, could you visit, hey open, okay open, ok now open, so open, um open, now open, also open, \
        excuse me open, no open, no no open, no wait open, wait open, sorry open, I said open, I am going to open, \
        open up, please bring up, pull up, load up, reopen, go to, go back to, take me to, please navigate to, \
        head over to, browse to, log in to, sign in on, refresh, bookmark, show, show me, give me, get me, try, check, \
        what is, what is on, it is, it's, the site is, open the link, open the portal, open this website, open our site, \
        open the web page, open the dashboard at, open the pricing page on, open a website called, open Chrome and go to, \
        open Chrome open, in a new tab open, in the browser open, open in a new tab, hey Sam open, why don't you open, \
        the page did not load so go to";

    #[test]
    fn what_stands_before_the_verb_is_never_a_part_of_the_name() {
        for before in BEFORE.split(", ") {
            for (name, host) in [
                ("example dot com", "example.com"),
                ("sketch dot example dot in", "sketch.example.in"),
                ("example dot co dot in", "example.co.in"),
                ("www dot example dot com", "www.example.com"),
            ] {
                let spoken = format!("{before} {name}");
                assert_eq!(written(&spoken), format!("{before} {host}"));
                if let Meaning::Visit(address) = understand(&written(&spoken), &[]) {
                    assert_eq!(address.host(), host, "{spoken}");
                }
            }
        }
    }

    /// Small words around a name, in any order. Whatever comes of them, it is this page or none.
    #[test]
    fn small_words_never_lead_to_another_page() {
        const SMALL: &str = "a an the this that my our your and or but then to of for with about in into on at from is \
            are was me please now again also just quickly once okay ok hey no wait sorry actually instead um uh hmm mean \
            meant said chrome browser window tab site website page link portal address called named it's that's I open \
            visit bhai zara ab aur haan nahi arre accha konjam ippo seri enakku nee illa mujhe https www dot by";
        let check = |spoken: &str| {
            for host in hosts(&written(spoken)) {
                // "Please.example.com" still belongs to the same people.
                let is_right = host == "example.com" || host.ends_with(".example.com");
                assert!(is_right, "{spoken}: {}", written(spoken));
            }
        };
        for first in SMALL.split(' ') {
            // Whatever follows them is the name.
            if first == "https" || first == "www" {
                continue;
            }
            for second in SMALL.split(' ') {
                // "Open open example dot com" and "a I example dot com", said letter by letter, are names.
                let is_verb = |word| word == "open" || word == "visit";
                if is_verb(second) || first.len() + second.len() == 2 {
                    continue;
                }
                check(&format!("{first} {second} example dot com"));
                check(&format!("{first} {second} example dot com kholo"));
                check(&format!("{first} {second} example dot com open pannu"));
                check(&format!("tell Sam {first} {second} example dot com"));
                if !is_verb(first) {
                    check(&format!("open {first} {second} example dot com"));
                    check(&format!("can you go to {first} {second} example dot com"));
                }
            }
        }
    }

    #[test]
    fn a_name_that_may_begin_elsewhere_stays_as_it_was_said() {
        stays(&[
            // The article belongs to many names, and as many people say it before one.
            "Open the daily example dot com",
            "Open the shop example dot com",
            "Open the next field dot com",
            "Open the window field dot com",
            "Open in a new window the daily example dot com",
            "Read it on the edge dot com",
            "open my example dot com",
            "open this example dot com",
            "open the open field dot com",
            // The browser, or a name that begins like it.
            "Open chrome field dot com",
            "Open browser field dot com",
            "open google chrome example dot com",
            "open website builder dot com",
            "open address book dot com",
            "open page turner dot com",
            // Whole phrases are names, too.
            "open made in example dot com",
            "open food for thought dot com",
            "open back to basics dot com",
            "open to do list dot com",
            "open point of view dot com",
            "open house of bricks dot com",
            "open black and white dot com",
            "open one to one dot com",
            "open the house of example dot com",
            "open add on example dot com",
            // Something went wrong in the middle.
            "open the calculator open example dot com",
            "open sample no wait example dot com",
            "open sample sorry example dot com",
            "open no example dot com",
            "open again example dot com",
            "open now example dot com",
            "open please example dot com",
            "open um example dot com",
            // Nothing says where the name begins.
            "wrong site sample example dot com",
            "Sam example dot com",
            "hey field dot com",
            "new york example dot com",
            "open sam's shop dot com",
            "open one big red example times dot com",
            "the daily example dot com",
            // A dot was not heard.
            "open example co dot in",
            "open example com dot in",
            "open example dot co in",
            "open dot com",
            "open the dot com",
        ]);
    }

    #[test]
    fn the_verb_can_be_a_part_of_the_name() {
        becomes(&[
            ("open open field dot com", "open openfield.com"),
            (
                "can you open open field dot com",
                "can you open openfield.com",
            ),
            ("go to open field dot com", "go to openfield.com"),
            ("open show example dot com", "open showexample.com"),
            ("open type field dot com", "open typefield.com"),
            ("open press field dot com", "open pressfield.com"),
            ("open click field dot com", "open clickfield.com"),
            ("open start up example dot com", "open startupexample.com"),
            ("open go example dot com", "open goexample.com"),
            ("open up dot com", "open up.com"),
            ("open search dot com", "open search.com"),
            (
                "a site called open field dot com",
                "a site called openfield.com",
            ),
        ]);
    }

    /// Somebody else reads it, so a wrong address is worse than a spoken one.
    #[test]
    fn an_address_in_a_message_stays_right() {
        becomes(&[
            (
                "tell Sam my website is example dot com",
                "tell Sam my website is example.com",
            ),
            (
                "Tell Sam that my website is example dot com.",
                "Tell Sam that my website is example.com.",
            ),
            (
                "message Sam that the address is example dot com",
                "message Sam that the address is example.com",
            ),
            (
                "write that our site is example dot com",
                "write that our site is example.com",
            ),
            (
                "write to Sam check example dot com",
                "write to Sam check example.com",
            ),
            (
                "tell Sam to check example dot com",
                "tell Sam to check example.com",
            ),
            (
                "tell Sam to visit example dot com",
                "tell Sam to visit example.com",
            ),
            (
                "tell Sam that example dot com is down",
                "tell Sam that example.com is down",
            ),
            ("send example dot com to Sam", "send example.com to Sam"),
            ("send example dot in to Sam", "send example.in to Sam"),
            (
                "send Sam the link example dot com",
                "send Sam the link example.com",
            ),
            (
                "Send Sam an email, the site is example dot com.",
                "Send Sam an email, the site is example.com.",
            ),
            (
                "reply that it is on example dot com",
                "reply that it is on example.com",
            ),
            ("type www example dot com", "type www.example.com"),
            (
                "tell Sam we use www example dot com",
                "tell Sam we use www.example.com",
            ),
        ]);
        stays(&[
            "send sam example dot com",
            "tell Sam the party is tonight example dot com",
            "tell Sam my website is open field dot com",
            "tell Sam my site is check example dot com",
            "tell Sam open field dot com",
            "tell Sam to open field dot com",
            "tell Sam welcome to open field dot com",
            "tell Sam we meet on monday example dot com",
            "tell Sam I bought it from made in example dot com",
            "write my blog is sam example dot com",
            "write hello dot open example dot com",
            "write hello dot sam example dot com",
            "type open field dot com",
        ]);
    }

    #[test]
    fn at_the_rate_is_a_mail_address() {
        // Written out, the check for private details would stop them.
        let rows = [
            (
                "send a mail to sam at the rate example dot com",
                "send a mail to sam(at)example.com",
            ),
            (
                "mail to sam at the rate example dot co dot in",
                "mail to sam(at)example.co.in",
            ),
            (
                "my email is sam dot lee at the rate example dot com.",
                "my email is sam.lee(at)example.com.",
            ),
            (
                "type sam underscore lee at the rate of example dot com",
                "type sam_lee(at)example.com",
            ),
            (
                "add sam at the rate example dot in to the invite",
                "add sam(at)example.in to the invite",
            ),
            ("sam at sign example dot com", "sam(at)example.com"),
            (
                "mail Sam at symbol open field dot com",
                "mail sam(at)openfield.com",
            ),
            // Nobody knows whether the name before belongs to it.
            (
                "send a mail to sam miller at the rate example dot com",
                "send a mail to sam miller at the rate example.com",
            ),
            (
                "look at sam at example dot com",
                "look at sam at example.com",
            ),
        ];
        for (said, wanted) in rows {
            becomes(&[(said, &wanted.replace("(at)", "@"))]);
        }
        stays(&[
            "Sell it at the rate of 5 rupees",
            "the interest is at the rate",
        ]);
        let written = written("open sam at the rate example dot com");
        assert_eq!(understand(&written, &[]), Meaning::Unknown, "{written}");
    }

    #[test]
    fn an_address_ends_at_its_ending() {
        for between in [
            "",
            "no ",
            "sorry ",
            "no wait ",
            "no wait open ",
            "or ",
            "and also ",
            "then ",
            "I mean ",
            "after that ",
            "comma ",
            "actually ",
        ] {
            for ending in ["com", "org"] {
                let spoken = format!("open example dot {ending} {between}sample dot com");
                let expected = format!("open example.{ending} {between}sample.com");
                assert_eq!(written(&spoken), expected);
                assert_eq!(understand(&expected, &[]), Meaning::Unknown, "{expected}");
            }
        }
        becomes(&[
            ("open example dot co dot in", "open example.co.in"),
            ("open news dot example dot org", "open news.example.org"),
            ("open docs dot open field dot in", "open docs.openfield.in"),
            ("open example dot com dot in", "open example.com.in"),
            (
                "open example dot in or sample dot com",
                "open example.in or sample.com",
            ),
            (
                "open example dot in sample dot com",
                "open example.in sample.com",
            ),
            (
                "open example dot in sorry sample dot com",
                "open example.in sorry sample.com",
            ),
            (
                "Open example dot com, no, sample dot com.",
                "Open example.com, no, sample.com.",
            ),
            // The second name may be a longer one.
            (
                "open example dot com and daily sample dot com",
                "open example.com and daily sample dot com",
            ),
        ]);
        // One long name, or two pages.
        stays(&["open docs dot ai example dot com"]);
    }

    #[test]
    fn dashes_and_letters_one_by_one() {
        becomes(&[
            ("open www example dot com", "open www.example.com"),
            ("Open WWW example dot in", "Open www.example.in"),
            ("open w w w example dot com", "open www.example.com"),
            ("open w w w dot example dot com", "open www.example.com"),
            ("open triple w dot example dot com", "open www.example.com"),
            ("open triple w example dot com", "open www.example.com"),
            (
                "open https www dot example dot com",
                "open https://www.example.com",
            ),
            (
                "open https colon slash slash example dot com",
                "open https://example.com",
            ),
            ("open my dash example dot com", "open my-example.com"),
            ("open my hyphen example dot com", "open my-example.com"),
            ("open my minus example dot com", "open my-example.com"),
            (
                "send my dash example dot com to Sam",
                "send my-example.com to Sam",
            ),
            ("open hyphen dot com", "open hyphen.com"),
            ("open example dash dot com", "open exampledash.com"),
            ("open a b c dot com", "open abc.com"),
            ("open a b dot in", "open ab.in"),
            ("open O A K S dot com", "open oaks.com"),
            ("open e x a m p l e dot com", "open example.com"),
            (
                "send e x a m p l e dot com to Sam",
                "send example.com to Sam",
            ),
            ("open s a m example dot com", "open samexample.com"),
            ("open 1 2 3 dot com", "open 123.com"),
            ("open example dot c o dot i n", "open example.co.in"),
        ]);
        stays(&[
            "open a example dot com",
            "open my underscore example dot com",
        ]);
    }

    #[test]
    fn a_name_that_was_cut_in_two_is_put_together_after_a_second_verb() {
        becomes(&[
            ("visit open field.in", "visit openfield.in"),
            ("Visit Open Field.in.", "Visit openfield.in."),
            ("open open field.com please", "open openfield.com please"),
            (
                "can you go to load example.org",
                "can you go to loadexample.org",
            ),
        ]);
        stays(&[
            "open field.in",
            "visit new field.in",
            "tell Sam to visit open field.in",
            "I want to visit, open field.in",
            "is it open field.in",
        ]);
    }

    #[test]
    fn an_ending_that_is_a_word_counts_after_a_verb_that_opens() {
        const AFTER: &str = "please, now, again, quickly, website, page, thanks, scroll down, click login, search shoes, \
            from chrome, for me, and scroll down, once more";
        for after in AFTER.split(", ") {
            let spoken = format!("open example dot in {after}");
            assert_eq!(written(&spoken), format!("open example.in {after}"));
        }
        becomes(&[
            ("example dot in ko kholo", "example.in ko kholo"),
            ("example dot in open kar do", "example.in open kar do"),
            ("example dot in par jao", "example.in par jao"),
            ("example dot in पर जाओ", "example.in पर जाओ"),
            ("example dot in kholo", "example.in kholo"),
            ("Example dot in open.", "example.in open."),
            ("go to example dot me please", "go to example.me please"),
            ("open example dot shop please", "open example.shop please"),
            (
                "open example dot it scroll down",
                "open example.it scroll down",
            ),
            (
                "search shoes on example dot in",
                "search shoes on example.in",
            ),
            (
                "my site is example dot in and I like it",
                "my site is example.in and I like it",
            ),
        ]);
    }

    #[test]
    fn a_dot_on_the_screen_stays_one() {
        stays(&[
            "Draw a red dot on the nose",
            "Draw a red dot in",
            "Draw a red dot in and a line",
            "Draw a red dot in blue",
            "Click the red dot on the left",
            "Click the blue dot by the name",
            "Click the red dot in the corner",
            "Click red dot in",
            "Draw a red dot or a blue one",
            "Draw a red dot of the same size",
            "Draw a red dot up here",
            "Draw a red dot an inch wide",
            "Draw a red dot he said",
            "Click the red dot one more time",
            "Click the red dot we saw",
            "Click the red dot if it is there",
            "Put a big dot on the map",
            "Draw a red dot to the left",
            "Draw a red dot at the top",
            "Go to the red dot in the corner",
            "Go to red dot in the corner",
            "Zoom in on the dot in the middle",
            "Connect the red dot to the blue dot",
            "Connect the first dot with the second dot in the corner",
            "draw dot to dot",
            "Search for polka dot design",
            "search polka dot art",
            "Open the polka dot shop",
            "Open polka dot shop",
            "Open green dot shop",
            "Type hello dot dot dot",
            "Write hello dot how are you dot",
            "Write hello dot so I am fine",
            "write hello dot I am fine dot",
            "meet at 10 dot 30 am",
            "Open report 2 dot 1",
        ]);
    }

    #[test]
    fn in_hindi_and_tamil_the_verb_comes_last() {
        const LEADS: &str = "konjam, ippo, seri, enakku, nee, bhai, zara, ek baar, ab, aur, haan, nahi nahi, arre, please, okay, \
            chrome la, chrome-la, chrome mein, naya tab mein, कृपया, எனக்கு, கொஞ்சம், Chrome में";
        for before in LEADS.split(", ") {
            for after in [
                "open pannu",
                "kholo",
                "ko kholo",
                "open kar do",
                "திற",
                "खोलो",
            ] {
                let spoken = format!("{before} example dot com {after}");
                assert_eq!(written(&spoken), format!("{before} example.com {after}"));
            }
        }
        becomes(&[
            (
                "chrome la open field dot in open pannu",
                "chrome la openfield.in open pannu",
            ),
            (
                "எனக்கு open field dot in open பண்ணு",
                "எனக்கு openfield.in open பண்ணு",
            ),
        ]);
        // The first word may be one that nobody here knows.
        stays(&[
            "anbe example dot com open pannu",
            "open example dot com open pannu",
            "konjam open field dot in open pannu",
        ]);
    }
}
