//! Ways of taking a picture or a video that have a name: "keep this as my report picture", and later "take my report picture".
//! Only data, which the settings keep.

use crate::editor::Format;
use crate::spoken::usual::sounds_like;
use crate::spoken::{plain_words, words_with_places};
use crate::{indian, local};
use serde::{Deserialize, Serialize};

/// What is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// The person chooses it each time.
    #[default]
    Area,
    Window,
    Screen,
    /// The whole page, also what is further down.
    LongPage,
    /// Only the words in an area.
    Words,
    VideoOfArea,
    VideoOfWindow,
    VideoOfScreen,
    /// A recording without a picture.
    OnlySound,
}

impl What {
    /// Whether it is recorded and not taken.
    pub fn is_video(self) -> bool {
        matches!(
            self,
            What::VideoOfArea | What::VideoOfWindow | What::VideoOfScreen | What::OnlySound
        )
    }

    fn in_words(self) -> &'static str {
        match self {
            What::Area => "an area",
            What::Window => "the window",
            What::Screen => "the whole screen",
            What::LongPage => "the whole page",
            What::Words => "the words in an area",
            What::VideoOfArea => "a video of an area",
            What::VideoOfWindow => "a video of the window",
            What::VideoOfScreen => "a video of the whole screen",
            What::OnlySound => "only sound",
        }
    }
}

/// What happens with it right after it was taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Then {
    #[default]
    Edit,
    Copy,
    Save,
    /// Only for a video. It is in the library, no window opens, and the bar offers to open it.
    Keep,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Way {
    pub what: What,
    pub pointer: bool,
    /// Before it is taken, to open a menu for example.
    pub wait_seconds: u32,
    pub then: Then,
    /// How it is saved. Nothing means as always.
    pub saved_as: Option<SavedAs>,
    /// These three are only for videos.
    pub my_voice: bool,
    pub computer_sound: bool,
    pub camera: bool,
}

/// The same as [`Format`], as the settings write it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedAs {
    Png,
    Jpeg,
    Pdf,
}

impl From<SavedAs> for Format {
    fn from(as_what: SavedAs) -> Format {
        match as_what {
            SavedAs::Png => Format::Png,
            SavedAs::Jpeg => Format::Jpeg,
            SavedAs::Pdf => Format::Pdf,
        }
    }
}

impl Way {
    /// "The window with the pointer after 3 seconds, ready to copy". So the person hears what was kept.
    pub fn in_words(&self) -> String {
        let mut with = Vec::new();
        let is_video = self.what.is_video();
        let has_picture = self.what != What::OnlySound;
        for (is_on, name) in [
            (has_picture && self.pointer, "the pointer"),
            (is_video && self.my_voice, "your voice"),
            (is_video && self.computer_sound, "the sound of the computer"),
            (is_video && has_picture && self.camera, "the camera"),
        ] {
            if is_on {
                with.push(name);
            }
        }
        let mut words = self.what.in_words().to_owned();
        if let Some((last, others)) = with.split_last() {
            words = match has_picture {
                true => words + " with ",
                false => "only ".into(),
            };
            if !others.is_empty() {
                words += &others.join(", ");
                words += " and ";
            }
            words += last;
        }
        match self.wait_seconds {
            0 => {}
            1 => words += " after a second",
            seconds => words += &format!(" after {seconds} seconds"),
        }
        words += match self.then {
            Then::Edit if is_video => ", opened at once",
            Then::Edit | Then::Keep => "",
            Then::Copy => ", copied at once",
            Then::Save => ", saved at once",
        };
        words
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    /// As the person said it, without "my".
    pub name: String,
    #[serde(default)]
    pub way: Way,
}

/// In the order in which they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Presets(Vec<Preset>);

impl From<Vec<Preset>> for Presets {
    fn from(all: Vec<Preset>) -> Presets {
        Presets(all)
    }
}

/// More than anybody can remember the names of.
const MOST: usize = 50;
const LONGEST_NAME: usize = 60;

impl Presets {
    pub fn all(&self) -> &[Preset] {
        &self.0
    }

    /// Also if the name was heard a little wrong, but then only if no second one is as near.
    pub fn find(&self, name: &str) -> Option<&Preset> {
        self.place(name).map(|at| &self.0[at])
    }

    /// Word for word.
    fn exactly(&self, name: &str) -> Option<usize> {
        let name = bare(name);
        self.0.iter().position(|it| bare(&it.name) == name)
    }

