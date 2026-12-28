//! What a person sees of openctrl. So far on macOS and Windows.
#![cfg(any(target_os = "macos", target_os = "windows"))]

mod app;
mod bar;
mod controls;
mod edit;
mod engine;
mod events;
mod home;
mod icon;
mod menu_bar;
mod overlay;
mod panel;
mod parts;
#[cfg(all(test, target_os = "macos"))]
mod pictures;
mod place;
mod scene_view;
mod settings;
mod shortcut;
mod text_input;
mod theme;
mod updates;

pub use app::run;
pub use engine::{Engine, Show, Suggestion};
pub use home::{Home, KnownApp, Permission};
pub use overlay::Options;
pub use updates::{Job, NewVersion, Updater};
