//! The videos of the person: the recorder, the recordings in the folder of openctrl, and everything that is made of one.
//!
//! | File | Its job |
//! |---|---|
//! | `running.rs` | A recording from its countdown until it is in the library or in the trash |
//! | `looking.rs` | A video for the window for cutting: its player, its timeline, and single pictures |
//! | `making.rs` | Files of it: the one that the person saves, and the one that they copy |
//! | `starting.rs` | What openctrl did not finish before it ended the last time |
//! | `asking.rs` | Lets the system ask for the screen, the microphone and the camera |
//! | `folders.rs` | Where the recordings lie, and where deleted ones wait |
//! | `desk.rs` | The computer around it |
//!
//! What the library itself knows about videos stands in `pictures/videos.rs`.
//!
//! A recording is large: an hour can take some gigabytes. What lies behind a video that was saved stays for 30 days after it was opened
//! or changed the last time, and all of them together need at most 20 GB, see `recordings.rs` of the album in the core. One that was
//! never saved as it looks now never goes by itself, and neither does one that somebody has open.
//!
//! What this part may rely on:
//!
//! - [`RealTools`](crate::tools::RealTools) makes the one [`Films`] of the app, and the windows, the engine and the ears have the same.
//!   Making it is free: nothing is read before somebody asks for it.
//! - Its videos are in the library of the [`Store`], in the same album and with the same trash as the pictures. `Entry::recording` is
//!   the name of a folder in [`Folders`](folders::Folders), and nobody else knows what lies there.
//! - Everything that touches the system is in `openctrl_desktop::film`. Its `Trouble` tells the person in whole sentences what they can
//!   do.
//!
//! What the others rely on, beside the rules of [`openctrl_ui::Films`]:
//!
//! - Only [`Films::begin`] starts the recorder. It looks at who asks first, and then whether the sign can be there.
//! - Pictures and videos that are deleted together come back together. So `Deleted` in `pictures/deleted.rs` takes the recording along,
//!   and [`Became::ThrownAway`](openctrl_ui::Became::ThrownAway) has a number of it.
//! - A folder moves only if nobody has it open: the window for cutting lets go of it before, and this lets go of everything else.
//! - After [`Films::ends`](openctrl_ui::Films::ends) no file is half done.
//! - The voice in a video is no command. `microphone::computer_plays` asks only about other programs, so the player writes down how loud
//!   it is, see `video::aloud`, and the ears leave that out of what they hear, see `voice/own_sound.rs`.

mod asking;
mod desk;
pub mod folders;
mod looking;
mod making;
mod running;
mod starting;
#[cfg(test)]
pub mod tests;

use crate::pictures::Store;
use desk::{Desk, System};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use openctrl_core::album::Id;
use openctrl_core::film::{Asker, Changes, Millis, Record, Source, Steps};
use openctrl_core::safety::Rules;
use openctrl_desktop::film;
use openctrl_picture::Thing;
use openctrl_ui::{May, RunningFilm, SaveFilm, Saving, There, ToCut, Unfinished};
use running::Film;
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

const NOT_YOU: &str = "Only you can begin a recording. Say “record the screen”.";
const RECORDS_ALREADY: &str = "A recording runs already. Say “stop recording” first.";
const NO_SIGN: &str =
    "openctrl cannot show that it records, so it does not. Close openctrl and open it again.";

type Sign = UnboundedSender<Arc<dyn RunningFilm>>;

pub struct Films {
    kit: Arc<Kit>,
    now: Mutex<Now>,
    /// Whoever begins a recording holds this. That takes a moment, and everybody else can ask for the one that runs meanwhile.
    begins: Mutex<()>,
    hears: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

/// What all parts need.
struct Kit {
    store: Arc<Store>,
    desk: Arc<dyn Desk>,
    copies: making::Copies,
    /// The person knows that the changes of these are lost.
    told: Mutex<HashSet<Id>>,
}

#[derive(Default)]
struct Now {
    /// To whoever shows that it records.
    sign: Option<Sign>,
    /// Or the last one.
    running: Option<Arc<Film>>,
}

/// What a mutex holds here is whole after every single change, so a fault elsewhere does not matter.
fn locked<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

fn in_words(why: &film::Trouble) -> String {
    sentence(&why.to_string())
}

/// The others tell the reason, and a person hears a whole sentence.
fn sentence(words: &str) -> String {
    match words.ends_with(['.', '!', '?', '”']) {
        true => words.into(),
        false => format!("{words}."),
    }
}

impl Films {
    /// `settings` is the folder with the settings. The recordings lie in that of the store.
    pub fn new(settings: &Path, store: Arc<Store>) -> Films {
        let settings = settings.to_owned();
        Films::with(store, Arc::new(System { settings }))
    }

