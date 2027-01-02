//! What openctrl does itself while a task runs: it takes a picture, begins to record, and shows what is in the library. The task goes on
//! and hears nothing of it. An AI could do none of it, and would look for an app that can.
//!
//! Nothing of this takes the mouse or the keyboard, so it does not wait for its turn.

use super::taking::{self, Taking, Wanted};
use super::{LocalEngine, Now, System, filming, lock};
use crate::job::Ended;
use openctrl_core::film::Record;
use openctrl_core::screen::{Signal, Trouble};
use openctrl_core::{ForStudio, Meaning, Scene, Wish, meant};
use openctrl_ui::Show;

impl<S: System> LocalEngine<S> {
    /// Whether these words are for that.
    pub(super) fn does_beside(&self, wish: &Wish, show: &Show) -> bool {
        let known = self.known_apps().unwrap_or_default();
        let meaning = meant(wish, &known.apps);
        match (
            taking::preset_or_picture(wish, &meaning, &self.worker),
            meaning,
        ) {
            (Some(Wanted::Record(record)), _) | (None, Meaning::Record(record)) => {
                self.records_beside(filming::in_the_browser(record, &known), show);
                true
            }
            (Some(Wanted::Take(taking)), _) => self.takes_beside(taking, wish, show),
            (None, Meaning::Take(take)) => self.takes_beside(take.into(), wish, show),
            (None, Meaning::Find(find)) => {
                show.scene(Scene::Studio(ForStudio::Find(find))); // without a bar, nobody can see it
                true
            }
            _ => false,
        }
    }

    /// On a thread of its own, because they may want it in five seconds.
    fn takes_beside(&self, taking: Taking, wish: &Wish, show: &Show) -> bool {
        if taking::beside::is_for_the_task(&taking) {
            return false;
        }
        let (tools, last, show) = (
            self.worker.tools.clone(),
            self.worker.last.clone(),
            show.clone(),
        );
        let (wish, signal) = (wish.clone(), self.signal_of_the_task());
        std::thread::spawn(move || {
            let taken = taking::beside::takes(&taking, &wish, &*tools, &last, &signal);
            // Whoever says "stop" wants nothing of it, and knows that.
            if signal.check() != Err(Trouble::Stopped) {
                show.scene(taken.unwrap_or_else(Ended::from).scene);
            }
        });
        true
    }

    /// "Stop" and Esc are for all that goes on.
    fn signal_of_the_task(&self) -> Signal {
        match &lock(&self.task).now {
            Now::Working(buttons) => buttons.signal(),
            _ => Signal::default(), // it has ended meanwhile
        }
    }

    /// On a thread of its own, because the recorder needs a moment.
    fn records_beside(&self, record: Record, show: &Show) {
        let (tools, last, show) = (
            self.worker.tools.clone(),
            self.worker.last.clone(),
            show.clone(),
        );
        std::thread::spawn(move || {
            let begun = filming::begins_beside(&record, &*tools, &last);
            show.scene(begun.unwrap_or_else(Ended::from).scene); // the sign says it, too
        });
    }
}
