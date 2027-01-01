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
//!   way, and not a second one.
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

#[cfg(test)]
mod tests;

use super::Worker;
use super::numbers::Numbers;
use super::taking::{Command, Last, Wanted, ended, goes_on};
use crate::ending::{Problem, problem};
use crate::job::{Ended, Job, Tools};
use openctrl_core::film::{Asker, Choice, Record, What, windows_called};
use openctrl_core::{ForStudio, Scene, Wish, is_the_browser, touch};
use openctrl_ui::AboutVideo;

/// "Try again" after one that did not begin. Only what is said whole begins one.
pub(super) const SAY_IT_WHOLE: &str =
    "Say once more what I should record, such as “record the screen”";

impl Worker {
    /// `browser` is the one that the person has chosen. The core does not know it.
    pub(super) fn records(&self, wish: Wish, mut record: Record, known: &super::Known) -> Job {
        if let What::App(name) = &mut record.what
            && is_the_browser(name, &known.apps)
            && let Some(browser) = &known.browser
        {
            name.clone_from(&browser.name);
        }
        self.about_pictures(wish, Wanted::Film(AboutVideo::Record(record)))
    }
}

/// What a window for videos wants, in the words that the person would say for it.
pub(super) fn wish(about: &AboutVideo) -> Wish {
    match about {
        AboutVideo::Record(_) => "record a video".into(),
        AboutVideo::Insert(_) => "insert the video".into(),
        AboutVideo::Send(wish, _) => wish.clone(),
        AboutVideo::Orders(asked) => (&*asked.words).into(),
    }
}

/// Blocks until it is done. A recording goes on after that by itself.
pub(super) fn carry_out(
    about: &AboutVideo,
    tools: &dyn Tools,
    last: &Last,
) -> Result<Ended, Problem> {
    let cannot = |title: &str, text: &str| Err(problem(title, text, None));
    match about {
        AboutVideo::Record(record) => begins(record, tools, last),
        AboutVideo::Insert(_) | AboutVideo::Send(..) => cannot(
            "openctrl cannot put a video into another app yet",
            "Say “copy it”, and then paste it there.",
        ),
        AboutVideo::Orders(_) => cannot(
            "I did not understand what to do with this video",
            "Say it in other words, such as “cut from 12 to 18 seconds”.",
        ),
    }
}

/// Only the person gets here, see above.
fn begins(record: &Record, tools: &dyn Tools, last: &Last) -> Result<Ended, Problem> {
    if record.what == What::AreaByHand {
        return Ok(goes_on(ForStudio::ChooseAreaOfVideo(record.clone())));
    }
    let mut record = record.clone();
    let choices = match &record.what {
        // Without a look at the windows, the recorder takes the first one.
        What::App(name) => tools.pictures().shown().map(|it| windows_called(name, &it)),
        _ => Ok(Vec::new()),
    };
    match &choices.unwrap_or_default()[..] {
        [] => {}
        [only] => record.what = What::Window(only.window),
        several => return Ok(asks_which(record, several.into(), last)),
    }
    let films = tools.films();
    let begun = films.begin(Asker::Person, &record, &tools.rules()?);
    let film = begun.map_err(|why| problem("Nothing is recorded", &why, None))?;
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
        let wanted = Wanted::Film(AboutVideo::Record(record));
        let command = Command::new(wanted, self.last.clone());
        Some(Job::picture(wish.clone(), command))
    }
}
