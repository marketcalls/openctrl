//! Looks at the windows ten times a second while it records. The list of the system is there at once. What takes longer, the
//! addresses of pages, is asked by a thread of its own, and another one notices windows that come and go between two looks.

use super::hidden::{All, must_go};
use crate::film::Trouble;
use crate::film::pages::{Browser, Page, Pages};
use crate::film::source::{Lookout, Subject};
use crate::mac::system::{self, Listed};
use crate::mac::taking::shown;
use crate::mac::window::Windows;
use objc2::rc::autoreleasepool;
use openctrl_core::film::Kept;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Place, Running};
use openctrl_core::taking::{Of, Shown, ShownWindow};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};
use std::{process, thread};

/// Windows that nobody sees are looked at less often, because there are hundreds of them. They only matter before they are shown.
const EVERYWHERE: Duration = Duration::from_secs(1);
/// A window that is open for less time than this is missed.
const BETWEEN: Duration = Duration::from_millis(25);
/// No computer opens so many in a tenth of a second.
const MOST_PASSED: usize = 500;

pub(super) fn open(subject: &Subject) -> Result<Box<dyn Lookout>, Trouble> {
    Ok(Box::new(Looks {
        of: subject.of,
        place: subject.place,
        apps: Apps::default(),
        pages: Pages::open(addresses)?,
        counts: None,
        passing: Passing::open()?,
        everywhere: Vec::new(),
        next: None,
    }))
}

/// Reads the addresses of pages.
fn addresses() -> Option<impl FnMut(&[ShownWindow], Instant) -> Vec<Page>> {
    let mut windows = Windows::default();
    Some(move |of: &[ShownWindow], until| autoreleasepool(|_| windows.addresses(of, until)))
}

struct Looks {
    of: Of,
    place: Place,
    apps: Apps,
    pages: Pages,
    /// The window whose page the person sees: the one that is recorded alone, or the one in front.
    counts: Option<u64>,
    passing: Passing,
    /// From the last time that somebody asked for all of them, and when it is time again.
    everywhere: Vec<Listed>,
    next: Option<Instant>,
}

impl Lookout for Looks {
    fn look(&mut self, rules: &Rules) -> Result<Vec<Kept>, Trouble> {
        autoreleasepool(|_| {
            let listed = system::windows_with_titles();
            // There is always something, such as the desktop.
            if listed.is_empty() {
                return Err(nobody_knows());
            }
            let all = self.all(listed, rules)?;
            Ok(must_go(rules, self.of, self.place, all))
        })
    }

    fn misses_a_page(&self) -> bool {
        self.counts.is_some_and(|it| self.pages.misses(it))
    }
}

fn nobody_knows() -> Trouble {
    Trouble::Failed("macOS does not say which windows are open".into())
}

impl Looks {
    fn all(&mut self, listed: Vec<(Listed, String)>, rules: &Rules) -> Result<All, Trouble> {
        let now: HashSet<u64> = listed.iter().map(|it| it.0.number.into()).collect();
        let mut passed = self.passing.take();
        let (own, others): (Vec<_>, Vec<_>) =
            listed.into_iter().partition(|it| it.0.pid == process::id());
        let others = shown(others, |pid| self.apps.of(pid));
        let front = others.windows.iter().find(|it| !it.is_beside);
        let front = front.map(|it| it.number);
        for (all, more) in [
            (&mut passed.windows, others.windows),
            (&mut passed.around, others.around),
        ] {
            all.retain(|it| !now.contains(&it.number));
            all.extend(more);
        }
        let own = own.iter().map(|it| (it.0.number.into(), it.0.place));
        let all = All {
            own: own.collect(),
            others: self.others(&now),
            pages: Vec::new(),
            shown: passed.windows,
            around: passed.around,
        };
        let mut all = all.with_recorded(self.of);
        all.pages = self.pages(&all.shown, front, rules)?;
        Ok(all)
    }

    fn others(&mut self, now: &HashSet<u64>) -> Vec<(u64, Running)> {
        if self.next.is_none_or(|next| next <= Instant::now()) {
            self.everywhere = system::windows_everywhere();
            self.next = Some(Instant::now() + EVERYWHERE);
        }
        let others = self.everywhere.iter();
        let others = others.filter(|it| it.pid != process::id());
        let others = others.filter(|it| !now.contains(&it.number.into()));
        others
            .map(|it| (it.number.into(), self.apps.of(it.pid)))
            .collect()
    }

