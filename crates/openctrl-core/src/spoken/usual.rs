//! Sites that a person says often. Whoever listens does not know their names and writes what sounds like them, and that can be the
//! site of a stranger.

use super::site::{AFTER, OPENING, PAGES, TELLING, WHICH};
use super::{PLEASE, without_mark};
use crate::address::is_site_ending;
use std::ops::Range;

/// The most words of one name, with every "dot".
const MOST: usize = 8;
/// All costs are in tenths of a letter. Of two sites that are less apart than that, nobody knows which one is meant.
const CLOSE: u32 = 5;
/// For a long name.
const MOST_APART: u32 = 18;

/// The words, with these sites as they are written. Everything else stays as it was said.
pub fn with_usual_sites(words: &str, sites: &[String]) -> String {
    let sites: Vec<_> = sites.iter().filter_map(|it| Usual::of(it)).collect();
    let plain: Vec<_> = words.split_whitespace().collect();
    let said: Vec<_> = plain.iter().map(|it| Said::of(it)).collect();
    // What comes after that may be meant for somebody else.
    let tells = said.iter().position(|it| it.is(&TELLING));
    let mut found = Vec::new();
    for start in 0..tells.unwrap_or(said.len()) {
        for end in start + 1..=said.len().min(start + MOST) {
            if let Some((cost, site)) = nearest(&said, start..end, &sites) {
                // If the name is there without the verb, the verb is one.
                let cost = cost + u32::from(took_the_verb(&said, start));
                found.push((cost, start, end, site));
            }
        }
    }
    if found.is_empty() {
        return words.into();
    }
    found.sort_by_key(|it| (it.0, it.1));
    let mut chosen: Vec<(Range<usize>, String)> = Vec::new();
    for (_, start, end, site) in found {
        if chosen
            .iter()
            .any(|(it, _)| start < it.end && it.start < end)
        {
            continue;
        }
        let mark = without_mark(plain[end - 1]).1;
        let verb = took_the_verb(&said, start).then(|| format!("{} ", plain[start]));
        let text = verb.unwrap_or_default() + &site.host + mark;
        chosen.push((start..end, text));
    }
    chosen.sort_by_key(|it| it.0.start);
    let (mut all, mut rest) = (Vec::<&str>::new(), 0);
    for (range, text) in &chosen {
        all.extend(&plain[rest..range.start]);
        all.push(text);
        rest = range.end;
    }
    all.extend(&plain[rest..]);
    all.join(" ")
}

struct Usual {
    host: String,
    /// How it sounds without its ending.
    name: Vec<char>,
    ending: String,
}

impl Usual {
    fn of(host: &str) -> Option<Usual> {
        let host = host.trim().to_lowercase();
        let (name, ending) = host.rsplit_once('.')?;
        // Nobody says it, and nobody needs it in between.
        let name = sound(name.trim_start_matches("www."));
        let ending = ending.to_string();
        (name.len() >= 4).then_some(Usual { host, name, ending })
    }
}

/// A word as it was heard.
struct Said {
    key: String,
    /// What is between the dots, with an empty one where a dot begins or ends it. Nothing if this cannot be in a name.
    parts: Vec<String>,
    /// A sign after it ends the name.
    ends: bool,
}

impl Said {
    fn of(word: &str) -> Said {
        let (word, mark) = without_mark(word);
        let key = word.to_lowercase();
        // What writes whole sentences takes a dot for the end of one.
        let with_dot = if mark == "." {
            format!("{key}.")
        } else {
            key.clone()
        };
        let dotted = if key == "dot" { "." } else { &with_dot };
        let fits = |c: char| c.is_alphanumeric() || "-.'\u{2019}".contains(c);
        let parts = match dotted.chars().all(fits) {
            true => dotted.split('.').map(Into::into).collect(),
            false => Vec::new(),
        };
        let ends = !mark.is_empty() && mark != ".";
        Said { key, parts, ends }
    }

    fn is(&self, of: &[&str]) -> bool {
        of.contains(&self.key.as_str())
    }
}

/// The site that these words are meant for.
fn nearest<'a>(said: &[Said], name: Range<usize>, all: &'a [Usual]) -> Option<(u32, &'a Usual)> {
    let words = &said[name.clone()];
    let (first, last) = (words.first()?, words.last()?);
    let is_one = words.iter().all(|it| !it.parts.is_empty())
        && !words[..words.len() - 1].iter().any(|it| it.ends)
        && !first.is(&WHICH)
        && !first.is(&PAGES)
        && !last.is(&PAGES);
    if !is_one {
        return None;
    }
    let mut parts = vec![String::new()];
    for word in words {
        parts.last_mut()?.push_str(&word.parts[0]);
        parts.extend_from_slice(&word.parts[1..]);
    }
    if last.key != "dot" && parts.len() > 1 && parts.last()?.is_empty() {
        parts.pop(); // the end of the sentence
    }
    if parts.first()?.is_empty() || parts.last()?.is_empty() {
        return None;
    }
    let without_ending = said_as_a_page(said, name);
    let costs = all.iter().filter_map(|site| {
        let cost = cost(&parts, site, without_ending)?;
        Some((cost, site))
    });
    let mut costs: Vec<_> = costs.collect();
    costs.sort_by_key(|it| it.0);
    let best = costs.first()?;
    let is_clear = best.0 == 0 || costs.get(1).is_none_or(|it| it.0 >= best.0 + CLOSE);
    is_clear.then_some((best.0, best.1))
}

