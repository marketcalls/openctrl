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
//!   ever learned.
//! - A recording that began is no task any more. So the bar leaves, and "stop" belongs to the recording.
//! - The bar gets every end as a [`Scene::Studio`](openctrl_core::Scene::Studio) or in words, and nothing comes after that.

pub(super) mod handing;
#[cfg(test)]
mod tests;

use super::Worker;
use super::taking::{Wanted, goes_on};
use crate::ending::{Problem, problem};
use crate::job::{Ended, Job, Tools};
use openctrl_core::film::{Asker, Record, What};
use openctrl_core::{ForStudio, Wish};

impl Worker {
    pub(super) fn records(&self, wish: Wish, record: Record) -> Job {
        self.about_pictures(wish, Wanted::Record(record))
    }
}

/// Only the person gets here, see above. The recording goes on by itself after that.
pub(super) fn begins(record: &Record, tools: &dyn Tools) -> Result<Ended, Problem> {
    if record.what == What::AreaByHand {
        return Ok(goes_on(ForStudio::ChooseAreaOfVideo(record.clone())));
    }
    let rules = tools.rules()?;
    let begun = tools.films().begin(Asker::Person, record, &rules);
    begun.map_err(|why| problem("Nothing is recorded", &why, None))?;
    Ok(goes_on(ForStudio::Records))
}
