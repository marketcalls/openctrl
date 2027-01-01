//! Hiding something by its name needs what can be read in the picture, and that takes a moment. So whoever has such orders asks which
//! pictures these are, has them read in the background, and gives the words to the window right before the orders.

use super::FilmWindow;
use openctrl_core::film::{Changes, Millis, Order};
use openctrl_picture::Thing;

impl FilmWindow {
    /// The video as it is now.
    pub fn changes(&self) -> &Changes {
        self.cutter.changes()
    }

    /// Nothing if these orders hide nothing by its name.
    pub fn has_to_read(&mut self, orders: &[Order], here: Millis) -> Vec<Millis> {
        self.cutter.has_to_read(orders, here)
    }

    /// What is in the finished picture of this moment.
    pub fn sees_at(&mut self, at: Millis, things: Vec<Thing>) {
        self.cutter.sees_at(at, things);
    }
}
