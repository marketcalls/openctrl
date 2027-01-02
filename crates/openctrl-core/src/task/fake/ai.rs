//! Gives prepared replies. They can break off, repeat themselves, do nothing or claim what is not true.

use super::world::{Moment, Shared, stopped};
use crate::action::Action;
use crate::address::Address;
use crate::ai::{Ai, AiTrouble, Reply, Request, Step, Thought, Turn, Usage};
use crate::privacy::{Masked, MaskedPicture};
use crate::projects::Work;
use crate::screen::{ControlId, Look, Signal};
use crate::sketch::Sketch;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::thread;
use std::time::{Duration, Instant};

/// Then the test fails instead of hanging.
const LONGEST_THOUGHT: Duration = Duration::from_secs(30);

/// Finds the numbers of the controls in what the AI was just shown.
pub type Cue = Box<dyn Fn(&Look) -> Step>;

pub struct Says {
    pub steps: Vec<Cue>,
    pub end: Result<(), AiTrouble>,
    pub dollars: Option<f64>,
}

pub fn says<const N: usize>(steps: [Cue; N]) -> Says {
    Says {
        steps: steps.into(),
        end: Ok(()),
        dollars: None,
    }
}

/// Breaks off after the steps.
pub fn breaks_off<const N: usize>(steps: [Cue; N]) -> Says {
    Says {
        end: Err(AiTrouble::BrokenReply),
        ..says(steps)
    }
}

/// Complete, but of no use after the steps.
pub fn makes_no_sense<const N: usize>(steps: [Cue; N], why: &str) -> Says {
    Says {
        end: Err(AiTrouble::UselessReply(why.into())),
        ..says(steps)
    }
}

pub fn step(step: Step) -> Cue {
    Box::new(move |_| step.clone())
}

/// On the first control with this name. If there is none, with a number that leads nowhere.
pub fn on(name: &'static str, action: impl Fn(ControlId) -> Action + 'static) -> Cue {
    Box::new(move |look| {
        let control = look.controls.iter().find(|c| c.name == name);
        Step::Do(action(control.map_or(ControlId(9), |c| c.id)))
    })
}

pub fn press(name: &'static str) -> Cue {
    on(name, Action::Press)
}

pub fn fill(name: &'static str, text: &'static str) -> Cue {
    on(name, move |id| Action::SetValue(id, text.into()))
}

pub fn types(name: &'static str, text: &'static str) -> Cue {
    on(name, move |id| Action::Type(id, text.into()))
}

pub fn opens(app: &str) -> Cue {
    step(Step::Do(Action::OpenApp(app.into())))
}

pub fn done(words: &str) -> Cue {
    step(Step::Done(words.into()))
}

type MakesUp = Box<dyn Fn(&Look) -> Says>;

pub struct FakeAi {
    pub world: Shared,
    pub replies: RefCell<VecDeque<Says>>,
    /// Makes one up when no prepared reply is left.
    pub otherwise: Option<MakesUp>,
    /// Every request as one text.
    pub asked: RefCell<Vec<String>>,
    /// How long it may think, for every request.
    pub thoughts: RefCell<Vec<Thought>>,
    /// The picture of every request.
    pub pictures: RefCell<Vec<Option<MaskedPicture>>>,
    /// The kept ones, in the same way.
    pub kept: RefCell<Vec<Option<MaskedPicture>>>,
    /// Whether each request offers to listen to an app.
    pub hears: RefCell<Vec<bool>>,
    /// The same for presentations.
    pub presents: RefCell<Vec<bool>>,
    pub sees: Cell<bool>,
    pub refuses_pictures: Cell<bool>,
    /// Goes on with its steps although it was told to end.
    pub does_not_listen: Cell<bool>,
    /// Gives up as soon as the person pressed Stop, as a real one should.
    pub hears_stop: Cell<bool>,
    /// Thinks until somebody ends it, and sends no step before that.
    pub thinks_until_stopped: Cell<bool>,
    /// By all requests, however they ended.
    pub used: Cell<Usage>,
    /// Letters of a request.
    pub reads_at_most: Cell<usize>,
}

pub fn as_text(request: &Request) -> String {
    let turn = |turn: &Turn| match turn {
        Turn::Person(text) => format!("PERSON {}", text.as_str()),
        Turn::Ai(text) => format!("AI {}", text.as_str()),
        Turn::Screen(text) => format!("SCREEN {}", text.as_str()),
    };
    let rules = request.rules.as_ref().map_or("", Masked::as_str);
    let turns: Vec<_> = request.turns.iter().map(turn).collect();
    format!("{rules}\n{}", turns.join("\n"))
}

