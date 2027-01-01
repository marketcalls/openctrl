//! Keeps openctrl's own windows out of the pictures. Windows can do that only for the windows of the program that asks, so it does
//! not help with any other app.

use super::subject::handle;
use super::system::stamp;
use crate::windows::system;
use crate::windows::taking::number;
use std::collections::HashMap;
use std::process;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};

/// So long a picture can be on its way that still shows a window.
const LINGERS: Duration = Duration::from_millis(300);

/// Whether a window is in the pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Out,
    /// It is out since a moment ago, so some pictures can still show it.
    OutLately,
    /// Windows does not do it, so it has to be painted over.
    In,
}

/// Those that openctrl took out for this recording, and when, by the clock of the system. Afterwards they can be seen again, such as
/// by somebody who looks at the screen from afar.
#[derive(Default)]
pub struct Own(Mutex<HashMap<u64, Duration>>);

impl Own {
    fn taken(&self) -> MutexGuard<'_, HashMap<u64, Duration>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn leave_out_all(&self) -> Vec<(HWND, Left)> {
        let own = system::windows().into_iter().filter(|it| is_own(*it));
        own.map(|it| (it, self.leave_out(it))).collect()
    }

    /// A hidden window is in no picture, and it is asked again as soon as it appears. By then the bar has said whether others may see it
    /// on a shared screen. If it were taken out before, nobody could tell the two apart, and the end of the recording would show it to
    /// everybody.
    pub fn leave_out(&self, window: HWND) -> Left {
        if !system::is_visible(window) {
            return Left::Out;
        }
        let (number, now) = (number(window), stamp());
        let mut affinity = 0;
        // SAFETY: `affinity` is a valid place for the answer. A window that is gone only gives an error.
        let known = unsafe { GetWindowDisplayAffinity(window, &mut affinity) }.is_ok();
        let mut taken = self.taken();
        if known && affinity == WDA_EXCLUDEFROMCAPTURE.0 {
            let since = taken.get(&number);
            return match since.is_some_and(|it| now.saturating_sub(*it) < LINGERS) {
                true => Left::OutLately,
                false => Left::Out,
            };
        }
        // SAFETY: the window belongs to this process. As above.
        if unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) }.is_err() {
            return Left::In;
        }
        taken.insert(number, now);
        Left::OutLately
    }
}

/// Of this process, also if it is the frame around something else.
pub fn is_own(window: HWND) -> bool {
    system::thread_and_process(window).1 == process::id()
}

impl Drop for Own {
    fn drop(&mut self) {
        let taken = self.taken();
        for window in taken.keys().map(|it| handle(*it)).filter(|it| is_own(*it)) {
            // SAFETY: a window that is gone by now only gives an error.
            let _ = unsafe { SetWindowDisplayAffinity(window, WDA_NONE) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SW_SHOWNOACTIVATE, ShowWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    use windows::core::w;

    fn a_hidden_window() -> HWND {
        let (kind, title) = (w!("STATIC"), w!("openctrl test"));
        let (none, style) = (WINDOW_EX_STYLE(0), WS_POPUP);
        // SAFETY: the window belongs to this thread, and whoever asked for it takes it away.
        let window = unsafe {
            CreateWindowExW(
                none, kind, title, style, 0, 0, 200, 100, None, None, None, None,
            )
        };
        window.unwrap()
    }

    fn is_hidden_from_others(window: HWND) -> bool {
        let mut affinity = u32::MAX;
        // SAFETY: a valid place for the answer.
        unsafe { GetWindowDisplayAffinity(window, &mut affinity) }.unwrap();
        affinity == WDA_EXCLUDEFROMCAPTURE.0
    }

    /// The setting says so, and the bar opens while something is recorded.
    #[test]
    fn what_others_may_not_see_stays_hidden_from_them_after_a_recording() {
        for hides in [true, false] {
            let (own, window) = (Own::default(), a_hidden_window());
            assert!(own.leave_out(window) == Left::Out && !is_hidden_from_others(window));
            // SAFETY: the window belongs to this thread.
            unsafe {
                if hides {
                    SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE).unwrap();
                }
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE); // it says whether it was shown before
            }
            let left = own.leave_out(window);
            assert_eq!(left, if hides { Left::Out } else { Left::OutLately });
            assert!(is_hidden_from_others(window), "it is not in the video");
            drop(own);
            assert_eq!(is_hidden_from_others(window), hides);
            // SAFETY: as above.
            unsafe { DestroyWindow(window) }.unwrap();
        }
    }
}
