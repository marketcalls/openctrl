//! "Record this window with my voice", and everything else that begins a recording. Only the words of the person come here.
//!
//! "Record" has other meanings: a song, a call, a macro, and names such as "my lesson video", which are for
//! [`preset`](crate::preset). So each word has to fit, and whatever openctrl does at once today stays as it is.

use crate::film::{COUNTDOWN, Record, Source, Then, What, With};
use crate::indian::film::start_in_english;
use crate::spoken::plain_words;
use crate::taking::read::{place, without_then, without_wait};
use crate::{local, taking};

/// What begins one. Everything behind it says what is recorded.
const VERBS: &[&[&str]] = &[
    &["record"],
    &["film"],
    &["start", "recording"],
    &["begin", "recording"],
    &["start", "to", "record"],
    &["start", "a", "recording", "of"],
    &["start", "a", "recording"],
    &["start", "recording", "of"],
    &["make", "a", "video", "of"],
    &["make", "a", "film", "of"],
    &["make", "a", "recording", "of"],
    &["make", "a", "screen", "recording", "of"],
    &["make", "a", "screen", "recording"],
    &["take", "a", "video", "of"],
    &["take", "a", "screen", "recording", "of"],
    &["shoot", "a", "video", "of"],
    &["create", "a", "video", "of"],
    &["create", "a", "recording", "of"],
    &["record", "a", "video", "of"],
    &["record", "a", "video"],
    &["capture", "a", "video", "of"],
    &["do", "a", "recording", "of"],
    &["do", "a", "screen", "recording"],
    &["start", "a", "screen", "recording", "of"],
    &["start", "a", "screen", "recording"],
    &["start", "screen", "recording"],
    &["make", "a", "video"],
    &["make", "a", "recording"],
    &["take", "a", "video"],
];
/// Behind these nothing is missing. "Record" alone could be anything.
const ENOUGH: &[&[&str]] = &[
    &["start", "recording"],
    &["begin", "recording"],
    &["start", "a", "recording"],
    &["make", "a", "screen", "recording"],
    &["do", "a", "screen", "recording"],
    &["start", "a", "screen", "recording"],
    &["start", "screen", "recording"],
    &["record", "a", "video"],
    &["make", "a", "recording"],
];
const POLITE: &[&[&str]] = &[
    &["can", "you"],
    &["could", "you"],
    &["would", "you"],
    &["will", "you"],
    &["i", "want", "you", "to"],
    &["i", "want", "to"],
    &["i", "need", "you", "to"],
    &["i", "need", "to"],
    &["i", "would", "like", "to"],
    &["id", "like", "to"],
    &["lets"],
    &["let", "us"],
    &["let", "me"],
];

/// Each name for something that can be recorded besides the screen, without "my" and "the".
const VOICE: &[&str] = &[
    "voice",
    "microphone",
    "mic",
    "own voice",
    "commentary",
    "narration",
    "speech",
    "me speaking",
    "me talking",
    "what i say",
    "explanation",
    "comments",
];
const COMPUTER: &[&str] = &[
    "computer",
    "computer sound",
    "computers sound",
    "sound of computer",
    "sounds of computer",
    "sound from computer",
    "sound that computer makes",
    "system sound",
    "sound",
    "sounds",
    "audio",
    "computer audio",
    "system audio",
    "its sound",
    "sound of app",
    "what computer plays",
];
const CAMERA: &[&str] = &[
    "camera",
    "webcam",
    "face",
    "me",
    "camera picture",
    "picture of me",
    "camera in corner",
    "camera in a corner",
    "face in corner",
    "me in corner",
    "webcam in corner",
    "small camera",
    "camera on",
];
const POINTER: &[&str] = &[
    "pointer",
    "mouse",
    "mouse pointer",
    "cursor",
    "clicks",
    "pointer and clicks",
    "mouse and clicks",
    "pointer and its clicks",
];

/// In words.
const LONGEST_NAME: usize = 6;

/// Nothing for everything that is no wish for a recording.
pub fn read(text: &str) -> Option<Record> {
    let english = start_in_english(text);
    let words = plain_words(english.as_deref().unwrap_or(text));
    let is_small = |word: &str| {
        matches!(
            word,
            "please"
                | "kindly"
                | "just"
                | "now"
                | "also"
                | "openctrl"
                | "the"
                | "my"
                | "immediately"
        )
    };
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let words: Vec<_> = words.into_iter().filter(|it| !is_small(it)).collect();
    let words = POLITE
        .iter()
        .find_map(|it| words.strip_prefix(*it))
        .unwrap_or(&words);
    let record = meant(words)?;
    let is_done_at_once = || local::read(text).is_some() || crate::touch::read(text).is_some();
    (!is_done_at_once()).then_some(record)
}

