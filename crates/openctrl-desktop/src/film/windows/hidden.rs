//! Which parts of the screen must not be in the video, out of what Windows says about all windows at one moment. Which windows those
//! are is said by the core. Only computes.

use super::veil::Veiled;
use crate::film::pages::Page;
use crate::windows::monitors::{Layer, around, to_cover};
use crate::windows::names::is_stand_in;
use crate::windows::points::Area;
use openctrl_core::film::{must_be_hidden, must_be_hidden_alone};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Look, Running, Window};
use openctrl_core::taking::{Of, Shown, ShownWindow};
use std::time::Duration;

/// One window, as somebody saw it on the screen.
#[derive(Clone, Debug)]
pub struct Seen {
    pub window: ShownWindow,
    /// In pixels over all displays.
    pub area: Area,
    /// Nothing shines through it.
    pub is_solid: bool,
    /// A menu, a dialog or something else of this kind. Windows can show it in the pictures of the window behind it, see
    /// [`Recorded::shows_others`].
    pub is_secondary: bool,
    /// Pixels for a point.
    pub factor: f32,
    /// Nobody can say yet to which app it belongs.
    pub is_unknown: bool,
    /// It belongs to Windows and shows small pictures of other windows, such as while the person switches between them.
    pub shows_others: bool,
}

/// If nobody knows its app after this time, it counts as one that is not hidden, as in a picture.
const UNKNOWN: Duration = Duration::from_secs(5);

/// Whether nobody can say to which app a window belongs that is known for so long.
pub fn is_unknown(class: &str, app: &Running, known_for: Duration) -> bool {
    is_stand_in(class) || app.id.is_empty() && known_for < UNKNOWN
}

/// All windows at one moment.
#[derive(Clone, Debug, Default)]
pub struct All {
    /// On the screen, from the front to the back, without openctrl's own. Also what is recorded alone, wherever it is.
    pub seen: Vec<Seen>,
    /// Those that were somewhere since the last look, and where. They may be gone again.
    pub passed: Vec<Seen>,
    /// Those that are open and that one does not see. Only needed while something shows small pictures of them.
    pub elsewhere: Vec<ShownWindow>,
    /// What the browsers among all of them show.
    pub pages: Vec<Page>,
}

impl All {
    /// A window that is recorded alone can go on giving pictures where nobody sees it, such as on another virtual desktop. So it counts
    /// like one that is seen. `look` says what is known about it.
    pub fn with_recorded(mut self, of: Of, look: impl FnOnce(u64) -> Option<Seen>) -> All {
        if let Of::Window(number) = of
            && !self.seen.iter().any(|it| it.window.number == number)
            && let Some(mut recorded) = look(number)
        {
            // Windows calls no window one of an app that nobody sees, and then nobody would ask for its page.
            recorded.window.is_beside = false;
            // Behind all others, because nobody knows what lies over it.
            self.seen.push(recorded);
        }
        self
    }
}

/// What is recorded.
#[derive(Clone, Copy, Debug)]
pub struct Recorded {
    pub of: Of,
    pub area: Area,
    /// Where the window was at the last look, if it is one.
    pub was: Option<Area>,
    /// Whether the pictures of a window also show the menus and dialogs over it, whoever they belong to.
    pub shows_others: bool,
}

impl Recorded {
    /// Whether something at this place could be in the pictures. A window moves, so nobody knows where its pictures will be.
    pub fn holds(&self, area: Area) -> bool {
        match self.of {
            Of::Window(_) => self.shows_others,
            Of::Area(_) | Of::Screen => area.overlap(self.area).is_some(),
        }
    }
}

/// So large that nothing of a picture is left, and small enough to compute with.
const EVERYTHING: Area = Area {
    left: -1_000_000,
    top: -1_000_000,
    right: 1_000_000,
    bottom: 1_000_000,
};

