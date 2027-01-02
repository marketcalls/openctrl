//! The thread that [`Desk`] lives on. An app that hangs can hold it up, but never whoever asks it something.

use super::desk::Desk;
use super::system::count_in_pixels;
use openctrl_core::screen::{Signal, Trouble};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

type Job = Box<dyn FnOnce(&mut Desk) + Send>;

/// How often a thread that watches an app takes in what Windows has for it, and how often a waiting one looks whether it was
/// stopped.
const BEAT: Duration = Duration::from_millis(50);
/// Under a heavy load Windows can fail to start what reads the screen, and a moment later it works.
const TRIES: u32 = 10;

/// A copy asks the same desk.
#[derive(Clone)]
pub struct Worker {
    jobs: Sender<Job>,
    only: Option<u32>,
}

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    Late,
    Stopped,
    /// Something in it went wrong. The next question begins with a new one.
    Ended,
}

impl From<Silence> for Trouble {
    /// For questions, which change nothing.
    fn from(silence: Silence) -> Trouble {
        match silence {
            Silence::Late => Trouble::NoAnswer,
            Silence::Stopped => Trouble::Stopped,
            Silence::Ended => {
                Trouble::Failed("Windows does not let openctrl read the screen right now.".into())
            }
        }
    }
}

impl Worker {
    pub fn start(only: Option<u32>) -> Worker {
        let (jobs, waiting) = channel();
        // It ends by itself when nobody can send jobs any more.
        thread::spawn(move || work(&waiting, only));
        Worker { jobs, only }
    }

    /// Waits for the answer, at most until `limit` and only as long as nobody presses Stop.
    pub fn ask<T: Send + 'static>(
        &mut self,
        limit: Option<Duration>,
        signal: Option<&Signal>,
        question: impl FnOnce(&mut Desk) -> T + Send + 'static,
    ) -> Result<T, Silence> {
        let (send, answer) = channel();
        let job: Job = Box::new(move |desk| drop(send.send(question(desk))));
        if let Err(unsent) = self.jobs.send(job) {
            *self = Worker::start(self.only);
            self.jobs.send(unsent.0).map_err(|_| Silence::Ended)?;
        }
        let end = limit.map(|it| Instant::now() + it);
        loop {
            let ended = match answer.recv_timeout(BEAT) {
                Ok(answer) => return Ok(answer),
                Err(why) => why == RecvTimeoutError::Disconnected,
            };
            // Whatever else went wrong, the person hears that Stop worked.
            if signal.is_some_and(|it| it.check() == Err(Trouble::Stopped)) {
                return Err(Silence::Stopped);
            }
            if ended {
                return Err(Silence::Ended);
            }
            if end.is_some_and(|it| Instant::now() > it) {
                return Err(Silence::Late);
            }
        }
    }
}

fn work(jobs: &Receiver<Job>, only: Option<u32>) {
    count_in_pixels();
    // SAFETY: paired with `CoUninitialize` below, when nothing of COM is left on this thread.
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    let desk = (0..TRIES).find_map(|_| {
        let desk = Desk::new(only);
        desk.map_err(|_| thread::sleep(BEAT)).ok()
    });
    if let Some(mut desk) = desk {
        let mut last = Instant::now();
        loop {
            // While nothing is watched, there is nothing to take in either, and the thread sleeps.
            let job = match desk.watch.is_some() {
                true => jobs.recv_timeout(BEAT),
                false => jobs.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match job {
                Ok(job) => {
                    job(&mut desk);
                    last = Instant::now();
                }
                Err(RecvTimeoutError::Timeout) => desk.rest(last.elapsed()),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }
    // SAFETY: see above.
    unsafe { CoUninitialize() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_asks_never_waits_longer_than_the_limit() {
        let mut worker = Worker::start(None);
        let start = Instant::now();
        let limit = Some(Duration::from_millis(100));
        let slow = |_: &mut Desk| thread::sleep(Duration::from_secs(2));
        assert_eq!(worker.ask(limit, None, slow), Err(Silence::Late));
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn stop_ends_the_waiting_at_once() {
        let mut worker = Worker::start(None);
        let signal = Signal::default();
        signal.stop();
        let start = Instant::now();
        let slow = |_: &mut Desk| thread::sleep(Duration::from_secs(2));
        assert_eq!(worker.ask(None, Some(&signal), slow), Err(Silence::Stopped));
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    /// It happened in a test on a busy computer: the person had pressed Stop, and heard that the screen cannot be read.
    #[test]
    fn stop_counts_also_if_something_else_goes_wrong() {
        let ends = || {
            let (jobs, waiting) = channel::<Job>();
            thread::spawn(move || drop(waiting.recv()));
            Worker { jobs, only: None }
        };
        let signal = Signal::default();
        assert_eq!(ends().ask(None, Some(&signal), |_| 7), Err(Silence::Ended));
        signal.stop();
        assert_eq!(
            ends().ask(None, Some(&signal), |_| 7),
            Err(Silence::Stopped)
        );
    }

    #[test]
    fn after_something_went_wrong_the_next_question_gets_an_answer() {
        let mut worker = Worker::start(None);
        let broken = |_: &mut Desk| -> u8 { panic!("on purpose") };
        assert_eq!(worker.ask(None, None, broken), Err(Silence::Ended));
        let limit = Some(Duration::from_secs(10));
        // The old thread may need a moment to end.
        let mut answers = (0..20).map(|_| worker.ask(limit, None, |_| 7));
        assert!(answers.any(|it| it == Ok(7)));
    }
}
