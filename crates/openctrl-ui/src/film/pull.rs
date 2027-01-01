//! What somebody pulls is tried out on a copy of the video, which the window shows and the player plays. Only when they let go, it becomes
//! one order. So one pull is one step to take back, nothing is written down in between, and Escape leaves everything as it was.

use super::{Files, FilmWindow};
use crate::film::rows::{End, Pull, Pulled, chosen_cut, orders_for};
use gpui::{Context, Task};
use openctrl_core::film::{By, Millis, Moment, Order, Steps};
use openctrl_picture::film::Cutter;
use std::time::Duration;

/// With the arrow keys nobody lets go of anything, so it counts as done after this time.
const DONE: Duration = Duration::from_millis(600);

pub struct Trial {
    cutter: Cutter,
    /// What is done with the video itself in the end.
    orders: Vec<Order>,
    _done: Option<Task<()>>,
}

impl FilmWindow {
    /// The video as the person sees it now, also while they pull something.
    pub(super) fn shown(&self) -> &Cutter {
        self.trial.as_ref().map_or(&self.cutter, |it| &it.cutter)
    }

    /// Shows what these orders would do. Whatever was tried before is forgotten.
    pub(super) fn tries(&mut self, orders: Vec<Order>, cx: &mut Context<Self>) {
        let changes = self.cutter.changes().clone();
        let mut copy = Cutter::new(self.recorded.clone(), changes, Steps::default());
        if let Some(part) = self.cutter.chosen() {
            copy.carry_out(
                &Order::Choose(Moment::At(part.from), Moment::At(part.to)),
                Millis(0),
            );
        }
        // What cannot be done is not tried either, such as a cut that would leave nothing.
        if copy
            .carry_out_all(&orders, self.here(), By::Person)
            .is_err()
        {
            return;
        }
        let is_new = copy.changes() != self.shown().changes();
        if let Some(Files { player, .. }) = self.files.as_mut().filter(|_| is_new) {
            player.change(copy.changes());
        }
        self.trial = Some(Trial {
            cutter: copy,
            orders,
            _done: None,
        });
        self.look(cx);
        cx.notify();
    }

    /// For the keyboard: it is done as soon as nobody goes on.
    pub(super) fn settles_soon(&mut self, cx: &mut Context<Self>) {
        if let Some(trial) = &mut self.trial {
            trial._done = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(DONE).await;
                let _ = this.update(cx, |this, cx| this.settle(cx));
            }));
        }
    }

    /// The knob is let go, or something else begins.
    pub(super) fn settle(&mut self, cx: &mut Context<Self>) {
        let Some(trial) = self.trial.take() else {
            return;
        };
        let was = trial.cutter.changes().clone();
        let here = self.here();
        // It was tried already, so nothing can go wrong but what would have been seen.
        if let Err(why) = self.apply(&trial.orders, here, By::Person, cx) {
            self.host.tell(&why.to_string());
        }
        // Whoever pulls at a hidden place goes on with the same one, which is the last one now.
        if trial.orders.iter().any(|it| matches!(it, Order::Hide(..))) {
            self.ways.hidden = self.cutter.changes().hidden.last().map(|it| it.id);
        }
        self.plays_what_is(&was, cx);
    }

    /// The person does not want it after all.
    pub(super) fn gives_up(&mut self, cx: &mut Context<Self>) {
        if let Some(trial) = self.trial.take() {
            let was = trial.cutter.changes().clone();
            self.plays_what_is(&was, cx);
        }
    }

    fn plays_what_is(&mut self, was: &openctrl_core::film::Changes, cx: &mut Context<Self>) {
        let changes = self.cutter.changes();
        if let Some(files) = self.files.as_mut().filter(|_| changes != was) {
            files.player.change(changes);
        }
        self.look(cx);
        cx.notify();
    }

    /// The window goes away while somebody still holds something. What they saw last is kept.
    pub(super) fn settle_for_good(&mut self) {
        let Some(trial) = self.trial.take() else {
            return;
        };
        let here = self.here();
        let done = self.cutter.carry_out_all(&trial.orders, here, By::Person);
        if done.is_ok() && !self.cutter.is_kept() {
            let changes = self.cutter.changes().clone();
            self.host.keep(changes, self.cutter.steps());
            self.cutter.keep();
        }
    }

    /// One end of a part goes somewhere, and the picture shows what is there.
    pub(super) fn pulls(&mut self, pull: &Pull, cx: &mut Context<Self>) {
        let part = pull.result();
        let orders = orders_for(pull.what, part, &self.now_of(&self.cutter));
        if orders.is_empty() {
            self.gives_up(cx);
        } else {
            self.tries(orders, cx);
        }
        let before =
            |time: Millis| Millis(time.0.saturating_sub(Moment::ONE_PICTURE.unsigned_abs()));
        let is_cut = chosen_cut(&self.now_of(self.shown())).is_some();
        // The last picture that stays and the first one that goes cannot both be seen. What stays, or what is black, counts more.
        let moment = match (pull.what, pull.end) {
            (Pulled::Chosen, End::From) if is_cut => before(part.from),
            (_, End::From) => part.from,
            (Pulled::Chosen, End::To) => part.to,
            (Pulled::Stays | Pulled::Hidden, End::To) => before(part.to),
        };
        self.shows_moment(moment, cx);
    }
}
