//! Puts the finished picture into the app that was used before. It is pasted with one key, and nothing is sent.

use super::ends;
use crate::ending::{Problem, problem};
use crate::face::Face;
use crate::job::{Ended, Tools};
use crate::slides::presenter;
use openctrl_core::insert;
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
    let mut desktop = tools.desktop()?;
    let rules = tools.rules()?;
    begins(false);
    let slides = tools.slides().map(|it| it.begins(None));
    let mut hands = Hands {
        desktop: &mut *desktop,
        person: face,
        judge: &|action, target, told| rules.judge(action, target, told),
        signal,
        presenter: presenter(slides.as_ref()),
        did: false,
        entered: false,
    };
    let outcome = insert::insert(&mut || tools.lend(&png), told, &mut hands);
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
