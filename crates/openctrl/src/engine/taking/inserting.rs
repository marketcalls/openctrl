//! Puts something finished into the app that was used before. It is pasted with one key, and nothing is sent.

use super::ends;
use crate::ending::{Problem, problem};
use crate::face::Face;
use crate::job::{Ended, Tools};
use crate::slides::{OneCommand, presenter};
use openctrl_core::insert::{self, Thing};
use openctrl_core::safety::{Rules, Told};
use openctrl_core::screen::{Desktop, Signal};
use openctrl_core::task::{End, Hands, Outcome};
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
    let mut work = Work::new(tools, signal)?;
    begins(false);
    let lend = &mut || tools.lend(&png);
    let outcome = work.goes_on(face, |hands| {
        insert::insert(Thing::Picture, lend, told, hands)
    });
    Ok(work.ends(outcome))
}

/// What openctrl works with while it does that. Only the same desktop still knows a window that it has seen.
pub(in crate::engine) struct Work<'a> {
    desktop: Box<dyn Desktop>,
    rules: Rules,
    signal: &'a Signal,
    slides: Option<OneCommand>,
    did: bool,
    entered: bool,
}

impl<'a> Work<'a> {
    /// Whoever calls this watches the stop keys already.
    pub fn new(tools: &dyn Tools, signal: &'a Signal) -> Result<Work<'a>, Problem> {
        Ok(Work {
            desktop: tools.desktop()?,
            rules: tools.rules()?,
            signal,
            slides: tools.slides().map(|it| it.begins(None)),
            did: false,
            entered: false,
        })
    }

    /// The person may have changed them meanwhile.
    pub fn renews_the_rules(&mut self, tools: &dyn Tools) -> Result<(), Problem> {
        self.rules = tools.rules()?;
        Ok(())
    }

    pub fn goes_on<T>(&mut self, face: &mut Face, does: impl FnOnce(&mut Hands) -> T) -> T {
        let rules = &self.rules;
        let mut hands = Hands {
            desktop: &mut *self.desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal: self.signal,
            presenter: presenter(self.slides.as_ref()),
            did: self.did,
            entered: self.entered,
        };
        let done = does(&mut hands);
        (self.did, self.entered) = (hands.did, hands.entered);
        done
    }

    pub fn ends(self, outcome: Outcome) -> Ended {
        let ended = ends(outcome);
        let is_there = matches!(ended.end, End::Done(_));
        Ended {
            // The key went out, so saying it again could paste a second one.
            in_part: self.did && !is_there,
            wrote: is_there,
            entered: self.entered,
            ..ended
        }
    }
}

/// As the file that an app pastes.
pub(super) fn png(picture: &Finished) -> Result<Vec<u8>, Problem> {
    openctrl_picture::file::png(&picture.picture, picture.scale).ok_or_else(|| {
        let instead = "It may be too large. Cut it smaller, and say it again.";
        problem("I cannot use this picture", instead, None)
    })
}
