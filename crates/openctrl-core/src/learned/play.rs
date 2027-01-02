//! Does a saved task again.

use super::memory::Task;
use super::request::Request;
use super::sight::Sight;
use super::step::{Step, Way};
use crate::action::Action;
use crate::safety::{Told, Verdict};
use crate::screen::{Desktop, Look, Signal, Target, Trouble};
use crate::task::{Budget, Computer, Nobody, Outcome, Person, Replay, Report, Rest, Worker};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What it takes to do a saved task. The same as for a `Worker`, but no AI.
pub struct Player<'a> {
    pub desktop: &'a mut dyn Desktop,
    pub person: &'a mut dyn Person,
    /// `Rules::judge`. Whatever stands here, only the rules can make an approval.
    pub judge: &'a dyn Fn(&Action, &Target, &Told) -> Verdict,
    pub signal: &'a Signal,
}

#[derive(Debug)]
pub enum Played {
    /// Everything was as before, or the person stopped it.
    Ended(Box<Report>),
    /// Something was different. `Worker::go_on` lets the AI continue: it hears which steps have run, and none of them is done
    /// again by itself.
    NeedsAi(Box<Rest>),
}

/// Why it does not go on.
enum End {
    Different,
    Over(Outcome),
}

impl From<Outcome> for End {
    fn from(outcome: Outcome) -> End {
        End::Over(outcome)
    }
}

/// A window can need a moment longer than last time, but not longer than this.
const LONGEST: Duration = Duration::from_secs(4);
/// Nor more looks than this, if nothing moves and every look is quick.
const LOOKS: u32 = 40;

impl Player<'_> {
    /// Only for exactly the words that the person typed just now. Blocks until the task ends, so never on the UI thread.
    pub fn play(&mut self, task: &Task) -> Played {
        let mut worker = Worker {
            desktop: &mut *self.desktop,
            ai: &Nobody,
            person: &mut *self.person,
            judge: self.judge,
            signal: self.signal,
            budget: Budget::default(),
            computer: Computer::default(),
            workshop: None,
            hears: None,
            presenter: None,
            decisions: None,
        };
        let request = Rc::new(Request::new(task.words()));
        let mut again = Replay::new(&mut worker, task.words());
        match go_through(&task.way, &request, &mut again) {
            Ok(()) if again.tried() => {
                Played::Ended(Box::new(again.end(Outcome::Done(DONE.into()))))
            }
            Ok(()) => Played::Ended(Box::new(again.end(Outcome::Said(ALREADY.into())))),
            Err(End::Over(outcome)) => Played::Ended(Box::new(again.end(outcome))),
            Err(End::Different) if self.signal.check() == Err(Trouble::Stopped) => {
                Played::Ended(Box::new(again.end(Outcome::Stopped)))
            }
            Err(End::Different) => Played::NeedsAi(Box::new(again.hand_over())),
        }
    }
}

const DONE: &str = "Done, the same way as before.";
const ALREADY: &str = "Everything is already the way you want it.";

enum Next {
    PassOver(Action),
    Do(Action),
}

fn go_through(way: &Way, request: &Rc<Request>, again: &mut Replay) -> Result<(), End> {
    again.look()?;
    for step in &way.steps {
        go(step, way, request, again)?;
    }
    let end = |_: &Look, sight: Option<&Sight>| {
        let unlike = sight.is_some_and(|sight| way.is_unlike(sight));
        (!unlike).then_some(())
    };
    wait_for(again, request, end)?;
    match again.hears_something() {
        true => Err(End::Different),
        false => Ok(()),
    }
}

fn go(step: &Step, way: &Way, request: &Rc<Request>, again: &mut Replay) -> Result<(), End> {
    if again.hears_something() {
        return Err(End::Different);
    }
    let lasting = step.is_lasting(request);
    let next = wait_for(again, request, |look, sight| {
        if lasting && step.is_done(look, sight) {
            return step.deed.in_look(look).map(Next::PassOver);
        }
        let unlike = || sight.is_some_and(|sight| way.is_unlike(sight));
        let action = step.fits(look, sight)?;
        (step.before.is_none() || !unlike()).then_some(Next::Do(action))
    })?;
    let action = match next {
        Next::PassOver(action) => {
            again.pass_over(&action);
            return Ok(());
        }
        Next::Do(action) => action,
    };
    if !again.act(action, step.expected(request))? {
        return Err(End::Different);
    }
    wait_for(again, request, |look, sight| {
        step.is_done(look, sight).then_some(())
    })
}

/// Before anything was done there is nothing to wait for.
fn wait_for<T>(
    again: &mut Replay,
    request: &Request,
    find: impl Fn(&Look, Option<&Sight>) -> Option<T>,
) -> Result<T, End> {
    let began = Instant::now();
    let mut looks = 0;
    loop {
        let (visible, look) = again.seen();
        let sight = visible.then(|| Sight::of(look, request)).flatten();
        if let Some(found) = find(look, sight.as_ref()) {
            return Ok(found);
        }
        looks += 1;
        if !again.tried() || looks > LOOKS || began.elapsed() > LONGEST {
            return Err(End::Different);
        }
        again.look_later()?;
    }
}
