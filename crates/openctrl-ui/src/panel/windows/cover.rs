//! A window over everything on a display, on which a person draws.

use super::{BAR, BEFORE, Panel};
use gpui::{Bounds, Pixels};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow,
};

/// The window that had the keyboard before the cover. [`BEFORE`] may be the cover itself, once the bar has taken the keyboard from
/// it.
static UNDER: AtomicIsize = AtomicIsize::new(0);

impl Panel {
    /// Shows it over the task bar. Call it once, and not [`Panel::prepare`].
    pub fn cover(&self, at: Bounds<Pixels>) {
        let front = front().0.0 as isize;
        let under = match front == BAR.load(Ordering::Relaxed) {
            true => BEFORE.load(Ordering::Relaxed), // the bar took it from the app
            false => front,
        };
        UNDER.store(under, Ordering::Relaxed);
        self.prepare();
        self.show(at, false);
    }

    /// That brings it in front of the bar, too. So the bar needs [`Panel::stays_above_cover`] afterwards.
    pub fn cover_takes_keyboard(&self) {
        let (front, is_ours) = front();
        if !is_ours {
            UNDER.store(front.0 as isize, Ordering::Relaxed);
        }
        self.take_keyboard();
        if !self.has_keyboard() {
            crate::panel::takes_part();
            self.take_keyboard();
        }
    }

    fn has_keyboard(&self) -> bool {
        front().0 == self.0
    }

    /// For the bar, whether it can be seen or not.
    pub fn stays_above_cover(&self) {
        let only_the_order = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: our own window. If it fails, the bar lies below, and everything can still be said.
        let _ = unsafe { SetWindowPos(self.0, Some(HWND_TOPMOST), 0, 0, 0, 0, only_the_order) };
    }

    /// The app that had the keyboard before has it again.
    pub fn uncover(&self) {
        let (this, under) = (self.0.0 as isize, UNDER.load(Ordering::Relaxed));
        // The bar gives the keyboard to the app then, and not to a window that is gone.
        let _ = BEFORE.compare_exchange(this, under, Ordering::Relaxed, Ordering::Relaxed);
        if self.has_keyboard() {
            BEFORE.store(under, Ordering::Relaxed);
            self.hide();
        } else {
            // SAFETY: our own window.
            let _ = unsafe { ShowWindow(self.0, SW_HIDE) };
        }
    }
}

/// The window with the keyboard, and whether it is one of openctrl.
fn front() -> (HWND, bool) {
    let mut process = 0;
    // SAFETY: only asks which window has the keyboard and whose it is, and writes into `process`.
    let front = unsafe {
        let front = GetForegroundWindow();
        GetWindowThreadProcessId(front, Some(&mut process));
        front
    };
    (front, process == std::process::id())
}
