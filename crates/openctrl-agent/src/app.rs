//! Reaches the app that does the work.

use openctrl_core::agent::{Call, Reply};
use openctrl_desktop::link::{Line, Place};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long it takes at most until openctrl hears that the agent gave up.
const LOOK_AGAIN: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    NotOpen,
    /// It got the call, and nobody knows how far it came.
    Left,
    /// The agent does not want the answer any more.
    Stopped,
}

pub trait App: Send + Sync + 'static {
    /// Blocks until there is an answer or `stop` is set.
    fn answer(&self, call: &Call, stop: &AtomicBool) -> Result<Reply, NoAnswer>;
}

pub struct Openctrl(pub Place);

impl App for Openctrl {
    fn answer(&self, call: &Call, stop: &AtomicBool) -> Result<Reply, NoAnswer> {
        let mut line = Line::call(&self.0).map_err(|_| NoAnswer::NotOpen)?;
        let call = serde_json::to_string(call).map_err(|_| NoAnswer::NotOpen)?;
        line.send(&call).map_err(|_| NoAnswer::Left)?;
        // Letting go of the line is what tells openctrl to stop.
        while !line.is_ready(LOOK_AGAIN).map_err(|_| NoAnswer::Left)? {
            if stop.load(Ordering::Relaxed) {
                return Err(NoAnswer::Stopped);
            }
        }
        let answer = line.receive().ok().flatten().ok_or(NoAnswer::Left)?;
        serde_json::from_str(&answer).map_err(|_| NoAnswer::Left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::agent::{SPEAKS, Wants};
    use openctrl_desktop::link::Listener;
    use std::sync::Arc;
    use std::thread;
    use std::time::Instant;

    fn call() -> Call {
        Call {
            speaks: SPEAKS,
            agent: "a coding agent".into(),
            wants: Wants::See { picture: true },
        }
    }

    fn openctrl(test: &str) -> (Listener, Openctrl) {
        let place = Place::for_test(test).unwrap();
        (Listener::open(&place).unwrap(), Openctrl(place))
    }

    static GO_ON: AtomicBool = AtomicBool::new(false);

    #[test]
    fn brings_the_call_there_and_the_answer_back() {
        let (listener, openctrl) = openctrl("agent-answer");
        let reply = Reply {
            text: "Mail is in front.".into(),
            picture: Some("UE5H".into()),
            failed: false,
        };
        let answer = serde_json::to_string(&reply).unwrap();
        let app = thread::spawn(move || {
            let mut line = listener.accept().unwrap();
            let asked = line.receive().unwrap().unwrap();
            line.send(&answer).unwrap();
            asked
        });
        assert_eq!(openctrl.answer(&call(), &GO_ON), Ok(reply));
        let asked: Call = serde_json::from_str(&app.join().unwrap()).unwrap();
        assert_eq!(asked, call());
    }

    #[test]
    fn says_when_openctrl_is_not_open() {
        let place = Place::for_test("agent-nobody").unwrap();
        assert_eq!(
            Openctrl(place).answer(&call(), &GO_ON),
            Err(NoAnswer::NotOpen)
        );
    }

    #[test]
    fn says_when_openctrl_leaves_or_makes_no_sense() {
        for answer in [None, Some("no JSON")] {
            let (listener, openctrl) = openctrl("agent-leaves");
            let app = thread::spawn(move || {
                let mut line = listener.accept().unwrap();
                line.receive().unwrap();
                if let Some(answer) = answer {
                    line.send(answer).unwrap();
                }
            });
            assert_eq!(openctrl.answer(&call(), &GO_ON), Err(NoAnswer::Left));
            app.join().unwrap();
        }
    }

    #[test]
    fn openctrl_notices_at_once_when_the_agent_gives_up() {
        let (listener, openctrl) = openctrl("agent-stops");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_it = stop.clone();
        let app = thread::spawn(move || {
            let mut line = listener.accept().unwrap();
            line.receive().unwrap();
            assert!(!line.is_gone());
            stop_it.store(true, Ordering::Relaxed);
            let since = Instant::now();
            while !line.is_gone() {
                assert!(since.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(1));
            }
        });
        assert_eq!(openctrl.answer(&call(), &stop), Err(NoAnswer::Stopped));
        app.join().unwrap();
    }
}
