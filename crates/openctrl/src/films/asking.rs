//! Lets the system ask the person for what a recording needs. It asks only once. After that the switch is in its settings, and this opens
//! the page with it.

use openctrl_core::film::Source;
use openctrl_desktop::apps;
use openctrl_desktop::film::{self, May};
use openctrl_desktop::microphone::{self, Permission};
use std::thread;

const CAMERA: &str = if cfg!(target_os = "macos") {
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera"
} else {
    "ms-settings:privacy-webcam"
};

/// Returns at once, because finding out about the devices takes a moment.
pub fn ask_for(source: Source, answered: Box<dyn Fn() + Send>) {
    let ask = move || match source {
        Source::Voice => ask_for_voice(answered),
        Source::Camera => ask_for_camera(answered),
        // Both systems give the sound of the computer and the pointer with the screen.
        Source::Screen | Source::Computer | Source::Pointer => {
            ask_for_screen();
            answered();
        }
    };
    // If the system has no thread left, the person presses the button again.
    let _ = thread::Builder::new().spawn(ask);
}

fn ask_for_voice(answered: Box<dyn Fn() + Send>) {
    // Windows has no question to show.
    if cfg!(target_os = "macos") && microphone::permission() == Permission::NotAsked {
        return microphone::ask(move |_| answered());
    }
    apps::open_settings(microphone::SETTINGS);
    answered();
}

fn ask_for_camera(answered: Box<dyn Fn() + Send>) {
    if film::what_is_there().camera == May::AsksFirst {
        return film::ask_for_the_camera(move |_| answered());
    }
    apps::open_settings(CAMERA);
    answered();
}

#[cfg(target_os = "macos")]
fn ask_for_screen() {
    use openctrl_desktop::permissions::Permission::{self as All, RecordScreen};
    if let Some(screen) = All::ALL.iter().position(|it| *it == RecordScreen) {
        crate::permissions::lead_to(screen);
    }
}

/// Windows lets every app see the screen.
#[cfg(not(target_os = "macos"))]
fn ask_for_screen() {}
