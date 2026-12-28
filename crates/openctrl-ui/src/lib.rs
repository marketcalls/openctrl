//! What a person sees of openctrl. So far on macOS and Windows.
#![cfg(any(target_os = "macos", target_os = "windows"))]

mod bar;
mod edit;
mod engine;
mod events;
mod icon;
mod menu_bar;
mod overlay;
mod panel;
mod parts;
#[cfg(all(test, target_os = "macos"))]
mod pictures;
mod place;
mod scene_view;
mod shortcut;
mod text_input;
mod theme;

pub use engine::{Engine, Show, Suggestion};
pub use overlay::{Options, run};
