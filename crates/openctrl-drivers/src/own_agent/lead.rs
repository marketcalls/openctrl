//! An agent that carries out a whole task in its own loop. It calls the one tool of openctrl with its next steps, and that call
//! stays open while openctrl does them. The next request of the task answers it.

use super::pool::Running;
use super::tool::Call;
use super::words::{self, Part};
use super::{ENDED, Heard, LOOK, OWN_TOOL, OwnAgent, go_on, silence};
use crate::reading::holds_steps;
use crate::trouble::Failure;
use openctrl_core::ai::{Request, Step, Turn};
use openctrl_core::screen::Signal;
use openctrl_core::steps;
use serde_json::Value;
use std::collections::VecDeque;
use std::mem::{Discriminant, discriminant};
use std::ops::ControlFlow;
use std::sync::PoisonError;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Instant;

/// So many calls in a row may be wrong. After that, the task hears of it.
const MOST_WRONG: u32 = 3;
/// Of what it writes without a call.
const MOST_LETTERS: usize = 64_000;

const TWICE: &str = "Nothing of this call ran. You wrote it before you knew what came of the call before it, and the numbers of the \
    controls may be others now. Look at that answer first. Next time, put all steps into one call.";
const NO_STEPS: &str = "Nothing ran, because this call has no list of steps in it. \"steps\" has to be a list of steps, not a text.";
const NOTHING_RAN: &str = "Nothing else of this call ran either, so send all of it once more.";

/// What an agent knows of the task by now.
pub(super) struct Live {
    running: Running,
    /// What it was told, in the order of the talk. Only what comes after that is new to it.
    told: Vec<Discriminant<Turn>>,
    /// It waits for what came of these steps.
    open: Option<Call>,
    /// What it said while openctrl did the steps.
    lines: VecDeque<Value>,
    /// The calls that it has begun to write, less those that arrived.
    announced: i64,
    /// So many of the next calls were written too early.
    early: i64,
}

fn kinds(turns: &[Turn]) -> Vec<Discriminant<Turn>> {
    turns.iter().map(discriminant).collect()
}

impl Live {
    /// Whether this request goes on from where the agent is.
    fn fits(&self, request: &Request) -> bool {
        let waits = self.open.as_ref().is_none_or(|call| !call.is_gone());
        waits
            && request.turns.len() > self.told.len()
            && kinds(&request.turns).starts_with(&self.told)
    }

    /// Whether it was told.
    fn tell(&mut self, parts: &[Part], request: &Request) -> bool {
        let Some(call) = self.open.take() else {
            return self.running.ask(parts, request.thought);
        };
        // What it began to write before this answer, it wrote without knowing it.
        self.lines.extend(self.running.lines.try_iter());
        let kind = self.running.kind;
        let begun = self
            .lines
            .iter()
            .filter(|line| kind.is_some_and(|kind| kind.hear(line) == Heard::Calls));
        self.early = (self.announced + begun.count() as i64).max(0);
        call.answer(parts.to_vec());
        true
    }

    fn next_call(&mut self) -> Option<Call> {
        let calls = &self.running.tool.as_ref()?.calls;
        while let Ok(call) = calls.try_recv() {
            self.announced -= 1;
            if self.early == 0 {
                return Some(call);
            }
            self.early -= 1;
            call.answer(vec![Part::Text(TWICE.into())]);
        }
        None
    }

    fn next_line(&mut self) -> Result<Value, RecvTimeoutError> {
        match self.lines.pop_front() {
            Some(line) => Ok(line),
            None => self.running.lines.recv_timeout(LOOK),
        }
    }
}

impl OwnAgent {
    /// Until the agent wants steps or has said its last word.
    pub(super) fn lead(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        handed: &mut usize,
    ) -> Result<String, Failure> {
        go_on(signal)?;
        let live = self
            .live
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let (mut live, parts) = match live.filter(|live| live.fits(request)) {
            Some(live) => {
                let news = words::news(request, live.told.len(), &self.mark);
                (live, news)
            }
            None => (
                self.begin(request)?,
                words::parts(request, &self.mark, true),
            ),
        };
        live.told = kinds(&request.turns);
        // Whoever fails does not come back. The next one hears the whole talk.
        let text = self.follow(&mut live, &parts, request, signal, each, handed)?;
        *self.live.lock().unwrap_or_else(PoisonError::into_inner) = Some(live);
        Ok(text)
    }

