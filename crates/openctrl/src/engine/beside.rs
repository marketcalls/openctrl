//! What openctrl does itself while a task runs: it begins to record, and shows what is in the library. The task goes on and hears nothing
//! of it. An AI could do neither, and would look for an app that can.
//!
//! Nothing of this takes the mouse or the keyboard, so it does not wait for its turn.

use super::taking::{self, Wanted};
use super::{LocalEngine, System, filming};
use crate::job::Ended;
use openctrl_core::film::Record;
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
            (None, Meaning::Find(find)) => {
                show.scene(Scene::Studio(ForStudio::Find(find))); // without a bar, nobody can see it
                true
            }
            _ => false,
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
