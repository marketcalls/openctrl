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
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    /// It works. Its last words may be on their way although it is over already.
    Work,
    /// Something to read, until then.
    Until(Instant),
    Question,
    /// Why it did not work, and how long one needs to read that. No line covers it. What they have ordered may begin then, because whoever
    /// works hands-free does not come back to close it.
    Fault(Scene, Instant),
    /// What a window said, or what the engine did for one. Only what has waited already comes after it.
    Ours(Instant),
}

/// What waits.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Line,
    Order,
}

type Does = Box<dyn FnOnce(&mut Studio, &mut Context<Studio>)>;

/// One line that waits. Whoever has it can ask whether it still does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Turn(usize);

#[derive(Default)]
pub(super) struct Waiting {
    all: VecDeque<(Turn, What, Does)>,
    last: usize,
    shows: Option<Shows>,
    /// The last one that waited is read until then.
    read_until: Option<Instant>,
}

impl Waiting {
    pub fn has(&self, turn: Option<Turn>) -> bool {
        self.all.iter().any(|(it, ..)| Some(*it) == turn)
    }

    pub fn forgets(&mut self, turn: Turn) {
        self.all.retain(|(it, ..)| *it != turn);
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
        self.waits(What::Line, cx, does)
    }

    /// The same for what they have ordered and only the engine can do. A fault of the task holds it only until that was read, and comes back
    /// after it.
    pub(super) fn orders_when_no_task_runs(
        &mut self,
        cx: &mut Context<Self>,
        does: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        self.waits(What::Order, cx, does);
    }

    fn waits(
        &mut self,
        what: What,
        cx: &mut Context<Self>,
        does: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) -> Option<Turn> {
        let is_first = self.waiting.all.is_empty();
        let is_shown = !matches!(self.waiting.shows, None | Some(Shows::Ours(_)));
        if is_first && !is_shown && !self.engine.is_working() {
            does(self, cx);
            return None;
        }
        let turn = self.next_turn();
        self.waiting.all.push_back((turn, what, Box::new(does)));
        if is_first {
            self.looks_for_its_turn(cx);
        }
        Some(turn)
    }

    fn next_turn(&mut self) -> Turn {
        self.waiting.last += 1;
        Turn(self.waiting.last)
    }

    /// Before something covers a fault that nobody has answered. Without its button, because that belongs to the task, and the engine has
    /// gone on since.
    pub(super) fn fault_comes_back(&mut self) {
        let Some(Shows::Fault(Scene::Problem { title, text, .. }, _)) = self.waiting.shows.take()
        else {
            return;
        };
        let again = move |this: &mut Studio, _: &mut Context<Studio>| {
            this.show().scene(Scene::Problem {
                title,
                text,
                fix: None,
            });
        };
        let turn = self.next_turn();
        let all = &mut self.waiting.all;
        all.push_front((turn, What::Line, Box::new(again)));
    }

    fn looks_for_its_turn(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut was_free = false;
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let some_wait = this.update(cx, |this, cx| {
                    this.filming_still_waits();
                    let next = this.next_to_go(cx);
                    let is_free = next.is_some();
                    // With the second look, the last words of the task are there.
                    let is_over = is_free && (was_free || this.waiting.shows != Some(Shows::Work));
                    was_free = is_free;
                    if let Some(next) = next.filter(|_| is_over) {
                        this.has_its_turn(next, cx);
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

    /// Its place, if the bar is free for one of them.
    fn next_to_go(&self, cx: &App) -> Option<usize> {
        let now = cx.background_executor().now();
        let Waiting {
            all, read_until, ..
        } = &self.waiting;
        if self.engine.is_working() || read_until.is_some_and(|it| it > now) {
            return None;
        }
        let an_order = || all.iter().position(|(_, what, _)| *what == What::Order);
        match &self.waiting.shows {
            Some(Shows::Question) => None,
            Some(Shows::Fault(_, until)) => an_order().filter(|_| *until <= now),
            // How far a file is changes all the time, and nobody has to read that to its end.
            Some(Shows::Ours(time)) => (*time <= now || self.savings.are_shown()).then_some(0),
            Some(Shows::Until(time)) => (*time <= now).then_some(0),
            Some(Shows::Work) | None => Some(0),
        }
    }

    fn has_its_turn(&mut self, place: usize, cx: &mut Context<Self>) {
        let Some((.., does)) = self.waiting.all.remove(place) else {
            return;
        };
        does(self, cx);
        self.waiting.read_until = Some(cx.background_executor().now() + EACH_STAYS);
    }
}
