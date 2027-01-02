//! What a typed command means, as far as that is certain without any AI. In English, and a few commands also in Indian
//! languages.

use crate::action::Dial;
use crate::address::{Address, Refused};
use crate::album::{self, Find};
use crate::everyday;
use crate::film::{self, Record};
use crate::indian;
use crate::local::{self, Local, Playing};
use crate::spoken::plain_words;
use crate::sum::{self, Sum};
use crate::taking::{self, Take};
use crate::touch::{self, Touch};
use crate::wish::Wish;
use std::path::PathBuf;

/// An app on this computer, with the name that the person sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Meaning {
    Open(App),
    /// Something with the computer itself or with an app, without opening one.
    Do(Local),
    /// Something in the window in front. Whether it is there shows only when it is done.
    Touch(Touch),
    Visit(Address),
    /// The words fit more than one app. The person chooses.
    Several(Vec<App>),
    Refused(Refused),
    /// A picture of the screen, for the editor, the clipboard or a file. "Take a screenshot" stays a [`Local`]
    /// command and is saved at once.
    Take(Take),
    /// Something with the pictures that openctrl has taken, such as "show my last pictures".
    Find(Find),
    /// A video of the screen with its sound, or only sound.
    Record(Record),
    /// "8+3+7+6" and "what is 18 percent of 2,450". Whoever carries it out tells what comes out.
    Sum(Sum),
    Unknown,
}

/// What was said, whatever the language. A translation is not always as short as the words themselves.
pub fn meant(wish: &Wish, apps: &[App]) -> Meaning {
    match understand(wish.in_english(), apps) {
        // "Mail close karo na" can be an order as they wrote it, and the translation knows that it says not to do it.
        Meaning::Unknown if wish.english.as_deref().is_some_and(is_no_order) => Meaning::Unknown,
        Meaning::Unknown if wish.english.is_some() => understand(&wish.words, apps),
        // These are not the words of the person, and only the AI can write them in the right language.
        Meaning::Touch(Touch::Type(..) | Touch::Edit(..)) if wish.translated_from.is_some() => {
            Meaning::Unknown
        }
        // Whoever dictates in Tamil does not want to read it in English.
        Meaning::Touch(Touch::Type(..) | Touch::Edit(..)) if wish.english.is_some() => {
            match understand(&wish.words, apps) {
                Meaning::Touch(touch) => Meaning::Touch(touch),
                _ => Meaning::Unknown,
            }
        }
        // A translation can get a number wrong, so their own words count if they can be read.
        Meaning::Sum(sum) if wish.english.is_some() => match understand(&wish.words, apps) {
            own @ Meaning::Sum(_) => own,
            _ => Meaning::Sum(sum),
        },
        meaning => meaning,
    }
}

/// "Don't close this" and "can I close this?".
fn is_no_order(english: &str) -> bool {
    let words = plain_words(&bare(english));
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    matches!(words[..], ["dont" | "never", ..] | ["do", "not", ..]) || asks_whether(&words)
}

/// "Open the browser". The core does not know which one the person has chosen. Not if an app has this very name.
pub fn asks_for_the_browser(wish: &Wish, apps: &[App]) -> bool {
    let is_it = |text: &str| {
        let text = bare(text);
        let (named, words) = split(&text, &OPENING);
        let words: Vec<_> = words.iter().map(|word| word.to_lowercase()).collect();
        let is_article = |word: &&String| !ARTICLES.contains(&word.as_str());
        let name: Vec<_> = words
            .iter()
            .filter(is_article)
            .map(String::as_str)
            .collect();
        named && is_the_browser(&name.join(" "), apps)
    };
    is_it(wish.in_english())
}

/// "Open the calculator", whatever that is. Only the app knows which ones are installed.
pub(crate) fn opens_something(text: &str) -> bool {
    let is_order = |text: &str| {
        let text = bare(text);
        let (named, words) = split(&text, &OPENING);
        let it = plain_words(&words.join(" "));
        named
            && !matches!(&it[..], [] | [_] if it.iter().all(|it| ["it", "this", "that", "again"].contains(&it.as_str())))
    };
    is_order(text) || indian::in_english(text).is_some_and(|text| is_order(&text))
}

/// Whether it asks for something new from the screen: a picture, a screenshot that is saved at once, or a recording. What is said of "it"
/// behind that is about the new one.
pub(crate) fn takes_from_screen(text: &str) -> bool {
    let is_new = match without_everyday(text, &[]) {
        Meaning::Take(_) | Meaning::Record(_) => true,
        Meaning::Do(local) => matches!(
            local,
            Local::Photograph(_) | Local::Adjust(Dial::Screenshot)
        ),
        _ => false,
    };
    is_new || local::read_pictured(text).is_some()
}

/// Whether this name, without an article, is no app but the browser that the person has chosen.
pub fn is_the_browser(name: &str, apps: &[App]) -> bool {
    let words = plain_words(name);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_it = matches!(words[..], ["browser"] | ["web" | "internet", "browser"]);
    is_it && exactly(name, apps).is_none()
}

/// Only a command that matches completely counts. "Open my mail and reply to Sam" is for the AI.
///
/// Everyday words and sums come last, so that everything keeps the meaning that it had before them. See [`everyday`] and [`sum`].
pub fn understand(text: &str, apps: &[App]) -> Meaning {
    let known = |text: &str| {
        let meaning = without_everyday(text, apps);
        (meaning != Meaning::Unknown).then_some(meaning)
    };
    let sum = || {
        let plain = || (!goes_on(text)).then(|| sum::read(&bare(text)))?;
        sum::read(text).or_else(plain)
    };
    known(text)
        .or_else(|| everyday::read(text))
        .or_else(|| known(&everyday::as_meant(text)?))
        .or_else(|| sum().map(Meaning::Sum))
        .unwrap_or(Meaning::Unknown)
}

/// "And then 8 + 3" can be for the calculator that they have just opened, and "no, 12 + 30" corrects something. What that was knows
/// only the AI. Every other command says itself what it is about.
fn goes_on(text: &str) -> bool {
    let plain = bare(text);
    let first = plain.split_whitespace().next();
    let before = text
        .split_whitespace()
        .take_while(|word| Some(*word) != first);
    let mut before = before.flat_map(plain_words);
    before.any(|word| ["and", "then", "also", "no"].contains(&word.as_str()))
}

/// Recordings of the screen come after everything else here, because [`film::read`] knows nothing of the apps. So "start recording"
/// still opens the app that is called "Recording".
pub(crate) fn without_everyday(text: &str, apps: &[App]) -> Meaning {
    match without_recordings(text, apps) {
        Meaning::Unknown => film::read(text).map_or(Meaning::Unknown, Meaning::Record),
        meaning => meaning,
    }
}

/// What everything meant before recordings came. What is taken from the screen is first, because [`taking::read`] leaves alone what
/// has a meaning below. The pictures that there are come last, because their sentences have few words of their own.
fn without_recordings(text: &str, apps: &[App]) -> Meaning {
    if let Some(take) = taking::read(text) {
        return Meaning::Take(take);
    }
    match without_pictures(text, apps) {
        Meaning::Unknown => {
            let find = album::read(text).filter(|find| !find.only_here);
            find.map_or(Meaning::Unknown, Meaning::Find)
        }
        meaning => meaning,
    }
}

/// What everything meant before pictures of the screen came.
pub(crate) fn without_pictures(text: &str, apps: &[App]) -> Meaning {
    // "Scroll down करो".
    if let Some(local) = indian::without_do(text).and_then(|text| local::read(&text)) {
        return Meaning::Do(local);
    }
    let english = indian::in_english(text).map(with_the);
    let text = english.as_deref().unwrap_or(text);
    // In a text, the signs at the end are a part of it.
    if let Some(touch @ (Touch::Type(..) | Touch::Edit(..))) = touch::read(text) {
        return Meaning::Touch(touch);
    }
    // A question mark is none of the address before it.
    let text = text.trim_end_matches(|c: char| c.is_whitespace() || ".,!?;:\u{2026}".contains(c));
    match exact(text, apps) {
        Meaning::Unknown => exact(&bare(text), apps),
        meaning => meaning,
    }
}

