//! The windows, each with a number that stays the same for as long as it exists.

use super::desk::{MOST_NODES, WAKING};
use super::kind::Part;
use super::known;
use super::names::{self, DIALOG, is_popup};
use super::page;
use super::pages::{self, Inside};
use super::read::{Limits, Reading, Roots, is_busy, read};
use super::system::{self, Programs};
use super::uia::{ANSWER, Element, Uia, flag};
use super::watch::listen;
use crate::seen::places::side;
use openctrl_core::screen::{Place, Unreadable, Window, WindowId};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{UIA_IsDialogPropertyId, UIA_WindowIsModalPropertyId};

/// For the addresses of all other windows together.
const OTHERS: Duration = Duration::from_millis(250);
/// For the page behind a question.
const BEHIND: Duration = Duration::from_millis(500);
/// Enough to come from a window to the page in it.
const WAY_TO_PAGE: usize = 300;
/// More menus are never open at the same time.
const MOST_MENUS: usize = 6;

/// Of what a browser shows. Nothing for what is no page.
type Address = Option<Result<String, Unreadable>>;

#[derive(Default)]
pub struct Windows {
    /// Windows gives the number of a closed window to a new one, but hardly one of the same thread.
    known: Vec<(HWND, (u32, u32), WindowId)>,
    last: u64,
    browsers: Option<Vec<String>>,
    /// The browsers behind others that have had the time to get their pages ready.
    asked: Vec<u32>,
    pub programs: Programs,
}

/// The window that waits for the answer to this one. It is switched off meanwhile.
fn behind(question: HWND) -> Option<HWND> {
    system::owner(question).filter(|it| system::is_visible(*it) && !system::is_enabled(*it))
}

/// A question stays with the window that waits for it, so that one goes where the person wants it.
pub fn that_moves(window: HWND) -> HWND {
    let all = std::iter::successors(Some(window), |it| behind(*it));
    all.take(MOST_MENUS).last().unwrap_or(window)
}

/// Of the one that this window is on, in pixels of all displays together.
fn whole_display(window: HWND) -> Option<Place> {
    let (all, _) = system::areas(system::display(window))?;
    Some(Place {
        x: all.left as f32,
        y: all.top as f32,
        width: all.width() as f32,
        height: all.height() as f32,
    })
}

impl Windows {
    fn id(&mut self, window: HWND) -> WindowId {
        let from = system::thread_and_process(window);
        let known = self.known.iter().find(|it| it.0 == window && it.1 == from);
        if let Some((.., id)) = known {
            return *id;
        }
        self.last += 1;
        let id = WindowId(self.last);
        self.known.retain(|it| it.0 != window);
        self.known.push((window, from, id));
        id
    }

    /// Nothing if it is closed.
    pub fn handle(&self, id: WindowId) -> Option<HWND> {
        let known = self.known.iter().find(|it| it.2 == id)?;
        let is_same = system::exists(known.0) && system::thread_and_process(known.0) == known.1;
        is_same.then_some(known.0)
    }

    /// Everything except the address, which takes longer. `root` is the same window for UI Automation, if it is known.
    pub fn describe(&mut self, window: HWND, root: Option<&Element>) -> Window {
        let owner = system::owner(window);
        let says = |property| {
            let value = root.and_then(|it| it.now(property).ok());
            value.as_ref().and_then(flag) == Some(true)
        };
        let dialog = behind(window).is_some()
            || system::class(window) == DIALOG
            || says(UIA_IsDialogPropertyId)
            || says(UIA_WindowIsModalPropertyId);
        let mut title = system::title(window);
        if title.is_empty() {
            // It belongs to another window, and that is what the person knows it by.
            title = owner.map(system::title).unwrap_or_default();
        }
        let minimized = system::is_minimized(window);
        // Windows puts such a window far outside of the screen.
        let seen = system::seen(window).filter(|_| !minimized);
        let place = seen.map(|it| system::scale(window).place(it));
        let app = self.programs.of(window);
        if known::is_run(window, &app.id) {
            title = "Run".into();
        }
        Window {
            id: self.id(window),
            app,
            title,
            dialog,
            minimized,
            place: place.unwrap_or_default(),
            away: None,
            address: None,
        }
    }

