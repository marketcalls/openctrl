//! What counts as one step when it is taken back: one press, one pull of a slider, one text that is typed, a key that is held, and
//! everything that one sentence wanted.

use crate::photo::PhotoWindow;
use crate::photo::rows::{begins_with, is_on};
use crate::photo::work::Work;
use gpui::{Context, Window};
use openctrl_core::editor::{Order, Shift, Which};
use openctrl_picture::Done;

impl PhotoWindow {
    /// One order of the mouse or the keyboard. Only what went wrong needs words, because the rest can be seen.
    pub fn give(&mut self, order: Order, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_no_more();
        let about_the_look = matches!(&order, Order::Set { which, .. } if *which == Which::Chosen);
        if self.typing.is_some() && about_the_look {
            // The text gets another color while it is written, and both are one step.
            self.series = None;
            self.steer("Look", order, window, cx);
            self.series = None;
            return self.write_on(window, cx);
        }
        // To look closer and to copy it changes nothing.
        if !matches!(order, Order::Zoom(_) | Order::Use(_)) {
            self.end_typing(window, cx);
            self.end_series();
        }
        let done = self.carry_out(&order, window, cx);
        self.ask_if_needed(&done, cx);
        self.tell_what_is_not_seen(&done);
    }

    /// Why nothing happened, or what one should know about it. The rest can be seen.
    pub fn tell_what_is_not_seen(&self, done: &Done) {
        let words = match done {
            Done::Not(why) => Some(why.as_str()),
            done => done.warning(),
        };
        if let Some(words) = words.filter(|words| !words.is_empty()) {
            self.host.tell(words);
        }
    }

    /// Whoever goes on with something else does not want to answer any more. What comes now is a step of its own.
    pub fn ask_no_more(&mut self) {
        (self.asked, self.missing, self.sentence) = (None, None, None);
        self.waiting.clear();
        self.work.watch_no_more();
    }

    /// All of it is one step to take back, whatever it was.
    pub fn sentence_is_over(&mut self) {
        if let Some(before) = self.sentence.take() {
            self.work.join_steps(before);
        }
    }

    /// The next order of a series. `about` keeps two of them apart.
    pub fn steer(
        &mut self,
        about: &'static str,
        order: Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let goes_on = self.series == Some(about);
        if goes_on && matches!(order, Order::Move(_, Shift::By(..))) {
            self.work.settle(); // each press of an arrow key goes on from the one before
        }
        // The settings of an effect that is off show how it would begin, so it begins like that when one of them is pulled.
        let first = self.first_of_the_effect(&order).filter(|_| !goes_on);
        let tries = |work: &mut dyn Work| {
            if let Some(first) = first {
                let _ = work.try_out(&first);
                work.settle();
            }
            work.try_out(&order)
        };
        self.try_out(about, tries, window, cx);
    }

    fn first_of_the_effect(&self, order: &Order) -> Option<Order> {
        match order {
            Order::Effect(effect, _) if !is_on(&self.work.sheet().whole, *effect) => {
                Some(Order::Effect(*effect, begins_with(*effect)))
            }
            _ => None,
        }
    }

    /// The same for one press in the settings.
    pub fn as_shown(&self, order: Order) -> Order {
        match (self.first_of_the_effect(&order), order) {
            (Some(Order::Effect(_, mut first)), Order::Effect(effect, settings)) => {
                first.extend(settings);
                Order::Effect(effect, first)
            }
            (_, order) => order,
        }
    }

    /// Whatever comes of it takes the place of the last try about the same.
    pub fn try_out(
        &mut self,
        about: &'static str,
        tries: impl FnOnce(&mut dyn Work) -> Done,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.series != Some(about) {
            self.ask_no_more();
            match self.typing {
                Some(_) => self.work.settle(),
                None => self.work.begin_series(),
            }
            self.series = Some(about);
        }
        let before = self.work.sheet().clone();
        let done = tries(&mut *self.work);
        self.after(&before, window, cx);
        self.tell_what_is_not_seen(&done);
    }

    /// The knob is let go, or something else begins. As long as somebody types, all of it belongs to the text.
    pub fn end_series(&mut self) {
        self.series = None;
        if self.typing.is_none() {
            self.work.end_series();
        }
    }

    /// The person does not want what they pull at any more. While they type, the words would go with it, so then all of it stays.
    pub fn give_up_series(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.series = None;
        if self.typing.is_some() {
            return;
        }
        let before = self.work.sheet().clone();
        self.work.give_up_series();
        self.after(&before, window, cx);
    }
}
