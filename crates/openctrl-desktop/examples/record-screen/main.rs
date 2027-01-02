//! Records the whole screen with the sound of the computer, says every minute what that takes, and looks whether a window of openctrl
//! itself is in the video. Such a window is there all the time, in a color that hardly anything else has. What it recorded is deleted.
//!
//! cargo run --release -p openctrl-desktop --example record-screen [MINUTES]
//!
//! Whatever is on the screen is in that video as long as it exists, so close what nobody may see. On a Mac, the test app can cover it:
//! `openctrl-test-app --stage --everywhere`.

// Linux has no part for videos yet.
#![cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(unused))]

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod recorded;
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[path = "../play-video/used.rs"]
#[expect(dead_code, reason = "the other trial also asks about one thread")]
mod used;

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() {
    let minutes = std::env::args().nth(1).and_then(|it| it.parse().ok());
    recorded::beside_a_window(minutes.unwrap_or(1).clamp(1, 60));
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {}
