//! Which windows the system left out at which moment. A filter takes effect some hundredths of a second after it was asked for, and
//! nobody says from which picture on. So no picture from in between is used at all. Only computes.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::time::Duration;

/// What one filter keeps out.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Left {
    /// Processes with everything that they show, also what they open later.
    pub apps: BTreeSet<u32>,
    pub windows: BTreeSet<u64>,
}

/// A window and the process that it belongs to.
pub(super) type Owned = (u64, u32);

impl Left {
    pub fn holds(&self, (window, app): Owned) -> bool {
        self.windows.contains(&window) || self.apps.contains(&app)
    }
}

struct Filter {
    /// Surely from here on, and surely up to there.
    from: Duration,
    until: Option<Duration>,
    left: Left,
}

/// The system says when it has taken a new filter. A picture from just before can still be on its way then.
const SETTLES: Duration = Duration::from_millis(50);
/// A picture that stands still can be from an old one.
const MOST: usize = 50;

/// All filters of one recording.
pub(super) struct Filters {
    all: VecDeque<Filter>,
    /// Since when a new one is wanted.
    changing: Option<Duration>,
    owners: HashMap<u64, u32>,
}

impl Filters {
    /// The one with which the pictures began.
    pub fn new(left: Left) -> Filters {
        Filters {
            all: VecDeque::from([Filter {
                from: Duration::ZERO,
                until: None,
                left,
            }]),
            changing: None,
            owners: HashMap::new(),
        }
    }

    /// From now on another one is wanted. Until it is there, no picture counts.
    pub fn wanted(&mut self, now: Duration) {
        self.changing.get_or_insert(now);
    }

    /// The system has taken this one.
    pub fn taken(&mut self, now: Duration, left: Left) {
        let since = self.changing.take().unwrap_or(now);
        if let Some(last) = self.all.back_mut() {
            last.until = Some(since);
        }
        if self.all.len() >= MOST {
            self.all.pop_front();
        }
        self.all.push_back(Filter {
            from: now + SETTLES,
            until: None,
            left,
        });
    }

    /// Whom these windows belong to. If that one is left out as a whole, they were never in a picture.
    pub fn know(&mut self, windows: &[Owned]) {
        self.owners.extend(windows.iter().copied());
    }

    fn newest(&self) -> Option<&Left> {
        self.all.back().map(|it| &it.left)
    }

    /// Whether the newest one leaves all of these out.
    pub fn holds(&self, windows: &[Owned]) -> bool {
        let newest = self.newest();
        newest.is_some_and(|left| windows.iter().all(|it| left.holds(*it)))
    }

    /// What was left out in a picture that was taken at this moment. Nothing if nobody knows.
    pub fn without(&self, taken: Duration) -> Option<Vec<u64>> {
        let left = self.at(taken)?;
        let owners = self.owners.iter();
        let of_apps = owners.filter(|it| left.apps.contains(it.1)).map(|it| *it.0);
        let all: BTreeSet<u64> = left.windows.iter().copied().chain(of_apps).collect();
        Some(all.into_iter().collect())
    }

    fn at(&self, moment: Duration) -> Option<&Left> {
        if self.changing.is_some_and(|since| since <= moment) {
            return None;
        }
        let holds = |it: &&Filter| it.from <= moment && it.until.is_none_or(|end| moment < end);
        self.all.iter().find(holds).map(|it| &it.left)
    }

    pub fn is_changing(&self, at: Duration) -> bool {
        self.at(at).is_none()
    }

    /// Windows that may be seen and are not, because all others of their app had to go when the filter was made. `own` is openctrl,
    /// which stays out in any case.
    pub fn too_many(&self, shown: &[Owned], must_go: &[u64], own: u32) -> bool {
        let may_be_seen = |it: &&Owned| it.1 != own && !must_go.contains(&it.0);
        let mut shown = shown.iter().filter(may_be_seen);
        let newest = self.newest();
        newest.is_some_and(|left| shown.any(|it| left.holds(*it)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;
    const OWN: u32 = 1;

    fn left(apps: &[u32], windows: &[u64]) -> Left {
        Left {
            apps: apps.iter().copied().collect(),
            windows: windows.iter().copied().collect(),
        }
    }

    #[test]
    fn a_picture_from_while_the_filter_changes_counts_for_nothing() {
        let mut filters = Filters::new(left(&[OWN], &[]));
        assert_eq!(filters.without(MILLI(100)), Some(vec![]));
        filters.wanted(MILLI(200));
        assert_eq!(filters.without(MILLI(199)), Some(vec![]), "it was before");
        assert_eq!(filters.without(MILLI(200)), None);
        filters.taken(MILLI(260), left(&[OWN], &[7]));
        assert_eq!(filters.without(MILLI(230)), None);
        assert_eq!(filters.without(MILLI(280)), None, "still on its way");
        assert!(filters.is_changing(MILLI(280)));
        assert_eq!(filters.without(MILLI(310)), Some(vec![7]));
        assert!(!filters.is_changing(MILLI(310)));
        // A picture that stands still was taken under the old one.
        assert_eq!(filters.without(MILLI(150)), Some(vec![]));
    }

    /// Two wishes can follow each other before the system has taken the first one.
    #[test]
    fn nothing_counts_until_the_last_wish_is_fulfilled() {
        let mut filters = Filters::new(left(&[], &[]));
        filters.wanted(MILLI(200));
        filters.wanted(MILLI(230));
        assert_eq!(filters.without(MILLI(210)), None);
        filters.taken(MILLI(260), left(&[], &[7]));
        filters.wanted(MILLI(261));
        assert_eq!(filters.without(MILLI(330)), None);
        filters.taken(MILLI(360), left(&[], &[7, 8]));
        assert_eq!(filters.without(MILLI(330)), None);
        assert_eq!(filters.without(MILLI(420)), Some(vec![7, 8]));
    }

    /// The window opens and is known only afterwards. Its app was left out the whole time, so it was in no picture.
    #[test]
    fn a_new_window_of_an_app_that_is_left_out_was_never_seen() {
        let mut filters = Filters::new(left(&[OWN, 30], &[]));
        filters.know(&[(7, 30), (8, 40)]);
        assert_eq!(filters.without(MILLI(100)), Some(vec![7]));
        filters.know(&[(9, 30)]);
        assert_eq!(filters.without(MILLI(100)), Some(vec![7, 9]));
        assert!(filters.holds(&[(7, 30), (9, 30)]));
        assert!(!filters.holds(&[(7, 30), (8, 40)]));
    }

    /// A browser whose only window had to go is left out as a whole. Its next window may be seen.
    #[test]
    fn what_may_be_seen_comes_back() {
        let filters = Filters::new(left(&[OWN, 30], &[5]));
        assert!(!filters.too_many(&[(7, 30), (3, OWN), (4, 40)], &[7], OWN));
        assert!(filters.too_many(&[(7, 30), (8, 30)], &[7], OWN));
        assert!(filters.too_many(&[(5, 40)], &[], OWN));
        assert!(!filters.too_many(&[(5, 40)], &[5], OWN));
    }

    #[test]
    fn old_filters_do_not_fill_the_memory() {
        let mut filters = Filters::new(left(&[], &[]));
        for round in 1..500 {
            filters.wanted(MILLI(round * 100));
            filters.taken(MILLI(round * 100 + 1), left(&[], &[round]));
        }
        assert!(filters.all.len() <= MOST);
        assert_eq!(filters.without(MILLI(50_000)), Some(vec![499]));
        assert_eq!(filters.without(MILLI(100)), None, "nobody knows any more");
    }
}
