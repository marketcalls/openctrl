//! Looks at the windows ten times a second while it records. The list of Windows is there at once. What takes longer, the addresses
//! of pages, is asked by a thread of its own, and another one hears what happens between two looks.
//!
//! Windows leaves openctrl's own windows out of the pictures. All others that must not be seen are painted over where one sees them,
//! and while nobody knows where that is, there are no pictures.

use super::between::Between;
use super::hidden::{All, Recorded, Seen, hidden};
use super::news::News;
use super::own::{Left, Own, is_own};
use super::sight::{Sight, is_shown};
use super::subject::handle;
use super::system::stamp;
use super::veil::{Veil, Veiled};
use crate::film::Trouble;
use crate::film::pages::{Browser, Page, Pages};
use crate::film::source::{Lookout, Subject};
use crate::microphone::prepare;
use crate::session;
use crate::windows::points::Area;
use crate::windows::system::{self, Browsers, is_cloaked};
use crate::windows::taking::{laid_out, number, on_screen};
use crate::windows::uia::Uia;
use crate::windows::window::Windows;
use openctrl_core::film::Kept;
use openctrl_core::safety::Rules;
use openctrl_core::screen::Unreadable;
use openctrl_core::taking::{Of, ShownWindow};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So long a picture can be on its way that still shows what was before.
const LATE: Duration = Duration::from_millis(100);

pub fn open(subject: &Subject, between: &Arc<Between>) -> Result<Box<dyn Lookout>, Trouble> {
    let own = Arc::new(Own::default());
    own.leave_out_all();
    Ok(Box::new(Looks {
        of: subject.of,
        between: between.clone(),
        news: News::open(&own)?,
        pages: Pages::open(addresses)?,
        counts: None,
        own,
        sight: Sight::default(),
        browsers: Browsers::default(),
        veil: Veil::default(),
        last: Vec::new(),
        was: None,
        passed: Vec::new(),
    }))
}

/// Reads the addresses of pages. Nothing if Windows gives no access to other apps.
fn addresses() -> Option<impl FnMut(&[ShownWindow], Instant) -> Vec<Page>> {
    system::count_in_pixels();
    prepare();
    let uia = Uia::new().ok()?;
    let mut windows = Windows::default();
    Some(move |of: &[ShownWindow], until| {
        let read = |it: &ShownWindow| {
            let found = windows.address_from_outside(&uia, handle(it.number), it.app.pid, until)?;
            Some((it.number, found))
        };
        of.iter().filter_map(read).collect()
    })
}

struct Looks {
    of: Of,
    between: Arc<Between>,
    news: News,
    pages: Pages,
    /// The window whose page the person sees: the one that is recorded alone, or the one in front.
    counts: Option<u64>,
    own: Arc<Own>,
    sight: Sight,
    browsers: Browsers,
    veil: Veil,
    /// What had to be covered at the last look.
    last: Vec<Veiled>,
    /// Where the recorded window was at the last look, if it is one.
    was: Option<Area>,
    /// What happened since the last look that came to an end.
    passed: Vec<Seen>,
}

fn nobody_knows() -> Trouble {
    Trouble::Failed("Windows does not say at this moment which windows are open".into())
}

impl Lookout for Looks {
    fn look(&mut self, rules: &Rules) -> Result<Vec<Kept>, Trouble> {
        system::count_in_pixels();
        prepare();
        // Windows shows something of its own on the whole screen then, and nobody can say what.
        if session::is_locked() {
            return Err(nobody_knows());
        }
        let between = self.between.clone();
        let still = between.still();
        let own = self.own_in_sight();
        let (mut all, now) = (self.all(), stamp());
        drop(still);
        all.pages = self.pages(&all, rules).map_err(|_| nobody_knows())?;
        let recorded = self.recorded();
        let (found, is_unsure) = hidden(rules, &recorded, &all);
        let place = all
            .seen
            .iter()
            .find(|it| recorded.of == Of::Window(it.window.number));
        self.was = place.map(|it| it.area).or(self.was);
        self.passed.clear();
        if is_unsure || found != self.last || !own.is_empty() {
            self.between.stir(now + LATE);
            self.last.clone_from(&found);
        }
        let covered = self.veil.looked(now, found, is_unsure);
        let covered = covered.ok_or_else(nobody_knows)?;
        let scale = self.between.scale();
        let kept = covered.into_iter().chain(own).map(|it| Kept {
            number: it.number,
            seen: it.seen.into_iter().map(|it| scale.place(it)).collect(),
            is_doubtful: false,
        });
        Ok(kept.collect())
    }

