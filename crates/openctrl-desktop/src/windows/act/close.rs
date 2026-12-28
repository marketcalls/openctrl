//! Asks an app to close its windows, and notices if it asks back.

use super::super::desk::Desk;
use super::super::find::Found;
use super::super::habits::asks_anew;
use super::super::read::Reading;
use super::super::system;
use super::super::uia::{ABOVE_US, ANSWER};
use super::super::watch::listen;
use super::{BUSY, Done, SIGN};
use openctrl_core::screen::{Signal, Trouble};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{GetLastActivePopup, PostMessageW, WM_CLOSE};

/// What the task loop gets if the app asks something instead of closing.
const ASKS: &str = "asks";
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
                return Ok(Some(ASKS.into()));
            }
            if start.elapsed() > BUSY {
                // Switched off, so it waits for something, whatever that is.
                let waits = open.iter().all(|(it, _)| !system::is_enabled(**it));
                return match waits || asking > 0 {
                    true => Ok(Some(ASKS.into())),
                    false => Err(Trouble::Unclear),
                };
            }
            listen(Duration::from_millis(50));
        }
    }

    fn asks_inside(&mut self, window: HWND, before: Option<&Reading>) -> bool {
        let end = Instant::now() + ANSWER * 2;
        before.is_some_and(|before| {
            let now = self.windows.glimpse(&self.uia, window, end);
            now.is_some_and(|now| asks_anew(&before.nodes, &now.nodes))
        })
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
            return Err(Trouble::NotPermitted(ABOVE_US.into()));
        }
    }
    Ok(())
}

fn is_closed(window: HWND) -> bool {
    !system::exists(window) || !system::is_visible(window)
}

/// A classic question is a window of its own and switches off the one that it belongs to.
fn has_question(window: HWND) -> bool {
    // SAFETY: a window that is gone only gives an error.
    let last = unsafe { GetLastActivePopup(window) };
    !system::is_enabled(window) && last != window && system::is_visible(last)
}
