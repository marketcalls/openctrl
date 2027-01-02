//! Sums that openctrl works out alone.

use super::{System, Task, Worker, lock};
use crate::job::Job;
use openctrl_core::{Sum, Wish};
use std::sync::{Arc, Mutex};

/// The next order can go on from what comes out. If nobody knows how to read one of the numbers, the AI decides, and so it does after
/// a question or a "no": "How much is it?", and "half of 90".
pub(super) fn works_out(
    system: &impl System,
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    wish: &Wish,
    no: Option<Wish>,
    sum: &Sum,
) {
    let is_answer = no.is_some() || lock(task).asked_back();
    let answer = sum.answer(system.language().as_deref());
    match answer.filter(|_| !is_answer) {
        Some(answer) => worker.work(task, number, Job::sum(wish.clone(), answer)),
        None => worker.thinks_about(task, number, wish, no),
    }
}
