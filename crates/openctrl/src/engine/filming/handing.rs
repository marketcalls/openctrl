//! A finished video goes into another app: "insert it" and "send it to Mara". It goes the way of pictures, as a file on the clipboard, with
//! every check before each key. Only, the file has to be made first, and that can take minutes. Meanwhile the person goes on with whatever
//! they do.

#[cfg(test)]
mod tests;

use crate::ending::{Problem, problem};
use crate::engine::taking::orders::Asks;
use crate::engine::taking::sending::Handed;
use crate::engine::taking::{Wanted, inserting::Work};
use crate::engine::{LocalEngine, System};
use crate::face::Face;
use crate::job::{Ended, Tools};
use openctrl_core::album::Id;
use openctrl_core::insert::{Loan, Place, Thing};
use openctrl_core::safety::Told;
use openctrl_core::screen::{Signal, Trouble};
use openctrl_core::task::{Outcome, Person};
use openctrl_core::{Progress, Scene};
use openctrl_ui::{AboutVideo, Made, Saving, Show};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// How often it looks how far the file is, and whether the person stops it.
const MOMENT: Duration = Duration::from_millis(50);
const ELSEWHERE: &str = "The video is ready, but another window is in front now, so I did not paste it.\nGo to the place where it should be, \
                         and say “insert it” again.";
const CHANGED: &str =
    "You changed the video meanwhile, so I did not take the old one.\nSay it again.";
const NO_FILE: &str = "The file of the video is not there.\nSay it again.";

impl<S: System> LocalEngine<S> {
    /// What the windows for videos want. Only "send it to Mara" is a task of the AI.
    pub(in crate::engine) fn about_video(&self, about: AboutVideo, show: Show) {
        // With the words that the person would say for a button.
        let (wish, wanted) = match about {
            AboutVideo::Send(wish, id) => return self.sends(&wish, Handed::Video(id), show),
            AboutVideo::Record(record) => ("record a video".into(), Wanted::Record(record)),
            AboutVideo::Insert(id) => ("insert the video".into(), Wanted::InsertVideo(id)),
            AboutVideo::Orders(asked) => {
                let wish = asked.words.clone();
                (wish, Wanted::Orders(Asks::Cutting(asked), false))
            }
        };
        self.carries_out(&*wish, wanted, show);
    }
}

/// The finished file, as the video looks now.
pub(in crate::engine) struct File {
    path: PathBuf,
    /// Knows whether the person changes the video after that.
    made: Arc<dyn Saving>,
    /// It was not there yet, and the person may have done something else since.
    was_awaited: bool,
}

impl File {
    /// As `lend` of [`insert`](openctrl_core::insert::insert).
    pub fn lend(&self, tools: &dyn Tools) -> Result<Box<dyn Loan>, String> {
        self.is_wanted()?;
        let made = self.made.clone();
        let lent = tools.lend_file(&self.path)?;
        Ok(Box::new(OfVideo { lent, made }))
    }

    /// What to say if the person has changed the video since.
    fn is_wanted(&self) -> Result<(), String> {
        match self.made.is_outdated() {
            true => Err(CHANGED.into()),
            false => Ok(()),
        }
    }
}

/// The file of a video on the clipboard. It can take half a minute until somebody pastes it.
struct OfVideo {
    lent: Box<dyn Loan>,
    made: Arc<dyn Saving>,
}

impl Loan for OfVideo {
    fn is_there(&self) -> bool {
        self.lent.is_there()
    }

    fn is_outdated(&self) -> bool {
        self.made.is_outdated()
    }

    fn give_back(self: Box<Self>) {
        self.lent.give_back();
    }

    fn give_back_later(self: Box<Self>) {
        self.lent.give_back_later();
    }
}

pub(in crate::engine) enum NoFile {
    /// By the person, and nothing is left of it.
    Stopped,
    Because(String),
}

/// Blocks until it is there, and shows how far it is.
pub(in crate::engine) fn file_of(
    id: &Id,
    tools: &dyn Tools,
    face: &mut Face,
    signal: &Signal,
) -> Result<File, NoFile> {
    let making = tools.films().for_an_app(id).map_err(NoFile::Because)?;
    let was_awaited = making.result().is_none();
    match wait(&making, face, signal) {
        Made::Stopped => Err(NoFile::Stopped),
        Made::Done(Err(why)) => Err(NoFile::Because(why)),
        Made::Done(Ok(_)) => {
            let path = making.file();
            let path = path.ok_or_else(|| NoFile::Because(NO_FILE.into()))?;
            Ok(File {
                path,
                made: making,
                was_awaited,
            })
        }
    }
}

fn wait(making: &Arc<dyn Saving>, face: &mut Face, signal: &Signal) -> Made {
    let mut shown = None;
    loop {
        if signal.check() == Err(Trouble::Stopped) {
            making.stop();
            return Made::Stopped;
        }
        if let Some(made) = making.result() {
            return made;
        }
        // Not all of it before it is over, and a mistake in it becomes 0 here.
        let percent = (making.progress() * 100.0).clamp(0.0, 99.0) as u32;
        if shown != Some(percent) {
            face.show(Scene::Working(Progress {
                title: format!("Getting the video ready, {percent} percent"),
                ..Progress::default()
            }));
            shown = Some(percent);
        }
        thread::sleep(MOMENT);
    }
}

/// Into the app that was used before. One key pastes it, and nothing is sent. The place is the one that was there when they said so: if they
/// went to another window while the file was made, this waits for their hands and brings the right one back.
pub(in crate::engine) fn insert(
    id: &Id,
    told: &Told,
    tools: &dyn Tools,
    face: &mut Face,
    signal: &Signal,
    begins: &dyn Fn(bool),
) -> Result<Ended, Problem> {
    let _watch = tools.watch(signal)?;
    let mut work = Work::new(tools, signal)?;
    begins(false);
    let found = work.goes_on(face, |hands| Place::find(Thing::Video, told, hands));
    let mut place = match found {
        Ok(place) => place,
        Err(end) => return Ok(work.ends(end)),
    };
    let file = match file_of(id, tools, face, signal) {
        Ok(file) => file,
        Err(NoFile::Stopped) => return Ok(work.ends(Outcome::Stopped)),
        Err(NoFile::Because(why)) => {
            return Err(problem("I could not insert the video", &why, None));
        }
    };
    work.renews_the_rules(tools)?;
    let lend = &mut || file.lend(tools);
    let pasted = work.goes_on(face, |hands| {
        if file.was_awaited {
            file.is_wanted().map_err(Outcome::Said)?;
            place.look_again(told, hands)?;
        }
        Ok(place.paste(lend, told, hands))
    });
    Ok(work.ends(match pasted {
        Err(Outcome::Stuck(Trouble::LostFocus(_))) => Outcome::Said(ELSEWHERE.into()),
        Ok(end) | Err(end) => end,
    }))
}
