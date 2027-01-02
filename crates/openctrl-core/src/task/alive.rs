//! Numbers that change by themselves, such as "Visitors 1000", a price or "3 people look at this". A page with one of them is never the
//! same twice, so a task that goes round in circles there would look like one that gets on.
//!
//! A number that somebody counts up with "+" must not be taken for one of them, also if the shop answers only after some seconds. It
//! changes once for each step. What lives by itself changes more often than that, or not each time.

use super::page::Seen;
use crate::screen::{Control, Place, Role};
use std::borrow::Cow;

/// So often more or less than the steps explain. Once can be an answer that came too late.
const NOT_FROM_STEPS: u32 = 2;
/// So many looks without it, and it is gone for good. There are three for each reply.
const GONE: u32 = 12;

/// When a look was taken.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum When {
    AfterAStep,
    /// At the start of a turn.
    BeforeTheAiThinks,
    /// Before the first step of the reply.
    AfterTheAiThought,
}

#[derive(Default)]
pub(super) struct Alive {
    numbers: Vec<Number>,
}

struct Number {
    role: Role,
    place: Place,
    /// What stands around it. Another text at the same place is another one.
    words: String,
    now: String,
    /// The looks in a row that did not show it.
    missing: u32,
    /// Replies and steps that began while it was there.
    replies: u32,
    steps: u32,
    changes: u32,
    /// Of these, the ones with no step right before them.
    alone: u32,
}

impl Number {
    fn is(&self, control: &Control) -> bool {
        self.role == control.role
            && is_at(self.place, control.place)
            && self.words == words(&text(control))
    }

    fn lives(&self) -> bool {
        let too_often = self.changes >= self.steps + NOT_FROM_STEPS;
        let too_rarely = self.changes + NOT_FROM_STEPS <= self.replies;
        self.alone > 0 && (too_often || too_rarely)
    }
}

impl Alive {
    /// Nothing is remembered before the first look [`When::AfterTheAiThought`].
    pub(super) fn sees(&mut self, seen: &Seen, when: When) {
        let controls = &seen.look.controls;
        for number in &mut self.numbers {
            let was_there = number.missing == 0;
            number.steps += u32::from(when == When::AfterAStep && was_there);
            let Some(control) = controls.iter().find(|it| number.is(it)) else {
                number.missing += 1;
                continue;
            };
            number.missing = 0;
            number.replies += u32::from(when == When::AfterTheAiThought);
            let now = text(control);
            if number.now != now {
                number.changes += 1;
                number.alone += u32::from(when != When::AfterAStep);
                number.now = now;
                number.place = control.place; // "1000" is wider than "999"
            }
        }
        self.numbers.retain(|number| number.missing < GONE);
        if when == When::AfterTheAiThought {
            let is_new = |it: &&Control| {
                let has_a_number = text(it).chars().any(|c| c.is_numeric());
                has_a_number && !self.numbers.iter().any(|number| number.is(it))
            };
            let new: Vec<_> = controls.iter().filter(is_new).map(begun).collect();
            self.numbers.extend(new);
        }
    }

    /// The same look without what lives in it by itself.
    pub(super) fn without<'a>(&self, seen: &'a Seen) -> Cow<'a, Seen> {
        let alive: Vec<_> = self.numbers.iter().filter(|it| it.lives()).collect();
        if alive.is_empty() {
            return Cow::Borrowed(seen);
        }
        let mut calm = seen.clone();
        let mut texts = Vec::new();
        for control in &mut calm.look.controls {
            let Some(number) = alive.iter().find(|number| number.is(control)) else {
                continue;
            };
            control.place = number.place;
            texts.push(std::mem::replace(&mut control.name, number.words.clone()));
            texts.extend(control.value.take());
        }
        texts.retain(|text| !text.is_empty());
        // Everything in a row says what else stands in it.
        for row in calm
            .look
            .controls
            .iter_mut()
            .filter_map(|it| it.row.as_mut())
        {
            for text in &texts {
                *row = row.replace(text, "");
            }
        }
        Cow::Owned(calm)
    }
}

