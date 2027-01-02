//! Every state before a change, for taking it back.

use super::part::Part;
use crate::mark::{Kind, Mark, MarkId};
use crate::sheet::Sheet;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// In bytes, for pictures that are only kept for taking something back.
const MOST: usize = 512 << 20;

/// What a change can change.
#[derive(Clone, Debug)]
pub struct Moment {
    pub sheet: Sheet,
    pub chosen: Vec<MarkId>,
    /// "It", if nothing is chosen: what was put or changed last.
    pub last: Vec<MarkId>,
    pub part: Option<Part>,
    /// The number of the next step.
    pub next_step: u32,
}

impl Moment {
    /// What is chosen is no part of it.
    pub fn looks_like(&self, other: &Sheet) -> bool {
        self.sheet.looks_like(other)
    }
}

impl Sheet {
    /// Whether nothing was changed on it since this copy.
    pub fn looks_like(&self, other: &Sheet) -> bool {
        Arc::ptr_eq(&self.ground, &other.ground)
            && self.scale == other.scale
            && self.whole == other.whole
            && self.marks.len() == other.marks.len()
            && self
                .marks
                .iter()
                .zip(&other.marks)
                .all(|(one, other)| Arc::ptr_eq(one, other) || is_same(one, other))
    }
}

/// Without looking at the pixels of a piece, because this is asked all the time.
fn is_same(one: &Mark, other: &Mark) -> bool {
    let kind = match (&one.kind, &other.kind) {
        (
            Kind::Piece { pixels, area, .. },
            Kind::Piece {
                pixels: others,
                area: place,
                ..
            },
        ) => Arc::ptr_eq(pixels, others) && area == place,
        (one, other) => one == other,
    };
    let look = |it: &Mark| (it.id, it.turned, it.group, it.fixed);
    kind && look(one) == look(other) && one.style == other.style
}

#[derive(Clone)]
pub struct History {
    before: VecDeque<Moment>,
    /// The last one is the next to come again.
    after: Vec<Moment>,
    /// What could come again before the last step, in case that step is given up.
    cleared: Vec<Moment>,
    /// As the picture was when it was opened.
    pub original: Sheet,
    saved: Sheet,
    most: usize,
    /// So many of the oldest states had no room any more.
    gone: usize,
    /// It has happened, so whoever cannot go back any further hears why.
    pub forgot: bool,
}

impl History {
    pub fn new(sheet: Sheet) -> History {
        History::with_room(sheet, MOST)
    }

    fn with_room(sheet: Sheet, most: usize) -> History {
        History {
            before: VecDeque::new(),
            after: Vec::new(),
            cleared: Vec::new(),
            saved: sheet.clone(),
            original: sheet,
            most,
            gone: 0,
            forgot: false,
        }
    }

    /// Keeps the state before a change, if there was one. True if an older one had to go for the first time.
    pub fn keep(&mut self, before: Moment, now: &Moment) -> bool {
        if now.looks_like(&before.sheet) {
            return false;
        }
        self.before.push_back(before);
        self.cleared = std::mem::take(&mut self.after);
        let knew = self.forgot;
        if self.cost(now) > self.most {
            self.cleared.clear();
        }
        while self.cost(now) > self.most && self.before.pop_front().is_some() {
            self.gone += 1;
        }
        self.forgot |= self.gone > 0;
        self.forgot && !knew
    }

    /// As if the last step was not done yet: the state before it, and what could come again then can come again.
    pub fn reopen(&mut self) -> Option<Moment> {
        let before = self.before.pop_back()?;
        self.after = std::mem::take(&mut self.cleared);
        Some(before)
    }

    /// How many steps were done, also those that had no room any more.
    pub fn steps(&self) -> usize {
        self.gone + self.before.len()
    }

    /// All after so many are one step.
    pub fn join(&mut self, since: usize) {
        // If the state before all of them had no room, nothing leads back to a place in the middle.
        let left = (since + 1).saturating_sub(self.gone);
        self.gone = self.gone.min(since + 1);
        self.before.truncate(left);
    }

    /// How many steps it went back.
    pub fn back(&mut self, now: &mut Moment, steps: usize) -> usize {
        self.cleared.clear();
        let mut done = 0;
        while done < steps
            && let Some(before) = self.before.pop_back()
        {
            self.after.push(std::mem::replace(now, before));
            done += 1;
        }
        done
    }

    pub fn forward(&mut self, now: &mut Moment, steps: usize) -> usize {
        self.cleared.clear();
        let mut done = 0;
        while done < steps
            && let Some(after) = self.after.pop()
        {
            self.before.push_back(std::mem::replace(now, after));
            done += 1;
        }
        done
    }