fn meant(words: &[&str]) -> Option<Record> {
    let (mut words, mut wait, mut then) = (words, COUNTDOWN, Then::default());
    loop {
        let (rest, more) = without_wait(words)?;
        wait = wait.max(more);
        let rest = match without_then(rest) {
            Some((rest, next)) => {
                then = match next {
                    taking::Then::Edit => Then::Edit,
                    taking::Then::Save => Then::Save,
                    taking::Then::Copy => Then::Copy,
                    taking::Then::Words => return None,
                };
                rest
            }
            None => rest,
        };
        if rest.len() == words.len() {
            break;
        }
        words = rest;
    }
    let verbs = VERBS.iter().filter(|it| words.starts_with(it));
    // The longest one that leaves something that is known, because "record a video" can go on with "of this page".
    let mut verbs: Vec<_> = verbs.collect();
    verbs.sort_by_key(|it| std::cmp::Reverse(it.len()));
    let (what, with) = verbs.into_iter().find_map(|verb| {
        let rest = &words[verb.len()..];
        subject(rest, ENOUGH.contains(verb))
    })?;
    Some(Record {
        what,
        with,
        wait,
        then,
    })
}

/// What is recorded, and what with it. `is_enough`: without a word it is the window in front, because that shows the least.
fn subject(words: &[&str], is_enough: bool) -> Option<(What, With)> {
    if let Some(with) = only_sound(words) {
        return Some((What::OnlySound, with));
    }
    let is_with =
        |word: &&str| matches!(*word, "with" | "without" | "including" | "using" | "plus");
    // The first "with" that leaves names which are known. "And my voice" says it, too.
    let joints = words
        .iter()
        .enumerate()
        .filter(|(_, it)| is_with(it) || **it == "and");
    let joints = joints.map(|(at, _)| at).chain([words.len()]);
    let found = joints.into_iter().find_map(|at| {
        let with = sources(&words[at..])?;
        let what = match &words[..at] {
            [] if is_enough => What::Front,
            [] => return None,
            thing => what(thing)?,
        };
        Some((what, with))
    });
    // "My voice and the screen".
    found.or_else(|| {
        let and = words.iter().rposition(|it| *it == "and")?;
        let (names, thing) = (&words[..and], &words[and + 1..]);
        Some((what(thing)?, sources(names)?))
    })
}

fn what(words: &[&str]) -> Option<What> {
    match words {
        ["what", "i", "do"]
        | ["what", "i", "am", "doing"]
        | ["what", "im", "doing"]
        | ["what", "happens"]
        | ["what", "happens", "on", "screen"]
        | ["everything", "i", "do"]
        | ["everything", "that", "happens"] => return Some(What::Screen),
        // A camera alone, and words that are no window.
        ["it"] | ["a", ..] | ["an", ..] if !says_by_hand(words) => return None,
        _ => {}
    }
    Some(match place(words)? {
        taking::What::Front | taking::What::LongPage => What::Front,
        taking::What::App(name) => What::App(name),
        taking::What::Screen => What::Screen,
        taking::What::Display(number) => What::Display(number),
        taking::What::Area(place) => What::Area(place),
        taking::What::AreaByHand => What::AreaByHand,
        taking::What::Control(_) | taking::What::LastArea => return None,
    })
}

/// "An area" and "a part of the screen". "A song" and "a call" are something else.
fn says_by_hand(words: &[&str]) -> bool {
    matches!(place(words), Some(taking::What::AreaByHand))
}

/// "Only my voice", "my voice", "only the sound of the computer", "my voice and the sound of the computer".
fn only_sound(words: &[&str]) -> Option<With> {
    let sounds = match sounds_alone(words) {
        Some(sounds) if sounds.is_empty() => vec![Source::Voice, Source::Computer],
        Some(sounds) => sounds,
        None => sounds_by_name(words)?,
    };
    let mut with = With {
        my_voice: false,
        computer: false,
        camera: false,
        pointer: false,
    };
    for source in sounds {
        with.set(source, true);
    }
    Some(with)
}

/// What somebody wants to hear who says that there is no picture: "only my voice", "my voice without a picture". None of the two by its
/// name for "only sound". Nothing if no word says that there is no picture, or if anything else is in these words, which come without
/// "the" and "my".
pub(crate) fn sounds_alone(words: &[&str]) -> Option<Vec<Source>> {
    let words = match words {
        ["only", words @ ..]
        | [words @ .., "only"]
        | [words @ .., "without", "a" | "any", "picture" | "video"]
        | [words @ .., "without", "picture" | "video" | "screen"] => words,
        _ => return None,
    };
    if matches!(words, ["sound" | "audio" | "sounds"]) {
        return Some(Vec::new());
    }
    let sounds: Option<Vec<_>> = items(words).map(|item| sound(&item.join(" "))).collect();
    sounds.filter(|sounds| !sounds.is_empty())
}