fn begun(control: &Control) -> Number {
    let now = text(control);
    Number {
        role: control.role,
        place: control.place,
        words: words(&now),
        now,
        missing: 0,
        replies: 0,
        steps: 0,
        changes: 0,
        alone: 0,
    }
}

fn text(control: &Control) -> String {
    let value = control.value.as_deref().unwrap_or_default();
    format!("{}\n{value}", control.name)
}

fn words(text: &str) -> String {
    text.chars().filter(|c| c.is_alphabetic()).collect()
}

/// Whether one of them lies around the middle of the other. A number that gets longer moves its edges.
fn is_at(one: Place, other: Place) -> bool {
    let middle = |place: Place| (place.x + place.width / 2.0, place.y + place.height / 2.0);
    let (ones, others) = (middle(one), middle(other));
    one == other || one.has(others.0, others.1) || other.has(ones.0, ones.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Look;
    use When::*;

    fn at(x: f32, width: f32) -> Place {
        Place {
            x,
            y: 10.0,
            width,
            height: 20.0,
        }
    }

    fn text(name: &str, place: Place) -> Control {
        Control {
            role: Role::Text,
            name: name.into(),
            place,
            ..Control::default()
        }
    }

    fn page(controls: Vec<Control>) -> Seen {
        let look = Look {
            controls,
            ..Look::default()
        };
        Seen {
            look,
            ..Seen::default()
        }
    }

    /// What is on the page after each look, for some replies with one step each.
    fn watched(replies: u32, number: impl Fn(u32, When) -> u32) -> Alive {
        let mut alive = Alive::default();
        for reply in 0..replies {
            for when in [AfterTheAiThought, AfterAStep, BeforeTheAiThinks] {
                let name = format!("{} left", number(reply, when));
                alive.sees(&page(vec![text(&name, at(0.0, 50.0))]), when);
            }
        }
        alive
    }

    fn lives(alive: &Alive) -> bool {
        alive.numbers.iter().any(Number::lives)
    }

    #[test]
    fn what_changes_with_each_step_does_not_live() {
        let at_once = |reply, when| reply + u32::from(when != AfterTheAiThought);
        let soon = |reply, when| reply + u32::from(when == BeforeTheAiThinks);
        let late = |reply: u32, _| reply;
        assert!(!lives(&watched(30, at_once)));
        assert!(!lives(&watched(30, soon)));
        assert!(!lives(&watched(30, late)));
    }

    #[test]
    fn what_changes_more_often_or_not_each_time_lives() {
        let always = |reply: u32, when| 3 * reply + when as u32;
        let now_and_then = |reply: u32, _| reply / 3;
        assert!(lives(&watched(5, always)));
        assert!(lives(&watched(8, now_and_then)));
        // Nothing has changed without a step, so a step can have done it.
        let only_with_steps = |reply: u32, when| (reply + u32::from(when != AfterTheAiThought)) / 3;
        assert!(!lives(&watched(20, only_with_steps)));
    }

    /// "1000" is wider than "999", and whatever stands in the same row says it, too.
    #[test]
    fn only_the_number_is_left_out() {
        let page = |count: u32, light: &str| {
            let number = text(
                &format!("{count} visitors"),
                at(0.0, if count < 1000 { 60.0 } else { 70.0 }),
            );
            let mut light = text(light, at(200.0, 50.0));
            light.row = Some(format!("{count} visitors Light"));
            page(vec![number, light])
        };
        let mut alive = Alive::default();
        for reply in 0..4 {
            for (at, when) in [AfterTheAiThought, AfterAStep, BeforeTheAiThinks]
                .into_iter()
                .enumerate()
            {
                alive.sees(&page(995 + 3 * reply + at as u32, "off"), when);
            }
        }
        let same = |one: &Seen, other: &Seen| alive.without(one).same(&alive.without(other), &[]);
        assert!(same(&page(998, "off"), &page(1234, "off")));
        assert!(!same(&page(998, "off"), &page(1234, "on")));
        // What stands elsewhere is another number.
        let elsewhere =
            |count: u32| self::page(vec![text(&format!("{count} visitors"), at(400.0, 60.0))]);
        assert!(!same(&elsewhere(998), &elsewhere(999)));
    }
}
