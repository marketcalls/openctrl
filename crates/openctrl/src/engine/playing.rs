//! Music and films that the person has going: "pause", and "continue" after that.

use super::{Before, LocalEngine, Now, System, Task};
use openctrl_core::action::Dial;
use openctrl_core::local::Local;
use openctrl_core::short::goes_on_playing;
use openctrl_core::{Meaning, Wish, meant};

impl<S: System> LocalEngine<S> {
    /// "Continue" after "pause the music".
    pub(super) fn plays_on(&self, wish: &Wish) {
        let (system, begins) = (self.system.clone(), self.begins());
        let plain = wish.clone();
        // "Continue" itself would bring back the task.
        let music = Wish {
            words: "play or pause the music".into(),
            english: None,
            ..wish.clone()
        };
        // One key does both, so it is right only while nothing plays. The system can take a moment to say so, and this thread
        // draws the window.
        std::thread::spawn(move || begins(if system.plays() { &plain } else { &music }));
    }
}

impl Task {
    /// "Pause the music", and then "continue". A task that stopped long before stays as it is.
    pub(super) fn is_about_what_plays(&self, wish: &Wish) -> bool {
        let pauses = |last: &Before| {
            let meant = meant(&last.earlier.wish, &[]);
            let is_it = matches!(meant, Meaning::Do(Local::Adjust(Dial::PlayOrPause)));
            is_it && last.is_recent()
        };
        let is_free = matches!(self.now, Now::Finished);
        is_free && goes_on_playing(wish.in_english()) && self.before.last().is_some_and(pauses)
    }
}

/// A film without sound seems to be nothing that plays.
pub(super) fn says_pause(wish: &Wish) -> bool {
    wish.in_english().to_lowercase().contains("pause")
}

/// Whether they say what to pause. Without a task, that is something else, such as a film.
pub(super) fn pauses_something(wish: &Wish) -> bool {
    let words = wish.in_english().to_lowercase();
    let mut things = ["it", "this", "that"].iter();
    things.any(|thing| words.contains(&format!("pause {thing}")))
}