fn exact(text: &str, apps: &[App]) -> Meaning {
    // An app can have this very name.
    let app = || exactly(&plain(&split(text, &OPENING).1), apps).cloned();
    if let Some(local) = local::read(text) {
        let app = matches!(local, Local::Open(_)).then(app).flatten();
        return app.map_or(Meaning::Do(local), Meaning::Open);
    }
    if let Some(touch) = touch::read(text) {
        let app = matches!(&touch, Touch::Keys(stroke, _) if stroke.opens_start()).then(app);
        return app.flatten().map_or(Meaning::Touch(touch), Meaning::Open);
    }
    if let Some(name) = local::read_pictured(text) {
        return match &called(&name, apps)[..] {
            [only] => Meaning::Do(Local::Photograph(Some(only.clone()))),
            _ => Meaning::Unknown,
        };
    }
    if let Some(playing) = about_the_song(text) {
        return Meaning::Do(Local::Playing(playing));
    }
    for (verbs, local) in [
        (&FORCING[..], Local::End as fn(App) -> Local),
        (&CLOSING, Local::Close),
    ] {
        if let (true, wanted) = split(text, verbs) {
            if kills_something(text, &wanted) {
                return Meaning::Unknown;
            }
            return match &named_so(&wanted, apps)[..] {
                [only] => Meaning::Do(local(only.clone())),
                _ => Meaning::Unknown,
            };
        }
    }
    let (named, wanted) = split(text, &OPENING);
    if wanted.is_empty() {
        return Meaning::Unknown;
    }
    let name = plain(&wanted);
    if let Some(app) = exactly(&name, apps).or_else(|| only_with_letters(&name, apps)) {
        return Meaning::Open(app.clone());
    }
    let is_said = |word: &&str| named && AROUND_PAGE.contains(&word.to_lowercase().as_str());
    let page: Vec<_> = wanted
        .iter()
        .copied()
        .filter(|word| !is_said(word))
        .collect();
    if let [address] = without_browser(&page)[..]
        && let Some(address) = Address::read(address)
    {
        return address.map_or_else(Meaning::Refused, Meaning::Visit);
    }
    if !named {
        return Meaning::Unknown;
    }
    let mut found = named_so(&wanted, apps);
    match found.len() {
        0 => Meaning::Unknown,
        1 => Meaning::Open(found.remove(0)),
        _ => Meaning::Several(found),
    }
}

/// "Close the music" is about what plays, as "stop the music" and "music off" are, also if there is an app with this name. They open
/// that one and quit it.
fn about_the_song(text: &str) -> Option<Playing> {
    let mut words = plain_words(text);
    words.retain(|word| !["the", "my", "this"].contains(&word.as_str()));
    let [verb, "music" | "song" | "songs" | "track"] =
        words.iter().map(String::as_str).collect::<Vec<_>>()[..]
    else {
        return None;
    };
    match verb {
        "close" => Some(Playing::Stops),
        "start" => Some(Playing::GoesOn),
        _ => None,
    }
}

/// "Kill the numbers" is said about what is on the screen. Only "kill the numbers app" means the app of that name.
fn kills_something(text: &str, wanted: &[&str]) -> bool {
    let is = |word: Option<&&str>, of: &[&str]| {
        word.is_some_and(|word| of.contains(&word.to_lowercase().as_str()))
    };
    split(text, &[&["kill"]]).0 && is(wanted.first(), &["the", "my"]) && !is(wanted.last(), &KINDS)
}

fn exactly<'a>(name: &str, apps: &'a [App]) -> Option<&'a App> {
    apps.iter().find(|app| {
        let app = app.name.to_lowercase();
        name == app || name.strip_suffix(".app") == Some(&app)
    })
}

/// What is open or shown in a window. Some apps have such a word in their name.
const THINGS: [&str; 14] = [
    "link",
    "file",
    "folder",
    "image",
    "picture",
    "video",
    "document",
    "attachment",
    "message",
    "email",
    "chat",
    "note",
    "tab",
    "page",
];

/// An app is called after many of these, such as "Photos". So "the photos" is the app, and "the photo" is one that they see.
const ONES: [&str; 7] = [
    "photo", "contact", "book", "map", "reminder", "shortcut", "team",
];

/// Words that stand in the name of many an app and mean no app by themselves, as in "go to page" and "open image".
const IN_MANY_NAMES: [&str; 14] = [
    "image",
    "time",
    "access",
    "store",
    "app",
    "apps",
    "page",
    "screenshots",
    "contact",
    "book",
    "map",
    "reminder",
    "shortcut",
    "team",
];

/// If the words point at something in the window, such as "the link": the word for it.
fn pointed_at(words: &[String]) -> Option<&str> {
    let points = |word: &&String| ["up", "the", "this", "that", "my"].contains(&word.as_str());
    let [pointing @ .., thing] = words else {
        return None;
    };
    // "My files" is what a person calls the app, and "the files" are in front of them.
    let is_mine = pointing.last().is_some_and(|word| word == "my");
    let one = thing.strip_suffix('s').filter(|_| !is_mine);
    let is_thing = THINGS.contains(&thing.as_str())
        || one.is_some_and(|it| THINGS.contains(&it))
        || ONES.contains(&thing.as_str());
    let is_pointed = pointing.last().is_some_and(|word| word != "up");
    (is_thing && is_pointed && pointing.iter().all(|word| points(&word))).then_some(thing)
}

/// Indian languages have no "the", so "link खोलो" can mean the one in the window as well.
fn with_the(command: String) -> String {
    let is_thing = |it: &str| {
        let it = it.to_lowercase();
        THINGS.contains(&it.as_str()) || ONES.contains(&it.as_str())
    };
    match command.rsplit_once(' ') {
        Some((verb @ ("open" | "close" | "go to"), thing)) if is_thing(thing) => {
            format!("{verb} the {thing}")
        }
        _ => command,
    }
}

/// The apps with the name in these words. "My calculator application" and "the app called calculator" say no more than the name.
fn named_so(words: &[&str], apps: &[App]) -> Vec<App> {
    let lower: Vec<_> = words.iter().map(|word| word.to_lowercase()).collect();
    if let Some(thing) = pointed_at(&lower) {
        return exactly(thing, apps).cloned().into_iter().collect();
    }
    let mut words = words;
    loop {
        let is_kind = |word: &str| KINDS.contains(&word) || CALLED.contains(&word);
        let is = |word: &str| ARTICLES.contains(&word) || is_kind(word);
        let lower: Vec<_> = words.iter().map(|word| word.to_lowercase()).collect();
        // "Open the app" says nothing about which one.
        if lower.iter().all(|word| is(word)) {
            return exactly(&lower.join(" "), apps)
                .cloned()
                .into_iter()
                .collect();
        }
        let found = called(&lower.join(" "), apps);
        words = match words {
            _ if !found.is_empty() => return found,
            [_, rest @ ..] if is(&lower[0]) => rest,
            // "A photo" is one of them, and not the app.
            [_, rest @ ..]
                if ["a", "an"].contains(&&*lower[0])
                    && lower.get(1).is_some_and(|it| is_kind(it)) =>
            {
                rest
            }
            [rest @ .., _] if KINDS.contains(&lower[rest.len()].as_str()) => rest,
            _ => return found,
        };
    }
}

/// Speech to text writes "sketch barn" for Sketchbarn, "tuneshed" for Tune Shed and "what's new" for Whatsnew.
fn letters(name: &str) -> String {
    let is_between = |c: char| c.is_whitespace() || ['\'', '\u{2019}', '-'].contains(&c);
    name.replace(is_between, "")
}

/// The app whose whole name has these letters, however they are parted, if it is the only one.
fn only_with_letters<'a>(name: &str, apps: &'a [App]) -> Option<&'a App> {
    let said = letters(name);
    let mut found = apps
        .iter()
        .filter(|app| letters(&app.name.to_lowercase()) == said);
    found.next().filter(|_| found.next().is_none())
}

