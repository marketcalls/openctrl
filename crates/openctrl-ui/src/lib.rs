//! What a person sees of openctrl. So far on macOS and Windows.
#![cfg(any(target_os = "macos", target_os = "windows"))]

mod ai_form;
mod app;
mod bar;
mod bubble;
mod controls;
mod edit;
mod engine;
mod events;
mod hint;
mod home;
mod icon;
mod menu_bar;
mod note;
mod numbers;
mod overlay;
mod own;
mod panel;
mod parts;
mod photo;
#[cfg(all(test, target_os = "macos"))]
mod pictures;
mod place;
mod scene_view;
mod settings;
mod setup;
mod shortcut;
mod sketch;
mod text_input;
mod theme;
mod updates;
mod voice;

pub use app::run;
pub use engine::{Engine, Show, Suggestion};
pub use events::Events;
pub use hint::{Help, Hint, say};
pub use home::{
    AboutMicrophone, Agent, Choice, Commands, Connected, Connecting, Connects, Costs, Home,
    KnownAgent, KnownApp, Model, NotConnected, Permission, SavedTask, Service, ServiceAt,
    SpeechModel, SpeechNow, SpeechService, Understands,
};
pub use overlay::Options;
pub use photo::{Answer, Host, KeptStyle, LastPicture, PhotoWindow, open as open_picture};
pub use updates::{Job, NewVersion, Updater};
pub use voice::{Aim, Aside, Ears, Listening, Moment, Open};
