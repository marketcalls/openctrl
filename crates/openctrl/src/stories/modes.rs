//! Whole orders in YOLO mode and in safe mode, with the real bar, the real engine and the real rules. Only the apps and the AI are
//! pretended. In YOLO mode nothing waits for the person. In safe mode one question comes before the last step of everything that
//! sends, pays, deletes or changes access, and none for anything else.

use super::computer::Pretended;
use super::orders::{self, Do, Order};
use crate::engine::LocalEngine;
use crate::engine::tests::FakeSystem;
use crate::job::tests::FakeTools;
use crate::services::LastAgent;
use openctrl_core::agent::{Call, Reply, SPEAKS, Wants};
use openctrl_core::ai::Step;
use openctrl_core::{Mode, Wish};
use openctrl_desktop::link::{Line, Listener, Place};
use openctrl_ui::Stage;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::{self, JoinHandle};

/// What the AI says at the end.
pub const DONE: &str = "That is done";

pub struct Story {
    pub computer: Pretended,
    pub tools: FakeTools,
    pub stage: Stage,
    /// Where coding agents call.
    place: Place,
    /// So many of the questions are over.
    answered: usize,
}

/// What the AI says to this order, one after the other.
fn replies(order: &Order) -> Vec<Vec<Step>> {
    let steps = order.replies.iter();
    let steps = steps.map(|reply| reply.iter().flat_map(|it| it.steps()).collect());
    steps.chain([vec![Step::Done(DONE.into())]]).collect()
}

impl Story {
    pub fn new(mode: Mode, order: &Order) -> Story {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let computer = Pretended::new(vec![order.window.clone()]);
        let tools = FakeTools::saying(replies(order));
        *tools.0.computer.lock().unwrap() = Some(computer.clone());
        *tools.0.no_questions.lock().unwrap() = mode == Mode::Yolo;
        let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let place = Place::for_test(&format!("stories-{number}")).unwrap();
        let listener = Listener::open(&place).unwrap();
        let agents = Arc::new(engine.agents(LastAgent::default(), || {}));
        thread::spawn(move || agents.serve(&listener));
        let stage = Stage::new(tools.0.library.clone(), tools.0.films.clone(), engine);
        Story {
            computer,
            tools,
            stage,
            place,
            answered: 0,
        }
    }

    /// The person says it.
    pub fn spoken(mode: Mode, order: &Order) -> Story {
        let mut story = Story::new(mode, order);
        story.stage.hears(order.wish.clone());
        story
    }

    /// On another day, with everything as it was at first.
    pub fn says_again(&mut self, order: &Order) {
        let replies = replies(order).into_iter().map(Ok);
        *self.tools.0.replies.lock().unwrap() = replies.collect();
        self.computer.person_opens(order.window.clone());
        self.says(&order.wish.words);
    }

    /// As a coding agent gives its steps, on a thread of its own, because it waits for the answer.
    pub fn gives(&self, steps: &[Do]) -> JoinHandle<Reply> {
        let steps = steps.iter().flat_map(|it| it.for_an_agent()).collect();
        self.calls(Wants::DoSteps { steps })
    }

    /// It has to see the numbers of the controls first.
    pub fn looks(&self) -> JoinHandle<Reply> {
        self.calls(Wants::See { picture: false })
    }

    fn calls(&self, wants: Wants) -> JoinHandle<Reply> {
        let call = Call {
            speaks: SPEAKS,
            agent: "A coding agent".into(),
            wants,
        };
        let mut line = Line::call(&self.place).unwrap();
        line.send(&serde_json::to_string(&call).unwrap()).unwrap();
        thread::spawn(move || serde_json::from_str(&line.receive().unwrap().unwrap()).unwrap())
    }

    /// Until the next question or the end.
    fn goes_on(&mut self) {
        let answered = self.answered;
        self.stage.until("it asks or ends", |stage| {
            let is_over = !stage.line().is_empty() && stage.question().is_none();
            stage.waited_for().len() > answered || is_over
        });
    }

    /// The title of what it asks now.
    pub fn asks(&mut self) -> String {
        self.goes_on();
        self.answered += 1;
        match self.stage.question() {
            Some(question) => question.title,
            None => panic!("no question: {}", self.stage.line()),
        }
    }

    pub fn says(&mut self, words: &str) {
        self.answered = self.stage.waited_for().len();
        self.stage.hears(Wish::spoken(words, None));
    }

    pub fn ends(&mut self) -> String {
        self.goes_on();
        self.stage.line()
    }
}

#[test]
fn in_yolo_mode_nothing_waits_for_the_person() {
    for order in orders::all() {
        let words = &order.wish.words;
        let mut story = Story::spoken(Mode::Yolo, &order);
        assert_eq!(story.ends(), DONE, "{words}");
        assert_eq!(story.stage.waited_for(), [""; 0], "{words}");
        let inputs = story.computer.inputs();
        assert_eq!(inputs.len(), order.inputs(), "{words}: {inputs:?}");
        let steps = story.stage.steps().expect("the end shows them");
        assert_eq!(steps.0, steps.1, "{words}");
    }
}

#[test]
fn safe_mode_asks_once_and_before_the_last_step() {
    for order in orders::all() {
        let words = &order.wish.words;
        let mut story = Story::spoken(Mode::Safe, &order);
        if let Some((title, left)) = order.asks {
            assert_eq!(story.asks(), title, "{words}");
            let inputs = story.computer.inputs();
            assert_eq!(inputs.len(), order.inputs() - left, "{words}: {inputs:?}");
            story.says(order.yes);
        }
        assert_eq!(story.ends(), DONE, "{words}");
        let asked: Vec<_> = order.asks.iter().map(|(title, _)| *title).collect();
        assert_eq!(story.stage.waited_for(), asked, "{words}");
        let inputs = story.computer.inputs();
        assert_eq!(inputs.len(), order.inputs(), "{words}: {inputs:?}");
    }
}

/// It gives the same steps, and nothing else about them is different. Into a terminal it never types.
#[test]
fn a_coding_agent_waits_for_nobody_either_and_safe_mode_asks_it_the_same() {
    for mode in Mode::ALL {
        for order in orders::all() {
            let words = &order.wish.words;
            if order
                .replies
                .iter()
                .flatten()
                .any(|it| matches!(it, Do::Enter(..)))
            {
                continue;
            }
            let mut story = Story::new(mode, &order);
            let asks = order.asks.filter(|_| mode == Mode::Safe);
            let looks = story.looks();
            story.stage.until("it has looked", |_| looks.is_finished());
            for steps in &order.replies {
                let call = story.gives(steps);
                story.stage.until("it asks or ends", |stage| {
                    stage.waited_for().len() > story.answered || call.is_finished()
                });
                if !call.is_finished() {
                    assert_eq!(Some(story.asks().as_str()), asks.map(|it| it.0), "{words}");
                    story.says(order.yes);
                    story.stage.until("the call ends", |_| call.is_finished());
                }
                let reply = call.join().unwrap();
                assert!(!reply.failed, "{words}: {}", reply.text);
            }
            let asked: Vec<_> = asks.iter().map(|(title, _)| *title).collect();
            assert_eq!(story.stage.waited_for(), asked, "{mode:?} {words}");
            let inputs = story.computer.inputs();
            assert_eq!(inputs.len(), order.inputs(), "{mode:?} {words}: {inputs:?}");
        }
    }
}