    /// The title of a window that is not in front, with the page of the settings that is open in it.
    pub fn title_from_outside(
        &self,
        uia: &Uia,
        window: HWND,
        about: &Window,
        end: Instant,
    ) -> String {
        if !known::is_settings(&about.app.id) {
            return about.title.clone();
        }
        let read = way_to_page(uia, window, end);
        read.map_or(about.title.clone(), |read| known::title(about, &read))
    }

    /// `read` is what this window shows.
    pub fn address(&mut self, uia: &Uia, window: HWND, read: &Reading) -> Address {
        if !self.is_browser(system::app_of(window)) {
            return page::address(&page::pages(&read.nodes), false);
        }
        let end = Instant::now() + BEHIND;
        Some(pages::of_window(inside(window, read), |it| {
            look_inside(uia, it, end)
        }))
    }

    pub fn is_browser(&mut self, pid: u32) -> bool {
        let browsers = self.browsers.get_or_insert_with(system::browsers);
        let program = system::program(pid).map(|it| names::program_id(&it));
        program.is_some_and(|it| browsers.contains(&it))
    }

    /// From now on the program that runs in this process is the only browser.
    #[cfg(test)]
    pub fn take_for_browser(&mut self, pid: u32) {
        self.browsers = system::program(pid).map(|it| vec![names::program_id(&it)]);
    }

    /// All others on this desktop, from the front to the back, and then the minimized ones. `only` is for tests, which must not
    /// read a person's windows.
    pub fn others(&mut self, uia: &Uia, front: HWND, only: Option<u32>) -> Vec<Window> {
        let end = Instant::now() + OTHERS;
        let mut found = Vec::new();
        let mut windows = system::app_windows();
        windows.sort_by_key(|it| system::is_minimized(*it));
        let here = whole_display(front);
        for window in windows {
            let pid = system::app_of(window);
            let is_ours = only.map_or(!system::is_own(pid), |only| only == pid);
            if window == front || !is_ours {
                continue;
            }
            let mut described = self.describe(window, None);
            if !described.minimized {
                let there = here.zip(whole_display(window));
                described.away = there.and_then(|(here, there)| side(here, there));
            }
            described.address = self.address_from_outside(uia, window, pid, end);
            found.push(((window, pid), described));
        }
        self.wake(uia, &mut found);
        found.into_iter().map(|(_, window)| window).collect()
    }

    /// Without its address the rules take a browser for something private and leave its window out.
    fn wake(&mut self, uia: &Uia, found: &mut [((HWND, u32), Window)]) {
        let is_new = |pid: &u32| !self.asked.contains(pid);
        let may_wake = |((_, pid), window): &&mut ((HWND, u32), Window)| {
            window.address.is_some() && !window.minimized && is_new(pid)
        };
        let asked = found.iter_mut().filter(may_wake);
        let (mut windows, mut open): (Vec<_>, Vec<_>) = asked
            .filter_map(|(which, window)| Some(((*which, window.address.clone()?), window)))
            .unzip();
        let end = Instant::now() + WAKING;
        let ask = |&(window, pid): &(HWND, u32)| {
            let answer = self.address_from_outside(uia, window, pid, Instant::now() + ANSWER);
            answer.unwrap_or(Err(Unreadable))
        };
        let wait = || listen(Duration::from_millis(100));
        pages::ask_again(&mut windows, ask, wait, || Instant::now() < end);
        for (((_, pid), address), window) in windows.into_iter().zip(&mut open) {
            window.address = Some(address);
            self.asked.push(pid);
        }
    }

    /// Whether the page in this window is still on its way.
    pub fn is_loading(&mut self, uia: &Uia, window: HWND, pid: u32) -> bool {
        if !self.is_browser(pid) {
            return false;
        }
        let read = way_to_page(uia, window, Instant::now() + ANSWER);
        let page = |read: &Reading| read.nodes.iter().position(|it| it.part == Part::Page);
        read.is_some_and(|read| page(&read).is_some_and(|it| is_busy(&read.elements[it])))
    }