/// Whether some words of this name, one after the other, have these letters. The letters begin and end where a word does.
fn has_letters(name: &str, said: &str) -> bool {
    let words: Vec<_> = name.split_whitespace().map(letters).collect();
    let mut from = 0..words.len();
    from.any(|from| (from + 1..=words.len()).any(|to| words[from..to].concat() == said))
}

/// Short forms that everybody uses for one thing only. Any other beginning of a name can be meant for something else.
const SHORT_FORMS: [(&str, &str); 2] = [("calc", "calculator"), ("prefs", "preferences")];

/// The app with this name, or else all that have these words in their name.
fn called(name: &str, apps: &[App]) -> Vec<App> {
    if let Some(app) = exactly(name, apps) {
        return vec![app.clone()];
    }
    let words: Vec<_> = name.split(' ').collect();
    let all = |is: &dyn Fn(&str) -> bool| -> Vec<App> {
        let is_it = |app: &&App| is(&app.name.to_lowercase());
        apps.iter().filter(is_it).cloned().collect()
    };
    let has = |app: &[&str], is: fn(&str, &str) -> bool| {
        let mut parts = app.windows(words.len());
        parts.any(|part| words.iter().zip(part).all(|(a, b)| is(a, b)))
    };
    let mut found = all(&|app| is_nearly(name, app));
    if found.is_empty() && IN_MANY_NAMES.contains(&name) {
        return found;
    }
    // Nobody says the year or the version in the middle of a name.
    for is_left_out in [|_: &str| false, is_version] {
        for is in [|a: &str, b: &str| a == b, is_nearly] {
            if found.is_empty() {
                found = all(&|app| {
                    let app = app.split_whitespace().filter(|word| !is_left_out(word));
                    has(&app.collect::<Vec<_>>(), is)
                });
            }
        }
    }
    if !found.is_empty() {
        return found;
    }
    // From here on the name is not as it is written. So it counts only if nothing else can be meant.
    let said = letters(name);
    found = all(&|app| has_letters(app, &said));
    let long = SHORT_FORMS.iter().find(|(short, _)| *short == name);
    if let (true, Some((_, long))) = (found.is_empty(), long) {
        found = called(long, apps);
    }
    if found.len() > 1 {
        found.clear();
    }
    found
}

/// "2027", "9.5", "v3" or "(x64)".
fn is_version(word: &str) -> bool {
    let number = word.trim_start_matches(['(', 'v', 'x']);
    number.starts_with(|c: char| c.is_ascii_digit())
}

/// "Photo" for "Photos" and "voice memo" for "VoiceMemos". People leave out the last "s", and so does the model that hears them.
fn is_nearly(said: &str, name: &str) -> bool {
    let (said, name) = (said.replace(' ', ""), name.replace(' ', ""));
    let is_one = |one: &str, all: &str| all.strip_suffix('s') == Some(one);
    // "New" is no News, "page" is no Pages, and who wants to see "the screenshots" does not want to take one.
    let is_other = ["new", "page", "screenshots"].contains(&said.as_str());
    said == name || !is_other && (is_one(&said, &name) || is_one(&name, &said))
}

/// Up to three apps that the person may be about to name, and whether their name begins with what was typed.
pub fn suggest<'a>(text: &str, apps: &'a [App]) -> Vec<(&'a App, bool)> {
    let (named, mut words) = split(text, &OPENING);
    if named && words.len() > 1 && ARTICLES.contains(&words[0].to_lowercase().as_str()) {
        words.remove(0);
    }
    if named && words.len() > 1 && KINDS.contains(&words[words.len() - 1].to_lowercase().as_str()) {
        words.pop();
    }
    let begun = plain(&words);
    if begun.is_empty() || OPENING.iter().any(|verb| verb.join(" ") == begun) {
        return Vec::new();
    }
    // The smaller the number, the better the match.
    let rank = |app: &App| {
        let name = app.name.to_lowercase();
        if name == begun {
            Some(0)
        } else if is_nearly(&begun, &name) {
            Some(1)
        } else if name.starts_with(&begun) {
            Some(2)
        } else {
            let inside = name.match_indices(' ');
            let mut later_words = inside.map(|(space, _)| &name[space + 1..]);
            later_words
                .any(|word| word.starts_with(&begun))
                .then_some(3)
        }
    };
    let mut found: Vec<_> = apps
        .iter()
        .filter_map(|app| Some((rank(app)?, app)))
        .collect();
    found.sort_by_key(|(rank, app)| (*rank, app.name.to_lowercase()));
    let found = found.into_iter().take(3);
    found.map(|(rank, app)| (app, rank < 3)).collect()
}

/// Words before the name of an app.
const ARTICLES: [&str; 3] = ["up", "the", "my"];
const KINDS: [&str; 3] = ["app", "application", "program"];
const CALLED: [&str; 2] = ["called", "named"];
/// Words around an address.
const AROUND_PAGE: [&str; 12] = [
    "the", "my", "a", "an", "this", "website", "site", "webpage", "page", "link", "called", "named",
];

const CLOSING: [&[&str]; 3] = [&["close"], &["quit"], &["exit"]];

const FORCING: [&[&str]; 4] = [
    &["force", "quit"],
    &["force", "close"],
    &["force", "stop"],
    &["kill"],
];

const OPENING: [&[&str]; 9] = [
    &["open"],
    &["opening"],
    &["bring", "up"],
    &["pull", "up"],
    &["start"],
    &["launch"],
    &["visit"],
    &["go", "to"],
    &["switch", "to"],
];

/// Whether the person said what to do, and the words that say with what. Those keep their capitals, because the path of an
/// address needs them.
fn split<'a>(text: &'a str, verbs: &[&[&str]]) -> (bool, Vec<&'a str>) {
    let text = text.trim().trim_end_matches(['.', '!']);
    let mut words: Vec<_> = text.split_whitespace().collect();
    if words
        .first()
        .is_some_and(|w| w.eq_ignore_ascii_case("please"))
    {
        words.remove(0);
    }
    // Some models set a comma after the verb if the person takes a breath there.
    let is =
        |verb: &str, word: &str| verb.eq_ignore_ascii_case(word.trim_end_matches([',', ':', '.']));
    let verb = verbs.iter().find(|verb| {
        words.len() > verb.len() && verb.iter().zip(&words).all(|(verb, word)| is(verb, word))
    });
    if let Some(verb) = verb {
        words.drain(..verb.len());
    }
    (verb.is_some(), words)
}

/// What people put before a command and behind it. It changes nothing about what they want.
const POLITE: [&[&str]; 48] = [
    &["please"],
    &["kindly"],
    &["hey"],
    &["hi"],
    &["hello"],
    &["ok"],
    &["okay"],
    &["now"],
    &["so"],
    &["just"],
    &["also"],
    &["and"],
    &["then"],
    &["yes"],
    &["no"],
    &["well"],
    &["um"],
    &["uh"],
    &["actually"],
    &["lets"],
    &["can", "you"],
    &["could", "you"],
    &["would", "you"],
    &["will", "you"],
    &["can", "we"],
    &["can", "i"],
    &["i", "want", "to"],
    &["i", "want", "you", "to"],
    &["i", "need", "to"],
    &["i", "need", "you", "to"],
    &["i", "would", "like", "to"],
    &["i", "would", "like", "you", "to"],
    &["id", "like", "to"],
    &["id", "like", "you", "to"],
    &["i", "wanna"],
    &["go", "ahead", "and"],
    &["try", "to"],
    &["help", "me"],
    &["next"],
    &["quickly"],
    &["first"],
    &["again"],
    &["wait"],
    &["sorry"],
    &["excuse", "me"],
    &["i", "said"],
    &["would", "you", "mind"],
    &["do", "you", "mind"],
];
const THANKS: [&[&str]; 11] = [
    &["please"],
    &["for", "me"],
    &["now"],
    &["right", "now"],
    &["thanks"],
    &["thank", "you"],
    &["quickly"],
    &["ok"],
    &["okay"],
    &["if", "you", "can"],
    &["if", "you", "could"],
];

