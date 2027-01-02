//! What the studio has to say while the bar belongs to a task. It waits until what the task said is read, and nothing of it gets lost.
//!
//! The bar tells with every change what it shows of a task, see [`Studio::task_shows`]. So nothing takes the place of an answer that the
//! person has waited for, and a question or a fault stays until they did something about it. Whoever says or presses something has
//! read it.

use super::Studio;
use gpui::{App, Context};
use openctrl_core::Scene;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How often to look whether the bar is free.
pub(super) const LOOK_AGAIN: Duration = Duration::from_millis(500);
/// One of several lines stays for so long before the next one comes.
const EACH_STAYS: Duration = Duration::from_secs(6);

/// What the bar shows of a task, and for how long it needs that place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shows {
    /// It works. Its last words may be on their way although it is over already.
    Work,
    /// Something to read, until then.
    Until(Instant),
    /// A question, or why it did not work.
    UntilAnswered,
}

type Does = Box<dyn FnOnce(&mut Studio, &mut Context<Studio>)>;

/// One line that waits. Whoever has it can ask whether it still does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Turn(usize);

#[derive(Default)]
pub(super) struct Waiting {
    all: VecDeque<(Turn, Does)>,
    last: usize,
    shows: Option<Shows>,
    /// The last one that waited is read until then.
    read_until: Option<Instant>,
}

impl Waiting {
    pub fn has(&self, turn: Option<Turn>) -> bool {
        self.all.iter().any(|(it, _)| Some(*it) == turn)
    }

    pub fn forgets(&mut self, turn: Turn) {
        self.all.retain(|(it, _)| *it != turn);
    }
}

impl Studio {
    /// Nothing if no task has the bar, or if the person has read what it said.
    pub fn task_shows(&mut self, shows: Option<Shows>) {
        self.waiting.shows = shows;
    }

    /// They say or press something, so whatever stands in the bar is read.
    pub fn is_read(&mut self) {
        (self.waiting.shows, self.waiting.read_until) = (None, None);
    }

    pub(super) fn as_soon_as_free(&mut self, scene: Scene, cx: &mut Context<Self>) -> Option<Turn> {
        self.offered = None;
        self.when_no_task_runs(cx, move |this, _| {
            this.show().scene(scene);
        })
    }

    /// At once most of the time, and otherwise as soon as the bar belongs to no task. What comes back is its turn, if it waits.
    pub(super) fn when_no_task_runs(
        &mut self,
        cx: &mut Context<Self>,
        does: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) -> Option<Turn> {
        let is_first = self.waiting.all.is_empty();
        if is_first && self.waiting.shows.is_none() && !self.engine.is_working() {
            does(self, cx);
            return None;
        }
        self.waiting.last += 1;
        let turn = Turn(self.waiting.last);
        self.waiting.all.push_back((turn, Box::new(does)));
        if is_first {
            self.looks_for_its_turn(cx);
        }
        Some(turn)
    }

    fn looks_for_its_turn(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut was_free = false;
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let some_wait = this.update(cx, |this, cx| {
                    this.filming_still_waits();
                    let is_free = this.is_free(cx);
                    // With the second look, the last words of the task are there.
                    let is_over = is_free && (was_free || this.waiting.shows != Some(Shows::Work));
                    was_free = is_free;
                    if is_over {
                        this.next_one_has_its_turn(cx);
                    }
                    !this.waiting.all.is_empty()
                });
                if !some_wait.unwrap_or_default() {
                    return;
                }
            }
        })
        .detach();
    }

    fn is_free(&self, cx: &App) -> bool {
        let now = cx.background_executor().now();
        let is_read = match self.waiting.shows {
            Some(Shows::Until(time)) => time <= now,
            Some(Shows::UntilAnswered) => false,
            Some(Shows::Work) | None => true,
        };
        is_read && self.waiting.read_until.is_none_or(|it| it <= now) && !self.engine.is_working()
    }

    fn next_one_has_its_turn(&mut self, cx: &mut Context<Self>) {
        let Some((_, does)) = self.waiting.all.pop_front() else {
            return;
        };
        does(self, cx);
        self.waiting.read_until = Some(cx.background_executor().now() + EACH_STAYS);
    }
}
