//! What somebody does bit by bit: pulling a slider, holding a key, writing words. Each try takes the place of the one before, and
//! one undo takes all of it back. As long as nothing comes of it, what was taken back before can still come again.

use super::history::Moment;
use super::look::{ALREADY, NO_FURTHER};
use super::{Done, Editor, Stop, refused};
use openctrl_core::editor::Order;

pub(super) struct Series {
    /// For undo.
    before: Moment,
    /// Where each try begins, so that it does not add to the one before.
    base: Moment,
}

impl Series {
    pub fn before(&self) -> &Moment {
        &self.before
    }
}

impl Editor {
    /// All tries from now on are one step.
    pub fn begin_series(&mut self) {
        self.release();
        self.give_up_question();
        self.end_series();
        self.series = Some(Series {
            before: self.now.clone(),
            base: self.now.clone(),
        });
    }

    /// The same, and the step that was done last belongs to it. A new text is put first, and its words follow.
    pub fn go_on_with_last_step(&mut self) {
        self.begin_series();
        if let Some(before) = self.history.reopen()
            && let Some(series) = &mut self.series
        {
            series.before = before;
        }
    }

    /// Carries out one order instead of the last try. The words of a refusal are empty if there is nothing to tell, because a
    /// slider also comes past the place where it was.
    pub fn try_out(&mut self, order: &Order) -> Done {
        if self.series.is_none() {
            self.begin_series();
        }
        if let Some(series) = &self.series {
            self.now = series.base.clone();
        }
        let before = self.now.clone();
        self.one(order).unwrap_or_else(|stop| {
            self.now = before;
            match stop {
                Stop::Not(words) if [ALREADY, NO_FURTHER].contains(&&words[..]) => {
                    Done::Not(String::new())
                }
                stop => refused(stop),
            }
        })
    }

    /// What was tried last stays, and the next try comes on top of it.
    pub fn settle(&mut self) {
        if let Some(series) = &mut self.series {
            series.base = self.now.clone();
        }
    }

    pub fn end_series(&mut self) {
        if let Some(series) = self.series.take() {
            self.keep(series.before);
        }
    }

    /// As if nothing of it had ever been done.
    pub fn give_up_series(&mut self) {
        if let Some(series) = self.series.take() {
            self.now = series.before;
        }
    }

    /// How many steps can be taken back. For `join_steps`.
    pub fn steps_done(&self) -> usize {
        self.history.steps()
    }

    /// Everything since there were so many steps is one of them. For the orders of one sentence.
    pub fn join_steps(&mut self, since: usize) {
        self.end_series();
        self.history.join(since);
    }
}