/// "Can you open the calculator, please?" is "open the calculator". Alone, each of these words may be a name, and "next" begins
/// "next page". So whoever uses this tries the words as they are first.
pub fn bare(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let plain: Vec<_> = words
        .iter()
        .map(|word| plain_words(word).concat())
        .collect();
    let (mut begin, mut end) = (0, words.len());
    loop {
        let rest = &plain[begin..end];
        let after = thanks_after(rest).filter(|after| *after < rest.len());
        match (polite_before(rest), after) {
            (0, None) => break,
            (0, Some(after)) => end -= after,
            (before, _) => begin += before,
        }
    }
    let rest = words[begin..end].join(" ");
    rest.trim_end_matches(['.', ',']).into()
}

/// How many words at the beginning are only polite. Never all of them.
pub(crate) fn polite_before(words: &[impl AsRef<str>]) -> usize {
    if asks_whether(words) {
        return 0;
    }
    let starts = |known: &&&[&str]| {
        let mut both = known.iter().zip(words);
        words.len() > known.len() && both.all(|(known, word)| *known == word.as_ref())
    };
    let found = POLITE.iter().filter(starts).map(|known| known.len());
    found.max().unwrap_or(0)
}

/// "Can I close this?" wants an answer: something may get lost, or paper be used. "Can I open mail?" and "can we go back?" cost
/// nothing, and "can you close this?" is an order.
fn asks_whether(words: &[impl AsRef<str>]) -> bool {
    const CANNOT_BE_UNDONE: [&str; 19] = [
        "close", "quit", "exit", "kill", "force", "end", "delete", "remove", "erase", "clear",
        "discard", "throw", "cut", "save", "replace", "print", "undo", "redo", "send",
    ];
    const SAYS_NOTHING: [&str; 7] = ["please", "just", "now", "also", "then", "maybe", "quickly"];
    let mut words = words.iter().map(AsRef::as_ref);
    let begins =
        words.next() == Some("can") && words.next().is_some_and(|it| ["i", "we"].contains(&it));
    let verb = words.find(|word| !SAYS_NOTHING.contains(word));
    begins && verb.is_some_and(|it| CANNOT_BE_UNDONE.contains(&it))
}

/// How many words at the end are only thanks and the like.
pub(crate) fn thanks_after(words: &[impl AsRef<str>]) -> Option<usize> {
    let ends = |known: &&&[&str]| {
        let mut both = known.iter().rev().zip(words.iter().rev());
        words.len() >= known.len() && both.all(|(known, word)| *known == word.as_ref())
    };
    THANKS.iter().find(ends).map(|known| known.len())
}

/// Without "in the browser" and "in a new tab", because that is where every page opens.
fn without_browser<'a, 'b>(words: &'b [&'a str]) -> &'b [&'a str] {
    let is = |word: &str, of: &[&str]| of.iter().any(|it| word.eq_ignore_ascii_case(it));
    let is_there = |words: &[&str]| {
        let [first, between @ .., last] = words else {
            return false;
        };
        let which = |word: &&str| is(word, &["the", "my", "a", "new", "web"]);
        is(first, &["in", "on"]) && between.iter().all(which) && is(last, &["browser", "tab"])
    };
    match words {
        [_, there @ ..] if is_there(there) => &words[..1],
        [there @ .., _] if is_there(there) => &words[there.len()..],
        words => words,
    }
}

fn plain(words: &[&str]) -> String {
    words.join(" ").to_lowercase()
}

