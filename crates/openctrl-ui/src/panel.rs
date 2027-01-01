//! What GPUI cannot do with a window: show and hide it, take the keyboard and give it back, and place it anywhere.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
mod windows;

// A Mac moves the bar with the mouse by itself, so nobody asks there where the pointer was a moment ago.
#[cfg(target_os = "macos")]
pub use mac::{
    Panel, chosen_accent, front, is_pressed, numbered_displays, pointer, pointer as pointer_then,
    scrolls, touches,
};
#[cfg(target_os = "windows")]
pub use windows::{
    Panel, chosen_accent, front, is_pressed, numbered_displays, pointer, pointer_then, scrolls,
    touches,
};

use crate::place::Display;
use gpui::{Bounds, Pixels};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The first display first.
pub fn displays() -> Vec<Display> {
    let numbered = numbered_displays().into_iter();
    numbered.map(|(_, display)| display).collect()
}

/// The window that the person works in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    pub window: u64,
    /// In units of the system.
    pub place: Bounds<Pixels>,
}

/// Whether this system can keep a window out of the screen that a person shares. On a Mac, only some apps respect the wish.
pub const CAN_HIDE_FROM_OTHERS: bool = cfg!(windows);

static HIDES: AtomicBool = AtomicBool::new(true);

/// It counts for every window that is shown from now on.
pub fn hide_from_others(hide: bool) {
    HIDES.store(hide, Ordering::Relaxed);
}

#[cfg_attr(not(target_os = "windows"), expect(dead_code, reason = "see above"))]
fn hides_from_others() -> bool {
    HIDES.load(Ordering::Relaxed)
}

static TAKES_PART: OnceLock<fn()> = OnceLock::new();

/// Windows gives the keyboard only to the app that got the last key or click, and whoever speaks presses none. This makes openctrl that
/// app, with an input that does nothing and that its own watchers know. Say it once, at the start.
pub fn takes_part_with(does: fn()) {
    let _ = TAKES_PART.set(does); // the first one stays
}

#[cfg_attr(
    not(target_os = "windows"),
    expect(dead_code, reason = "a Mac does not need it")
)]
fn takes_part() {
    if let Some(does) = TAKES_PART.get() {
        does();
    }
}