/// A real AI copies the whole placeholder. A prepared reply only knows how it begins.
fn with_placeholder(mut step: Step, request: &str) -> Step {
    if let Step::Do(Action::SetValue(_, text) | Action::Type(_, text)) = &mut step
        && text.starts_with("HIDDEN_")
    {
        let words = request.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        let known = words.rev().find(|word| word.starts_with(text.as_str()));
        *text = known.expect("the placeholder in the request").into();
    }
    let texts = match &mut step {
        Step::Say(text) | Step::Done(text) => vec![text],
        Step::Project(Work::Write(_, text)) => vec![text],
        Step::Project(Work::Change { old, new, .. }) => vec![old, new],
        Step::Slides(order) => order.texts(),
        Step::Ask(text, choices) => [text].into_iter().chain(choices).collect(),
        Step::Show(Sketch { marks, board }) => {
            let board = board.iter_mut().flat_map(|board| {
                let marks = board.marks.iter_mut().map(|mark| &mut mark.words);
                marks.chain([&mut board.title, &mut board.text])
            });
            let marks = marks.iter_mut().map(|mark| &mut mark.words);
            marks.chain(board).collect()
        }
        _ => Vec::new(),
    };
    for text in texts {
        let Some(at) = text.find("HIDDEN_") else {
            continue;
        };
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let end = text[at..]
            .find(|c| !is_word(c))
            .map_or(text.len(), |end| at + end);
        let mut words = request.split(|c: char| !is_word(c)).rev();
        let known = words.find(|word| word.starts_with(&text[at..end]));
        text.replace_range(at..end, known.expect("the placeholder in the request"));
    }
    if let Step::Do(Action::OpenUrl(address)) = &mut step
        && let Some(at) = address.as_str().find("HIDDEN_")
    {
        let (before, begins) = address.as_str().split_at(at);
        let words = request.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        let known = words.rev().find(|word| word.starts_with(begins));
        let known = known.expect("the placeholder in the request");
        let whole = Address::read(&format!("{before}{known}"));
        *address = whole.expect("an address").expect("a web page");
    }
    step
}

/// One more request.
fn plus(before: Usage, dollars: Option<f64>) -> Usage {
    let sum = before.dollars.unwrap_or_default() + dollars.unwrap_or_default();
    Usage {
        sent_tokens: before.sent_tokens + 100,
        known_tokens: before.known_tokens + 50,
        received_tokens: before.received_tokens + 10,
        dollars: before.dollars.or(dollars).map(|_| sum),
    }
}

impl Ai for FakeAi {
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        self.world.borrow_mut().not_after_the_end("A request");
        self.asked.borrow_mut().push(as_text(request));
        self.thoughts.borrow_mut().push(request.thought);
        self.hears.borrow_mut().push(request.hears);
        self.presents.borrow_mut().push(request.presents);
        self.pictures.borrow_mut().push(request.picture.clone());
        self.kept.borrow_mut().push(request.kept.clone());
        if (request.picture.is_some() || request.kept.is_some()) && self.refuses_pictures.get() {
            self.sees.set(false);
            return Err(AiTrouble::Other("No pictures, please.".into()));
        }
        if as_text(request).len() > self.reads_at_most.get() {
            let why = "This task has become too long for this model.";
            return Err(AiTrouble::TooLong(why.into()));
        }
        let look = self.world.borrow().newest.clone();
        self.world.borrow_mut().meant = look.window.as_ref().map(|w| w.id);
        self.world.borrow_mut().meant_at = Some(Instant::now());
        let made_up = || self.otherwise.as_ref().map(|say| say(&look));
        let next = self.replies.borrow_mut().pop_front().or_else(made_up);
        let says = next.ok_or(AiTrouble::Other("Nothing was prepared.".into()))?;
        self.world.borrow_mut().now(Moment::Think);
        self.used.set(plus(self.used.get(), says.dollars));
        if self.thinks_until_stopped.get() {
            let end = Instant::now() + LONGEST_THOUGHT;
            while !stopped(signal) && Instant::now() < end {
                thread::sleep(Duration::from_millis(1));
            }
            return Err(AiTrouble::Stopped);
        }
        let mut text = String::new();
        for cue in &says.steps {
            let step = with_placeholder(cue(&look), &as_text(request));
            self.world.borrow_mut().allowed = None;
            text += &format!("{step:?}\n");
            let end = each(step).is_break();
            if end && !self.does_not_listen.get() {
                break;
            }
            self.world.borrow_mut().now(Moment::Think);
            if self.hears_stop.get() && stopped(signal) {
                return Err(AiTrouble::Stopped);
            }
        }
        says.end?;
        let usage = plus(Usage::default(), says.dollars);
        Ok(Reply { text, usage })
    }

    fn used(&self) -> Usage {
        self.used.get()
    }

    fn sees(&self) -> bool {
        self.sees.get()
    }
}