#[cfg(test)]
mod beside_everyday;
#[cfg(test)]
mod beside_films;
#[cfg(test)]
mod beside_pictures;
#[cfg(test)]
mod in_doubt;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Dial;
    use crate::folder::Folder;

    fn apps() -> Vec<App> {
        [
            "Calculator",
            "Calendar",
            "Mail",
            "Big Mail",
            "Photo Studio",
            "Sound Studio",
            "Text Editor",
            "Éditeur",
            "Go",
        ]
        .map(|name| App {
            name: name.into(),
            path: PathBuf::from(format!("/Apps/{name}.app")),
        })
        .to_vec()
    }

    #[test]
    fn the_browser_is_the_one_that_the_person_has_chosen() {
        let asks = |text: &str, apps: &[App]| asks_for_the_browser(&text.into(), apps);
        for text in [
            "open the browser",
            "Open my browser.",
            "please open the web browser",
            "launch internet browser",
            "switch to the browser",
        ] {
            assert!(asks(text, &apps()), "{text}");
        }
        for text in [
            "open the browser settings",
            "open mail in the browser",
            "close the browser",
            "browser",
            "open the photo browser",
        ] {
            assert!(!asks(text, &apps()), "{text}");
        }
        // Somebody may have an app with this very name.
        let own = App {
            name: "Browser".into(),
            path: "/Apps/Browser.app".into(),
        };
        assert!(!asks("open the browser", &[own]));
        let tamil = Wish::spoken("browser-ஐ திற", Some("Open the browser."));
        assert!(asks_for_the_browser(&tamil, &apps()));
    }

    #[test]
    fn an_app_called_start_wins_over_the_menu_of_windows() {
        let opens = |text: &str, apps: &[App]| matches!(understand(text, apps), Meaning::Open(_));
        let mut apps = apps();
        assert!(!opens("open start", &apps));
        apps.push(App {
            name: "Start".into(),
            path: "/Apps/Start.app".into(),
        });
        assert!(opens("Open Start.", &apps));
        for text in ["open the start menu", "press the windows key"] {
            assert!(!opens(text, &apps), "{text}");
        }
        // Not so with the words that mean something in every window.
        apps.push(App {
            name: "Print".into(),
            path: "/Apps/Print.app".into(),
        });
        assert!(!opens("print", &apps));
    }

    fn understood(text: &str) -> String {
        match understand(text, &apps()) {
            Meaning::Open(app) => format!("open {}", app.name),
            Meaning::Visit(address) => format!("visit {}", address.as_str()),
            Meaning::Do(Local::Close(app)) => format!("close {}", app.name),
            Meaning::Do(Local::End(app)) => format!("end {}", app.name),
            Meaning::Do(Local::Photograph(Some(app))) => format!("photograph {}", app.name),
            Meaning::Do(Local::Photograph(None)) => "photograph what is in front".into(),
            Meaning::Do(local) => local.done(),
            Meaning::Touch(touch) => format!("{touch:?}"),
            Meaning::Several(apps) => {
                let names: Vec<_> = apps.iter().map(|app| app.name.as_str()).collect();
                format!("which: {}", names.join(", "))
            }
            Meaning::Refused(reason) => format!("{reason:?}"),
            Meaning::Take(take) => format!("take {take:?}"),
            Meaning::Find(find) => format!("find {find:?}"),
            Meaning::Record(record) => format!("record {record:?}"),
            Meaning::Sum(sum) => format!("{sum:?}"),
            Meaning::Unknown => "unknown".into(),
        }
    }

    fn suggested(text: &str) -> Vec<String> {
        let apps = apps();
        let found = suggest(text, &apps);
        found.iter().map(|(app, _)| app.name.clone()).collect()
    }

    /// Nobody says the year or the version, and it can stand in the middle.
    #[test]
    fn a_year_in_the_name_of_an_app_need_not_be_said() {
        let named = |name: &str| App {
            name: name.into(),
            path: PathBuf::from(format!("/Apps/{name}.app")),
        };
        let apps = [
            "Film Cutter 2027 Pro",
            "Film Player",
            "Sheet Maker 9.5 (x64)",
        ]
        .map(named);
        let opened = |text: &str| match understand(text, &apps) {
            Meaning::Open(app) => app.name,
            meaning => format!("{meaning:?}"),
        };
        assert_eq!(opened("open film cutter pro"), "Film Cutter 2027 Pro");
        assert_eq!(opened("open film cutter 2027 pro"), "Film Cutter 2027 Pro");
        assert_eq!(opened("open film cutter"), "Film Cutter 2027 Pro");
        assert_eq!(opened("open sheet maker"), "Sheet Maker 9.5 (x64)");
        assert_eq!(opened("open film player pro"), "Unknown");
        // Two years of the same app are two apps.
        let both = ["Film Cutter 2026 Pro", "Film Cutter 2027 Pro"].map(named);
        let several = understand("open film cutter pro", &both);
        assert!(matches!(several, Meaning::Several(apps) if apps.len() == 2));
        let one = understand("open film cutter 2026 pro", &both);
        assert!(matches!(one, Meaning::Open(app) if app.name.contains("2026")));
    }

    /// Speech to text writes one word as two, two as one, and sets an apostrophe where the name has none.
    #[test]
    fn a_name_counts_however_its_letters_are_parted() {
        let named = |name: &str| App {
            name: name.into(),
            path: PathBuf::from(format!("/Apps/{name}.app")),
        };
        let apps = [
            "Northfield Sketchbarn 2027",
            "Whatsnew",
            "Tune Shed",
            "Sheet-Maker",
            "Night Sky",
            "Skyline Viewer",
            "Skyline Maker",
            "Notewell",
            "Notewell Viewer",
            "Inboxer",
        ]
        .map(named);
        let opened = |text: &str| match understand(text, &apps) {
            Meaning::Open(app) | Meaning::Do(Local::Close(app)) => app.name,
            Meaning::Do(Local::Photograph(Some(app))) => app.name,
            Meaning::Several(_) => "several".into(),
            Meaning::Unknown => String::new(),
            meaning => format!("{meaning:?}"),
        };
        for (text, app) in [
            ("open sketch barn", "Northfield Sketchbarn 2027"),
            ("Open the Sketch Barn app.", "Northfield Sketchbarn 2027"),
            (
                "switch to north field sketch barn",
                "Northfield Sketchbarn 2027",
            ),
            ("close sketch barn", "Northfield Sketchbarn 2027"),
            ("sketch barn खोलो", "Northfield Sketchbarn 2027"),
            (
                "take a screenshot of sketch barn",
                "Northfield Sketchbarn 2027",
            ),
            ("open what's new", "Whatsnew"),
            ("open what’s new", "Whatsnew"),
            ("open tuneshed", "Tune Shed"),
            ("open sheet maker", "Sheet-Maker"),
            ("open nightsky", "Night Sky"),
            // Alone only the whole name counts, and it is the only one.
            ("whats new", "Whatsnew"),
            ("tuneshed", "Tune Shed"),
            ("note well", "Notewell"),
            ("open note well", "Notewell"),
            // Only a part of the name, without a word that says what to do.
            ("sketch barn", ""),
            ("night skies", ""),
            // The letters go on, or begin in the middle of a word.
            ("open sketch barns of Sam", ""),
            ("open sketch", ""),
            ("open field sketch barn", ""),
            ("open in box", ""),
            ("open night sky photos", ""),
            ("open what's new in this page", ""),
            // Both fit equally well.
            ("open sky line", ""),
            // And with the names as they are written, it asks as before.
            ("open skyline", "several"),
        ] {
            assert_eq!(opened(text), app, "{text}");
        }
    }

    /// Only a short form that everybody uses for one thing. Any other beginning may be meant for something else.
    #[test]
    fn a_short_form_opens_what_it_is_short_for_if_there_is_one() {
        for text in ["open calc", "start the calc app", "Calc kholo"] {
            assert_eq!(understood(text), "open Calculator", "{text}");
        }
        assert_eq!(understood("close calc"), "close Calculator");
        for text in [
            "calc",
            "open cal",
            "open calcu",
            "open photo stud",
            "open edit",
            "open calc sheet",
            "calc 18 and 20",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
        let named = |name: &str| App {
            name: name.into(),
            path: PathBuf::from(format!("/Apps/{name}.app")),
        };
        // Who has an app that is called so means that one. With two calculators nobody knows.
        let own = ["Calculator", "Free Calc"].map(named);
        let meaning = understand("open calc", &own);
        assert!(matches!(meaning, Meaning::Open(app) if app.name == "Free Calc"));
        let two = ["Loan Calculator", "Tax Calculator"].map(named);
        assert_eq!(understand("open calc", &two), Meaning::Unknown);
    }

    #[test]
    fn opens_an_app_by_its_name() {
        for text in [
            "open calculator",
            "Open Calculator",
            "  please   open the calculator app. ",
            "launch calculator",
            "start calculator",
            "switch to Calculator",
            "go to calculator",
            "calculator",
        ] {
            assert_eq!(understood(text), "open Calculator", "{text}");
        }
        assert_eq!(understood("open éditeur"), "open Éditeur");
        assert_eq!(understood("open go"), "open Go");
    }

    /// Nothing else helps if it no longer answers. "Close" asks it, and it can save first.
    #[test]
    fn ends_an_app_that_hangs() {
        for text in [
            "force quit Calculator",
            "Force quit the calculator app.",
            "please force close calculator",
            "force stop calculator",
            "kill Calculator",
            "kill the calculator app",
            "force quit the calculator",
        ] {
            assert_eq!(understood(text), "end Calculator", "{text}");
        }
        assert_eq!(understood("quit Calculator"), "close Calculator");
        for text in [
            "force quit",
            "force quit studio",
            "kill the noise",
            // Said about what is on the screen, too.
            "kill the calculator",
            "kill my calculator",
            "kill the studio",
            "force Calculator",
            "do not force quit Calculator",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    /// The verb comes last there, and many people say "open" and "close" in English.
    #[test]
    fn opens_and_closes_an_app_in_indian_languages() {
        for text in [
            "Calculator खोलो।",
            "calculator kholo",
            "Calculator खोल दो",
            "Calculator open करो।",
            "Calculator open பண்ணு.",
            "Calculator open பண்ணுங்க",
            "calculator open pannu",
            "Calculator teruvu.",
            "Calculator open చెయ్యి",
            "Calculator open ಮಾಡಿ.",
            "Calculator খোলো।",
            "कृपया Calculator खोलिए",
        ] {
            assert_eq!(understood(text), "open Calculator", "{text}");
        }
        assert_eq!(understood("Calculator बंद करो।"), "close Calculator");
        assert_eq!(understood("Calculator close பண்ணு"), "close Calculator");
        assert_eq!(understood("example.com खोलो"), "visit https://example.com/");
        assert_eq!(
            understood("Studio खोलो"),
            "which: Photo Studio, Sound Studio"
        );
        for text in [
            "Calculator open பண்ணி mail பாரு",
            "Mail और Calculator खोलो",
            "Mail खोलो और Sam को लिखो",
            "Calculator मत खोलो",
            "Calculator बंद मत करो",
            "Mail delete करो",
            "Mail करो",
            "खोलो",
            "open करो",
            "बंद करो",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn a_text_is_typed_in_the_language_it_was_said_in() {
        let typed = |words, english| match meant(&Wish::spoken(words, Some(english)), &apps()) {
            Meaning::Touch(Touch::Type(text, _)) => text,
            other => format!("{other:?}"),
        };
        assert_eq!(typed("Type வணக்கம்", "Type hello."), "வணக்கம்");
        assert_eq!(typed("Type hello.", "Type hello."), "hello");
        assert_eq!(typed("வணக்கம் type பண்ணு", "Type hello."), "Unknown");
        let coming = "Type I will come tomorrow.";
        for (words, english, text) in [
            ("Type करो मैं कल आऊंगा।", coming, "मैं कल आऊंगा"),
            ("Type कर दो कि मैं कल आऊंगा", coming, "मैं कल आऊंगा"),
            (
                "type pannu naan naalaikku varen",
                coming,
                "naan naalaikku varen",
            ),
            // These begin the text.
            (
                "Type दो किलो चावल",
                "Type two kilos of rice.",
                "दो किलो चावल",
            ),
            ("Type कर विभाग", "Type tax department.", "कर विभाग"),
            ("Type कि मैं", "Type that I.", "कि मैं"),
            ("Type do not forget", "Type do not forget.", "do not forget"),
            ("type karo", "Type.", "Unknown"),
            ("Type பண்ணு.", "Type.", "Unknown"),
        ] {
            assert_eq!(typed(words, english), text, "{words}");
        }
        // Nor are the words in the text English.
        let edited = |words, english| meant(&Wish::spoken(words, Some(english)), &apps());
        let english = "Replace five with six.";
        assert_eq!(edited("ஐந்தை ஆறு ஆக்கு", english), Meaning::Unknown);
        let here = edited("replace ஐந்து with ஆறு", english);
        assert_eq!(here, understand("replace ஐந்து with ஆறு", &apps()));
        assert!(matches!(here, Meaning::Touch(Touch::Edit(_))), "{here:?}");
    }

    /// What a service for speech says in English is as certain as if the person had typed it.
    #[test]
    fn what_was_said_in_any_language_is_understood_through_its_english() {
        let meant = |words, english| match meant(&Wish::spoken(words, Some(english)), &apps()) {
            Meaning::Open(app) => format!("open {}", app.name),
            Meaning::Do(local) => local.done(),
            Meaning::Visit(address) => format!("visit {}", address.as_str()),
            other => format!("{other:?}"),
        };
        for (words, english, expected) in [
            ("கால்குலேட்டர் திற", "Open the calculator.", "open Calculator"),
            ("క్యాలిక్యులేటర్ ఓపెన్", "Calculator open.", "open Calculator"),
            ("आवाज़ बंद करो", "Mute the sound.", "The sound is off"),
            (
                "திரையை படம் எடு",
                "Take a screenshot.",
                "The screenshot is saved",
            ),
            (
                "example dot com खोलो",
                "Open example dot com.",
                "visit https://example.com/",
            ),
            // Not every translation is as short as the words.
            (
                "Calculator खोलो",
                "Could you get the calculator going",
                "open Calculator",
            ),
            ("Sam को लिखो", "Write to Sam.", "Unknown"),
        ] {
            assert_eq!(meant(words, english), expected, "{words}");
        }
    }

    /// The whole screen can show what is nobody's business.
    #[test]
    fn a_screenshot_of_one_app_is_not_one_of_the_whole_screen() {
        for text in [
            "take a screenshot of mail",
            "Take only a screenshot of Mail.",
            "take only screenshot of mail",
            "Please take a screenshot of the Mail app",
            "can you take a screenshot of the mail window only",
            "take a screenshot of just mail",
            "screenshot of mail",
            "take a mail screenshot",
            "Mail screenshot",
            "capture the mail window",
            "screenshot mail",
            "Mail screenshot எடு",
            "mail screenshot lo",
            "Mail का screenshot लो",
            "mail oda screenshot edu",
            "only mail screenshot edu",
            "Mail mattum screenshot edu",
            "Mail மட்டும் screenshot எடுங்க",
            "sirf mail ka screenshot lo",
        ] {
            assert_eq!(understood(text), "photograph Mail", "{text}");
        }
        for text in [
            "take a screenshot of this window",
            "take a screenshot of this app",
            "take a screenshot of the window",
            "capture this window",
        ] {
            assert_eq!(understood(text), "photograph what is in front", "{text}");
        }
        for text in [
            // Nobody knows which one.
            "take a screenshot of studio",
            "take a screenshot of the invoice",
            "take a screenshot of mail and send it to Sam",
            "take a screenshot of mail and calendar",
            "take a screenshot of mail in dark mode",
            "take a picture of mail",
            "delete the mail screenshot",
            "Mail screenshot delete करो",
            "Mail screenshot मत लो",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn takes_a_screenshot_in_indian_languages() {
        for text in [
            "screenshot எடு",
            "Screenshot edu.",
            "ஒரு screenshot எடுங்க",
            "ஸ்கிரீன்ஷாட் எடு",
            "screenshot लो",
            "एक स्क्रीनशॉट लीजिए।",
            "ek screenshot lo",
            "screenshot తీసుకో",
            "Screenshot ತೆಗೆ.",
            "screenshot എടുക്കൂ",
            "screenshot নাও",
            "screenshot karo",
        ] {
            assert_eq!(understood(text), "The screenshot is saved", "{text}");
        }
        for text in [
            "screenshot मत लो",
            "screenshot delete करो",
            "Mail लो",
            "लो",
            "screenshot लेकर Sam को भेजो",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    /// One system has an app with that name, but whoever has just had one taken wants to see it.
    #[test]
    fn opens_the_screenshot_that_it_took() {
        let mut apps = apps();
        apps.push(App {
            name: "Screenshot".into(),
            ..apps[0].clone()
        });
        for text in [
            "open the screenshot",
            "Open screenshot.",
            "screenshot open pannu",
            "Screenshot kholo",
            "screenshot खोलो",
            "स्क्रीनशॉट खोलो",
            "ஸ்கிரீன்ஷாட்டை திற",
            "ஸ்கிரீன்ஷாட் ஓபன் பண்ணு",
            "screenshot தெற",
        ] {
            let meant = understand(text, &apps);
            assert!(
                matches!(meant, Meaning::Do(Local::Adjust(Dial::OpenScreenshot))),
                "{text}: {meant:?}"
            );
        }
        let app = understand("open the Screenshot app", &apps);
        assert!(
            matches!(&app, Meaning::Open(app) if app.name == "Screenshot"),
            "{app:?}"
        );
    }

    #[test]
    fn opens_a_folder_of_the_person_without_ai() {
        for (text, folder) in [
            ("open my downloads", Folder::Downloads),
            ("downloads folder ah thora", Folder::Downloads),
            ("downloads kholo", Folder::Downloads),
            ("documents folder open pannu", Folder::Documents),
            ("open the recycle bin", Folder::Trash),
        ] {
            let meant = understand(text, &apps());
            let is_it = matches!(&meant, Meaning::Do(Local::Open(it)) if *it == folder);
            assert!(is_it, "{text}: {meant:?}");
        }
        let mut apps = apps();
        apps.push(App {
            name: "Documents".into(),
            ..apps[0].clone()
        });
        let app = understand("open documents", &apps);
        assert!(
            matches!(&app, Meaning::Open(app) if app.name == "Documents"),
            "{app:?}"
        );
        let folder = understand("open the documents folder", &apps);
        assert!(
            matches!(folder, Meaning::Do(Local::Open(Folder::Documents))),
            "{folder:?}"
        );
    }

    #[test]
    fn closes_an_app_that_it_knows() {
        for text in [
            "quit calculator",
            "Close the Calculator app.",
            "please exit calculator",
        ] {
            assert_eq!(understood(text), "close Calculator", "{text}");
        }
        assert_eq!(understood("close editor"), "close Text Editor");
        for text in ["close studio", "close", "quit", "close mail and go"] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn the_computer_itself_comes_before_an_app_unless_the_person_says_open() {
        let mut apps = apps();
        apps.push(App {
            name: "Mute".into(),
            path: PathBuf::new(),
        });
        assert!(matches!(understand("mute", &apps), Meaning::Do(_)));
        assert!(matches!(understand("open mute", &apps), Meaning::Open(_)));
        assert_eq!(understood("switch to dark mode"), "Dark mode is on");
    }

    /// Whoever says in Hindi what to type does not want it in English.
    #[test]
    fn a_text_that_is_only_a_translation_is_not_typed() {
        let hindi = |words| {
            let wish = Wish::spoken(words, None).translated_from(Some("Hindi".into()));
            meant(&wish, &apps())
        };
        assert_eq!(hindi("Type hello."), Meaning::Unknown);
        assert_eq!(hindi("Type hello in the search field"), Meaning::Unknown);
        assert_eq!(
            hindi("Open the calculator."),
            Meaning::Open(apps()[0].clone())
        );
        assert_eq!(hindi("Scroll down"), understand("scroll down", &apps()));
        let own = Wish::spoken("Type hello.", None);
        assert!(matches!(meant(&own, &apps()), Meaning::Touch(_)));
    }

    #[test]
    fn a_word_of_the_name_is_enough_if_only_one_app_has_it() {
        assert_eq!(understood("open editor"), "open Text Editor");
        // The app that is called exactly that wins.
        assert_eq!(understood("open mail"), "open Mail");
        // Without "open", only the whole name counts.
        assert_eq!(understood("editor"), "unknown");
        // A piece of a word is not the word.
        assert_eq!(understood("open edit"), "unknown");
    }

    #[test]
    fn never_guesses_between_two_apps() {
        assert_eq!(
            understood("open studio"),
            "which: Photo Studio, Sound Studio"
        );
    }

    #[test]
    fn opens_a_website() {
        assert_eq!(understood("open example.com"), "visit https://example.com/");
        for text in [
            "open in the browser example.com",
            "Open example.com in my web browser.",
            "go to example.com in a new tab",
        ] {
            assert_eq!(understood(text), "visit https://example.com/", "{text}");
        }
        for text in [
            "open example.com in a new window",
            "open example.com in the browser and scroll down",
            "open in the browser",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
        assert_eq!(
            understood("go to Example.com/News."),
            "visit https://example.com/News"
        );
        assert_eq!(
            understood("visit http://example.com"),
            "visit http://example.com/"
        );
        assert_eq!(understood("example.com"), "visit https://example.com/");
    }

    #[test]
    fn a_name_with_app_at_its_end_is_the_app_if_there_is_one() {
        assert_eq!(understood("open Mail.app"), "open Mail");
        assert_eq!(understood("open example.app"), "visit https://example.app/");
    }

    #[test]
    fn a_dangerous_address_is_refused_with_its_reason() {
        assert_eq!(
            understood("open https://mybank.com@192.0.2.7"),
            "HidesItsHost"
        );
        assert_eq!(understood("open file:///etc/hosts"), "NotAWebPage");
    }

    /// Whoever speaks says more than whoever types.
    #[test]
    fn a_polite_command_needs_no_ai_either() {
        for (text, meaning) in [
            ("Can you open the calculator?", "open Calculator"),
            ("Could you please open Calculator for me", "open Calculator"),
            ("Hey, can you open calculator please?", "open Calculator"),
            ("Okay now close the calculator, thanks.", "close Calculator"),
            ("Now open the calculator.", "open Calculator"),
            ("I want you to open the calculator", "open Calculator"),
            ("No, open the calculator", "open Calculator"),
            ("Can you mute the sound?", "The sound is off"),
            ("would you scroll down please", "Scrolled down"),
            (
                "Can you open sketch.example.in?",
                "visit https://sketch.example.in/",
            ),
            (
                "please open example.com, please.",
                "visit https://example.com/",
            ),
            // "Next" is a part of this one.
            ("Next song.", "Next song"),
            ("and now the next song please", "Next song"),
            ("Can you see the calculator?", "unknown"),
            ("can you", "unknown"),
            ("please", "unknown"),
            ("Can you open the calculator and add 2 and 3?", "unknown"),
        ] {
            assert_eq!(understood(text), meaning, "{text}");
        }
    }

    fn all_mean(texts: &str, meaning: &str) {
        for text in texts.split('|').map(str::trim) {
            assert_eq!(understood(text), meaning, "{text}");
        }
    }

    #[test]
    fn small_words_around_a_command_change_nothing() {
        all_mean(
            "Can you open the calculator?|Could you please open calculator?|Open the calculator, please.|open calculator, please|\
             open calculator now|okay open calculator|now open the calculator|open my calculator|\
             open up calculator|open up the calculator|open the calculator application|open calculator program|\
             open the app calculator|open the app called calculator|open an app called calculator|open application calculator|\
             I want to open the calculator|wait, open the calculator|sorry open calculator|excuse me, open calculator|\
             I said open calculator|no wait open calculator|would you mind opening the calculator|bring up the calculator|\
             pull up calculator|open calculator if you can|Open calculator;|open calculator,|Open calculator\u{2026}|\
             Open, calculator.|open calculator okay",
            "open Calculator",
        );
        all_mean(
            "close calculator please|Close the calculator, please.|can you close the calculator|\
             close my calculator app|close the calculator application now",
            "close Calculator",
        );
        all_mean(
            "Can you open example.com?|open example.com please|open the website example.com|open website example.com|\
             open the example.com website|open example.com website|open the site called example.com|\
             open a website called example.com|open the link example.com|open example.com page|go to the website example.com|\
             visit the website example.com|open example.com, please|open the website example.com in the browser|\
             open example.com;|open example.com\u{2026}",
            "visit https://example.com/",
        );
        all_mean(
            "Turn up the volume, please.|can you please turn up the volume|turn the volume up a bit|make it a bit louder|\
             a little louder|volume up a little bit|louder again|turn up the volume some more",
            "Louder",
        );
        all_mean(
            "scroll down a bit|Scroll down a little, please.|scroll down again|scroll a bit down|scroll down once more|\
             scroll down some more|can you scroll down more",
            "Scrolled down",
        );
        all_mean(
            "mute it|Can you mute it?|mute it please",
            "The sound is off",
        );
    }

    /// The same words around something else are no command that openctrl knows.
    #[test]
    fn small_words_hide_nothing() {
        all_mean(
            "open calculator and calendar|do not open calculator|don't open calculator|can you not open calculator|\
             never open the calculator|open calculator or calendar|open the calculator in lantern|open example.com in lantern|\
             open example.com and sample.com|open the website example.com sample.com|open the website|open the app|open up|\
             open my|open the app called|open up example.com|close|close it|close my app|close all apps|open the calendar event|\
             tell Sam to open calculator|scroll|scroll more|a bit|play the song again|next song again|\
             take a screenshot again and again|turn up the volume by 10|did you open the calculator|\
             if you can open calculator|why did you open calculator|delete my calculator",
            "unknown",
        );
        assert_eq!(understood("open mail: inbox"), "unknown");
    }

    #[test]
    fn polite_commands_in_hindi_and_tamil_need_no_ai() {
        all_mean(
            "Calculator को खोलो|calculator ko kholo|Calculator खोल दीजिए|please Calculator खोलो|Calculator खोलो please|\
             calculator open kar do|calculator ko open karo|Calculator को open करो|Calculator ओपन करो|Calculator ஓபன் பண்ணு|\
             ज़रा Calculator खोलो|Calculator खोलो ना|bhai calculator kholo|calculator kholo bhai|calculator zara kholo|\
             mujhe calculator kholna hai|मुझे Calculator खोलना है|Calculator खोल सकते हो क्या|kya tum calculator khol sakte ho|\
             Calculator app खोलो|aur calculator kholo|konjam calculator open pannu|calculator konjam open pannu|\
             கொஞ்சம் Calculator open பண்ணு|நீ Calculator open பண்ணு|calculator open pannu da|Calculator open பண்ணுடா|\
             Calculator open பண்ண முடியுமா|calculator open panna mudiyuma|Calculator-ஐ திற|Calculatorஐ திற|\
             Calculator திறக்கவும்|calculator par jao",
            "open Calculator",
        );
        all_mean(
            "Calculator को बंद करो|calculator band kar do|calculator ko close karo|calculator close kar do|Calculator மூடு|\
             calculator moodu|Calculator-ஐ மூடு|please calculator close pannu",
            "close Calculator",
        );
        all_mean(
            "example.com ko kholo|example.com par jao|example.com पर जाओ|example.com ku po|bhai example.com kholo|\
             konjam example.com open pannu|example.com kholo please",
            "visit https://example.com/",
        );
        all_mean(
            "scroll down karo|scroll down pannu|zara scroll down karo",
            "Scrolled down",
        );
        all_mean(
            "mute பண்ணு|mute karo|mute kar do|please mute பண்ணு",
            "The sound is off",
        );
        all_mean("volume up karo|volume up பண்ணு", "Louder");
    }

    /// A word for "not", a question or another verb makes it something else.
    #[test]
    fn in_hindi_and_tamil_not_is_never_lost() {
        all_mean(
            "Calculator मत खोलो|calculator mat kholo|calculator na kholo|Calculator ना खोलो|calculator nahi kholna hai|\
             nahi calculator kholo|Calculator नहीं खोलना|calculator band na karo|calculator band mat karo|mute mat karo|\
             calculator band kar na do|mute na karo|mute मत करो|scroll down mat karo|calculator open hai|\
             calculator open hai kya|Calculator open है क्या|kya calculator open hai|calculator band hai|\
             calculator close hai|calculator open panna vendam|Calculator open பண்ணாதே|calculator delete kar do|\
             Mail kar do|Mail karo|calculator aur mail kholo|Sam ko kholo",
            "unknown",
        );
    }

    /// The model often hears only the first small word before a breath.
    #[test]
    fn one_small_word_is_no_app() {
        for verb in ["open", "Open up", "close", "quit", "go to", "launch"] {
            for word in
                "a|an|the|my|up|app|a.|an app|a a|the a|my an|called|a called|the app called a"
                    .split('|')
            {
                let text = format!("{verb} {word}");
                assert_eq!(understood(&text), "unknown", "{text}");
            }
        }
    }

    /// Whatever the model hears, reading it never stops the app.
    #[test]
    fn no_few_words_stop_it() {
        const WORDS: &str = "open|go|to|up|a|the|app|called|again|dot|com|in|at|slash|example.com|mail|can|that|mute|\
            kholo|ko|na|ek|-ஐ|.";
        let words: Vec<_> = WORDS.split('|').chain([""]).collect();
        for a in &words {
            for b in &words {
                for c in &words {
                    let text = format!("{a} {b} {c}");
                    let wish = crate::Wish::spoken(&text, Some(&text));
                    meant(&wish, &apps());
                    suggest(&text, &apps());
                    crate::spoken::is_unfinished(&text);
                }
            }
        }
    }

    #[test]
    fn a_name_without_its_s_is_that_app_first() {
        let apps = [
            "Books",
            "Font Book",
            "Messages",
            "News",
            "Photo Booth",
            "Photos",
            "System Settings",
            "Voice Memos",
        ];
        let app = |name: &str| App {
            name: name.into(),
            path: PathBuf::new(),
        };
        let apps = apps.map(app);
        for (text, name) in [
            ("open photo", "Photos"),
            ("open photos", "Photos"),
            ("open photo booth", "Photo Booth"),
            ("open book", "Books"),
            ("open font books", "Font Book"),
            ("open message", "Messages"),
            ("open setting", "System Settings"),
            ("open the settings", "System Settings"),
            ("open voice memo", "Voice Memos"),
        ] {
            assert_eq!(understand(text, &apps), Meaning::Open(app(name)), "{text}");
        }
        assert_eq!(
            understand("close photo", &apps),
            Meaning::Do(Local::Close(app("Photos")))
        );
        for text in [
            "open new",
            "photo",
            "open phot",
            "open a photo",
            "open an app",
        ] {
            assert_eq!(understand(text, &apps), Meaning::Unknown, "{text}");
        }
        let first = |text| suggest(text, &apps)[0].0.name.clone();
        assert_eq!(first("open photo"), "Photos");
        assert_eq!(first("book"), "Books");
        // Without an app that is called so, the word inside of a name counts.
        let one = [app("Photo Booth")];
        assert_eq!(
            understand("open photo", &one),
            Meaning::Open(app("Photo Booth"))
        );
    }

    /// Otherwise "open the link" opens an app with this word in its name, and "close the message" closes all of the chat app.
    #[test]
    fn a_thing_in_the_window_is_no_app() {
        let app = |name: &str| App {
            name: name.into(),
            path: PathBuf::new(),
        };
        let apps = [
            "Phone Link",
            "File Explorer",
            "Image Capture",
            "Messages",
            "Notes",
            "Mail",
            "Photos",
            "System Settings",
            "Video Editor",
        ]
        .map(app);
        for text in [
            "Open the link",
            "Open the link, please.",
            "Can you open the link?",
            "open up the link",
            "open this link",
            "open my link",
            "Open the file.",
            "open the files",
            "open the image",
            "open the video",
            "open the photo",
            "Close the message",
            "close that message",
            "close my message",
            "close the note",
            "quit the note",
            // These languages have no "the".
            "link kholo",
            "link को खोलो",
            "Link open பண்ணு",
            "message band karo",
            "message बंद करो",
            "Message மூடு",
            "Photo खोलो",
        ] {
            assert_eq!(understand(text, &apps), Meaning::Unknown, "{text}");
            let wish = Wish::spoken(text, Some("Close the message."));
            assert_eq!(meant(&wish, &apps), Meaning::Unknown, "{text}");
        }
        for (text, name) in [
            ("open the messages", "Messages"),
            ("open message", "Messages"),
            ("open my messages", "Messages"),
            ("open the message app", "Messages"),
            ("open the notes", "Notes"),
            ("open link", "Phone Link"),
            ("open the phone link", "Phone Link"),
            ("open the file explorer", "File Explorer"),
            ("open my files", "File Explorer"),
            ("open the photos", "Photos"),
            ("open the settings", "System Settings"),
            ("Messages खोलो", "Messages"),
            ("mail kholo", "Mail"),
            ("Photos खोलो", "Photos"),
        ] {
            assert_eq!(understand(text, &apps), Meaning::Open(app(name)), "{text}");
        }
        for text in ["close the mail", "close the mail app", "Mail बंद करो"] {
            let mail = Meaning::Do(Local::Close(app("Mail")));
            assert_eq!(understand(text, &apps), mail, "{text}");
        }
        let link = [app("Link"), app("Phone Link")];
        let exact = Meaning::Open(app("Link"));
        assert_eq!(understand("open the link", &link), exact);
    }

    /// "Type are you coming?" is a question to somebody.
    #[test]
    fn a_text_keeps_the_signs_at_its_end() {
        for (said, text) in [
            ("Type Are you coming?", "Are you coming?"),
            (
                "Type: Hi Sam, the contract is wrong.",
                "Hi Sam, the contract is wrong.",
            ),
            ("Type hello.", "hello"),
            ("type example.com.", "example.com"),
        ] {
            let typed = Meaning::Touch(Touch::Type(text.into(), None));
            assert_eq!(understand(said, &apps()), typed, "{said}");
        }
    }

    #[test]
    fn anything_longer_is_left_to_the_ai() {
        for text in [
            "open my mail and reply to Sam",
            "open mail and calendar",
            "open example.com and log in",
            "do not open mail",
            "open budget.pdf",
            "open",
            "please",
            "go to",
            "",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn suggests_apps_while_the_person_types() {
        assert_eq!(suggested("open cal"), ["Calculator", "Calendar"]);
        assert_eq!(suggested("CAL"), ["Calculator", "Calendar"]);
        // A name that begins with it comes before a word inside a name.
        assert_eq!(suggested("open ma"), ["Mail", "Big Mail"]);
        assert_eq!(suggested("photo st"), ["Photo Studio"]);
        // Only the first one is so likely that Return may take it.
        let apps = apps();
        let sure: Vec<_> = suggest("ma", &apps).iter().map(|(_, sure)| *sure).collect();
        assert_eq!(sure, [true, false]);
    }

    #[test]
    fn suggests_nothing_that_was_not_begun() {
        for text in ["", "open", "open ", "please", "open mail for Sam", "tudio"] {
            assert!(suggested(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn at_most_three_suggestions() {
        let apps: Vec<_> = (0..9)
            .map(|number| App {
                name: format!("Tool {number}"),
                path: PathBuf::new(),
            })
            .collect();
        assert_eq!(suggest("tool", &apps).len(), 3);
    }

    /// Whatever a person types or pastes: an answer, never a crash, and never a page that is not on the web.
    #[test]
    fn survives_anything() {
        const PIECES: [&str; 20] = [
            "open",
            "go",
            "to",
            "please",
            "the",
            "app",
            " ",
            "  ",
            ".",
            "/",
            ":",
            "@",
            "https://",
            "example.com",
            "İ",
            "ß",
            "👍🏽",
            "\u{0}",
            "mail",
            "%",
        ];
        let mut number: u64 = 0x2026_1228;
        for _ in 0..50_000 {
            let mut text = String::new();
            for _ in 0..6 {
                number ^= number << 13;
                number ^= number >> 7;
                number ^= number << 17;
                text.push_str(PIECES[(number % 20) as usize]);
            }
            suggest(&text, &apps());
            if let Meaning::Visit(address) = understand(&text, &apps()) {
                let page = address.as_str();
                assert!(page.starts_with("http://") || page.starts_with("https://"));
                assert!(!address.host().is_empty(), "{text}");
                assert!(!page.split('/').nth(2).unwrap().contains('@'), "{text}");
            }
        }
    }
}
