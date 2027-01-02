//! Sums that openctrl works out alone.

use super::{System, Task, Worker, answer, lock};
use openctrl_core::task::End;
use openctrl_core::{Sum, Wish};
use std::sync::{Arc, Mutex};

/// What comes out. The next order can go on from there. If nobody knows how to read one of the numbers, the AI decides.
pub(super) fn works_out(
    system: &impl System,
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    wish: &Wish,
    no: Option<Wish>,
    sum: &Sum,
) {
    let Some(text) = sum.answer(system.language().as_deref()) else {
        return worker.thinks_about(task, number, wish, no);
    };
    let mut task = lock(task);
    if task.number == number {
        // Often only the translation tells that it is a sum, and the AI has begun to think about it.
        task.early.draft = None;
        let scene = answer(&text, None);
        task.over(End::Answered(text.into()));
        task.ends_here(scene);
    }
}
