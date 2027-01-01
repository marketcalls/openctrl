//! The videos of the person: the recorder, the recordings in the folder of openctrl, and everything that is made of one.
//!
//! Each job goes into a file of its own in the folder beside this one. What is not there yet says so, and does nothing.
//!
//! What this part may rely on:
//!
//! - [`RealTools`](crate::tools::RealTools) makes the one [`Films`] of the app, and the windows, the engine and the ears have the same.
//!   Making it is free: nothing is read before somebody asks for it.
//! - Its videos are in the library of the [`Store`], in the same album and with the same trash as the pictures. `Entry::recording` is
//!   the name of a folder in [`Films::folder`], and nobody else knows what lies there.
//! - Everything that touches the system is in `openctrl_desktop::film`. Its `Trouble` tells the person in whole sentences what they can
//!   do.
//!
//! What the others rely on, beside the rules of [`openctrl_ui::Films`]:
//!
//! - Only [`Films::begin`] starts the recorder. It looks at who asks first, and then whether the sign can be there.
//! - Pictures and videos that are deleted together come back together. So `Deleted` in `pictures/deleted.rs` takes the recording along,
//!   with `film::to_trash`, and [`Became::ThrownAway`](openctrl_ui::Became::ThrownAway) has a number of it.
//! - A folder moves only if nobody has it open: the window for cutting lets go of it before, and this lets go of everything else.
//! - After [`Films::ends`](openctrl_ui::Films::ends) no file is half done.
//! - The voice in a video is no command. `microphone::computer_plays` asks only about other programs, so the ears would take the sound of
//!   the player that [`Films::open`](openctrl_ui::Films::open) gives away for the person. Whoever makes that player tells the ears when
//!   and how loud it plays.

#[cfg(test)]
pub mod tests;

use crate::pictures::Store;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use openctrl_core::album::Id;
use openctrl_core::film::{Asker, Changes, Millis, Record, Source, Steps};
use openctrl_core::safety::Rules;
use openctrl_desktop::film;
use openctrl_picture::Thing;
use openctrl_ui::{May, RunningFilm, SaveFilm, Saving, There, ToCut, Unfinished};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const NOT_YET: &str = "openctrl cannot do this with videos yet.";
const NOT_YOU: &str = "Only you can begin a recording. Say “record the screen”.";
const RECORDS_ALREADY: &str = "A recording runs already. Say “stop recording” first.";
const NO_SIGN: &str =
    "openctrl cannot show that it records, so it does not. Close openctrl and open it again.";

type Sign = UnboundedSender<Arc<dyn RunningFilm>>;

pub struct Films {
    /// Each recording has one of its own in it.
    #[expect(dead_code, reason = "nothing records yet")]
    folder: PathBuf,
    #[expect(dead_code, reason = "nothing records yet")]
    store: Arc<Store>,
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    /// To whoever shows that it records.
    sign: Option<Sign>,
    /// Or the last one.
    running: Option<Arc<dyn RunningFilm>>,
}

impl Films {
    /// `folder` is one of openctrl on this computer, and the recordings get one of their own in it.
    pub fn new(folder: &Path, store: Arc<Store>) -> Films {
        Films {
            folder: folder.join("recordings"),
            store,
            now: Mutex::default(),
        }
    }

    /// Nobody leaves anything half done in here.
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl openctrl_ui::Films for Films {
    fn begin(
        &self,
        asker: Asker,
        _: &Record,
        rules: &Rules,
    ) -> Result<Arc<dyn RunningFilm>, String> {
        if asker != Asker::Person || rules.agent.is_some() {
            return Err(NOT_YOU.into());
        }
        let now = self.now();
        let runs = |film: &Arc<dyn RunningFilm>| film.became().is_none();
        if now.running.as_ref().is_some_and(runs) {
            return Err(RECORDS_ALREADY.into());
        }
        if now.sign.as_ref().is_none_or(Sign::is_closed) {
            return Err(NO_SIGN.into());
        }
        Err(NOT_YET.into())
    }

    fn begun(&self) -> Option<UnboundedReceiver<Arc<dyn RunningFilm>>> {
        let mut now = self.now();
        if now.sign.is_some() {
            return None;
        }
        let (sign, begun) = unbounded();
        now.sign = Some(sign);
        Some(begun)
    }

    fn running(&self) -> Option<Arc<dyn RunningFilm>> {
        self.now().running.clone()
    }

    fn there(&self) -> There {
        let film::There {
            screen,
            voice,
            computer,
            camera,
            ..
        } = film::what_is_there();
        There {
            screen: may(screen),
            voice: may(voice),
            computer: may(computer),
            camera: may(camera),
        }
    }

    fn ask_for(&self, _: Source, answered: Box<dyn Fn() + Send>) {
        answered();
    }

    fn open(&self, _: &Id) -> Result<ToCut, String> {
        Err(NOT_YET.into())
    }

    fn read(&self, _: &Id, _: &Changes, _: Millis) -> Result<Vec<Thing>, String> {
        Err(NOT_YET.into())
    }

    fn keep_changes(&self, _: &Id, _: &Changes, _: &Steps) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    fn save(&self, _: &Id, _: &SaveFilm) -> Result<Arc<dyn Saving>, String> {
        Err(NOT_YET.into())
    }

    fn copy(&self, _: &Id) -> Result<Arc<dyn Saving>, String> {
        Err(NOT_YET.into())
    }

    fn for_an_app(&self, _: &Id) -> Result<Arc<dyn Saving>, String> {
        Err(NOT_YET.into())
    }

    fn how_large(&self, _: &Id, _: &SaveFilm) -> Result<String, String> {
        Err(NOT_YET.into())
    }

    fn as_picture(&self, _: &Id, _: Millis) -> Result<Id, String> {
        Err(NOT_YET.into())
    }

    fn unfinished(&self) -> Vec<Unfinished> {
        Vec::new()
    }

    fn ends(&self) {
        film::end_all_savings();
    }
}

fn may(may: film::May) -> May {
    match may {
        film::May::Yes => May::Yes,
        film::May::AsksFirst => May::AsksFirst,
        film::May::No(why) => May::No(why),
    }
}
