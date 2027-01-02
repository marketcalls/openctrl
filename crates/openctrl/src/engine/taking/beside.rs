//! A picture that somebody wants while a task runs. An AI would have to find an app for that, and hears nothing of it.
//!
//! It needs neither the mouse nor the keyboard, so it does not wait for its turn. What would need them, or the clipboard, could spoil a
//! step of the task, and is not done then.

use super::{Kit, Last, Taking};
use crate::draft::StillSpeaks;
use crate::ending::{Problem, problem};
use crate::job::{Ended, Tools, told};
use openctrl_core::Wish;
use openctrl_core::screen::Signal;
use openctrl_core::taking::{NotTaken, Then, What};
use openctrl_core::task::Hands;

const NOT_NOW: &str = "No picture is taken";
const LATER: &str = "While I work on something, I cannot do that as well. Say “take a picture of this” or “take a picture of the \
                     screen”, or say it again when I am done";

/// Blocks until it is there. `signal` is that of the task, because "stop" ends both.
pub(in crate::engine) fn takes(
    taking: &Taking,
    wish: &Wish,
    tools: &dyn Tools,
    last: &Last,
    signal: &Signal,
) -> Result<Ended, Problem> {
    let not_now = || problem(NOT_NOW, LATER, None);
    if needs_its_turn(taking) {
        return Err(not_now());
    }
    let (mut desktop, rules) = (tools.desktop()?, tools.rules()?);
    // The bar shows the task, so nobody is asked anything there.
    let mut person = StillSpeaks { asks: true };
    let mut hands = Hands {
        desktop: &mut *desktop,
        person: &mut person,
        judge: &|action, target, told| rules.judge(action, target, told),
        signal,
        presenter: None,
        did: false,
        entered: false,
    };
    match tools.take(&taking.take, &told(wish), &rules, &mut hands) {
        Ok(taken) => {
            last.was_taken(taking);
            taking.goes_on(taken, &wish.words, &mut Kit { tools, hands }, last)
        }
        Err(NotTaken::ByHand | NotTaken::Which(_)) => Err(not_now()),
        Err(why) => Ok(taking.not_taken(why, last)),
    }
}

/// Text is no picture. The AI can copy it as well, and it may belong to the task.
pub(in crate::engine) fn is_for_the_task(taking: &Taking) -> bool {
    taking.take.then == Then::Words
}

/// An area is drawn on a dark screen, a long page is scrolled, and of several things with one name each gets a number.
fn needs_its_turn(taking: &Taking) -> bool {
    let take = &taking.take;
    matches!(
        take.what,
        What::AreaByHand | What::LongPage | What::Control(_)
    ) || take.then == Then::Copy
}