    fn place(&self, name: &str) -> Option<usize> {
        if let Some(at) = self.exactly(name) {
            return Some(at);
        }
        let name = joined(&bare(name));
        if name.is_empty() {
            return None;
        }
        let names = self.0.iter().map(|it| joined(&bare(&it.name)));
        // "Lesson 2" is never "lesson 3".
        let digits = |text: &str| -> String { text.chars().filter(|c| c.is_numeric()).collect() };
        let near = names.enumerate().filter_map(|(at, it)| {
            let apart = sounds_like(&name, &it).filter(|_| digits(&it) == digits(&name))?;
            Some((apart, at))
        });
        let mut near: Vec<_> = near.collect();
        near.sort_unstable();
        match near[..] {
            [(_, at)] => Some(at),
            [(apart, at), (next, _), ..] if apart < next => Some(at),
            _ => None,
        }
    }

    /// One with exactly this name is replaced, and comes back from here for Undo.
    pub fn keep(&mut self, name: &str, way: Way) -> Result<Option<Preset>, String> {
        let name = checked(name)?;
        if let Some(at) = self.exactly(&name) {
            return Ok(Some(std::mem::replace(
                &mut self.0[at],
                Preset { name, way },
            )));
        }
        if self.0.len() >= MOST {
            return Err(format!(
                "You have {MOST} of them already. Say “forget my”, and the name of one that you do not need."
            ));
        }
        self.0.push(Preset { name, way });
        Ok(None)
    }

    /// Only word for word: what was thrown away by mistake has to be made again.
    pub fn forget(&mut self, name: &str) -> Option<Preset> {
        self.exactly(name).map(|at| self.0.remove(at))
    }

    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = checked(to)?;
        let at = self.exactly(from).ok_or_else(|| self.unknown(from))?;
        if self.exactly(&to).is_some_and(|other| other != at) {
            return Err(format!(
                "There is another one that is called “{to}”. Say another name."
            ));
        }
        self.0[at].name = to;
        Ok(())
    }

    /// What to say when there is no such name.
    pub fn unknown(&self, name: &str) -> String {
        let names: Vec<_> = self.0.iter().map(|it| format!("“{}”", it.name)).collect();
        match names.is_empty() {
            true => "You have not kept a way of taking pictures yet. Take one, and say “keep this as my report picture”.".into(),
            false => format!(
                "I know no “{}”. You have {}.",
                name.trim(),
                names.join(", ")
            ),
        }
    }
}

/// A name that can be said later, and then means only this.
fn checked(name: &str) -> Result<String, String> {
    let words = words_with_places(name);
    let start = words.iter().find(|(_, word)| !is_article(word));
    let name = match (start, words.last()) {
        (Some((first, _)), Some((last, _))) => &name[first.start..last.end],
        _ => return Err("It needs a name. Say “keep this as my report picture”.".into()),
    };
    if name.chars().count() > LONGEST_NAME {
        return Err("This name is too long to remember. Say a shorter one.".into());
    }
    let means_something = ["take", "take a", "record", "make"]
        .iter()
        .any(|verb| local::read(&format!("{verb} {name}")).is_some());
    let is_plain = bare(name).iter().all(|word| is_plain(word));
    if means_something || is_plain {
        return Err(format!(
            "“{name}” means something else already. Say another name, such as “my report picture”."
        ));
    }
    Ok(name.into())
}

/// "My report picture" and "my lesson video", and not "a draft": somebody who says "keep this as" can mean anything, and here only a
/// way of taking one.
pub fn names_one(name: &str) -> bool {
    const KINDS: [&str; 7] = [
        "picture",
        "pictures",
        "screenshot",
        "photo",
        "image",
        "video",
        "recording",
    ];
    ends_with(name, &KINDS)
}

/// "My lecture sound", for what was recorded without a picture. Only to be asked while a picture or a video is in front, because elsewhere
/// it can be the sound of an alarm.
pub fn names_a_sound(name: &str) -> bool {
    ends_with(name, &["sound", "audio"])
}

fn ends_with(name: &str, kinds: &[&str]) -> bool {
    let words = bare(name);
    let is_kind = |word: &String| kinds.contains(&word.as_str());
    words.last().is_some_and(is_kind) && !words.iter().all(is_kind)
}

