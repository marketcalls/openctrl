//! "Undo that" after a presentation was made or changed, and "do it again" after that. What becomes of the files is in
//! [`slides`](crate::slides), and which ones are meant in [`lately`](super::lately). Here is the rest of it: closing the window that
//! shows one.

use super::{Done, ends};
use crate::ending::Problem;
use crate::face::Face;
use crate::job::{Ended, Tools};
use crate::slides::{Deed, Windows, presenter};
use openctrl_core::safety::Told;
use openctrl_core::screen::Signal;
use openctrl_core::slides::{Closed, close, may_come_up};
use openctrl_core::task::{Hands, Outcome};
use std::path::Path;

struct OnScreen<'a, 'b> {
    told: &'a Told,
    hands: &'a mut Hands<'b>,
}

impl Windows for OnScreen<'_, '_> {
    fn close(&mut self, file: &Path) -> Result<Closed, Outcome> {
        close(file, self.told, self.hands)
    }

    fn may_come_up(&mut self) -> bool {
        may_come_up(self.hands)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Back,
    Again,
}

pub(in crate::engine) struct Goes {
    deed: Deed,
    way: Way,
    /// A coding agent that did something else after it. That stays, and the person hears it.
    also_did: Option<String>,
}

impl Goes {
    pub fn back(deed: Deed) -> Goes {
        Goes {
            deed,
            way: Way::Back,
            also_did: None,
        }
    }

    pub fn again(deed: Deed) -> Goes {
        Goes {
            way: Way::Again,
            ..Goes::back(deed)
        }
    }

    pub fn without(self, also_did: Option<&str>) -> Goes {
        Goes {
            also_did: also_did.map(Into::into),
            ..self
        }
    }

    pub fn carry_out(
        &self,
        told: &Told,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
    ) -> Result<Ended, Problem> {
        let Some(slides) = tools.slides() else {
            return Ok(ends(Outcome::Said(
                "I cannot do that with a presentation here.".into(),
            )));
        };
        // Stop has to work, because closing a window can wait for its app.
        let _watch = tools.watch(signal)?;
        let mut desktop = tools.desktop()?;
        let rules = tools.rules()?;
        begins(false);
        let command = slides.begins(None);
        let mut hands = Hands {
            desktop: &mut *desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            presenter: presenter(Some(&command)),
            did: false,
            entered: false,
        };
        let mut windows = OnScreen {
            told,
            hands: &mut hands,
        };
        let done = match self.way {
            Way::Back => slides.take_back(&self.deed, &mut windows, signal),
            Way::Again => slides.do_again(&self.deed, &mut windows, signal),
        };
        let mut lines = match done {
            Ok(lines) => lines.into_iter(),
            Err(why) => return Ok(ends(why)),
        };
        let text = lines.next().unwrap_or_default();
        let stays = self.also_did.iter();
        let stays =
            stays.map(|name| format!("What else {name} did stays. Ask it to take that back"));
        let more = lines.chain(stays).collect();
        let is_there = !self.deed.is_taken_back();
        Ok(Ended {
            slides: Some(self.deed.clone()),
            only_moved: true,
            ..Done { text, more }.ends(is_there)
        })
    }
}
