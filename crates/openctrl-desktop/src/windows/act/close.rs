//! Asks an app to close its windows, and notices if it asks back.

use super::super::desk::Desk;
use super::super::find::Found;
use super::super::habits::asks_anew;
use super::super::names::is_made_of_a_website;
use super::super::read::Reading;
use super::super::system;
use super::super::uia::{ABOVE_US, ANSWER};
use super::super::watch::listen;
use super::{BUSY, Done, SIGN, bring};
use crate::closing::{ASKS, ASKS_BEHIND, ENDS, runs_inside, still_open};
use openctrl_core::screen::{Signal, Trouble};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

/// A question stays until somebody answers. What goes away sooner only said that something is being saved.
const STAYS: Duration = Duration::from_millis(500);

impl Desk {
    /// As a person does with the cross in the corner. The app can still ask what to do with unsaved work.
    pub fn close_app(&mut self, found: &Found, signal: &Signal) -> Done {
        let windows = &found.windows;
        if windows.is_empty() {
            return Err(Trouble::Gone);
        }
        let end = Instant::now() + ANSWER * 2;
        let before: Vec<_> = windows
            .iter()
            .map(|it| self.windows.glimpse(&self.uia, *it, end))
            // What was there and not read would count as new.
            .map(|it| it.filter(|it| !it.cut))
            .collect();
        ask_to_close(windows, signal)?;
        let start = Instant::now();
        let mut asks_since = None;
        loop {
            let open = windows.iter().zip(&before);
            let open: Vec<_> = open.filter(|(it, _)| !is_closed(**it)).collect();
            if open.is_empty() {
                return Ok(None);
            }
            // Most apps close at once, and being read keeps them from it.
            let may_read = start.elapsed() > SIGN / 2;
            let asking = open.iter().filter(|(window, before)| {
                has_question(**window) || may_read && self.asks_inside(**window, before.as_ref())
            });
            let asking = asking.count();
            asks_since = (asking == open.len()).then(|| asks_since.unwrap_or_else(Instant::now));
            if asks_since.is_some_and(|it| it.elapsed() > STAYS) {
                self.show_question(open.iter().map(|it| *it.0), signal)?;
                return Ok(Some(ASKS.into()));
            }
            if start.elapsed() > BUSY {
                // Switched off, so it waits for something, whatever that is.
                let waits = open.iter().all(|(it, _)| !system::is_enabled(**it));
                if !waits && asking == 0 {
                    let app = &found.target.app;
                    let browser = self.browser_around(found);
                    return Err(Trouble::Failed(still_open(app, browser.as_deref())));
                }
                self.show_question(open.iter().map(|it| *it.0), signal)?;
                return Ok(Some(ASKS.into()));
            }
            listen(Duration::from_millis(50));
        }
    }

    /// The system does it, and the app cannot save anything.
    pub fn end_app(&mut self, found: &Found, signal: &Signal) -> Done {
        let app = &found.target.app;
        // Its window belongs to the program that shows the other pages.
        if let Some(browser) = self.browser_around(found) {
            return Err(Trouble::Failed(runs_inside(&browser)));
        }
        // The frame around an app from the store belongs to a program that all of them share.
        let mut programs: Vec<_> = found.windows.iter().map(|it| system::app_of(*it)).collect();
        programs.retain(|it| self.windows.programs.running(*it).id == app.id);
        programs.sort_unstable();
        programs.dedup();
        if programs.is_empty() {
            return Err(Trouble::Gone);
        }
        signal.check()?;
        for program in &programs {
            system::end(*program)?;
        }
        let end = Instant::now() + ENDS;
        while !programs.iter().all(|it| system::is_gone(*it)) {
            if Instant::now() > end {
                return Err(Trouble::Unclear);
            }
            listen(Duration::from_millis(50));
        }
        Ok(None)
    }

    /// The name of the browser, if the app is made of a website and the browser shows something else as well.
    fn browser_around(&mut self, found: &Found) -> Option<String> {
        let (app, windows) = (&found.target.app, &found.windows);
        let is_website = |it: &HWND| is_made_of_a_website(&system::entry(*it), &app.id);
        if !windows.iter().any(is_website) {
            return None;
        }
        let programs: Vec<_> = windows.iter().map(|it| system::app_of(*it)).collect();
        let is_other = |it: &HWND| !windows.contains(it) && programs.contains(&system::app_of(*it));
        let open = system::shown(&mut self.windows.programs);
        let has_others = open.iter().any(|it| is_other(&it.window));
        has_others.then(|| self.windows.programs.running(app.pid).name)
    }

    fn asks_inside(&mut self, window: HWND, before: Option<&Reading>) -> bool {
        let end = Instant::now() + ANSWER * 2;
        before.is_some_and(|before| {
            let now = self.windows.glimpse(&self.uia, window, end);
            now.is_some_and(|now| asks_anew(&before.nodes, &now.nodes))
        })
    }

    /// Whoever answers says it to the window in front. It can be behind another one, minimized or on another virtual desktop, and
    /// Windows goes there with the window.
    fn show_question(
        &self,
        mut open: impl Iterator<Item = HWND> + Clone,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let front = self.front_window().ok();
        let is_front = |it: HWND| front == Some(it) || front == Some(system::asking(it));
        if open.clone().any(is_front) {
            return Ok(());
        }
        // Another window of the same app would only cover it.
        let asking = open.clone().find(|it| has_question(*it));
        let shown = asking.or_else(|| open.next()).map(|it| bring(it, signal));
        match shown {
            Some(Err(Trouble::LostFocus(_))) => Err(Trouble::Failed(ASKS_BEHIND.into())),
            Some(shown) => shown,
            None => Ok(()),
        }
    }
}

fn ask_to_close(windows: &[HWND], signal: &Signal) -> Result<(), Trouble> {
    for (sent, window) in windows.iter().enumerate() {
        if let Err(trouble) = signal.check() {
            let half_done = sent > 0 && trouble != Trouble::Stopped;
            return Err(if half_done { Trouble::Unclear } else { trouble });
        }
        // SAFETY: the message carries nothing.
        if let Err(error) = unsafe { PostMessageW(Some(*window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            && error.code() == E_ACCESSDENIED
        {
            return Err(Trouble::OutOfReach(ABOVE_US.into()));
        }
    }
    Ok(())
}

/// Windows keeps the frame of an app from the store for a while and only hides it. The person can also have gone to another
/// virtual desktop meanwhile, and there the window is still open.
fn is_closed(window: HWND) -> bool {
    let is_hidden = || system::is_cloaked(window) && !system::is_elsewhere(window);
    !system::exists(window) || !system::is_visible(window) || is_hidden()
}

fn has_question(window: HWND) -> bool {
    system::asking(window) != window
}
