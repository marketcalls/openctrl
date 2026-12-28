//! What a person sees of openctrl. So far a plain test window, on macOS only.
#![cfg(target_os = "macos")]

mod command_window;
mod events;
mod line_input;
mod overlay;
mod panel;
mod place;
mod shortcut;

pub use overlay::{HideBy, Options, run};
