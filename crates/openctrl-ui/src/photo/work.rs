//! The editor behind the window. Orders go through a trait, so that a test can read them and answer one itself.

use openctrl_core::editor::Order;
use openctrl_picture::{Done, Editor, Sheet};
use std::ops::DerefMut;
use std::sync::Arc;

/// A picture for the window.
#[derive(Clone)]
pub struct ToWorkOn {
    pub sheet: Sheet,
    /// How it was taken, if somebody has changed it since. "Back to the original" means this one.
    pub original: Option<Sheet>,
}

/// One that was just taken, or that comes from a file.
impl From<Sheet> for ToWorkOn {
    fn from(sheet: Sheet) -> ToWorkOn {
        ToWorkOn {
            sheet,
            original: None,
        }
    }
}

pub trait Work: DerefMut<Target = Editor> {
    fn carry_out(&mut self, order: &Order) -> Done;
    /// One step for undo. What came of each, up to the first one that cannot be carried out yet or at all.
    fn carry_out_all(&mut self, orders: &[Order]) -> Vec<Done>;
    fn try_out(&mut self, order: &Order) -> Done;
    /// For the order that had to ask, and for those after it.
    fn answer_all(&mut self, number: usize) -> Vec<Done>;
}

impl Work for Box<Editor> {
    fn carry_out(&mut self, order: &Order) -> Done {
        Editor::carry_out(self, order)
    }

    fn carry_out_all(&mut self, orders: &[Order]) -> Vec<Done> {
        Editor::carry_out_all(self, orders)
    }

    fn try_out(&mut self, order: &Order) -> Done {
        Editor::try_out(self, order)
    }

    fn answer_all(&mut self, number: usize) -> Vec<Done> {
        Editor::answer_all(self, number)
    }
}

/// Whether both look the same. What is large is shared between them, so nobody has to compare a pixel.
pub fn is_the_same(one: &Sheet, other: &Sheet) -> bool {
    Arc::ptr_eq(&one.ground, &other.ground)
        && one.scale == other.scale
        && one.whole == other.whole
        && one.marks.len() == other.marks.len()
        && one
            .marks
            .iter()
            .zip(&other.marks)
            .all(|(one, other)| Arc::ptr_eq(one, other) || one == other)
}
