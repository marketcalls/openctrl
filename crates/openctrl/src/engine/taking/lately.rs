//! What was done with presentations lately, by commands of the person and by coding agents, and which of it "undo that" and "do it again"
//! are about. Each "undo that" goes back one of them, and each "do it again" brings back the one that went last. A picture that was saved
//! in between counts like one of them.

use super::last::{self, Last, Went};
use super::presented::Goes;
use crate::engine::{Before, JUST_DONE, LastCall, MOST_BEFORE, Task};
use crate::slides::Deed;
use openctrl_core::{Wish, slides, touch};
use std::cmp::Reverse;
use std::time::SystemTime;

#[derive(Default)]
pub(in crate::engine) struct Lately(Vec<Presented>);

struct Presented {
    deed: Deed,
    by: By,
    /// By the clock, because no other time goes on while the computer sleeps.
    since: SystemTime,
    /// When it was taken back or came again the last time.
    moved: Option<SystemTime>,
}

#[derive(PartialEq)]
enum By {
    /// With its number.
    Command(u64),
    Agent(String),
}

/// Something that was done, as long as somebody can mean it with "that".
enum Done<'a> {
    Slides(&'a Presented),
    /// Something else, by a command of the person.
    Command(&'a Before),
    /// Something else, by a coding agent.
    Call(&'a LastCall),
}

/// What "undo that" is about.
pub(super) enum Undo {
    Slides(Goes),
    Picture(Option<last::Deed>),
}

/// What "do it again" is about.
pub(super) enum Again {
    Slides(Goes),
    Picture(Went),
}

fn is_recent(since: SystemTime) -> bool {
    since.elapsed().is_ok_and(|ago| ago < JUST_DONE)
}

impl Done<'_> {
    fn since(&self) -> SystemTime {
        match self {
            Done::Slides(it) => it.since,
            Done::Command(before) => before.since,
            Done::Call(call) => call.since,
        }
    }

    fn is_meant(&self) -> bool {
        let moved = match self {
            Done::Slides(it) => it.moved,
            Done::Command(_) | Done::Call(_) => None,
        };
        is_recent(self.since()) || moved.is_some_and(is_recent)
    }
}

impl Presented {
    fn is_by(&self, agent: &str) -> bool {
        matches!(&self.by, By::Agent(name) if name == agent)
    }
}

impl Lately {
    fn add(&mut self, by: By, deed: Deed) {
        // A command that goes on, or an agent that sends the next portion, does more of the same.
        self.0.retain(|it| it.deed != deed);
        self.0.push(Presented {
            deed,
            by,
            since: SystemTime::now(),
            moved: None,
        });
        let old = self.0.len().saturating_sub(MOST_BEFORE);
        self.0.drain(..old);
    }

    pub(in crate::engine) fn forget(&mut self) {
        self.0.clear();
    }

    /// The one for which this agent has announced more slides, and when the last ones came.
    pub(in crate::engine) fn growing(&self, agent: &str) -> Option<(Deed, SystemTime)> {
        let mut all = self.0.iter().rev();
        let it = all.find(|it| it.is_by(agent) && it.deed.still_grows())?;
        Some((it.deed.clone(), it.since))
    }
}

impl Task {
    /// "Undo that" is about these from now on. `number` is the one of the command that made them, or only `moved` them: then it took them
    /// back or brought them back. Such a command has done nothing new, also if it was about a picture.
    pub(in crate::engine) fn has_presented(
        &mut self,
        number: u64,
        deed: Option<Deed>,
        moved: bool,
    ) {
        let mut before = self.before.iter_mut().rev();
        if let Some(before) = before.find(|it| it.number == number) {
            before.only_moved |= moved;
        }
        let Some(deed) = deed else { return };
        if !moved {
            return self.lately.add(By::Command(number), deed);
        }
        if let Some(it) = self.lately.0.iter_mut().find(|it| it.deed == deed) {
            it.moved = Some(SystemTime::now());
        }
    }

    pub(in crate::engine) fn agent_has_presented(&mut self, agent: &str, deed: Deed) {
        self.lately.add(By::Agent(agent.into()), deed);
    }

    /// The newest first.
    fn done_lately(&self) -> Vec<Done<'_>> {
        let slides = || self.lately.0.iter();
        let has_slides = |it: &&Before| slides().any(|slides| slides.by == By::Command(it.number));
        let commands = self.before.iter().filter(|it| it.has_done_something());
        let commands = commands.filter(|it| !has_slides(it)).map(Done::Command);
        let did_slides =
            |call: &&LastCall| slides().any(|it| it.is_by(&call.name) && it.since >= call.since);
        let call = self.agent_did.iter().filter(|it| !did_slides(it));
        let all = slides().map(Done::Slides).chain(commands);
        let all = all.chain(call.map(Done::Call));
        let mut all: Vec<_> = all.filter(Done::is_meant).collect();
        all.sort_by_key(|it| Reverse(it.since()));
        all
    }

    /// What is there of what was done last. What is taken back already does not count, so the second "undo that" goes back one further.
    /// It ends where something was done that is neither slides nor a picture.
    pub(super) fn to_take_back(&self, last: &Last) -> Option<Undo> {
        let (mut gone, mut also_did) = (None, None::<&str>);
        for done in self.done_lately() {
            match done {
                Done::Slides(it) if !it.deed.is_there() => {
                    gone = gone.or_else(|| Some(Undo::Slides(Goes::back(it.deed.clone()))));
                }
                Done::Slides(it) => {
                    // What one agent did last does not make the slides of somebody else the ones that are meant.
                    if also_did.is_some_and(|agent| !it.is_by(agent)) {
                        break;
                    }
                    let goes = Goes::back(it.deed.clone());
                    return Some(Undo::Slides(goes.without(also_did)));
                }
                Done::Call(call) => also_did = Some(&call.name),
                Done::Command(before) => {
                    let words = &before.earlier.wish.words;
                    match last.to_take_back(words).filter(|_| also_did.is_none()) {
                        Some(Some(deed)) => return Some(Undo::Picture(Some(deed))),
                        Some(None) => gone = gone.or(Some(Undo::Picture(None))),
                        None => break,
                    }
                }
            }
        }
        gone
    }

    /// What these words bring back, as long as nothing else was done since it went. A question in between does nothing.
    pub(super) fn to_do_again(&self, wish: &Wish, last: &Last) -> Option<Again> {
        let slides = self.lately.0.iter().filter(|it| it.deed.is_taken_back());
        let slides =
            slides.filter_map(|it| Some((Again::Slides(Goes::again(it.deed.clone())), it.moved?)));
        let picture = last.to_do_again();
        let picture = picture.map(|(went, since)| (Again::Picture(went), since));
        let (again, moved) = slides.chain(picture).max_by_key(|(_, moved)| *moved)?;
        let is_right_after = self.before.last().is_some_and(|last| last.only_moved);
        let says_so = slides::comes_back(wish) || is_right_after && says_once_more(wish);
        let all = self.done_lately();
        let is_newest = all.iter().all(|it| it.since() <= moved);
        (says_so && is_newest && is_recent(moved)).then_some(again)
    }

    pub(in crate::engine) fn agent_did_after(&self, since: SystemTime) -> bool {
        let agents = |it: &&Presented| matches!(it.by, By::Agent(_));
        let slides = self.lately.0.iter().filter(agents).map(|it| it.since);
        let call = self.agent_did.iter().map(|it| it.since);
        slides.chain(call).any(|it| it > since)
    }

    /// If the last thing that was done is something that a coding agent did.
    pub(in crate::engine) fn agent_did_it(&self) -> Option<&str> {
        let agent = self.agent_did.as_ref()?;
        let own = self.last_done();
        let is_newest = own.is_none_or(|own| own.since < agent.since);
        (is_newest && agent.is_within(JUST_DONE)).then_some(&agent.name)
    }
}

impl Before {
    /// An answer changed nothing, and whoever says "undo that" twice still means the same.
    pub(in crate::engine) fn has_done_something(&self) -> bool {
        let goes_back = || touch::takes_back(self.earlier.wish.in_english());
        !self.did_nothing() && !self.only_moved && !goes_back()
    }
}

/// Only right after "undo that", because at any other time these are about the last command, and "redo" alone is the key.
fn says_once_more(wish: &Wish) -> bool {
    let is_redo = |text: &str| {
        let text = text.trim_matches(|letter: char| !letter.is_alphanumeric());
        text.eq_ignore_ascii_case("redo")
    };
    wish.says_again() || is_redo(wish.in_english()) || is_redo(&wish.words)
}