/// The same behind "record" and everything else that begins a recording.
pub(crate) fn records_sounds_alone(words: &[&str]) -> Option<Vec<Source>> {
    let mut behind = VERBS.iter().filter_map(|verb| words.strip_prefix(*verb));
    behind.find_map(sounds_alone)
}

/// "My voice and the sound of the computer". It says nothing about the picture, so each sound has to be named without a doubt.
fn sounds_by_name(words: &[&str]) -> Option<Vec<Source>> {
    // "Record the sound" alone: nobody knows which one.
    let is_any = |item: &[&str]| matches!(item, ["sound" | "audio" | "sounds"]);
    let named = items(words).map(|item| match is_any(item) {
        true => None,
        false => sound(&item.join(" ")),
    });
    let sounds = named.collect::<Option<Vec<_>>>()?;
    // "Record the computer" can mean its screen.
    let says_sound = words
        .iter()
        .any(|it| it.starts_with("sound") || *it == "audio");
    let is_clear = sounds.contains(&Source::Voice) || !sounds.is_empty() && says_sound;
    is_clear.then_some(sounds)
}

fn sound(name: &str) -> Option<Source> {
    match () {
        () if VOICE.contains(&name) => Some(Source::Voice),
        () if COMPUTER.contains(&name) => Some(Source::Computer),
        () => None,
    }
}

fn items<'a, 'b>(words: &'b [&'a str]) -> impl Iterator<Item = &'b [&'a str]> {
    words.split(|it| *it == "and").filter(|it| !it.is_empty())
}

/// "With my voice and the camera in the corner but without the pointer". As usual if nothing is said.
fn sources(words: &[&str]) -> Option<With> {
    let mut with = With::default();
    for (source, is_on) in named_sources(words)? {
        with.set(source, is_on);
    }
    Some(with)
}

/// What is to be recorded and what is not, in the order in which it was said. Without "the" and "my", and nothing if anything else is
/// in these words.
pub(crate) fn named_sources(words: &[&str]) -> Option<Vec<(Source, bool)>> {
    let mut all = Vec::new();
    let mut is_on = true;
    let is_joint = |word: &str| {
        matches!(
            word,
            "with" | "including" | "using" | "plus" | "without" | "no" | "and" | "but" | "also"
        )
    };
    let mut rest = words;
    while let [first, more @ ..] = rest {
        if is_joint(first) {
            is_on = match *first {
                "without" | "no" => false,
                // "Without the camera and the pointer" is without both, and "with no sound" is without it.
                "and" | "also" => is_on,
                _ => true,
            };
            rest = more;
            continue;
        }
        // Nobody hears the comma in "my voice, the sound of the computer and the camera", so the longest name counts.
        let (end, named) = (1..=rest.len().min(LONGEST_NAME))
            .rev()
            .find_map(|end| Some((end, source(&rest[..end], is_on)?)))?;
        all.extend(named);
        rest = &rest[end..];
    }
    Some(all)
}

fn source(name: &[&str], is_on: bool) -> Option<Vec<(Source, bool)>> {
    let (is_only, name) = match name {
        ["only", name @ ..] | [name @ .., "only"] => (true, name),
        name => (false, name),
    };
    // "Without only my voice" is without that one, and says nothing about the other sound.
    let is_only = is_only && is_on;
    let name = name.join(" ");
    let is = |known: &[&str]| known.contains(&&*name);
    let sounds = vec![(Source::Voice, is_on), (Source::Computer, is_on)];
    Some(match () {
        // "Without sound" is without any.
        () if !is_on && is(&["sound", "sounds", "audio", "any sound"]) => sounds,
        () if is(&["both sounds", "both tracks"]) => sounds,
        () if is(&["everything", "all of it"]) && is_on => {
            vec![
                (Source::Voice, true),
                (Source::Computer, true),
                (Source::Camera, true),
            ]
        }
        () if is(VOICE) && is_only => vec![(Source::Voice, true), (Source::Computer, false)],
        () if is(VOICE) => vec![(Source::Voice, is_on)],
        // "Only sound" is not about one of the two.
        () if is(COMPUTER) && is_only && !is(&["sound", "sounds", "audio"]) => {
            vec![(Source::Computer, true), (Source::Voice, false)]
        }
        () if is(COMPUTER) => vec![(Source::Computer, is_on)],
        () if is(CAMERA) => vec![(Source::Camera, is_on)],
        () if is(POINTER) => vec![(Source::Pointer, is_on)],
        _ => return None,
    })
}
