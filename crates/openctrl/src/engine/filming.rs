//! Everything with videos of the screen that is a command: beginning a recording, putting a finished video into the app used before,
//! sending it, and asking the AI for the orders of the window for cutting.
//!
//! How a command gets here: what was said as [`Meaning::Record`](openctrl_core::Meaning::Record), or as the name of a way to record that
//! the person has kept. What the windows want comes by [`Engine::video`](openctrl_ui::Engine::video). Each of them is a command about
//! pictures like those in [`taking`](super::taking), so it ends the command before and runs on a thread of its own.
//!
//! What this part may rely on:
//!
//! - [`Tools::films`] is the same one that the windows and the ears have. What is made of a video there is made of the changes that the
//!   window kept last, so an [`Id`](openctrl_core::album::Id) is enough here.
//! - `inserting`, `sending` and `orders` in `taking/` do the same for a picture, with every check before each key. A video goes the same
//!   way, and not a second one. Only, its file has to be made before, which [`handing`] waits for.
//!
//! What the others rely on:
//!
//! - **This is the only place that calls [`Films::begin`](openctrl_ui::Films::begin).** Words of the person and clicks of theirs get
//!   here. A task of the AI, a saved task and a coding agent have no way to: their steps are carried out elsewhere, and nothing here is
//!   ever learned. There is a test for each of these ways.
//! - A recording that began is no task any more. So the bar leaves, and "stop" belongs to the recording. If a task runs as well,
//!   "stop" ends both.
//! - "Try again" never begins one, see [`SAY_IT_WHOLE`]. It is often said about something else, and a while after.
//! - If several windows have the name that the person said, each gets a number, and the countdown begins when they have said one.
//! - The bar gets every end as a [`Scene::Studio`](openctrl_core::Scene::Studio) or in words, and nothing comes after that.

pub(super) mod handing;
#[cfg(test)]
mod tests;

use super::Worker;
use super::apps::Known;
use super::numbers::Numbers;
use super::taking::{Command, Last, Wanted, ended, goes_on};
use crate::ending::{Problem, problem};
use crate::job::{Ended, Job, Tools};
use openctrl_core::film::{Asker, Choice, Record, What, windows_called};
use openctrl_core::{ForStudio, Scene, Wish, is_the_browser, touch};

/// "Try again" after one that did not begin. Only what is said whole begins one.
pub(super) const SAY_IT_WHOLE: &str =
    "Say once more what I should record, such as “record the screen”";

const NOT_NOW: &str = "Nothing is recorded";
const AREA_LATER: &str = "While I work, the screen cannot get dark for an area. Say “record the screen” or “record this window”";

impl Worker {
    pub(super) fn records(&self, wish: Wish, record: Record, known: &Known) -> Job {
        self.about_pictures(wish, Wanted::Record(in_the_browser(record, known)))
    }
}

/// "Record the browser" means the one that the person has chosen. The core does not know it.
pub(super) fn in_the_browser(mut record: Record, known: &Known) -> Record {
    if let What::App(name) = &mut record.what
        && is_the_browser(name, &known.apps)
        && let Some(browser) = &known.browser
    {
        name.clone_from(&browser.name);
    }
    record
}

/// Only the person gets here, see above. The recording goes on by itself after that.
pub(super) fn begins(record: &Record, tools: &dyn Tools, last: &Last) -> Result<Ended, Problem> {
    if record.what == What::AreaByHand {
        return Ok(goes_on(ForStudio::ChooseAreaOfVideo(record.clone())));
    }
    let choices = windows_for(record, tools);
    if choices.len() > 1 {
        return Ok(asks_which(record.clone(), choices, last));
    }
    starts(record, choices.first(), tools, last)
}

/// The same while a task runs. Numbers on the windows and a dark screen would be in its way, so of several windows it is the one in front.
pub(super) fn begins_beside(
    record: &Record,
    tools: &dyn Tools,
    last: &Last,
) -> Result<Ended, Problem> {
    if record.what == What::AreaByHand {
        return Err(problem(NOT_NOW, AREA_LATER, None));
    }
    starts(record, windows_for(record, tools).first(), tools, last)
}

/// Those of the app that they named. Without a look at the windows, the recorder takes the first one.
fn windows_for(record: &Record, tools: &dyn Tools) -> Vec<Choice> {
    let What::App(name) = &record.what else {
        return Vec::new();
    };
    let shown = tools.pictures().shown();
    shown
        .map(|it| windows_called(name, &it))
        .unwrap_or_default()
}

fn starts(
    record: &Record,
    window: Option<&Choice>,
    tools: &dyn Tools,
    last: &Last,
) -> Result<Ended, Problem> {
    let mut record = record.clone();
    if let Some(window) = window {
        record.what = What::Window(window.window);
    }
    let films = tools.films();
    let begun = films.begin(Asker::Person, &record, &tools.rules()?);
    let film = begun.map_err(|why| problem(NOT_NOW, &why, None))?;
    // It took a moment until it was there for everybody, and the person may have hidden something meanwhile.
    film.set_rules(&tools.rules()?);
    last.was_recorded(&record);
    Ok(goes_on(ForStudio::Records))
}

/// Several windows with the name that the person said, and each has its number on the screen.
pub struct Several {
    record: Record,
    choices: Vec<Choice>,
    last: Last,
}

fn asks_which(record: Record, choices: Vec<Choice>, last: &Last) -> Ended {
    let places = choices.iter().map(|it| it.place).collect();
    let several = Several {
        record,
        choices,
        last: last.clone(),
    };
    Ended {
        numbered: Some(Numbers::Film(several)),
        ..ended(Scene::Numbers(places))
    }
}

impl Several {
    /// The countdown begins only now, also a longer one that they said.
    pub(super) fn chosen(&self, words: &str, wish: &Wish) -> Option<Job> {
        let number = touch::read_one_of(words, self.choices.len())?;
        let mut record = self.record.clone();
        record.what = What::Window(self.choices.get(number)?.window);
        let command = Command::new(Wanted::Record(record), self.last.clone());
        Some(Job::picture(wish.clone(), command))
    }
}
