//! What GPUI cannot do with a window: show and hide it, take the keyboard and give it back, and place it anywhere.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use mac::{Panel, chosen_accent, displays, pointer, scrolls, touches};
#[cfg(target_os = "windows")]
pub use windows::{Panel, chosen_accent, displays, pointer, scrolls, touches};