/// How far they are apart, if that is not too much. `without_ending` is what a name may be apart that comes without one, in percent.
fn cost(parts: &[String], site: &Usual, without_ending: Option<u32>) -> Option<u32> {
    let far = |parts: &[String], percent: u32| {
        let cost = distance(&sound(&parts.concat()), &site.name);
        let most = (site.name.len() as u32 * percent / 10).min(MOST_APART);
        (cost <= most).then_some(cost)
    };
    let (ending, name) = parts.split_last()?;
    if !name.is_empty() {
        if *ending == site.ending {
            return far(name, 20);
        }
        // The same name with another ending is another site.
        if is_site_ending(ending) {
            return None;
        }
        let apart = distance(&sound(ending), &sound(&site.ending));
        if apart <= 6 {
            return Some(far(name, 20)? + apart);
        }
    }
    let percent = without_ending.filter(|_| site.name.len() >= 5)?;
    far(parts, percent)
}

/// Whether the person means a page, and how sure that is. An app can have such a name as well.
fn said_as_a_page(said: &[Said], name: Range<usize>) -> Option<u32> {
    let (before, last) = (&said[..name.start], &said[name.end - 1]);
    let next = said.get(name.end).filter(|_| !last.ends);
    if next.is_some_and(|it| it.is(&PAGES)) {
        return Some(20);
    }
    if next.is_some_and(|it| !it.is(&AFTER)) {
        return None;
    }
    if before.last().is_some_and(|it| it.is(&PAGES)) {
        return Some(20);
    }
    let ends_with = |verb: &&&[&str]| {
        let words = before.iter().rev().zip(verb.iter().rev());
        verb.len() <= before.len() && words.fold(true, |all, (it, verb)| all && it.is(&[verb]))
    };
    let verb = OPENING.iter().filter(ends_with).max_by_key(|it| it.len());
    match verb.map(|it| it[0]) {
        Some("go" | "visit" | "visiting" | "navigate" | "browse") => Some(20),
        Some(_) => Some(10),
        None => took_the_verb(said, name.start).then_some(5),
    }
}

/// "Open openexample" is heard as "open example".
fn took_the_verb(said: &[Said], start: usize) -> bool {
    let polite = |it: &Said| it.is(&PLEASE) || it.is(&["can", "could", "you"]);
    said[start].is(&["open"]) && said[..start].iter().all(polite)
}

/// Letters that stand for sounds, so that what is written differently and sounds the same is the same.
fn sound(text: &str) -> Vec<char> {
    const DIGITS: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    const SAME: [(&str, &str); 14] = [
        ("tch", "C"),
        ("sch", "S"),
        ("ch", "C"),
        ("sh", "S"),
        ("ph", "f"),
        ("gh", "g"),
        ("th", "t"),
        ("wh", "v"),
        ("ck", "k"),
        ("qu", "kv"),
        ("ce", "se"),
        ("ci", "si"),
        ("x", "ks"),
        ("ee", "i"),
    ];
    let letters = text.chars().filter(|it| it.is_alphanumeric());
    let mut text = String::new();
    for letter in letters {
        match letter.to_digit(10) {
            Some(digit) => text += DIGITS[digit as usize],
            None => text.push(letter),
        }
    }
    for (written, same) in SAME {
        text = text.replace(written, same);
    }
    let mut sounds: Vec<char> = text
        .chars()
        .map(|it| match it {
            'c' | 'q' => 'k',
            'z' => 's',
            'w' => 'v',
            'y' => 'i',
            other => other,
        })
        .collect();
    sounds.dedup();
    if sounds.len() > 2 && sounds.last() == Some(&'e') {
        sounds.pop(); // nobody hears it
    }
    sounds
}

/// What it takes to make one of the other.
fn distance(one: &[char], other: &[char]) -> u32 {
    let mut row: Vec<u32> = vec![0];
    for sound in other {
        row.push(row[row.len() - 1] + missing(*sound));
    }
    for from in one {
        let mut next = vec![row[0] + missing(*from)];
        for (at, to) in other.iter().enumerate() {
            let changed = row[at] + instead(*from, *to);
            let left_out = row[at + 1] + missing(*from);
            next.push(changed.min(left_out).min(next[at] + missing(*to)));
        }
        row = next;
    }
    row[other.len()]
}

