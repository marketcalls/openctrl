//! What openctrl decides, without any system, network or UI.

pub mod action;
mod address;
pub mod agent;
pub mod ai;
pub mod album;
pub mod answer;
mod boxes;
pub mod clock;
mod command;
pub mod decisions;
pub mod dictation;
pub mod drawing;
pub mod early;
pub mod echo;
pub mod editor;
pub mod escape;
mod everyday;
pub mod film;
pub mod folder;
pub mod hands;
pub mod hearing;
pub mod hold;
pub mod indian;
pub mod insert;
mod itself;
pub mod learned;
pub mod leftover;
pub mod local;
mod mode;
pub mod moment;
pub mod name;
mod own_window;
#[cfg(test)]
mod pages;
pub mod passage;
mod pixels;
pub mod preset;
pub mod privacy;
pub mod private_file;
pub mod projects;
pub mod safety;
mod scene;
pub mod screen;
pub mod sentence;
pub mod settings;
pub mod short;
pub mod sketch;
pub mod slides;
pub mod spoken;
pub mod steps;
mod sum;
pub mod taking;
pub mod task;
pub mod touch;
mod wish;

pub use address::{Address, Refused};
pub use command::{
    App, Meaning, asks_for_the_browser, bare, is_the_browser, meant, suggest, understand,
};
pub use itself::{
    AboutDeciding, AboutMode, Chosen, Itself, Source, about_deciding, about_itself, about_mode,
    can_only_be_about_deciding, can_only_be_about_mode, chosen, is_about_how_it_works,
    speaks_of_a_mode,
};
pub use mode::Mode;
pub use scene::{
    Action, Choice, Fix, ForStudio, It, Part, Progress, Scene, State, Step, Way, Weight,
};
pub use sum::Sum;
pub use wish::Wish;
