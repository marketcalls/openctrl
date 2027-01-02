//! The app's side of videos: everything that touches the recorder, the files of a recording, or the player.
//!
//! Its real one is `Films` in `crates/openctrl/src/films.rs`, which the engine and the ears use, too. Tests have one in
//! `tests/films.rs`. Videos lie in the same library as pictures and in the same trash, so a [`Card`](super::Card), a name, a word and
//! [`Pictures::delete`](super::Pictures::delete) are for both, and [`Pictures::bring_back`](super::Pictures::bring_back) brings back
//! either.
//!
//! As with [`Pictures`](super::Pictures), every function may block unless it says otherwise. So nobody calls it on the UI thread:
//! [`Studio::ask_films`](super::Studio::ask_films) runs it in the background and also catches a fault in it. Two can be called at the
//! same time. An error is a whole sentence for the person: what is wrong, and then what they can do.
//!
//! Three rules hold for everybody:
//!
//! - **Only the person begins a recording.** [`Films::begin`] is called in one place, `engine/filming.rs`, for what they said or
//!   clicked just now. The UI asks for it with [`AboutVideo::Record`](crate::AboutVideo::Record).
//! - **No recording without its sign.** [`Films::begun`] hands each of them to the studio, and as long as nobody listens there,
//!   nothing can begin.
//! - **Hidden means gone.** What is made of a video is made of the changes that were kept last, so whoever shows one keeps them first.
//!   Nothing that was made before is used again.

use super::{Deletion, Told};
use crate::film::ToCut;
use futures::channel::mpsc::UnboundedReceiver;
use openctrl_core::album::Id;
use openctrl_core::film::{
    Asker, Changes, During, End, Format, Millis, Order, Record, Said, Seen, Size, Source, State,
    Steps, Use, understand,
};
use openctrl_core::safety::Rules;
use openctrl_picture::Thing;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

pub trait Films: Send + Sync {
    /// Starts to record after the countdown, with the microphone of the settings and with the camera that the system offers. Only for
    /// [`Asker::Person`]: for everybody else, with the rules of a coding agent, while another one runs, and as long as nobody has
    /// [`begun`](Films::begun), it refuses. The studio has the recording before this returns.
    fn begin(
        &self,
        asker: Asker,
        record: &Record,
        rules: &Rules,
    ) -> Result<Arc<dyn RunningFilm>, String>;

    /// Each recording as it begins, whoever asked for it, so that its sign comes onto the screen. Asked for once, at the start, and
    /// returns at once.
    fn begun(&self) -> Option<UnboundedReceiver<Arc<dyn RunningFilm>>>;

    /// The one that runs, or the last one until the next begins. Returns at once, so that the ears can ask for every sentence.
    fn running(&self) -> Option<Arc<dyn RunningFilm>>;

    /// What can be recorded now. Opens nothing and asks nobody.
    fn there(&self) -> There;

    /// Lets the system ask the person for the screen, the microphone or the camera, and opens its settings if it has asked before.
    /// Returns at once. `answered` comes on any thread, and then [`there`](Films::there) says more.
    fn ask_for(&self, source: Source, answered: Box<dyn Fn() + Send>);

    /// To go on cutting it. What was said to openctrl is cut out when it is opened for the first time.
    fn open(&self, id: &Id) -> Result<ToCut, String>;

    /// What is in the finished picture of this moment, for "hide the address". Never what is hidden in these changes.
    fn read(&self, id: &Id, changes: &Changes, at: Millis) -> Result<Vec<Thing>, String>;

    /// This is how it is now. Its small picture, its words and everything that was made of it before go or are made anew.
    fn keep_changes(&self, id: &Id, changes: &Changes, steps: &Steps) -> Result<(), String>;

    /// Makes a file where the system puts its own screenshots. It goes on by itself.
    fn save(&self, id: &Id, how: &SaveFilm) -> Result<Arc<dyn Saving>, String>;

    /// Makes an MP4 and puts that onto the clipboard, for good. At once if [`for_an_app`](Films::for_an_app) has made it already.
    fn copy(&self, id: &Id) -> Result<Arc<dyn Saving>, String>;

    /// The same file for the engine, which puts it into another app: nothing of it gets onto the clipboard, and [`Saving::file`] says
    /// where it is. One that shows the video as it is now is taken again, and the next change takes it away.
    fn for_an_app(&self, id: &Id) -> Result<Arc<dyn Saving>, String>;

    /// Such as "about 14 MB".
    fn how_large(&self, id: &Id, how: &SaveFilm) -> Result<String, String>;

    /// The finished picture of this moment becomes one of the library.
    fn as_picture(&self, id: &Id, at: Millis) -> Result<Id, String>;