/// How far apart a name and what was heard are in tenths of a letter, if that is not too much.
pub(crate) fn sounds_like(heard: &str, name: &str) -> Option<u32> {
    let name = sound(&name.to_lowercase());
    let apart = distance(&sound(&heard.to_lowercase()), &name);
    (apart <= name.len() as u32 * 2).then_some(apart)
}

const VOWELS: &str = "aeiou";

fn missing(sound: char) -> u32 {
    match sound {
        'h' => 3,
        _ if VOWELS.contains(sound) => 5,
        _ => 8,
    }
}

fn instead(one: char, other: char) -> u32 {
    const ALIKE: [&str; 8] = ["bp", "dt", "gk", "bvf", "sSCj", "gj", "mn", "lr"];
    let both = |of: &str| of.contains(one) && of.contains(other);
    match () {
        _ if one == other => 0,
        _ if both(VOWELS) => 3,
        _ if ALIKE.iter().any(|it| both(it)) => 4,
        _ => 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITES: [&str; 3] = ["openkettle.in", "draw.greenladder.org", "web3-garden.co.in"];

    fn heard(words: &str) -> String {
        with_usual_sites(words, &SITES.map(String::from))
    }

    fn all(cases: &[(&str, &str)]) {
        for (said, meant) in cases {
            assert_eq!(heard(said), *meant, "{said}");
        }
    }

    #[test]
    fn a_name_that_sounds_like_a_usual_site_is_that_site() {
        all(&[
            ("go to open cattle dot in", "go to openkettle.in"),
            ("go to open kettle.in", "go to openkettle.in"),
            ("Visit Open Cattle.in", "Visit openkettle.in"),
            (
                "please visit opencattle.in now",
                "please visit openkettle.in now",
            ),
            (
                "open the site open ketel dot inn",
                "open the site openkettle.in",
            ),
            (
                "go to draw dot green ladder dot org",
                "go to draw.greenladder.org",
            ),
            (
                "open draw dot grin laddar dot org",
                "open draw.greenladder.org",
            ),
            (
                "go to web three garden dot co dot in",
                "go to web3-garden.co.in",
            ),
            (
                "Open draw. Green ladder. Org.",
                "Open draw.greenladder.org.",
            ),
        ]);
    }

    /// Most people leave out the ending.
    #[test]
    fn the_ending_does_not_have_to_be_said() {
        all(&[
            (
                "Can you open the browser and go to the website Open Kettl",
                "Can you open the browser and go to the website openkettle.in",
            ),
            (
                "go to the open cattle website and take a screenshot",
                "go to the openkettle.in website and take a screenshot",
            ),
            ("visit openkettle", "visit openkettle.in"),
            (
                "go to draw green ladder, then scroll down",
                "go to draw.greenladder.org, then scroll down",
            ),
            ("OpenKettle website போ", "openkettle.in website போ"),
        ]);
    }

    /// "Open openkettle" loses one of the two.
    #[test]
    fn the_verb_can_be_the_beginning_of_the_name() {
        all(&[
            ("open kettle dot in", "open openkettle.in"),
            ("Please open cattle dot in", "Please open openkettle.in"),
            ("open open kettle dot in", "open openkettle.in"),
            ("open kettle", "open openkettle.in"),
            (
                "search on open kettle dot in for tea",
                "search on openkettle.in for tea",
            ),
        ]);
        let both = ["kettle.in", "openkettle.in"].map(String::from);
        assert_eq!(
            with_usual_sites("open kettle dot in", &both),
            "open kettle.in"
        );
        assert_eq!(
            with_usual_sites("visit open kettle dot in", &both),
            "visit openkettle.in"
        );
    }

    #[test]
    fn everything_else_stays_as_it_was_said() {
        for said in [
            "",
            "open the calculator",
            "go to open kettle dot com",
            "go to green cattle dot in",
            "go to the green ladder",
            "open the kettle",
            "put the kettle on and open the window",
            "go to example.in",
            concat!("write to sam", "@openkettle.in"),
            "go to https://opencattle.in/tea",
            "tell Sam to visit open cattle dot in",
            "type open cattle dot in",
            "is the kettle open",
            "go to open, cattle dot in",
        ] {
            assert_eq!(heard(said), said);
        }
        assert_eq!(
            with_usual_sites("go to open cattle dot in", &[]),
            "go to open cattle dot in"
        );
    }

    #[test]
    fn of_two_that_sound_alike_the_nearer_one_is_meant_and_otherwise_none() {
        let two = ["openkettle.in", "openkittle.in"].map(String::from);
        let go = |name: &str| with_usual_sites(&format!("go to {name} dot in"), &two);
        assert_eq!(go("open kettle"), "go to openkettle.in");
        assert_eq!(go("open kittle"), "go to openkittle.in");
        assert_eq!(go("open cattle"), "go to open cattle dot in");
    }
}
