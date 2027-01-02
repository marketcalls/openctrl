//! What a person sees of openctrl. So far on macOS and Windows.
#![cfg(any(target_os = "macos", target_os = "windows"))]

mod ai_form;
mod app;
mod bar;
mod bubble;
mod controls;
mod day;
mod edit;
mod editors;
mod engine;
mod events;
mod film;
mod hint;
mod home;
mod icon;
mod menu_bar;
mod note;
mod numbers;
mod on_its_way;
mod overlay;
mod own;
mod panel;
mod parts;
mod photo;
#[cfg(all(test, target_os = "macos"))]
mod pictures;
mod place;
mod quit;
mod scene_view;
mod settings;
mod setup;
mod shortcut;
mod sketch;
mod spoken;
#[cfg(feature = "test-support")]
mod stage;
mod studio;
mod text_input;
mod theme;
mod thumb;
mod updates;
mod voice;
mod window_bar;

pub use app::{Parts, run};
pub use bar::asks_for_settings;
pub use engine::{AboutVideo, AskedOfEditor, AskedOfFilm, Engine, Show, Suggestion};
pub use events::Events;
pub use film::{Files, Frame, Player, Strip, StripNow, ToCut};
pub use hint::{Help, Hint, say};
pub use home::{
    AboutMicrophone, Agent, Choice, Commands, Connected, Connecting, Connects, Costs, DecisionKeys,
    Home, KnownAgent, KnownApp, Model, NotConnected, Permission, SavedTask, Service, ServiceAt,
    SpeechModel, SpeechNow, SpeechService, Understands,
};
pub use overlay::Options;
pub use panel::takes_part_with;
pub use photo::{
    Another, Answer, Brought, Host, KeptStyle, LastPicture, PhotoWindow, open as open_picture,
};
#[cfg(feature = "test-support")]
pub use stage::{Question, Stage};
pub use studio::{
    Back, Became, Card, Counts, Deletion, Films, Finished, Left, Made, May, NEWER_STYLES, Pictures,
    RunningFilm, SaveAs, SaveFilm, Saving, There, Told, Unfinished,
};
pub use updates::{Job, NewVersion, Updater};
pub use voice::{
    Aim, Aside, Asks, AtWork, Ears, Listening, Moment, NoService, NotDone, Open, Spoke, Unheard,
};
