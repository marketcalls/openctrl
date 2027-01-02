//! Music and films that the person has going: "pause", and "continue" after that.

use super::{Before, LocalEngine, Now, System, Task, Worker};
use crate::job::Job;
use openctrl_core::action::Dial;
use openctrl_core::local::{Local, Playing};
use openctrl_core::short::goes_on_playing;
use openctrl_core::{Meaning, Wish, meant};
use std::sync::{Arc, Mutex};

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

/// "Stop the song" and "continue playing". One key does both, so the sound decides whether it is right. If it is so already, they
/// mean something else or a film without sound, and the AI looks. In a call the others are a sound, too.
pub(super) fn plays<S: System>(
    system: &Arc<S>,
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    wish: &Wish,
    no: Option<Wish>,
    wanted: Playing,
) {
    let (system, worker) = (system.clone(), worker.clone());
    let (task, wish) = (task.clone(), wish.clone());
    // Both answers take a moment, and this thread may draw the window.
    std::thread::spawn(move || {
        let is_right = system.plays() == (wanted == Playing::Stops);
        if is_right && worker.tools.call().is_none() {
            let local = Local::Playing(wanted);
            return worker.work(&task, number, Job::local(wish, local));
        }
        worker.thinks_about(&task, number, &wish, no);
    });
}

impl Task {
    /// "Pause the music", and then "continue". A task that stopped long before stays as it is.
    pub(super) fn is_about_what_plays(&self, wish: &Wish) -> bool {
        let pauses = |last: &Before| {
            let meant = meant(&last.earlier.wish, &[]);
            let is_it = matches!(
                meant,
                Meaning::Do(Local::Adjust(Dial::PlayOrPause) | Local::Playing(Playing::Stops))
            );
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
