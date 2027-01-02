//! Opens an app or a page without any AI, and tells when it is there.

use super::{Next, Now, Outcome, System, Task, Then, Worker, goes_on_or_shows, lock, only_says};
use crate::job::Job;
use openctrl_core::local::Local;
use openctrl_core::safety::does_something;
use openctrl_core::task::End;
use openctrl_core::{Address, App, Meaning, Progress, Scene, State, Step, Wish};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) struct Opening {
    /// The app or the website, as the person knows it.
    pub name: String,
    pub since: Instant,
    /// What the AI would do for it, if the person is still speaking.
    pub early: Option<openctrl_core::action::Action>,
}

/// Then the app may be there and has only not said so.
pub(super) const LONGEST_OPENING: Duration = Duration::from_secs(10);

impl Opening {
    pub fn progress(&self, state: State) -> Progress {
        Progress {
            title: format!("Open {}", self.name),
            steps: vec![Step {
                text: format!("Opening {}", self.name),
                state,
            }],
            ..Progress::default()
        }
    }
}

pub(super) fn open_app<S: System>(
    system: &Arc<S>,
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    app: &App,
) {
    open(worker, task, number, &app.name, |then| {
        system.open_app(app, then);
    });
}

/// In safe mode, one that does something by being opened goes through the rules, because those ask.
pub(super) fn open_address<S: System>(
    system: &Arc<S>,
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    wish: &Wish,
    address: Address,
) {
    if does_something(&address) && worker.tools.asks() {
        let visit = Job::local(wish.clone(), Local::Visit(address));
        return worker.work(task, number, visit);
    }
    open(worker, task, number, address.host(), |then| {
        system.open_address(&address, then);
    });
}

fn open(
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    name: &str,
    open: impl FnOnce(Then),
) {
    {
        let mut now = lock(task);
        if now.number != number {
            return;
        }
        let opening = Opening {
            name: name.into(),
            since: Instant::now(),
            early: None,
        };
        now.show(Scene::Working(opening.progress(State::Now)));
        now.now = Now::Opening(opening);
        if !now.next.is_empty() {
            worker.waits_only_so_long(task, number);
        }
    }
    let task = task.clone();
    open(Box::new(move |outcome| {
        opened(&task, number, Some(outcome));
    }));
}

/// It opened while they were still speaking, and they wanted nothing else.
pub(super) fn is_there(task: &Mutex<Task>, number: u64, meaning: &Meaning) {
    let mut task = lock(task);
    if task.number != number {
        return;
    }
    let text = match meaning {
        Meaning::Open(app) => format!("Opened {}", app.name),
        Meaning::Visit(address) => format!("Opened {}", address.host()),
        _ => return,
    };
    task.over(End::Done(text.clone().into()));
    goes_on_or_shows(task, only_says(text));
}

/// Without an outcome, nobody waits for it any longer.
pub(super) fn opened(task: &Mutex<Task>, number: u64, outcome: Option<Outcome>) {
    let mut task = lock(task);
    if task.number != number {
        return;
    }
    let Now::Opening(opening) = std::mem::take(&mut task.now) else {
        return; // the person pressed Stop
    };
    if let Some(deed) = opening.early {
        // If it did not open, the AI may find another way.
        if outcome.is_none_or(|outcome| outcome.is_ok()) {
            task.early.opened.push(deed);
        }
        if let Some(Next { wish, begins }) = task.next.pop_front() {
            drop(task);
            begins(&wish);
        }
        return;
    }
    let name = &opening.name;
    let text = match outcome {
        Some(_) => format!("Opened {name}"),
        None => format!("{name} is still opening"),
    };
    if let Some(reason) = outcome.and_then(Result::err) {
        task.failed(End::nothing());
        let waited = !std::mem::take(&mut task.next).is_empty();
        return task.show(Scene::Problem {
            title: format!("{name} did not open"),
            text: match waited {
                true => format!("{reason} So I did not go on from there."),
                false => reason,
            },
            fix: None,
        });
    }
    task.over(End::Done(text.clone().into()));
    let progress = opening.progress(State::Done(opening.since.elapsed()));
    let scene = Scene::Done {
        progress,
        text,
        undo: None,
    };
    goes_on_or_shows(task, scene);
}
