//! Opens apps and pages, and makes sure that the person sees them.
//!
//! Windows says that something is open as soon as its program runs. Its window comes later, and Windows may keep it behind the
//! others, so that only its button in the task bar blinks. Whoever goes on then works in the wrong window.

use super::act::bring;
use super::apps;
use super::names::{is_app_window, program_id};
use super::post::take_part;
use super::same::runs_others;
use super::system::{self, Programs, app_of, front_window};
use super::watch::listen;
use openctrl_core::Address;
use openctrl_core::screen::{Signal, Trouble};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;

/// An app that starts for the first time is slow.
const START: Duration = Duration::from_secs(20);
/// Some apps start without a window.
const FIRST_WINDOW: Duration = Duration::from_secs(8);
/// How long something may take to come to the front by itself. Another window of the same app may be the right one.
const BY_ITSELF: Duration = Duration::from_millis(800);

/// Puts the window in front that the app has already, or else starts the app. `id` is the one of `names`.
///
/// Not every window of a program is the right one: the entry may open one folder, or the program only runs others.
pub fn app(programs: &mut Programs, path: &Path, id: &str, signal: &Signal) -> Result<(), Trouble> {
    let before = Before::new();
    let any = !runs_others(id) && apps::is_whole(path);
    let mut open = before.windows.iter().filter(|_| any);
    if let Some(window) = open.find(|it| is_of(programs, **it, id)) {
        return bring(*window, signal);
    }
    signal.check()?;
    take_part();
    let (send, answer) = channel();
    apps::start(path, move |outcome| drop(send.send(outcome)));
    opened(&answer, signal)?;
    before.comes_up(programs, id, any, signal)
}

/// `browser` is the id of the one that the person chose.
pub fn page(
    programs: &mut Programs,
    address: &Address,
    browser: &str,
    signal: &Signal,
) -> Result<(), Trouble> {
    let before = Before::new();
    signal.check()?;
    take_part();
    let (send, answer) = channel();
    apps::load(address, move |outcome| drop(send.send(outcome)));
    opened(&answer, signal)?;
    before.comes_up(programs, browser, true, signal)
}

fn is_of(programs: &mut Programs, window: HWND, id: &str) -> bool {
    // Windows names the browser that the person chose by its file, also if it is an app from the store.
    let file = || system::program(app_of(window)).is_some_and(|it| program_id(&it) == id);
    !id.is_empty() && (programs.shows(window, id) || file())
}

/// What was open before something else opens.
struct Before {
    windows: Vec<HWND>,
    /// Where the person was. Nothing if that was openctrl, which can go away in the meantime.
    front: Option<HWND>,
}

impl Before {
    fn new() -> Before {
        Before {
            windows: system::app_windows(),
            front: front_window().filter(|it| !system::is_own(app_of(*it))),
        }
    }

    fn has_changed(&self, front: HWND) -> bool {
        match self.front {
            Some(before) => front != before,
            None => !self.windows.contains(&front),
        }
    }

    /// Waits until the window is in front, and brings it there if it stays behind. `any` window of the program can be the one.
    fn comes_up(
        self,
        programs: &mut Programs,
        id: &str,
        any: bool,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let start = Instant::now();
        while start.elapsed() < FIRST_WINDOW {
            signal.check()?;
            let is_theirs = |it: &HWND| !system::is_own(app_of(*it));
            let front = front_window().filter(|it| is_app_window(&system::traits(*it)));
            let is_late = start.elapsed() > BY_ITSELF;
            // Some programs only hand over to another one, which then comes to the front.
            if let Some(front) = front.filter(is_theirs)
                && (self.has_changed(front) || (any || is_late) && is_of(programs, front, id))
            {
                return Ok(());
            }
            let mut windows = system::app_windows().into_iter();
            let window = windows.find(|it| {
                (any && is_late || !self.windows.contains(it)) && is_of(programs, *it, id)
            });
            if let Some(window) = window {
                return bring(window, signal);
            }
            listen(Duration::from_millis(50));
        }
        Ok(())
    }
}

fn opened(answer: &Receiver<apps::Outcome>, signal: &Signal) -> Result<(), Trouble> {
    let end = Instant::now() + START;
    loop {
        match answer.try_recv() {
            Ok(outcome) => return outcome.map_err(Trouble::Failed),
            Err(_) if Instant::now() > end => return Err(Trouble::Unclear),
            Err(_) => listen(Duration::from_millis(30)),
        }
        // It cannot be called back, but whoever pressed Stop must not have to wait for it.
        if signal.check() == Err(Trouble::Stopped) {
            return Err(Trouble::Stopped);
        }
    }
}

/// Why something is not in front, for a person who is told that it did not open.
pub fn reason(trouble: Trouble) -> String {
    match trouble {
        Trouble::Failed(why) => why,
        Trouble::Unclear => "Windows did not say in time whether it opened.".into(),
        _ => "Windows keeps it behind another window. Its button in the task bar brings it up."
            .into(),
    }
}