/// What could be in the pictures and must not be seen there. Also says whether such a window came and went since the last look.
pub fn hidden(rules: &Rules, recorded: &Recorded, all: &All) -> (Vec<Veiled>, bool) {
    let is_here = |it: &&Seen| {
        all.seen
            .iter()
            .any(|seen| seen.window.number == it.window.number)
    };
    let gone: Vec<&Seen> = all.passed.iter().filter(|it| !is_here(it)).collect();
    let numbers = numbers(rules, all, &gone);
    if let Of::Window(number) = recorded.of {
        if numbers.contains(&number) || goes_alone(rules, all, number) {
            let seen = vec![EVERYTHING];
            return (vec![Veiled { number, seen }], false);
        }
        if !recorded.shows_others {
            return (Vec::new(), false);
        }
    }
    // Of what is behind the recorded window, and of other windows over it, nothing is in its pictures.
    let recorded_at = match recorded.of {
        Of::Window(number) => all.seen.iter().position(|it| it.window.number == number),
        Of::Area(_) | Of::Screen => None,
    };
    let is_shown = |it: &Seen| it.is_secondary || !matches!(recorded.of, Of::Window(_));
    let is_in_it = |area: Area| recorded.holds(area);
    let came_and_went =
        |it: &&Seen| numbers.contains(&it.window.number) && is_shown(it) && is_in_it(it.area);
    let is_unsure = gone.iter().any(came_and_went);
    let hidden = all.seen.iter().enumerate();
    let hidden = hidden.take(recorded_at.unwrap_or(usize::MAX));
    let hidden = hidden.filter(|(_, it)| numbers.contains(&it.window.number) && is_shown(it));
    let found = hidden.filter_map(|(at, it)| {
        let number = it.window.number;
        let passed = all.passed.iter().filter(|it| it.window.number == number);
        let passed = passed.map(|it| it.area).filter(|passed| *passed != it.area);
        let passed: Vec<Area> = passed.filter(|it| is_in_it(*it)).collect();
        if !is_in_it(it.area) && passed.is_empty() {
            return None;
        }
        let now = match recorded.of {
            // What covers it on the screen need not be in the pictures of a window.
            Of::Window(_) => vec![it.area],
            Of::Area(_) | Of::Screen => one_sees(at, &all.seen, &numbers),
        };
        let now = now.into_iter().filter(|it| is_in_it(*it));
        let seen = now.chain(passed).collect();
        Some(Veiled { number, seen })
    });
    let found: Vec<Veiled> = found.collect();
    let is_unsure = is_unsure || moves_below(recorded, all, &found);
    (found, is_unsure)
}

/// Whether the recorded window has moved since the last look while something hidden was over it. Its newest pictures can be from before
/// that, and what lies over it does not move with it. So nobody knows where in them the hidden one is.
fn moves_below(recorded: &Recorded, all: &All, found: &[Veiled]) -> bool {
    let Of::Window(number) = recorded.of else {
        return false;
    };
    let seen = all.passed.iter().chain(&all.seen);
    let seen = seen.filter(|it| it.window.number == number);
    let places: Vec<Area> = seen.map(|it| it.area).chain(recorded.was).collect();
    let Some(way) = places.iter().copied().reduce(around) else {
        return false;
    };
    let mut found = found.iter().flat_map(|it| &it.seen);
    places.iter().any(|it| *it != places[0]) && found.any(|it| it.overlap(way).is_some())
}

/// Whether the recorded window shows a page that must not be seen when there is nothing else in the picture.
fn goes_alone(rules: &Rules, all: &All, number: u64) -> bool {
    let windows = all.seen.iter().map(|it| it.window.clone()).collect();
    let shown = Shown {
        windows,
        ..Shown::default()
    };
    let pages = all.pages.iter().filter(|it| it.0 == number);
    let look = look(&shown, pages);
    look.others.iter().any(|it| must_be_hidden_alone(rules, it))
}

/// What one sees of this window between those over it.
fn one_sees(at: usize, all: &[Seen], hidden: &[u64]) -> Vec<Area> {
    let layers = all.iter().enumerate().map(|(other, it)| Layer {
        area: it.area,
        is_hidden: other == at,
        // A hidden one is painted over where it is. If it moves, that is where it was, and then one sees what is behind it.
        is_solid: it.is_solid && !hidden.contains(&it.window.number),
        factor: it.factor,
    });
    to_cover(&layers.collect::<Vec<_>>())
}

/// Of all windows that must not be in the video, as the core says.
fn numbers(rules: &Rules, all: &All, gone: &[&Seen]) -> Vec<u64> {
    let windows = |which: Vec<&ShownWindow>| Shown {
        windows: which.into_iter().cloned().collect(),
        ..Shown::default()
    };
    let seen = gone.iter().copied().chain(&all.seen);
    let shown = windows(seen.map(|it| &it.window).collect());
    let mut numbers = must_be_hidden(rules, &shown, Some(&look(&shown, &all.pages)));
    numbers.extend(
        all.seen
            .iter()
            .filter(|it| it.is_unknown)
            .map(|it| it.window.number),
    );
    let switchers: Vec<u64> = all
        .seen
        .iter()
        .filter(|it| it.shows_others)
        .map(|it| it.window.number)
        .collect();
    if !switchers.is_empty() {
        let elsewhere = windows(all.elsewhere.iter().collect());
        let is_any = !numbers.is_empty()
            || !must_be_hidden(rules, &elsewhere, Some(&look(&elsewhere, &all.pages))).is_empty();
        if is_any {
            numbers.extend(switchers);
        }
    }
    numbers
}

/// As the core wants it: the windows with a page, and where they are.
fn look<'a>(shown: &Shown, pages: impl IntoIterator<Item = &'a Page>) -> Look {
    let window = |(number, address): &Page| {
        let window = shown.windows.iter().find(|it| it.number == *number)?;
        Some(Window {
            app: window.app.clone(),
            title: window.title.clone(),
            place: window.place,
            address: Some(address.clone()),
            ..Window::default()
        })
    };
    Look {
        others: pages.into_iter().filter_map(window).collect(),
        ..Look::default()
    }
}

#[cfg(test)]
mod tests;
