//! The steps of a task with what they need before them and what shows that they worked.

use super::deed::{Deed, aim};
use super::request::Request;
use super::sight::Sight;
use super::spot::state;
use crate::action::Action;
use crate::screen::{Look, Role, Target};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Step {
    pub deed: Deed,
    /// The person had to say yes.
    pub asked: bool,
    /// openctrl had read a text from somebody else by then, so the rules were stricter.
    pub foreign: bool,
    /// What the action really reached.
    pub aim: u64,
    /// Nothing if it works from anywhere.
    pub before: Option<Before>,
    /// Nothing if no window can show it, such as the sound.
    pub after: Option<After>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Before {
    pub window: u64,
    pub selected: Option<u64>,
    /// The state of the control.
    pub own: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct After {
    pub window: u64,
    /// The state of the control. Nothing if it is not there any more.
    pub own: Option<u64>,
    /// What else is there now and was not before, and the other way round. Only if it is still the same window.
    pub came: Vec<u64>,
    pub went: Vec<u64>,
}

/// What has to be true of a step in the last moment before it is done.
pub(crate) struct Expected {
    aim: u64,
    before: Option<Before>,
    request: Rc<Request>,
    pub asked: bool,
    pub foreign: bool,
}

impl Expected {
    /// Whether the action would reach the same as before.
    pub fn is(&self, action: &Action, target: &Target) -> bool {
        aim(action, target) == self.aim
    }

    /// Whether this look still shows the same window with everything in it that the request names.
    pub fn is_in(&self, look: Option<&Look>) -> bool {
        let Some(before) = &self.before else {
            return true;
        };
        let sight = look.and_then(|look| Sight::of(look, &self.request));
        sight.is_some_and(|sight| before.is_in(&sight))
    }
}

/// How a task was done.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Way {
    pub steps: Vec<Step>,
    /// How everything else was set. If a part of what the person wants was already so, no step shows that it is needed.
    pub states: Vec<(u64, u64)>,
}

impl Way {
    /// What both have in common, if it is the same way. What differs without making a difference is left out, such as a message
    /// that arrived in between.
    pub fn and(&self, other: &Way) -> Option<Way> {
        if self.steps.len() != other.steps.len() {
            return None;
        }
        let steps = self.steps.iter().zip(&other.steps);
        let steps: Option<Vec<_>> = steps.map(|(one, two)| one.and(two)).collect();
        let states = self.states.iter().filter(|one| other.states.contains(one));
        Some(Way {
            steps: steps?,
            states: states.copied().collect(),
        })
    }

    /// Whether something that no step is about is set in another way than it was.
    pub fn is_unlike(&self, sight: &Sight) -> bool {
        let unlike = |(which, now): &(u64, u64)| {
            let mut known = self.states.iter().filter(|(other, _)| other == which);
            known.any(|(_, then)| then != now)
        };
        sight.states.iter().any(unlike)
    }
}

impl Step {
    pub fn expected(&self, request: &Rc<Request>) -> Expected {
        Expected {
            aim: self.aim,
            before: self.before.clone(),
            request: request.clone(),
            asked: self.asked,
            foreign: self.foreign,
        }
    }

    fn and(&self, other: &Step) -> Option<Step> {
        let same = self.deed == other.deed && self.aim == other.aim && self.before == other.before;
        let after = match (&self.after, &other.after) {
            (None, None) => None,
            (Some(one), Some(two)) => Some(one.and(two)?),
            _ => return None,
        };
        same.then(|| Step {
            asked: self.asked || other.asked,
            foreign: self.foreign || other.foreign,
            after,
            ..self.clone()
        })
    }

    /// Whether the screen can show that it worked.
    pub fn shows(&self) -> bool {
        let Some(after) = &self.after else {
            return matches!(self.deed, Deed::Adjust(_));
        };
        let Some(before) = &self.before else {
            return true;
        };
        matches!(self.deed, Deed::SetValue(..))
            || before.window != after.window
            || before.own != after.own
            || !after.came.is_empty()
            || !after.went.is_empty()
    }

    /// The action for this look, if everything that matters is as it was.
    pub fn fits(&self, look: &Look, sight: Option<&Sight>) -> Option<Action> {
        let Some(before) = &self.before else {
            return self.deed.in_look(look);
        };
        let sight = sight?;
        let same = before.is_in(sight) && self.own(look) == before.own;
        let after = self.after.as_ref();
        let not_yet = after.is_none_or(|after| {
            let there = |thing| sight.things.contains(thing);
            !after.came.iter().any(there) && after.went.iter().all(there)
        });
        (same && not_yet).then(|| self.deed.in_look(look)).flatten()
    }

    /// Whether everything is as it was after this step.
    pub fn is_done(&self, look: &Look, sight: Option<&Sight>) -> bool {
        let Some(after) = &self.after else {
            return true;
        };
        let there = |sight: &Sight, thing| sight.things.contains(thing);
        sight.is_some_and(|sight| {
            sight.window == after.window
                && self.own(look) == after.own
                && after.came.iter().all(|thing| there(sight, thing))
                && !after.went.iter().any(|thing| there(sight, thing))
        })
    }

    /// Whether it is not needed when its result is already there. "Turn on" is like that. "Press" is not: whoever says that
    /// twice wants it twice.
    pub fn is_lasting(&self, request: &Request) -> bool {
        match (&self.deed, &self.before, &self.after) {
            (Deed::OpenApp(_) | Deed::OpenUrl(_) | Deed::FocusWindow { .. }, ..) => true,
            (Deed::SetValue(..), _, Some(after)) => after.own.is_some(),
            (Deed::Press(spot), Some(before), Some(after)) => {
                let stays_on = matches!(spot.role, Role::RadioButton | Role::Tab);
                after.own.is_some()
                    && before.own != after.own
                    && (stays_on || request.names_a_state())
            }
            _ => false,
        }
    }

    /// The state of its control in this look.
    pub fn own(&self, look: &Look) -> Option<u64> {
        self.deed.spot()?.find(look).map(state)
    }
}

impl Before {
    fn is_in(&self, sight: &Sight) -> bool {
        sight.window == self.window && sight.selected == self.selected
    }
}

impl After {
    #[cfg(test)]
    pub fn nothing() -> After {
        After {
            window: 0,
            own: None,
            came: Vec::new(),
            went: Vec::new(),
        }
    }

    fn and(&self, other: &After) -> Option<After> {
        let both = |one: &[u64], two: &[u64]| {
            let both = one.iter().filter(|thing| two.contains(thing));
            both.copied().collect()
        };
        (self.window == other.window && self.own == other.own).then(|| After {
            window: self.window,
            own: self.own,
            came: both(&self.came, &other.came),
            went: both(&self.went, &other.went),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learned::spot::Spot;
    use crate::screen::{Control, Window};

    fn look(value: &str) -> Look {
        let mut window = Window::default();
        window.app.id = "example.notes".into();
        Look {
            window: Some(window),
            controls: vec![Control {
                role: Role::Switch,
                name: "Light".into(),
                value: Some(value.into()),
                ..Control::default()
            }],
            ..Look::default()
        }
    }

    /// Nothing but the state of the control tells whether it is on.
    fn turn_on(request: &Request) -> Step {
        let (off, on) = (look("off"), look("on"));
        let window = |look| Sight::of(look, request).expect("a window").window;
        Step {
            deed: Deed::Press(Spot::of(&off.controls[0], off.window.as_ref())),
            asked: false,
            foreign: false,
            aim: 0,
            before: Some(Before {
                window: window(&off),
                selected: None,
                own: Some(state(&off.controls[0])),
            }),
            after: Some(After {
                window: window(&on),
                own: Some(state(&on.controls[0])),
                ..After::nothing()
            }),
        }
    }

    #[test]
    fn the_control_and_its_state_count_before_and_after() {
        let request = Request::new("Turn on the light");
        let step = turn_on(&request);
        let [off, on, none] = [
            look("off"),
            look("on"),
            Look {
                controls: vec![],
                ..look("off")
            },
        ];
        let fits = |look| {
            step.fits(look, Sight::of(look, &request).as_ref())
                .is_some()
        };
        let is_done = |look| step.is_done(look, Sight::of(look, &request).as_ref());
        assert_eq!([&off, &on, &none].map(fits), [true, false, false]);
        assert_eq!([&off, &on, &none].map(is_done), [false, true, false]);
    }

    #[test]
    fn only_steps_that_began_and_ended_the_same_way_are_the_same() {
        let request = Request::new("Turn on the light");
        let step = turn_on(&request);
        assert!(step.and(&step).is_some());
        let changes: [fn(&mut Step); 5] = [
            |step| step.aim += 1,
            |step| step.before = None,
            |step| step.before.as_mut().unwrap().window += 1,
            |step| step.after.as_mut().unwrap().window += 1,
            |step| step.after.as_mut().unwrap().own = None,
        ];
        for change in changes {
            let mut other = step.clone();
            change(&mut other);
            assert!(step.and(&other).is_none());
        }
    }
}