    /// Only one for a task, so no other one has to be ready.
    fn begin(&self, request: &Request) -> Result<Live, Failure> {
        let how = self.how(request);
        let running = self.pool.take(&how).map_err(|why| self.gone(&why))?;
        self.count(&running, words::guess(request, &how.rules));
        self.pool.remember(how);
        Ok(Live {
            running,
            told: vec![],
            open: None,
            lines: VecDeque::new(),
            announced: 0,
            early: 0,
        })
    }

    fn follow(
        &self,
        live: &mut Live,
        parts: &[Part],
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        handed: &mut usize,
    ) -> Result<String, Failure> {
        let mut is_told = false;
        let mut wrong = 0;
        let mut said = String::new();
        let mut heard = Instant::now();
        let silence = silence(request.thought, self.silence);
        loop {
            go_on(signal)?;
            is_told = is_told || live.tell(parts, request);
            if let Some(call) = live.next_call() {
                heard = Instant::now();
                wrong += 1;
                match read(&call.steps) {
                    Ok(steps) => {
                        live.open = Some(call);
                        return hand_over(steps, signal, each, handed);
                    }
                    Err(why) if wrong < MOST_WRONG => call.answer(vec![Part::Text(why)]),
                    Err(why) => return Err(Failure::useless(why)),
                }
            }
            let line = match live.next_line() {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) if heard.elapsed() < silence => continue,
                Err(RecvTimeoutError::Timeout) => return Err(self.is_silent()),
                Err(RecvTimeoutError::Disconnected) => return Err(self.gone(ENDED)),
            };
            heard = Instant::now();
            match self.kind.hear(&line) {
                Heard::Nothing => {}
                Heard::Message => said.clear(),
                Heard::Calls => {
                    live.announced += 1;
                    said.clear(); // only what it was about to do
                }
                Heard::Words(words) => said.push_str(&words),
                Heard::OwnTool => return Err(Failure::useless(OWN_TOOL.into())),
                Heard::Trouble(trouble) => return Err(self.trouble(trouble)),
                Heard::TooLong => return Err(Failure::too_long()),
                Heard::Declined => return Err(Failure::declined()),
                Heard::End => return last_word(said.trim(), each, handed),
            }
            if said.len() > MOST_LETTERS {
                return Err(Failure::too_long());
            }
        }
    }
}

/// Every step, and how it was written.
type Read = Vec<(Step, String)>;

/// The whole call is there, so none of it runs if a part of it is not understood.
fn read(steps: &Value) -> Result<Read, String> {
    let from_text = steps
        .as_str()
        .and_then(|text| serde_json::from_str(text).ok());
    let all = from_text.as_ref().unwrap_or(steps).as_array();
    let all = all.filter(|all| !all.is_empty()).ok_or(NO_STEPS)?;
    let numbers = 1..;
    let read = numbers.zip(all).map(|(number, step)| {
        let mut step = step.clone();
        if let Some(parts) = step.as_object_mut() {
            parts.retain(|_, value| !value.is_null());
            parts.insert("n".into(), number.into());
        }
        let step = step.to_string();
        match steps::read(number, &step) {
            Some(it) => Ok((it, step)),
            None => Err(format!(
                "{} {NOTHING_RAN}",
                steps::what_is_wrong(number, &step)
            )),
        }
    });
    read.collect()
}

/// Says what was handed over, as every other AI would have written it.
fn hand_over(
    steps: Read,
    signal: &Signal,
    each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    handed: &mut usize,
) -> Result<String, Failure> {
    let mut written = vec![];
    for (step, text) in steps {
        go_on(signal)?;
        *handed += 1;
        written.push(text);
        if each(step).is_break() {
            break;
        }
    }
    Ok(format!(r#"{{"steps":[{}]}}"#, written.join(",")))
}

/// It ended its turn without a call, so its words are for the person.
fn last_word(
    words: &str,
    each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    handed: &mut usize,
) -> Result<String, Failure> {
    if words.is_empty() {
        return Err(Failure::empty());
    }
    // It can repeat what stands on the screen, and nobody may give openctrl orders that way.
    if holds_steps(words) {
        return Err(Failure::steps_as_words());
    }
    *handed += 1;
    let _ = each(Step::Say(words.into()));
    Ok(words.into())
}