    fn misses_a_page(&self) -> bool {
        self.counts.is_some_and(|it| self.pages.misses(it))
    }
}

impl Looks {
    /// Everything that one can see, and what has happened since the last time.
    fn all(&mut self) -> All {
        let mut seen = Vec::new();
        for (window, area) in on_screen().filter(|it| !is_own(it.0)) {
            seen.extend(self.sight.of(window, area));
        }
        if self.is_away() {
            // What lies over it there, as far as Windows shows it in the pictures of a window.
            for (window, area) in laid_out().filter(|it| is_cloaked(it.0) && !is_own(it.0)) {
                seen.extend(self.sight.of(window, area).filter(|it| it.is_secondary));
            }
        }
        // Afterwards, so that nothing is lost in between. What opened meanwhile counts as gone, and the next look sees it.
        self.passed.extend(self.news.take());
        let elsewhere = match seen.iter().any(|it| it.shows_others) {
            true => self.elsewhere(&seen),
            false => Vec::new(),
        };
        let all = All {
            seen,
            passed: self.passed.clone(),
            elsewhere,
            pages: Vec::new(),
        };
        all.with_recorded(self.of, |number| {
            let window = handle(number);
            let area = system::seen(window).or(self.was).unwrap_or_default();
            self.sight.of(window, area)
        })
    }

    /// Whether a window is recorded alone that one does not see now, such as on another virtual desktop.
    fn is_away(&self) -> bool {
        matches!(self.of, Of::Window(number) if !is_shown(handle(number)))
    }

    /// Those of which Windows could show a small picture, although one does not see them now.
    fn elsewhere(&mut self, seen: &[Seen]) -> Vec<ShownWindow> {
        let is_seen = |it: u64| seen.iter().any(|seen| seen.window.number == it);
        let windows = system::app_windows_anywhere().into_iter();
        let windows = windows.filter(|it| !is_own(*it) && !is_seen(number(*it)));
        let sight = &mut self.sight;
        let all = windows.filter_map(|it| Some(sight.of(it, Area::default())?.window));
        all.collect()
    }

    /// The windows of openctrl that can be in the pictures.
    fn own_in_sight(&self) -> Vec<Veiled> {
        let own = self.own.leave_out_all();
        let recorded = self.recorded();
        let own = own
            .into_iter()
            .filter(|it| it.1 != Left::Out && is_shown(it.0));
        let own = own.filter_map(|(window, _)| {
            let area = system::seen(window).filter(|it| recorded.holds(*it))?;
            Some(Veiled {
                number: number(window),
                seen: vec![area],
            })
        });
        own.collect()
    }

    fn recorded(&self) -> Recorded {
        Recorded {
            of: self.of,
            area: self.between.area(),
            was: self.was,
            shows_others: self.between.shows_others(),
        }
    }

    /// Of every browser that could be in the pictures.
    fn pages(&mut self, all: &All, rules: &Rules) -> Result<Vec<Page>, Unreadable> {
        let recorded = self.recorded();
        let front = system::front_window().map(number);
        self.counts = match recorded.of {
            Of::Window(number) => Some(number),
            Of::Area(_) | Of::Screen => front,
        };
        let is_it = |it: &Seen| recorded.of == Of::Window(it.window.number);
        let counts = |it: &&Seen| !it.window.is_beside && (is_it(it) || recorded.holds(it.area));
        let seen = all.seen.iter().filter(counts);
        let seen = seen.map(|it| &it.window);
        let seen = seen.filter(|it| self.browsers.has(it.app.pid));
        let browser = |it: &ShownWindow| Browser {
            window: it.clone(),
            is_in_front: front == Some(it.number),
        };
        let browsers: Vec<Browser> = seen.map(browser).collect();
        let mut pages = self.pages.of(&browsers, rules)?;
        // Nobody can read those of a window that one does not see.
        let elsewhere = all.elsewhere.iter();
        let elsewhere = elsewhere.filter(|it| self.browsers.has(it.app.pid));
        pages.extend(elsewhere.map(|it| (it.number, Err(Unreadable))));
        Ok(pages)
    }
}
