//! What the sites of a task know already. An address can tell a site something in its path too, so whatever is new in one counts.

use crate::address::Address;
use crate::screen::{Look, Role};
use std::collections::HashSet;
use url::form_urlencoded;

/// By host, and in words in lower case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Visited {
    /// The names of links that stood on a page there.
    links: HashSet<(String, Vec<String>)>,
    /// The parts of addresses that the browser showed or that the person said yes to.
    parts: HashSet<(String, Vec<String>)>,
    /// What addresses told a site without a question, since the last yes.
    guessed: HashSet<(String, String)>,
}

/// More are only seen in a very long task. Then it begins anew, and may ask once more.
const MOST: usize = 2_000;
/// Longer ones are no names.
const LONGEST_LINK: usize = 25;

/// How much an address may say by itself, and all of them together.
struct Limit {
    words: usize,
    digits: usize,
}
const ONE: Limit = Limit {
    words: 2,
    digits: 3,
};
const ALL: Limit = Limit {
    words: 8,
    digits: 8,
};
/// In bytes, because in some languages few letters say a lot.
const LONGEST_WORD: usize = 15;

/// Parts of addresses that nearly every site has.
const COMMON: &str = "\
    www index home html htm php aspx jsp en us uk gb de fr es it pt nl in news blog blogs article articles post posts story \
    stories press events event about contact help support faq faqs docs doc documentation guide guides manual reference api \
    learn tutorial tutorials getting started start overview account accounts profile user users me my settings preferences \
    dashboard login signin signup register logout order orders cart basket checkout wishlist invoices invoice billing payments \
    shop store product products item items category categories collection collections sale new search results all list page \
    pages tag tags topic topics archive latest popular download downloads pricing plans features careers jobs team privacy \
    terms legal policy policies cookies security status inbox messages mail notifications calendar tasks projects project \
    issues pull requests releases wiki files file photos images videos video music books maps web app apps mobile desktop \
    the a an and of to for on with how what";

impl Visited {
    /// Whenever a page was read.
    pub(crate) fn see(&mut self, look: &Look) {
        let address = look
            .window
            .as_ref()
            .and_then(|window| window.address.as_ref());
        let address = address.and_then(|address| Address::read(address.as_ref().ok()?)?.ok());
        let Some(address) = address else {
            return;
        };
        self.knows_now(&address);
        if self.links.len() > MOST {
            self.links.clear();
        }
        for link in look
            .controls
            .iter()
            .filter(|control| control.role == Role::Link)
        {
            let words = words(&link.name);
            if (1..=LONGEST_LINK).contains(&words.len()) {
                self.links.insert((address.host().into(), words));
            }
        }
    }

    /// Directly before an address is opened. `agreed` if the person saw it and said yes.
    pub(super) fn opens(&mut self, address: &Address, agreed: bool, named: impl Fn(&str) -> bool) {
        let host = address.host();
        if agreed {
            self.guessed.retain(|(site, _)| site != host);
            self.knows_now(address);
        } else {
            let new = self.news(address, named).unwrap_or_default();
            self.guessed
                .extend(new.into_iter().map(|word| (host.into(), word)));
        }
    }

    fn knows_now(&mut self, address: &Address) {
        if self.parts.len() > MOST {
            self.parts.clear();
        }
        let parts = parts(address).map(|part| (address.host().to_owned(), words(&part)));
        self.parts.extend(parts);
    }

    /// Whether the address says more to its site than any ordinary one. `named` finds a part in the words of the person.
    pub(super) fn tells(&self, address: &Address, named: impl Fn(&str) -> bool) -> bool {
        let Some(new) = self.news(address, named) else {
            return true;
        };
        let before = self
            .guessed
            .iter()
            .filter(|(site, _)| site == address.host());
        let all: HashSet<_> = before.map(|(_, word)| word).chain(&new).collect();
        let digits = |word: &String| word.chars().filter(|c| c.is_numeric()).count();
        let is_over = |limit: Limit, words: usize, digits: usize| {
            words > limit.words || digits > limit.digits
        };
        new.iter().any(|word| word.len() > LONGEST_WORD)
            || is_over(ONE, new.len(), new.iter().map(digits).sum())
            || is_over(ALL, all.len(), all.iter().map(|word| digits(word)).sum())
    }

    /// The words that neither the site nor the person has said before. Nothing if a part has no words at all.
    fn news(&self, address: &Address, named: impl Fn(&str) -> bool) -> Option<Vec<String>> {
        let host = address.host();
        let mut new = Vec::new();
        for part in parts(address) {
            let words = words(&part);
            if words.is_empty() {
                return None;
            }
            let known = (host.to_owned(), words.clone());
            let mut links = self.links.iter().filter(|(site, _)| site == host);
            let is_known = self.parts.contains(&known)
                || links.any(|(_, link)| is_in_order(&words, link))
                || named(&part);
            if !is_known {
                new.extend(words);
            }
        }
        let new = without_dates(new).into_iter();
        let is_common = |word: &String| COMMON.split_whitespace().any(|known| known == word);
        let mut new: Vec<_> = new.filter(|word| !is_common(word)).collect();
        new.sort();
        new.dedup();
        Some(new)
    }
}

/// The port, if it is a special one, and every part of the path, as the site will read them.
fn parts(address: &Address) -> impl Iterator<Item = String> {
    let rest = address.as_str().split_once("://").map(|(_, rest)| rest);
    let (site, path) = rest
        .and_then(|rest| rest.split_once('/'))
        .unwrap_or_default();
    let port = site.rsplit_once(':').map(|(_, port)| port);
    let port = port.filter(|port| port.chars().all(|c| c.is_ascii_digit()));
    let parts = port.into_iter().chain(path.split('/'));
    parts.filter(|part| !part.is_empty()).map(|part| {
        let read = form_urlencoded::parse(part.as_bytes());
        read.map(|(name, value)| format!("{name} {value} "))
            .collect()
    })
}

fn words(text: &str) -> Vec<String> {
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.flat_map(super::names::humps);
    words
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// "How to prune roses" in the link "How to prune your roses in spring"
fn is_in_order(words: &[String], link: &[String]) -> bool {
    let mut link = link.iter();
    words.iter().all(|word| link.any(|next| next == word))
}

/// Without one date, such as "2026/12/28".
fn without_dates(words: Vec<String>) -> Vec<String> {
    let number = |word: &String| word.parse::<u32>().ok().filter(|_| word.len() < 5);
    let is_year = |word: &String| number(word).is_some_and(|year| (1990..2050).contains(&year));
    let is_day = |word: &String| number(word).is_some_and(|day| (1..32).contains(&day));
    let Some(at) = words.iter().position(is_year) else {
        return words;
    };
    let days = words[at + 1..]
        .iter()
        .take(2)
        .take_while(|word| is_day(word))
        .count();
    let mut words = words;
    words.drain(at..=at + days);
    words
}