    /// What openctrl did not finish before it ended the last time. Recordings are in the library by then, and the halves of files are
    /// gone. Asked for once, at the start.
    fn unfinished(&self) -> Vec<Unfinished>;

    /// openctrl is about to end, or another one begins in its place. What records ends and is kept, and every saving stops. Takes some
    /// seconds at most. It can be called more than once.
    fn ends(&self);
}

/// A recording that runs, for the sign, the ears and the engine at the same time. Everything returns at once. If nobody holds it any
/// more, it goes on: only the person, the time or the disk ends it.
pub trait RunningFilm: Send + Sync {
    /// What was asked for, and with it what comes after the end.
    fn record(&self) -> &Record;

    fn state(&self) -> State;

    /// What the person said to openctrl from `from` to `to`. It is carried out, and the sentence is not in the video. False if it
    /// changes nothing, such as "go on" while it records. Then they said it in their video.
    fn said(&self, what: During, from: Instant, to: Instant) -> bool;

    /// This was for openctrl, such as "openctrl, open the calculator". It is cut out when the video is opened, and one word brings it
    /// back.
    fn own_command(&self, from: Instant, to: Instant);

    fn pause(&self);

    fn go_on(&self);

    /// What was recorded is kept. During the countdown nothing is left of it.
    fn stop(&self);

    /// Whether pressing Esc twice does the same. Not if the system does not let openctrl see the keys, or hides them while somebody types
    /// a password, and then the sign does not say so.
    fn stops_with_escape(&self) -> bool;

    /// It ends and goes into the trash. [`Became::ThrownAway`] says how to bring it back.
    fn throw_away(&self);

    /// A place to find again when it is cut.
    fn mark(&self);

    /// The person has hidden another app, or shown one again.
    fn set_rules(&self, rules: &Rules);

    /// What came of it, as soon as it is over and where it belongs. The files are completed before, which takes a moment.
    fn became(&self) -> Option<Became>;

    /// It is over, but the person did not end it: what it recorded was closed, the time was up, or the disk was full. So they may still
    /// explain something to it, and what they say is no command. This is when it ended, or when they were last heard to go on. Nothing
    /// while it runs, if they ended it, and as soon as they know.
    fn unnoticed(&self) -> Option<Instant>;

    /// They went on until then. Nothing: now they know that it is over. Before the end, it says that the end will not be theirs, whatever
    /// ends it.
    fn set_unnoticed(&self, since: Option<Instant>);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Became {
    /// It is in the library, and this is why it ended.
    Kept { id: Id, length: Millis, end: End },
    /// It is in the trash.
    ThrownAway(Deletion),
    /// Nothing was recorded. Why, or nothing if the person stopped it before it began.
    Nothing(Option<String>),
}

/// A file that is made of a video. It goes on also if nobody holds this any more.
pub trait Saving: Send + Sync {
    /// From 0 to 1.
    fn progress(&self) -> f32;

    /// Nothing is left of the file.
    fn stop(&self);

    /// What to tell the person, once it is over. Nothing was done if they stopped it, and they know that.
    fn result(&self) -> Option<Made>;

    /// Where it is, once it is whole. Only for [`Films::for_an_app`]. All others have told the person where it went.
    fn file(&self) -> Option<PathBuf> {
        None
    }

    /// The video was changed or deleted since then, so this file shows more than the person wants. Only for [`Films::for_an_app`], and to
    /// be asked right before somebody else gets the file.
    fn is_outdated(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Made {
    Done(Told),
    Stopped,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveFilm {
    /// Otherwise its name tells the app and the time.
    pub name: Option<String>,
    pub format: Format,
    pub size: Size,
}

impl SaveFilm {
    /// "Save it", "save this as a small GIF called Our cabin". Nothing if they want something else.
    pub(crate) fn read(words: &str) -> Option<SaveFilm> {
        let Said::Orders(orders) = understand(words, &Seen::default()) else {
            return None;
        };
        let (name, format, size) = match orders.as_slice() {
            [Order::Use(Use::Save(format, size))] => (None, *format, *size),
            [Order::Use(Use::SaveAs(name, format, size))] => (Some(name.clone()), *format, *size),
            _ => return None,
        };
        Some(SaveFilm { name, format, size })
    }
}

/// Each with its own answer, because the person can also record without the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct There {
    pub screen: May,
    pub voice: May,
    pub computer: May,
    pub camera: May,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum May {
    Yes,
    /// The system asks the person when it is used for the first time.
    AsksFirst,
    /// Why not, in words for the person.
    No(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfinished {
    /// openctrl ended while it recorded. What was recorded until then is there.
    Recording(Id),
    /// A file of this video was being made, and this is how the person wanted to call it.
    File { of: Id, name: String },
}
