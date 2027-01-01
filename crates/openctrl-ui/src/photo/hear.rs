//! Orders that were said. If a place or a mark is not clear, numbers stand on all that fit, and the rest waits for the answer.

use crate::photo::PhotoWindow;
use gpui::{Context, Window};
use openctrl_core::editor::{Area, Order};
use openctrl_picture::Done;

/// What the numbers stand on, in pixels of the sheet. The first has the 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub places: Vec<Area>,
}

impl PhotoWindow {
    /// One after the other, until one has to ask or cannot be done. The app says what came of the last one: nothing here speaks.
    /// What was ordered by voice ends a word that is being typed, and a question that was not answered is over.
    pub fn hear(
        &mut self,
        orders: Vec<Order>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Done {
        self.end_typing(window, cx);
        self.end_series();
        self.ask_no_more();
        self.waiting = orders.into();
        self.go_on(Done::Not(String::new()), window, cx)
    }

    /// The person said, typed or pressed one of the numbers.
    pub fn answer(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) -> Done {
        let Some(asked) = &self.asked else {
            return Done::Not("There are no numbers to choose from at the moment.".into());
        };
        let count = asked.places.len();
        if !(1..=count).contains(&number) {
            return Done::Not(format!("Choose a number from 1 to {count}."));
        }
        self.asked = None;
        let before = self.work.sheet().clone();
        let done = self.work.answer(number);
        self.after(&before, window, cx);
        self.go_on(done, window, cx)
    }

    /// Whether numbers wait for an answer, so that the app gives the next number to [`PhotoWindow::answer`].
    pub fn asks(&self) -> bool {
        self.asked.is_some()
    }

    /// At the end all of it is one step to take back.
    pub fn go_on(&mut self, mut done: Done, window: &mut Window, cx: &mut Context<Self>) -> Done {
        loop {
            self.ask_if_needed(&done, cx);
            let failed = matches!(&done, Done::Not(why) if !why.is_empty());
            if failed {
                self.waiting.clear(); // the next one may have been about what did not happen
            }
            if self.asked.is_some() || self.brings.is_some() {
                return done;
            }
            let Some(order) = self.waiting.pop_front() else {
                self.work.join_steps(self.sentence);
                return done;
            };
            done = self.carry_out(&order, window, cx);
        }
    }

    pub fn ask_if_needed(&mut self, done: &Done, cx: &mut Context<Self>) {
        let places = match done {
            Done::WhichPlace(places) => places.clone(),
            Done::WhichMark(marks) => {
                let sheet = self.work.sheet();
                marks
                    .iter()
                    .filter_map(|id| sheet.marks.iter().find(|mark| mark.id == *id))
                    .map(|mark| mark.area(sheet.scale, &self.letters))
                    .collect()
            }
            _ => return,
        };
        self.asked = (!places.is_empty()).then_some(Asked { places });
        cx.notify();
    }
}