/// The words in which any picture is asked for.
fn is_plain(word: &str) -> bool {
    const PLAIN: [&str; 16] = [
        "picture",
        "pictures",
        "screenshot",
        "screen",
        "shot",
        "video",
        "recording",
        "area",
        "window",
        "page",
        "whole",
        "long",
        "words",
        "one",
        "it",
        "this",
    ];
    PLAIN.contains(&word)
}

fn is_article(word: &str) -> bool {
    ["my", "the", "a", "an", "our", "as"].contains(&word)
}

/// The words that count when two names are compared.
fn bare(name: &str) -> Vec<String> {
    let mut words = plain_words(name);
    let articles = words.iter().take_while(|word| is_article(word)).count();
    words.drain(..articles);
    words
}

fn joined(words: &[String]) -> String {
    words.join(" ")
}

/// What somebody says about these ways.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// The way in which the last picture was taken, or the one that is set now.
    Keep(String),
    Take(Preset),
    Forget(Preset),
    /// The one that is meant, and its new name.
    Rename(Preset, String),
    List,
}

/// Only names that are kept count as such, so that "take my order" stays what it is.
pub fn read(text: &str, presets: &Presets) -> Option<Said> {
    let words = words_with_places(text);
    let all: Vec<_> = words.iter().map(|(_, word)| word.as_str()).collect();
    let behind = |at: usize| -> Option<&str> {
        let (first, last) = (words.get(at)?, words.last()?);
        Some(&text[first.0.start..last.0.end])
    };
    let known = |at: usize| presets.find(behind(at)?).cloned();
    let (all, start) = match &all[..] {
        ["please", rest @ ..] => (rest, 1),
        rest => (rest, 0),
    };
    match all {
        ["keep" | "remember", "this" | "that" | "it", "as", _, ..] => {
            behind(start + 3).map(|name| Said::Keep(name.into()))
        }
        ["keep" | "remember", "this" | "that", "way", "as", _, ..] => {
            behind(start + 4).map(|name| Said::Keep(name.into()))
        }
        ["take" | "make" | "record" | "start" | "use", _, ..] if local::read(text).is_none() => {
            known(start + 1).map(Said::Take)
        }
        ["forget" | "delete" | "remove", _, ..] => {
            let at = presets.exactly(behind(start + 1)?)?;
            Some(Said::Forget(presets.0[at].clone()))
        }
        ["rename" | "call", _, ..] => rename(text, &words[start..], presets),
        ["show" | "list", "my", "presets"]
        | ["which" | "what", "presets", "do", "i", "have"]
        | ["my", "presets"] => Some(Said::List),
        // "My report picture" alone asks for it as well, but only word for word.
        _ => {
            let name = indian::album::what_to_take(text);
            let name = name.as_deref().unwrap_or(text);
            let at = presets
                .exactly(name)
                .filter(|_| local::read(text).is_none())?;
            Some(Said::Take(presets.0[at].clone()))
        }
    }
}

/// "Call this my voice note", for what is chosen on the screen now. Only to be asked while something is chosen: elsewhere "this" can be a
/// file or a person. "My" has to be there, because "call it a day" gives nothing a name.
pub fn calls_this(text: &str) -> Option<Said> {
    let words = words_with_places(text);
    let all: Vec<_> = words.iter().map(|(_, word)| word.as_str()).collect();
    let start = match all[..] {
        ["call" | "name", "this" | "that" | "it", "my", _, ..] => 2,
        [
            "please",
            "call" | "name",
            "this" | "that" | "it",
            "my",
            _,
            ..,
        ] => 3,
        _ => return None,
    };
    let name = &text[words[start].0.start..words.last()?.0.end];
    Some(Said::Keep(name.into()))
}

/// What to say to somebody who wants to forget one that is not there. Nothing if it can be about something else: a picture can be
/// deleted, but only one of these ways can be forgotten.
pub fn forgets_an_unknown_one(text: &str, presets: &Presets) -> Option<String> {
    let words = words_with_places(text);
    let all: Vec<_> = words.iter().map(|(_, word)| word.as_str()).collect();
    let start = match all[..] {
        ["forget", "my", _, ..] => 2,
        ["please", "forget", "my", _, ..] => 3,
        _ => return None,
    };
    let name = &text[words[start].0.start..words.last()?.0.end];
    let is_unknown = names_one(name) && presets.exactly(name).is_none();
    is_unknown.then(|| presets.unknown(name))
}

