//! Keeps openctrl's own windows out of the way of its own mouse.
//!
//! Its bar stays in front of everything while a task runs, because Stop is on it. So it can lie over the very thing that has to
//! be clicked.

use super::system;
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW,
    WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

/// Both together let the mouse through to whatever is behind, also if that belongs to another app.
const LETS_THROUGH: isize = (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) as isize;

/// The windows of openctrl that lie over the place of a click. The mouse goes through them until this is dropped, and they stay
/// visible. Windows of other apps stay in the way.
#[must_use]
pub struct Aside(Vec<(HWND, isize)>);

impl Aside {
    /// `window` is the one that is meant, and `pixels` are the places in it.
    pub fn new(window: HWND, pixels: &[(i32, i32)]) -> Aside {
        if pixels.is_empty() {
            return Aside(Vec::new());
        }
        let above = system::windows().into_iter().take_while(|it| *it != window);
        let covers = |it: &HWND| {
            let area = system::outer(*it).unwrap_or_default();
            system::is_visible(*it) && pixels.iter().any(|it| area.holds(*it))
        };
        let own = above.filter(|it| system::is_own(system::app_of(*it)) && covers(it));
        Aside(own.filter_map(let_through).collect())
    }
}

/// The window that a click of openctrl at this pixel would reach.
pub fn at(window: HWND, pixel: (i32, i32)) -> Option<HWND> {
    let _aside = Aside::new(window, &[pixel]);
    system::at(pixel)
}

/// Gives back what has to be taken away again. Nothing if the mouse goes through it anyway.
fn let_through(window: HWND) -> Option<(HWND, isize)> {
    // SAFETY: a window of this process. One that is gone only gives an error.
    unsafe {
        let kind = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let missing = LETS_THROUGH & !kind;
        if missing == 0 {
            return None;
        }
        SetWindowLongPtrW(window, GWL_EXSTYLE, kind | missing);
        if missing & WS_EX_LAYERED.0 as isize != 0 {
            // Windows shows such a window only once it knows how much of it can be seen.
            let _ = SetLayeredWindowAttributes(window, COLORREF(0), u8::MAX, LWA_ALPHA);
        }
        Some((window, missing))
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        for (window, added) in &self.0 {
            // SAFETY: as above.
            unsafe {
                let kind = GetWindowLongPtrW(*window, GWL_EXSTYLE);
                SetWindowLongPtrW(*window, GWL_EXSTYLE, kind & !added);
            }
        }
    }
}