    /// What can be seen of a window that need not be in front, with whatever opened beside it. Nothing if it does not answer.
    pub fn glimpse(&mut self, uia: &Uia, window: HWND, until: Instant) -> Option<Reading> {
        let root = uia.window(window).ok()?;
        let beside: Vec<_> = popups(window)
            .into_iter()
            .filter_map(|it| uia.window(it).ok())
            .collect();
        let limits = Limits {
            until,
            most: MOST_NODES,
            all: false,
            by_row: false,
        };
        let roots = Roots {
            first: &root,
            menus: &beside,
            focus: None,
            scale: system::scale(window),
            browser: self.is_browser(system::app_of(window)),
            terminal: false,
        };
        read(uia, &roots, &limits).ok()
    }

    pub fn address_from_outside(
        &mut self,
        uia: &Uia,
        window: HWND,
        pid: u32,
        end: Instant,
    ) -> Address {
        if !self.is_browser(pid) {
            return None;
        }
        let behind = |it| look_inside(uia, it, end);
        let first = behind(window);
        Some(first.map_or(Err(Unreadable), |it| pages::of_window(it, behind)))
    }
}

/// What this window of a browser shows, as far as its pages go.
fn inside(window: HWND, read: &Reading) -> Inside<HWND> {
    Inside {
        pages: page::pages(&read.nodes),
        // No browser puts a page into a classic dialog, and one with many files is hardly ever read completely.
        sure: read.complete || system::class(window) == DIALOG,
        owner: system::owner(window),
    }
}

fn look_inside(uia: &Uia, window: HWND, end: Instant) -> Option<Inside<HWND>> {
    way_to_page(uia, window, end).map(|read| inside(window, &read))
}

fn way_to_page(uia: &Uia, window: HWND, until: Instant) -> Option<Reading> {
    if Instant::now() >= until {
        // Even the first question takes a moment if the app hangs, and there can be many windows.
        return None;
    }
    let root = uia.window(window).ok()?;
    let limits = Limits {
        until,
        most: WAY_TO_PAGE,
        all: false,
        by_row: false,
    };
    let roots = Roots {
        first: &root,
        menus: &[],
        focus: None,
        scale: system::scale(window),
        browser: true,
        terminal: false,
    };
    read(uia, &roots, &limits).ok()
}

/// A menu of a menu of a window.
const MOST_OWNERS: usize = 5;

/// Whether this is the part of Windows that shows the web pages inside of other apps. A menu on such a page belongs to it and not to
/// the app. Any other program that opens a window for this one, such as the console of a tool, is no part of what the person sees.
fn shows_pages(program: &str) -> bool {
    program == "msedgewebview2.exe"
}

/// Menus and lists that opened beside this window and belong to the same app.
pub fn popups(window: HWND) -> Vec<HWND> {
    let (pid, (_, process)) = (system::app_of(window), system::thread_and_process(window));
    let above = system::windows().into_iter().take_while(|it| *it != window);
    let belongs = |it: &HWND| {
        let (_, other) = system::thread_and_process(*it);
        let owners = std::iter::successors(system::owner(*it), |it| system::owner(*it));
        let program = || names::program_id(&system::program(other).unwrap_or_default());
        [pid, process].contains(&other)
            || owners.take(MOST_OWNERS).any(|it| it == window) && shows_pages(&program())
    };
    let is_open = |it: &HWND| {
        let has_size = system::outer(*it).is_some_and(|it| it.width() > 1 && it.height() > 1);
        has_size && is_popup(&system::traits(*it))
    };
    let found = above.filter(belongs).filter(is_open);
    found.take(MOST_MENUS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_keeps_its_number() {
        let mut windows = Windows::default();
        let on_screen = system::windows();
        let [a, b, ..] = on_screen[..] else {
            return; // a computer without a screen
        };
        let first = windows.id(a);
        assert_ne!(first, windows.id(b));
        assert_eq!(first, windows.id(a));
        assert_eq!(windows.handle(WindowId(99)), None);
    }
}