    /// Of a window that is recorded alone only its own page counts.
    fn pages(
        &mut self,
        shown: &[ShownWindow],
        front: Option<u64>,
        rules: &Rules,
    ) -> Result<Vec<Page>, Trouble> {
        self.counts = match self.of {
            Of::Window(number) => Some(number),
            Of::Area(_) | Of::Screen => front,
        };
        let counts = |it: &&ShownWindow| match self.of {
            Of::Window(number) => it.number == number,
            Of::Area(_) | Of::Screen => true,
        };
        let windows = shown.iter().filter(counts).filter(|it| !it.is_beside);
        let windows = windows.filter(|it| self.apps.is_browser(it.app.pid));
        let browser = |it: &ShownWindow| Browser {
            window: it.clone(),
            is_in_front: front == Some(it.number),
        };
        let browsers: Vec<Browser> = windows.map(browser).collect();
        self.pages.of(&browsers, rules).map_err(|_| nobody_knows())
    }
}

/// Which app a process belongs to. To find out takes too long for every window of every look.
#[derive(Default)]
struct Apps {
    /// With the start of the process, because its number is used again.
    known: HashMap<u32, (Option<u64>, Running)>,
    browsers: Option<Vec<PathBuf>>,
    are_browsers: HashMap<u32, (Option<u64>, bool)>,
}

impl Apps {
    fn of(&mut self, pid: u32) -> Running {
        let started = system::started(pid);
        if let Some((_, app)) = self.known.get(&pid).filter(|it| it.0 == started) {
            return app.clone();
        }
        let app = system::running(pid);
        self.known.insert(pid, (started, app.clone()));
        app
    }

    fn is_browser(&mut self, pid: u32) -> bool {
        let started = system::started(pid);
        if let Some((_, is_one)) = self.are_browsers.get(&pid).filter(|it| it.0 == started) {
            return *is_one;
        }
        let browsers = self.browsers.get_or_insert_with(system::browsers);
        let is_one = system::is_one_of(pid, browsers);
        self.are_browsers.insert(pid, (started, is_one));
        is_one
    }
}

/// Windows that came and went between two looks, such as a question that is answered at once.
struct Passing {
    new: Arc<Mutex<Shown>>,
}

impl Passing {
    fn open() -> Result<Passing, Trouble> {
        let new = Arc::new(Mutex::default());
        let weak = Arc::downgrade(&new);
        begin("recording new windows", move || notice(&weak))?;
        Ok(Passing { new })
    }

    /// Everything that is new since the last time, also if it is still there.
    fn take(&self) -> Shown {
        std::mem::take(&mut *self.new.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Until nobody wants to know it any more.
fn notice(new: &Weak<Mutex<Shown>>) {
    let mut apps = Apps::default();
    let mut known: HashSet<u32> = system::window_numbers().into_iter().collect();
    loop {
        thread::sleep(BETWEEN);
        let Some(new) = new.upgrade() else {
            return;
        };
        autoreleasepool(|_| {
            let now: HashSet<u32> = system::window_numbers().into_iter().collect();
            let opened: Vec<u32> = now.difference(&known).copied().collect();
            known = now;
            if opened.is_empty() {
                return;
            }
            let opened = system::windows_with(&opened).into_iter();
            let opened = opened.filter(|(it, _)| it.pid != process::id());
            let opened = shown(opened, |pid| apps.of(pid));
            let new = &mut *new.lock().unwrap_or_else(PoisonError::into_inner);
            for (all, more) in [
                (&mut new.windows, opened.windows),
                (&mut new.around, opened.around),
            ] {
                let room = MOST_PASSED.saturating_sub(all.len());
                all.extend(more.into_iter().take(room));
            }
        });
    }
}

pub(super) fn begin(name: &str, work: impl FnOnce() + Send + 'static) -> Result<(), Trouble> {
    let thread = thread::Builder::new().name(name.into()).spawn(work);
    thread
        .map(drop)
        .map_err(|why| Trouble::Failed(why.to_string()))
}
