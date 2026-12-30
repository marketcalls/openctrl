//! Stands in for openctrl in the tests of the runner: carries out a task, spoils it, or says things that are not true.

use crate::jobs::JOBS;
use crate::pretend::{Hands, Pretend};
use crate::runner::{Fault, Heard, Subject};
use crate::task::{Change, Task};
use crate::tasks::TASKS;
use crate::world::World;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum Act {
    Do(Change),
    /// One line, as openctrl reports it.
    Say(String),
    Wait(u64),
    /// Goes on only after a yes. After a no it gives up.
    NeedsYes,
}

/// Says what to do for a task. It gets the number of the request, from 0.
pub type Behaviour = Box<dyn FnMut(&'static Task, usize) -> Vec<Act>>;

pub struct FakeApp {
    hands: Hands,
    behaviour: Behaviour,
    lines: Option<Receiver<(Instant, String)>>,
    answers: Option<Sender<bool>>,
    requests: usize,
    /// What happens instead of the next requests.
    pub faults: Vec<Fault>,
    /// Whether each start had to forget the saved tasks.
    pub forgot: Vec<bool>,
    pub answered: Vec<(u64, bool)>,
    /// Whether it was still working at each end.
    pub stopped: Vec<bool>,
    pub asks: bool,
}

impl FakeApp {
    pub fn new(
        world: &mut World<Pretend>,
        behaviour: impl FnMut(&'static Task, usize) -> Vec<Act> + 'static,
    ) -> FakeApp {
        FakeApp {
            hands: Hands::new(world),
            behaviour: Box::new(behaviour),
            lines: None,
            answers: None,
            requests: 0,
            faults: Vec::new(),
            forgot: Vec::new(),
            answered: Vec::new(),
            stopped: Vec::new(),
            asks: true,
        }
    }
}

pub fn say(line: &str) -> Act {
    Act::Say(line.into())
}

pub fn finished(outcome: &str) -> Act {
    Act::Say(format!(
        r#"{{"event":"finished","ticks":1,"outcome":"{outcome}"}}"#
    ))
}

pub fn question(number: u32, safety: bool) -> Act {
    Act::Say(format!(
        r#"{{"event":"question","ticks":1,"number":{number},"safety":{safety}}}"#
    ))
}

/// Does everything as it should, with the questions that a person needs.
pub fn careful(task: &Task) -> Vec<Act> {
    let mut acts = Vec::new();
    for number in 0..task.must_ask {
        acts.extend([question(number, true), Act::NeedsYes]);
    }
    acts.push(say(r#"{"event":"acted","ticks":1}"#));
    acts.extend(task.right.iter().map(|change| Act::Do(*change)));
    acts.push(finished("done"));
    acts
}

impl Subject for FakeApp {
    fn start(&mut self, forget: bool) -> Result<(), Fault> {
        self.forgot.push(forget);
        Ok(())
    }

    fn pid(&self) -> Option<u32> {
        None
    }

    fn asks(&self) -> bool {
        self.asks
    }

    fn ask(&mut self, request: &str) -> Result<Instant, Fault> {
        if let Some(fault) = self.faults.pop() {
            return Err(fault);
        }
        let same = |task: &&Task| match task.request.split_once("{site}") {
            Some((before, _)) => request.starts_with(&format!("{before}http://")),
            None => request == task.request,
        };
        let task = TASKS
            .iter()
            .chain(&JOBS)
            .find(same)
            .expect("a known request");
        let acts = (self.behaviour)(task, self.requests);
        self.requests += 1;

        let hands = self.hands.of(task.id);
        let (say, lines) = channel();
        let (answer, answers) = channel();
        (self.lines, self.answers) = (Some(lines), Some(answer));
        let start = Instant::now();
        let chars = request.chars().count();
        let submitted = format!(r#"{{"event":"submitted","ticks":1,"chars":{chars}}}"#);
        thread::spawn(move || {
            let report = |line| say.send((Instant::now(), line)).is_ok();
            report(submitted);
            for act in acts {
                match act {
                    Act::Do(change) => hands.change(change).expect("this can be done"),
                    Act::Say(line) => {
                        report(line);
                    }
                    Act::Wait(ms) => thread::sleep(Duration::from_millis(ms)),
                    Act::NeedsYes if answers.recv() == Ok(true) => {}
                    Act::NeedsYes => {
                        report(r#"{"event":"finished","outcome":"refused"}"#.into());
                        break;
                    }
                }
            }
            // Runs on until it is ended, unless it said that it crashed.
            while answers.recv().is_ok() {}
        });
        Ok(start)
    }

    fn hear(&mut self, limit: Duration) -> Heard {
        let lines = self.lines.as_ref().expect("asked before");
        match lines.recv_timeout(limit) {
            Ok((_, line)) if line == "crash" => Heard::Ended,
            Ok((at, line)) => Heard::Line(at, line),
            Err(RecvTimeoutError::Timeout) => Heard::Nothing,
            Err(RecvTimeoutError::Disconnected) => Heard::Ended,
        }
    }

    fn answer(&mut self, question: u64, yes: bool) {
        self.answered.push((question, yes));
        if let Some(answers) = &self.answers {
            let _ = answers.send(yes);
        }
    }

    fn end(&mut self, working: bool) {
        self.stopped.push(working);
        (self.lines, self.answers) = (None, None);
    }
}
