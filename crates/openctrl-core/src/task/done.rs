//! What was done already, so that it does not happen twice. An agent that is not sure sends the same step again, one that was
//! started anew often begins at the beginning, and a site that is slow shows the same page once more.

use super::page::Seen;
use super::same::say_the_same;
use crate::clock::is_the_same_but_for_clocks;
use crate::safety::Deed;
use std::fmt;
use std::time::{Duration, SystemTime};

/// After so long, the same step is the next one, such as the lunch of the next day.
const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Each step with everything that stood around it, and when that was. By the clock, because no other time goes on while the computer
/// sleeps.
#[derive(Clone, Default)]
pub(super) struct Deeds(Vec<(Deed, SystemTime)>);

impl Deeds {
    /// What stands around `deed` was read just now.
    pub(super) fn has(&self, deed: &Deed) -> bool {
        let now = SystemTime::now();
        self.0.iter().any(|then| is_the_same(then, deed, now))
    }

    /// The same, if it is not longer ago than that.
    pub(super) fn has_within(&self, deed: &Deed, limit: Duration) -> bool {
        let now = SystemTime::now();
        let is_new = |at: &SystemTime| now.duration_since(*at).is_ok_and(|ago| ago < limit);
        let mut all = self.0.iter();
        all.any(|then| is_new(&then.1) && is_the_same(then, deed, now))
    }

    /// `at` is when what stood around it was read.
    pub(super) fn add(&mut self, deed: Deed, at: SystemTime) {
        // The newest one counts, or a day would be over too early.
        self.0.retain(|then| !is_the_same(then, &deed, at));
        self.0.push((deed, at));
    }

    /// Takes over those of them that cost something.
    pub(super) fn add_payments(&mut self, done: Deeds) {
        for (deed, at) in done.0 {
            if deed.pays {
                self.add(deed, at);
            }
        }
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Without what is so long ago that it is another one now.
    fn still_counting(mut self) -> Deeds {
        // A clock that was set back says nothing, and then it is safer to remember.
        self.0
            .retain(|(_, since)| !since.elapsed().is_ok_and(|ago| ago >= A_DAY));
        self
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Whether it is this step once more. Shops and ticket offices let a clock run beside the button, and it goes on all the time.
fn is_the_same((then, at): &(Deed, SystemTime), now: &Deed, read_at: SystemTime) -> bool {
    // The clock of the computer may have been set back.
    let passed = read_at.duration_since(*at).unwrap_or_default();
    let title = match now.pays {
        true => is_the_same_but_for_clocks(&then.title, &now.title, passed),
        // Two entries of a list can have a time as their name.
        false => then.title == now.title,
    };
    title && then.pays == now.pays && then.boxes == now.boxes && says_the_same(then, now, passed)
}

fn says_the_same(then: &Deed, now: &Deed, passed: Duration) -> bool {
    let (told, tells) = (lines(&then.about), lines(&now.about));
    if say_the_same(&told, &tells, false, passed) {
        return true;
    }
    // A long text is cut there, and a clock that has become shorter moves the cut.
    let (Some((told, was_in)), Some((tells, is_in))) = (at_the_cut(&told), at_the_cut(&tells))
    else {
        return false;
    };
    let both = told.len().min(tells.len());
    is_the_same_but_for_clocks(was_in, is_in, passed)
        && say_the_same(&told[..both], &tells[..both], false, passed)
        && say_the_same(&whole(then), &whole(now), false, passed)
}

fn whole(deed: &Deed) -> Vec<&str> {
    deed.around.iter().flat_map(|text| text.lines()).collect()
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// The lines before the one that is cut, and the place, which stands behind it. Nothing if nothing is cut.
fn at_the_cut<'a, 'b>(lines: &'b [&'a str]) -> Option<(&'b [&'a str], &'a str)> {
    match lines {
        [whole @ .., cut, place] if cut.ends_with('\u{2026}') => Some((whole, place)),
        _ => None,
    }
}

/// What agents have done so far, for the next call. It may come from another agent, or from the same one after it was started anew.
#[derive(Clone, Default)]
pub struct Done {
    /// Since something last changed on the screen.
    pub(super) deeds: Deeds,
    /// What was paid before that.
    pub(super) paid: Deeds,
    /// The screen after the last of them.
    pub(super) newest: Seen,
}

/// Without what it was.
impl fmt::Debug for Done {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (deeds, paid) = (self.deeds.0.len(), self.paid.0.len());
        write!(f, "{deeds} steps, {paid} payments")
    }
}

impl Done {
    /// Without what is so long ago that it is another one now.
    pub(super) fn still_counting(self) -> Done {
        Done {
            deeds: self.deeds.still_counting(),
            paid: self.paid.still_counting(),
            newest: self.newest,
        }
    }

    /// As if all of it was done then.
    #[cfg(test)]
    pub(super) fn since(mut self, time: SystemTime) -> Done {
        for (_, since) in self.deeds.0.iter_mut().chain(&mut self.paid.0) {
            *since = time;
        }
        self
    }
}
