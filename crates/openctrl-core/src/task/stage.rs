//! Puts the fake world, AI and person together and lets the task loop work.

use super::fake::*;
use super::listen::tests::Ears;
use super::software::Shop;
use super::{Budget, Computer, Hands, Report, Worker};
use crate::action::Action;
use crate::ai::DecisionModel;
use crate::hearing::Hears;
use crate::learned::{Played, Player, Task};
use crate::projects::Workshop;
use crate::safety::Told;
use crate::scene::Scene;
use crate::screen::{Place, Target};
use crate::slides::Presenter;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

pub struct Stage {
    pub world: Shared,
    pub ai: FakeAi,
    pub person: FakePerson,
    pub budget: Budget,
    pub computer: Computer,
    pub workshop: Option<Shop>,
    pub ears: Option<Ears>,
    pub presenter: Option<Rc<dyn Presenter>>,
    /// Which way it is used stands in `computer.decides`.
    pub decisions: Option<Arc<FakeDecisions>>,
    /// To find a random world again.
    pub seed: u64,
}

pub fn stage<const N: usize>(panes: Vec<Pane>, replies: [Says; N]) -> Stage {
    let world = Rc::new(RefCell::new(World::new(panes)));
    let ai = FakeAi {
        world: world.clone(),
        replies: RefCell::new(replies.into_iter().collect()),
        otherwise: None,
        asked: RefCell::default(),
        thoughts: RefCell::default(),
        pictures: RefCell::default(),
        kept: RefCell::default(),
        hears: RefCell::default(),
        presents: RefCell::default(),
        sees: Cell::new(false),
        refuses_pictures: Cell::new(false),
        does_not_listen: Cell::new(false),
        hears_stop: Cell::new(false),
        thinks_until_stopped: Cell::new(false),
        used: Cell::default(),
        reads_at_most: Cell::new(usize::MAX),
    };
    let person = FakePerson {
        world: world.clone(),
        yes: Default::default(),
        is_away: false,
        answers: Default::default(),
        adds: Default::default(),
        in_pause: Default::default(),
        in_question: Default::default(),
        scenes: Vec::new(),
        answered_at: 0,
        questions: Vec::new(),
        again: Vec::new(),
        abouts: Vec::new(),
        choices: Vec::new(),
        waits: Vec::new(),
        wants_no_questions: false,
        then_wants_none: false,
        leaves: false,
    };
    Stage {
        world,
        ai,
        person,
        budget: Budget::default(),
        computer: Computer::default(),
        workshop: None,
        ears: None,
        presenter: None,
        decisions: None,
        seed: 0,
    }
}

impl Stage {
    pub fn play(&mut self, words: &str) -> Report {
        self.world.borrow_mut().words = words.into();
        let told = Told {
            words: Some(words.into()),
            ..Told::default()
        };
        self.with(|worker| worker.work(told))
    }

    pub fn with(&mut self, run: impl FnOnce(&mut Worker) -> Report) -> Report {
        self.world.borrow_mut().no_questions = self.person.wants_no_questions;
        self.world.borrow_mut().decisions = self.decisions.clone();
        let signal = self.world.borrow().signal.clone();
        let verdict = |action: &Action, target: &Target, told: &Told| {
            self.world.borrow_mut().now(Moment::Judge);
            if let Some(over) = &told.written_there {
                let mut world = self.world.borrow_mut();
                world.judged_over.push(over.there.join("\n"));
                world.judged_over.dedup();
                world.judged_around.push(over.clone());
                let for_it = matches!(
                    action,
                    Action::ClickAt { .. } | Action::DragAt { .. } | Action::Draw(..)
                );
                // The window comes to the front before it.
                if !for_it && !matches!(action, Action::FocusWindow(_)) {
                    world.wrong(format!(
                        "What stood under an earlier click was told for {action:?}"
                    ));
                }
            }
            self.world.borrow().judge(action, target, told)
        };
        let report = run(&mut Worker {
            desktop: &mut FakeDesktop(self.world.clone()),
            ai: &self.ai,
            person: &mut self.person,
            judge: &verdict,
            signal: &signal,
            budget: self.budget,
            computer: self.computer.clone(),
            workshop: self.workshop.as_ref().map(|it| it as &dyn Workshop),
            hears: self.ears.as_ref().map(|it| it as &dyn Hears),
            presenter: self.presenter.as_deref(),
            decisions: (self.decisions.clone()).map(|it| it as Arc<dyn DecisionModel>),
        });
        assert_eq!(self.world.borrow().wrong, [""; 0], "world {}", self.seed);
        report
    }

