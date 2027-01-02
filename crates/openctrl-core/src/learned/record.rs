//! What a task did and how, as far as it matters for doing it again. It is written down while the task runs.

use super::deed::{Deed, aim, applies_to};
use super::fixed::is_from_before;
use super::request::Request;
use super::sight::{Sight, place};
use super::spot::Spot;
use super::step::{After, Before, Step, Way};
use crate::action::Action;
use crate::screen::{Look, Target};
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct Record {
    /// Nothing if nobody knows them, as with a coding agent.
    words: Option<Arc<Words>>,
    steps: Vec<Step>,
    /// How everything was set directly before the steps and at the end.
    states: Vec<(u64, u64)>,
    /// The newest look at the window in front.
    seen: Option<Arc<Sight>>,
    /// What was there before the newest step.
    before: Option<Arc<Sight>>,
    /// It does not count, because something was not as it has to be.
    spoiled: bool,
    pub(super) ending: Ending,
}

struct Words {
    text: String,
    request: Request,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Ending {
    /// The task did not end, or not well.
    #[default]
    Open,
    /// The AI did all of it, and the end was as it should be.
    ByAi,
    FromMemory,
    /// A saved task did not fit after its first step, or the person said no to it.
    Misfit,
    Corrected,
}

impl Record {
    pub(crate) fn new(words: Option<&str>) -> Record {
        let words = words.map(|text| Words {
            text: text.trim().into(),
            request: Request::new(text),
        });
        let fixed = words.as_ref().is_some_and(|w| w.request.is_fixed());
        Record {
            words: words.map(Arc::new),
            spoiled: !fixed,
            ..Record::default()
        }
    }

    pub(super) fn words(&self) -> Option<&str> {
        self.words.as_ref().map(|words| words.text.as_str())
    }

    /// From here on, this run does not count as one that worked.
    pub(crate) fn spoil(&mut self) {
        self.spoiled = true;
        self.steps.clear();
        self.states.clear();
    }

    /// The person had something to add, or said no to a step.
    pub(crate) fn correct(&mut self) {
        self.spoil();
        self.ending = Ending::Corrected;
    }

    /// Directly before an action. `look` is the newest one.
    pub(crate) fn begin(
        &mut self,
        action: &Action,
        target: &Target,
        look: &Look,
        asked: bool,
        foreign: bool,
    ) {
        if self.spoiled {
            return;
        }
        match self.step(action, target, look, asked, foreign) {
            Some(step) => self.steps.push(step),
            None => self.spoil(),
        }
    }

    fn step(
        &mut self,
        action: &Action,
        target: &Target,
        look: &Look,
        asked: bool,
        foreign: bool,
    ) -> Option<Step> {
        let deed = Deed::of(action, target, look)?;
        let button = target.pressed_by_key.iter().map(|control| &control.name);
        if button
            .chain(&target.menu_item)
            .any(|name| is_from_before(name))
        {
            return None;
        }
        // Tomorrow another file can be selected.
        let request = &self.words.as_ref()?.request;
        let is_named = |name: &String| request.has_words(name, |_| false);
        let selected = applies_to(action, target);
        if !selected.is_none_or(|names| names.iter().all(is_named)) {
            return None;
        }
        // Not every app says what is selected in its list.
        let is_any_list = |spot: &Spot| spot.is_list() && !request.names(&spot.name);
        if let Deed::Key(spot, _) = &deed
            && is_any_list(spot)
            && selected.is_none()
        {
            return None;
        }
        let mut step = Step {
            asked,
            foreign,
            aim: aim(action, target),
            before: None,
            after: None,
            deed,
        };
        self.before = None;
        if !step.deed.works_anywhere() {
            let seen = self.seen.clone()?;
            // While the AI was thinking, it may have become another one.
            if target.window.as_ref().and_then(place)? != seen.place {
                return None;
            }
            // What the person had selected was meant without being named.
            let first = self.steps.iter().all(|step| step.before.is_none());
            if first && seen.selected.is_some() {
                return None;
            }
            step.before = Some(Before {
                window: seen.window,
                selected: seen.selected,
                own: step.own(look),
            });
            self.states.extend(&seen.states);
            self.before = Some(seen);
        }
        Some(step)
    }

    /// Whenever there is a newer look at the window in front. Nothing if it is private or could not be read.
    pub(crate) fn see(&mut self, look: Option<&Look>) {
        let Some(words) = self.words.clone().filter(|_| !self.spoiled) else {
            return;
        };
        let sight = look.and_then(|look| Sight::of(look, &words.request));
        self.seen = sight.map(Arc::new);
        let Some(step) = self.steps.last_mut() else {
            return;
        };
        if matches!(step.deed, Deed::Adjust(_)) {
            return;
        }
        // What came of the newest step can also show a little later.
        match look.zip(self.seen.as_deref()) {
            Some((look, seen)) => {
                step.after = Some(after(step, look, seen, self.before.as_deref()))
            }
            None => self.spoil(),
        }
    }

    /// The task has ended, and the AI said that everything is done. `sure` if nothing speaks against it.
    pub(crate) fn end(&mut self, sure: bool) {
        if self.spoiled || !sure {
            return self.spoil();
        }
        if let Some(seen) = &self.seen {
            self.states.extend(&seen.states);
        }
        self.ending = Ending::ByAi;
    }

    /// A saved task did all of it.
    pub(crate) fn repeated(&mut self) {
        self.spoil();
        self.ending = Ending::FromMemory;
    }

    /// A saved task began, and the AI has to finish it. That way does not work any more.
    pub(crate) fn misfit(&mut self) {
        self.spoil();
        self.ending = Ending::Misfit;
    }

    /// How it was done, if the AI did it and it can be done like that again.
    pub(super) fn way(&self) -> Option<Way> {
        let words = self.words.as_ref()?;
        let known = self.ending == Ending::ByAi && !self.spoiled && !self.steps.is_empty();
        let way = known.then(|| Way {
            steps: self.steps.clone(),
            states: only_one_state(&self.states),
        });
        way.filter(|way| super::fixed::qualifies(&words.text, &words.request, way))
    }
}

/// So many changes are enough to tell that a step worked.
const CHANGES: usize = 20;

fn after(step: &Step, look: &Look, now: &Sight, before: Option<&Sight>) -> After {
    let new = |here: &Sight, there: &Sight| -> Vec<u64> {
        let new = here
            .things
            .iter()
            .filter(|thing| !there.things.contains(thing));
        new.take(CHANGES).copied().collect()
    };
    let before = before.filter(|before| before.place == now.place);
    After {
        window: now.window,
        own: step.own(look),
        came: before.map_or(Vec::new(), |before| new(now, before)),
        went: before.map_or(Vec::new(), |before| new(before, now)),
    }
}

/// Without what the steps changed. They look after that themselves.
fn only_one_state(states: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut states = states.to_vec();
    states.sort_unstable();
    states.dedup();
    let same = |one: &(u64, u64)| states.iter().filter(|other| other.0 == one.0).count() == 1;
    states.iter().filter(|one| same(one)).copied().collect()
}

/// Without anything that was typed or shown.
impl fmt::Debug for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Record({} steps)", self.steps.len())
    }
}