    /// Whether this is so in any state that can come back.
    pub fn knows(&self, is_so: impl Fn(&Sheet) -> bool) -> bool {
        let all = self.before.iter().chain(&self.after);
        all.map(|moment| &moment.sheet).any(is_so)
    }

    pub fn can_go_back(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.after.is_empty()
    }

    pub fn save(&mut self, now: &Moment) {
        self.saved = now.sheet.clone();
    }

    pub fn is_saved(&self, now: &Moment) -> bool {
        now.looks_like(&self.saved)
    }

    /// The bytes that would be free without the states before and after. What is on the screen or is the original does not count.
    fn cost(&self, now: &Moment) -> usize {
        let mut kept: HashMap<*const (), usize> = HashMap::new();
        let all = self.before.iter().chain(&self.after);
        for moment in all.chain(&self.cleared) {
            kept.extend(pictures(&moment.sheet));
            kept.extend(moment.part.as_ref().and_then(Part::in_memory));
        }
        for sheet in [&now.sheet, &self.original, &self.saved] {
            for (picture, _) in pictures(sheet) {
                kept.remove(&picture);
            }
        }
        kept.values().sum()
    }
}

/// Where each picture of a sheet lies in the memory, and its bytes.
fn pictures(sheet: &Sheet) -> impl Iterator<Item = (*const (), usize)> + '_ {
    let pieces = sheet.marks.iter().filter_map(|mark| match &mark.kind {
        Kind::Piece { pixels, .. } => Some(pixels),
        _ => None,
    });
    let all = pieces.chain([&sheet.ground]);
    all.map(|picture| (Arc::as_ptr(picture).cast(), picture.data().len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::{About, Whole};
    use tiny_skia::Pixmap;

    /// 400 bytes.
    fn sheet() -> Sheet {
        Sheet {
            ground: Arc::new(Pixmap::new(10, 10).unwrap()),
            scale: 1.0,
            things: [].into(),
            marks: Vec::new(),
            whole: Whole::default(),
            about: Arc::new(About::default()),
        }
    }

    fn moment(sheet: Sheet) -> Moment {
        Moment {
            sheet,
            chosen: Vec::new(),
            last: Vec::new(),
            part: None,
            next_step: 1,
        }
    }

    #[test]
    fn old_pictures_go_when_they_take_too_much_but_never_the_original() {
        let first = sheet();
        let mut history = History::with_room(first.clone(), 1_000);
        let mut now = moment(first.clone());
        let mut told = 0;
        for _ in 0..10 {
            let before = std::mem::replace(&mut now, moment(sheet()));
            told += usize::from(history.keep(before, &now));
        }
        assert_eq!(told, 1);
        assert!(history.forgot);
        assert_eq!(history.back(&mut now, 100), 2);
        assert!(Arc::ptr_eq(&history.original.ground, &first.ground));
    }

    /// Each order of a long sentence can make a new picture, and then the states before it have no room.
    #[test]
    fn a_sentence_is_one_step_also_if_old_states_had_to_go() {
        let first = sheet();
        let mut history = History::with_room(first.clone(), 1_300);
        let mut now = moment(first);
        let change = |history: &mut History, now: &mut Moment| {
            let before = std::mem::replace(now, moment(sheet()));
            history.keep(before, now);
        };
        for _ in 0..3 {
            change(&mut history, &mut now);
        }
        let (since, before) = (history.steps(), now.clone());
        for _ in 0..3 {
            change(&mut history, &mut now);
        }
        history.join(since);
        assert_eq!(history.steps(), since + 1);
        assert_eq!(history.back(&mut now, 1), 1);
        assert!(now.looks_like(&before.sheet));
        // The state before the next one has no room any more, so nothing leads into the middle of it.
        let since = history.steps();
        for _ in 0..9 {
            change(&mut history, &mut now);
        }
        history.join(since);
        assert_eq!((history.steps(), history.can_go_back()), (since + 1, false));
    }

    #[test]
    fn states_that_share_their_picture_cost_nothing() {
        let first = sheet();
        let mut history = History::with_room(first.clone(), 0);
        let mut now = moment(first);
        for scale in 2..500 {
            let before = now.clone();
            now.sheet.scale = scale as f32;
            assert!(!history.keep(before, &now));
        }
        assert_eq!(history.back(&mut now, usize::MAX), 498);
        assert_eq!(history.forward(&mut now, 3), 3);
        assert_eq!(now.sheet.scale, 4.0);
    }

    #[test]
    fn what_changes_nothing_is_no_step() {
        let mut now = moment(sheet());
        let mut history = History::new(now.sheet.clone());
        let before = now.clone();
        now.chosen.push(MarkId(1));
        history.keep(before, &now);
        assert!(!history.can_go_back());
        assert!(history.is_saved(&now));
    }
}
