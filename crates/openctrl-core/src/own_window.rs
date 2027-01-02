//! A job without an AI that works in one window for a while, such as the picture of a long page.
//!
//! If the person clicks into another window meanwhile, nothing of the job goes there. It waits until their hands rest, puts its own
//! window in front again and goes on. Only what was surely not done is done then. A task of the AI has the same in `task::back`.

use crate::action::Action;
use crate::hands::{LETS_GO, WAITS, is_at_it, rest};
use crate::local::{step, stuck};
use crate::safety::{Told, Verdict};
use crate::scene::{Progress, Scene};
use crate::screen::{Look, Target, Trouble};
use crate::task::{Hands, Outcome};
use std::time::Instant;

/// So often within one job. Whoever goes away once more wants to be somewhere else.
const MOST: u32 = 3;

/// Whether it still makes sense to go on, or how it ends otherwise.
type Still<'a> = &'a dyn Fn() -> Result<(), Outcome>;

pub(crate) struct OwnWindow {
    /// With the window in front.
    look: Look,
    /// A click or a switch before that says nothing about what is in front now: when that look began, or when the window last came
    /// back.
    since: Instant,
    /// What the bar says when it goes on.
    doing: &'static str,
    times: u32,
}

impl OwnWindow {
    /// The window in front in this look, which began at `since`.
    pub fn new(look: &Look, since: Instant, doing: &'static str) -> OwnWindow {
        OwnWindow {
            look: look.clone(),
            since,
            doing,
            times: 0,
        }
    }

    /// Like `local::step`, but it begins anew if nothing was done because of the hands of the person.
    pub fn step(
        &mut self,
        action: &Action,
        look: &Look,
        told: &Told,
        hands: &mut Hands,
    ) -> Result<Option<String>, Outcome> {
        loop {
            match step(action, look, told, hands) {
                Err(end) if self.begins_anew(&end, told, hands)? => {}
                done => return done,
            }
        }
    }

    /// Whether a step that ended like this can be tried again: nothing was done because of the hands of the person, and the window
    /// is in front.
    pub fn begins_anew(
        &mut self,
        end: &Outcome,
        told: &Told,
        hands: &mut Hands,
    ) -> Result<bool, Outcome> {
        self.begins_anew_if(end, told, hands, &|| Ok(()))
    }

    /// The same for something that can lose its sense meanwhile. `still` says so, and is asked before the wait for their hands, and
    /// once more before the window takes the place of theirs.
    pub fn begins_anew_if(
        &mut self,
        end: &Outcome,
        told: &Told,
        hands: &mut Hands,
        still: Still,
    ) -> Result<bool, Outcome> {
        match end {
            Outcome::Stuck(Trouble::Held) => self.waits(LETS_GO, hands),
            Outcome::Stuck(Trouble::LostFocus(_)) => self.comes_back_if(told, hands, still),
            _ => Ok(false),
        }
    }

    /// Puts the window in front again if the person went to another one. Whether it is there now.
    pub fn comes_back(&mut self, told: &Told, hands: &mut Hands) -> Result<bool, Outcome> {
        self.comes_back_if(told, hands, &|| Ok(()))
    }

    fn comes_back_if(
        &mut self,
        told: &Told,
        hands: &mut Hands,
        still: Still,
    ) -> Result<bool, Outcome> {
        still()?;
        if !self.is_left(hands) && self.is_below_ours(hands)? {
            return self.waits(WAITS, hands);
        }
        if !self.is_left(hands) || is_private(told, hands)? || !self.waits(WAITS, hands)? {
            return Ok(false);
        }
        still()?;
        let window = self.look.window.as_ref().map(|it| it.id);
        let focus = Action::FocusWindow(window.unwrap_or_default());
        self.since = Instant::now();
        match step(&focus, &self.look, told, hands) {
            Err(Outcome::Stopped) => Err(Outcome::Stopped),
            done => Ok(done.is_ok()),
        }
    }

    /// Since when they can have used what is in front: when it was looked at first, or when it last came back.
    pub fn since(&self) -> Instant {
        self.since
    }

    /// Whether they clicked into what is in front now, or switched to another window. One can also come up by itself, and nobody
    /// takes that away.
    pub fn is_left(&self, hands: &mut Hands) -> bool {
        let clicked = hands.desktop.person_clicked_here();
        let switched = hands.desktop.person_did().switched;
        clicked.max(switched).is_some_and(|at| at >= self.since)
    }

    /// Whether they type or click at this moment in a window of openctrl itself, such as the one for cutting a video. Then the right one
    /// is the first below that, and nobody took it away.
    fn is_below_ours(&self, hands: &mut Hands) -> Result<bool, Outcome> {
        if !is_at_it(hands.desktop) {
            return Ok(false);
        }
        let look = hands.desktop.look_at_front(false).map_err(stuck)?;
        let id = |look: &Look| look.window.as_ref().map(|it| it.id);
        Ok(id(&look) == id(&self.look))
    }

    /// Until their hands rest. Not if that was too often already, or if they never do.
    fn waits(&mut self, why: &str, hands: &mut Hands) -> Result<bool, Outcome> {
        if self.times == MOST {
            return Ok(false);
        }
        self.times += 1;
        hands.person.show(says(why));
        let rested = loop {
            match rest(&mut *hands.desktop, hands.signal) {
                // They said "wait", and they go on by themselves.
                Err(Trouble::Paused) => {
                    let desktop = &mut *hands.desktop;
                    let left = &mut || desktop.person_left();
                    hands.person.wait_until_back(hands.signal, None, left);
                }
                rested => break rested.map_err(stuck)?,
            }
        };
        hands.person.show(says(self.doing));
        Ok(rested)
    }
}

/// A password manager, for example. Nobody looks behind it, and nothing is moved.
fn is_private(told: &Told, hands: &mut Hands) -> Result<bool, Outcome> {
    let Ok(look) = hands.desktop.look_at_front(false) else {
        hands.signal.check().map_err(stuck)?;
        return Ok(true);
    };
    let window = look.window.as_ref().map(|it| it.id);
    let action = Action::FocusWindow(window.unwrap_or_default());
    let target = Target {
        app: look.front,
        window: look.window,
        ..Target::default()
    };
    let verdict = (hands.judge)(&action, &target, told);
    Ok(matches!(verdict, Verdict::Never(_)))
}

fn says(title: &str) -> Scene {
    Scene::Working(Progress {
        title: title.into(),
        ..Progress::default()
    })
}
