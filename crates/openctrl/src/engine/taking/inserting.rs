//! Puts something finished into the app that was used before. It is pasted with one key, and nothing is sent.

use super::ends;
use crate::ending::{Problem, problem};
use crate::face::Face;
use crate::job::{Ended, Tools};
use openctrl_core::insert::{self, Loan, Thing};
use openctrl_core::safety::Told;
use openctrl_core::screen::Signal;
use openctrl_core::task::{End, Hands};
use openctrl_ui::Finished;

pub(super) fn insert(
    picture: &Finished,
    told: &Told,
    tools: &dyn Tools,
    face: &mut Face,
    signal: &Signal,
    begins: &dyn Fn(bool),
) -> Result<Ended, Problem> {
    let png = png(picture)?;
    let _watch = tools.watch(signal)?;
    let lend = &mut || tools.lend(&png);
    paste(Thing::Picture, lend, told, tools, face, signal, begins)
}

/// Whoever calls this watches the stop keys already. `lend` as for [`insert::insert`].
pub(in crate::engine) fn paste(
    thing: Thing,
    lend: &mut dyn FnMut() -> Result<Box<dyn Loan>, String>,
    told: &Told,
    tools: &dyn Tools,
    face: &mut Face,
    signal: &Signal,
    begins: &dyn Fn(bool),
) -> Result<Ended, Problem> {
    let mut desktop = tools.desktop()?;
    let rules = tools.rules()?;
    begins(false);
    let mut hands = Hands {
        desktop: &mut *desktop,
        person: face,
        judge: &|action, target, told| rules.judge(action, target, told),
        signal,
        did: false,
        entered: false,
    };
    let outcome = insert::insert(thing, lend, told, &mut hands);
    let (did, entered) = (hands.did, hands.entered);
    let ended = ends(outcome);
    let is_there = matches!(ended.end, End::Done(_));
    Ok(Ended {
        // The key went out, so saying it again could paste a second one.
        in_part: did && !is_there,
        wrote: is_there,
        entered,
        ..ended
    })
}

/// As the file that an app pastes.
pub(super) fn png(picture: &Finished) -> Result<Vec<u8>, Problem> {
    openctrl_picture::file::png(&picture.picture, picture.scale).ok_or_else(|| {
        let instead = "It may be too large. Cut it smaller, and say it again.";
        problem("I cannot use this picture", instead, None)
    })
}