    /// A saved task, without any AI.
    pub fn again(&mut self, task: &Task) -> Played {
        self.world.borrow_mut().words = task.words().into();
        self.world.borrow_mut().without_ai = true;
        let signal = self.world.borrow().signal.clone();
        let verdict = |action: &Action, target: &Target, told: &Told| {
            self.world.borrow_mut().now(Moment::Judge);
            if !matches!(action, Action::FocusWindow(_)) {
                self.world.borrow_mut().judged_foreign |= told.read_foreign_text;
            }
            self.world.borrow().judge(action, target, told)
        };
        let played = Player {
            desktop: &mut FakeDesktop(self.world.clone()),
            person: &mut self.person,
            judge: &verdict,
            signal: &signal,
        }
        .play(task);
        self.world.borrow_mut().without_ai = false;
        assert_eq!(self.world.borrow().wrong, [""; 0], "world {}", self.seed);
        played
    }

    pub fn hands<T>(&mut self, run: impl FnOnce(&mut Hands) -> T) -> T {
        {
            let mut world = self.world.borrow_mut();
            world.no_questions = self.person.wants_no_questions;
            world.is_for_an_agent = true;
        }
        let signal = self.world.borrow().signal.clone();
        if self.world.borrow().meant.is_none() {
            let front = self.world.borrow().panes.last().map(|pane| pane.window.id);
            self.world.borrow_mut().meant = front;
            self.world.borrow_mut().meant_at = Some(Instant::now());
        }
        let verdict = |action: &Action, target: &Target, told: &Told| {
            self.world.borrow().judge(action, target, told)
        };
        let given = run(&mut Hands {
            desktop: &mut FakeDesktop(self.world.clone()),
            person: &mut self.person,
            judge: &verdict,
            signal: &signal,
            presenter: self.presenter.as_deref(),
            did: false,
            entered: false,
        });
        let mut world = self.world.borrow_mut();
        assert_eq!(world.wrong, [""; 0]);
        // For its next call, an agent knows only what it was shown in this one.
        world.means_the_newest_look();
        drop(world);
        given
    }

    pub fn at(&self, moment: Moment, what: impl FnOnce(&mut World) + 'static) {
        self.world.borrow_mut().at(moment, what);
    }

    pub fn after(&self, times: u32, moment: Moment, what: impl FnOnce(&mut World) + 'static) {
        self.world.borrow_mut().after(times, moment, what);
    }

    pub fn sent(&self) -> Vec<String> {
        self.world.borrow().sent.clone()
    }

    pub fn inputs(&self) -> Vec<String> {
        self.world.borrow().inputs.clone()
    }

    pub fn place(&self, name: &str) -> Place {
        let controls = self.world.borrow().controls();
        controls.into_iter().find(|c| c.name == name).unwrap().place
    }

    pub fn value(&self, name: &str) -> String {
        self.world.borrow_mut().value(name)
    }

    /// The part of a request that was not in the one before.
    pub fn told_ai(&self, request: usize) -> String {
        let asked = self.ai.asked.borrow();
        let before = request.checked_sub(1).map_or("", |place| &asked[place]);
        let new = asked[request].strip_prefix(before);
        new.expect("a request that begins like the last one").into()
    }

    pub fn requests(&self) -> usize {
        self.ai.asked.borrow().len()
    }

    /// The step under way in each picture that the person saw.
    pub fn scenes(&self) -> Vec<String> {
        let step = |scene: &Scene| match scene {
            Scene::Working(progress) => progress.now().to_owned(),
            Scene::Paused(progress) => format!("Paused: {}", progress.now()),
            other => format!("{other:?}"),
        };
        let mut scenes: Vec<_> = self.person.scenes.iter().map(step).collect();
        scenes.dedup();
        scenes
    }
}
