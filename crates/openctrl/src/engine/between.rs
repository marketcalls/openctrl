//! What the person says while a task runs.

use super::{LocalEngine, Now, System, lock, takes_back};
use openctrl_core::short::Short;
use openctrl_core::{Action, Wish};
use openctrl_ui::Engine;

impl<S: System> LocalEngine<S> {
    /// Returns whether it was for the task. Otherwise it is a command of its own.
    pub(super) fn hears_between(&self, wish: &Wish) -> bool {
        match wish.short() {
            Some(Short::Stop) => {
                self.press(Action::Stop); // if it has just ended by itself, that is what they wanted, too
                return true;
            }
            Some(Short::Afresh) if self.is_working() => {
                self.press(Action::Stop);
                let mut task = lock(&self.task);
                task.wish = None;
                task.forget();
                return true;
            }
            _ => {}
        }
        let mut task = lock(&self.task);
        let taken_back = takes_back(wish).then(|| task.all_that_waits()).flatten();
        let with_that = taken_back.map(|mut all| {
            all.add(wish);
            all
        });
        let wish = with_that.as_ref().unwrap_or(wish);
        let added = matches!(&task.now, Now::Working(buttons) if buttons.add(wish));
        if added && with_that.is_some() {
            task.next.clear();
        }
        if added && let Some(all) = &mut task.wish {
            all.add(wish);
        }
        added
    }
}