    fn with(store: Arc<Store>, desk: Arc<dyn Desk>) -> Films {
        Films {
            kit: Arc::new(Kit {
                store,
                desk,
                copies: making::Copies::default(),
                told: Mutex::default(),
            }),
            now: Mutex::default(),
            begins: Mutex::default(),
            hears: OnceLock::new(),
        }
    }

    /// Without a key and with the bar closed nobody would listen for "stop". `hears` is called with each recording that has begun, and
    /// must not wait for anything.
    pub fn when_one_begins(&self, hears: impl Fn() + Send + Sync + 'static) {
        let _ = self.hears.set(Box::new(hears)); // only once, at the start
    }
}

impl openctrl_ui::Films for Films {
    fn begin(
        &self,
        asker: Asker,
        record: &Record,
        rules: &Rules,
    ) -> Result<Arc<dyn RunningFilm>, String> {
        if asker != Asker::Person || rules.agent.is_some() {
            return Err(NOT_YOU.into());
        }
        let _only_one = locked(&self.begins);
        let (sign, last) = {
            let now = locked(&self.now);
            (now.sign.clone(), now.running.clone())
        };
        if last.is_some_and(|film| film.became().is_none()) {
            return Err(RECORDS_ALREADY.into());
        }
        let sign = sign.filter(|it| !it.is_closed()).ok_or(NO_SIGN)?;
        let film = Film::begin(&self.kit, asker, record, rules)?;
        locked(&self.now).running = Some(film.clone());
        if sign.unbounded_send(film.clone()).is_err() {
            film.stop(); // in its countdown, so nothing is left of it
            return Err(NO_SIGN.into());
        }
        if let Some(hears) = self.hears.get() {
            hears();
        }
        Ok(film)
    }

    fn begun(&self) -> Option<UnboundedReceiver<Arc<dyn RunningFilm>>> {
        let mut now = locked(&self.now);
        if now.sign.is_some() {
            return None;
        }
        let (sign, begun) = unbounded();
        now.sign = Some(sign);
        Some(begun)
    }

    fn running(&self) -> Option<Arc<dyn RunningFilm>> {
        let running = locked(&self.now).running.clone();
        running.map(|film| film as Arc<dyn RunningFilm>)
    }

    fn there(&self) -> There {
        let film::There {
            screen,
            voice,
            computer,
            camera,
            ..
        } = self.kit.desk.there();
        There {
            screen: may(screen),
            voice: may(voice),
            computer: may(computer),
            camera: may(camera),
        }
    }

    fn ask_for(&self, source: Source, answered: Box<dyn Fn() + Send>) {
        self.kit.desk.ask_for(source, answered);
    }

    fn open(&self, id: &Id) -> Result<ToCut, String> {
        looking::open(&self.kit, id)
    }

    fn read(&self, id: &Id, changes: &Changes, at: Millis) -> Result<Vec<Thing>, String> {
        looking::read(&self.kit, id, changes, at)
    }

    fn keep_changes(&self, id: &Id, changes: &Changes, steps: &Steps) -> Result<(), String> {
        making::keep_changes(&self.kit, id, changes, steps)
    }

    fn save(&self, id: &Id, how: &SaveFilm) -> Result<Arc<dyn Saving>, String> {
        Ok(making::save(&self.kit, id, how)?)
    }

    fn copy(&self, id: &Id) -> Result<Arc<dyn Saving>, String> {
        Ok(making::copy(&self.kit, id)?)
    }

    fn for_an_app(&self, id: &Id) -> Result<Arc<dyn Saving>, String> {
        Ok(making::for_an_app(&self.kit, id)?)
    }

    fn how_large(&self, id: &Id, how: &SaveFilm) -> Result<String, String> {
        making::how_large(&self.kit, id, how)
    }

    fn as_picture(&self, id: &Id, at: Millis) -> Result<Id, String> {
        looking::as_picture(&self.kit, id, at)
    }

    fn unfinished(&self) -> Vec<Unfinished> {
        starting::unfinished(&self.kit)
    }

    /// Both take a moment, and whoever ends openctrl waits for 8 seconds at most.
    fn ends(&self) {
        const AT_MOST: Duration = Duration::from_secs(6);
        let running = locked(&self.now).running.clone();
        if let Some(film) = &running {
            film.stop();
        }
        film::end_all_savings(self.kit.store.recordings().all());
        if let Some(film) = running {
            film.wait(AT_MOST);
        }
    }
}

fn may(may: film::May) -> May {
    match may {
        film::May::Yes => May::Yes,
        film::May::AsksFirst => May::AsksFirst,
        film::May::No(why) => May::No(sentence(&why)),
    }
}