/// "Rename my report picture to weekly picture", "call my report picture weekly picture".
fn rename(
    text: &str,
    words: &[(std::ops::Range<usize>, String)],
    presets: &Presets,
) -> Option<Said> {
    let end = words.last()?.0.end;
    let (is_call, start) = (words[0].1 == "call", words.get(1)?.0.start);
    let splits = words
        .iter()
        .enumerate()
        .skip(2)
        .filter_map(|(at, (_, word))| {
            let next = if is_call {
                at
            } else if word == "to" || word == "as" {
                at + 1
            } else {
                return None;
            };
            let old = text[start..words[at - 1].0.end].trim();
            Some((old, text[words.get(next)?.0.start..end].trim()))
        });
    let mut found = splits.filter_map(|(old, new)| {
        let at = presets.exactly(old)?;
        Some(Said::Rename(presets.0[at].clone(), new.into()))
    });
    found.next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Way {
        Way {
            what: What::Window,
            pointer: true,
            wait_seconds: 3,
            then: Then::Copy,
            saved_as: Some(SavedAs::Jpeg),
            ..Way::default()
        }
    }

    fn some() -> Presets {
        let mut presets = Presets::default();
        presets.keep("my report picture", window()).unwrap();
        let lesson = Way {
            what: What::VideoOfScreen,
            my_voice: true,
            ..Way::default()
        };
        presets.keep("Lesson Video", lesson).unwrap();
        presets
    }

    fn name(said: Option<Said>) -> Option<String> {
        match said? {
            Said::Take(preset) => Some(preset.name),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn whoever_forgets_an_unknown_one_hears_which_there_are() {
        for text in [
            "forget my weekly picture",
            "Please forget my weekly picture.",
        ] {
            let told = forgets_an_unknown_one(text, &some()).unwrap();
            assert!(told.contains("no “weekly picture”") && told.contains("“report picture”"));
        }
        // These are there, or about something else, such as what the AI remembers.
        for text in [
            "forget my report picture",
            "forget my birthday",
            "forget it",
            "delete my profile picture",
            "forget my picture",
        ] {
            assert_eq!(forgets_an_unknown_one(text, &some()), None, "{text}");
        }
    }

    #[test]
    fn some_names_can_only_be_for_a_picture_or_a_video() {
        for name in [
            "my report picture",
            "weekly screenshot",
            "The Cabin Photo",
            "my lesson video",
        ] {
            assert!(names_one(name), "{name}");
        }
        for name in [
            "a draft",
            "a picture",
            "picture",
            "my video",
            // An app can have one, too. It counts only beside what openctrl recorded.
            "my alarm sound",
            "picture of the cabin",
            "",
        ] {
            assert!(!names_one(name), "{name}");
        }
    }

    #[test]
    fn a_way_is_kept_under_its_name_and_comes_back_by_voice() {
        let presets = some();
        assert_eq!(presets.find("report picture").unwrap().way, window());
        for said in [
            "take my report picture",
            "Take my Report Picture.",
            "please take the report picture",
            "my report picture",
            "take my rapport picture",
            "मेरी report picture लो",
            "en report picture edu",
        ] {
            assert_eq!(
                name(read(said, &presets)),
                Some("report picture".into()),
                "{said}"
            );
        }
        assert_eq!(
            name(read("record my lesson video", &presets)),
            Some("Lesson Video".into())
        );
        assert_eq!(
            read("keep this as my report picture", &Presets::default()),
            Some(Said::Keep("my report picture".into()))
        );
        assert_eq!(read("which presets do I have?", &presets), Some(Said::List));
    }

    #[test]
    fn what_means_something_else_stays_that() {
        let presets = some();
        for said in [
            "",
            "take a screenshot",
            "take a picture of the window",
            "take my order",
            "take a break",
            "my report",
            "picture",
            "keep this",
            "keep it up",
            "delete my report",
            "rename the file to report picture",
            "call Sam",
            "write a report picture",
        ] {
            assert_eq!(read(said, &presets), None, "{said}");
        }
    }

    #[test]
    fn it_can_be_replaced_renamed_and_forgotten() {
        let mut presets = some();
        let before = presets.keep("the Report picture", Way::default()).unwrap();
        assert_eq!(before.unwrap().way, window());
        assert_eq!(presets.all().len(), 2);
        let report = presets.find("report picture").unwrap().clone();
        for said in [
            "rename my report picture to weekly picture",
            "call my report picture weekly picture",
        ] {
            let meant = Said::Rename(report.clone(), "weekly picture".into());
            assert_eq!(read(said, &presets), Some(meant), "{said}");
        }
        presets
            .rename("report picture", "my weekly picture")
            .unwrap();
        assert!(presets.find("weekly picture").is_some());
        assert!(presets.rename("weekly picture", "lesson video").is_err());
        assert!(presets.rename("holiday", "trip").is_err());
        let weekly = presets.find("weekly picture").unwrap().clone();
        assert_eq!(
            read("forget my weekly picture", &presets),
            Some(Said::Forget(weekly.clone()))
        );
        assert_eq!(presets.forget("weekly picture"), Some(weekly));
        assert_eq!(presets.forget("weekly picture"), None);
        assert!(presets.unknown("weekly").contains("Lesson Video"));
        assert!(
            Presets::default()
                .unknown("weekly")
                .contains("keep this as")
        );
    }

    /// What sounds almost the same is good enough to take a picture, but not to throw something away.
    #[test]
    fn only_the_exact_name_is_forgotten() {
        let mut presets = some();
        presets.keep("lessons picture", Way::default()).unwrap();
        for said in [
            "delete my last picture",
            "delete my lesson picture",
            "forget my rapport picture",
            "remove the lesson videos",
        ] {
            assert_eq!(read(said, &presets), None, "{said}");
        }
        assert!(read("forget my lessons picture", &presets).is_some());
    }

    /// "Take a screenshot" must never become something else because of a name.
    #[test]
    fn a_name_that_cannot_be_used_is_refused_in_words() {
        let mut presets = Presets::default();
        let long = "very ".repeat(40);
        for name in [
            "",
            " . ",
            "my",
            "screenshot",
            "a picture",
            "the whole screen",
            &long,
        ] {
            let why = presets.keep(name, Way::default()).unwrap_err();
            assert!(why.ends_with('.'), "{name}: {why}");
        }
        for number in 0..MOST {
            presets
                .keep(&format!("way {number}"), Way::default())
                .unwrap();
        }
        assert!(presets.keep("one more way", Way::default()).is_err());
        assert_eq!(presets.all().len(), MOST);
    }

    /// Elsewhere these can be about a file or a person.
    #[test]
    fn what_is_chosen_can_be_called_something() {
        for (said, expected) in [
            ("call this my voice note", Some("my voice note")),
            ("Call it my Voice Note.", Some("my Voice Note")),
            ("please name this my voice note", Some("my voice note")),
            ("call that my report picture", Some("my report picture")),
            ("call this number", None),
            ("call my mother", None),
            ("call it a day", None),
            ("call this my", None),
            ("call it", None),
            ("", None),
        ] {
            let meant = expected.map(|name| Said::Keep(name.into()));
            assert_eq!(calls_this(said), meant, "{said}");
            assert_eq!(read(said, &Presets::default()), None, "{said}");
        }
    }

    #[test]
    fn two_names_that_sound_alike_are_not_guessed() {
        let mut presets = Presets::default();
        for name in ["lesson 2", "lesson 3", "morning shoot", "morning shoots"] {
            presets.keep(name, Way::default()).unwrap();
        }
        assert_eq!(presets.find("lesson 3").unwrap().name, "lesson 3");
        assert_eq!(presets.find("lesson 4"), None);
        assert_eq!(presets.find("morning shoot").unwrap().name, "morning shoot");
    }

    #[test]
    fn the_person_hears_what_was_kept() {
        assert_eq!(
            window().in_words(),
            "the window with the pointer after 3 seconds, copied at once"
        );
        let video = Way {
            what: What::VideoOfArea,
            my_voice: true,
            computer_sound: true,
            camera: true,
            then: Then::Keep,
            ..Way::default()
        };
        assert_eq!(
            video.in_words(),
            "a video of an area with your voice, the sound of the computer and the camera"
        );
        let opened = Way {
            what: What::VideoOfWindow,
            ..Way::default()
        };
        assert_eq!(opened.in_words(), "a video of the window, opened at once");
        for (my_voice, computer_sound, words) in [
            (true, false, "only your voice"),
            (false, true, "only the sound of the computer"),
            (true, true, "only your voice and the sound of the computer"),
            (false, false, "only sound"),
        ] {
            let way = Way {
                what: What::OnlySound,
                my_voice,
                computer_sound,
                ..video.clone()
            };
            assert_eq!(way.in_words(), words);
        }
        let silent = Way {
            what: What::Screen,
            ..video
        };
        assert_eq!(silent.in_words(), "the whole screen");
    }
}
