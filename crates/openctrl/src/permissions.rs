//! `openctrl --permissions`: what a person has to allow, and whether it really works.

use crate::ending;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};
use openctrl_desktop::permissions::{Permission, ask, can_control, granted, wait};
use openctrl_desktop::stop::{StopProof, StopWatch};
use std::fmt;
use std::time::Duration;

const PROOF_LIMIT: Duration = Duration::from_millis(500);

#[derive(PartialEq, Eq)]
struct State {
    /// In the order of [`Permission::ALL`].
    granted: [bool; 3],
    /// Nothing if the system does not even let openctrl try.
    stop: Option<StopProof>,
    controls_front_app: bool,
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (permission, granted) in Permission::ALL.into_iter().zip(self.granted) {
            let mark = if granted { "[yes]" } else { "[no] " };
            writeln!(f, "{mark} {}", reason(permission))?;
        }
        writeln!(f, "Stop: {}", stop_text(self.stop))?;
        let can = if self.controls_front_app {
            "can"
        } else {
            "cannot"
        };
        write!(f, "The app in front: {can} be controlled.")
    }
}

fn reason(permission: Permission) -> &'static str {
    match permission {
        Permission::ControlApps => {
            "Control other apps, so that openctrl can press buttons and type for you."
        }
        Permission::WatchInput => {
            "Notice the keyboard and mouse, so that pressing Esc twice always stops it."
        }
        Permission::RecordScreen => {
            "Record the screen, so that the AI you chose can see what you ask about."
        }
    }
}

fn stop_text(stop: Option<StopProof>) -> &'static str {
    match stop {
        Some(StopProof::Works) => "openctrl can see the stop keys.",
        Some(StopProof::NoEvents) => "does not work. macOS passes no keys on.",
        Some(StopProof::SecureInput) => "waits, because a password is being typed somewhere.",
        None => "macOS does not allow it.",
    }
}

/// For the settings window, in the order of [`Permission::ALL`].
pub fn all() -> Vec<openctrl_ui::Permission> {
    let words = |permission| match permission {
        Permission::ControlApps => (
            ending::CONTROL_APPS,
            "So it can press buttons and type for you.",
        ),
        Permission::WatchInput => (
            "Notice Esc and the mouse",
            "So you can stop it at any moment, and speak while you hold a key.",
        ),
        Permission::RecordScreen => (
            ending::SEE_THE_SCREEN,
            "So it can find things. openctrl has to be opened again after this one.",
        ),
    };
    let shown = |permission| {
        let (name, reason) = words(permission);
        openctrl_ui::Permission {
            name: name.into(),
            reason: reason.into(),
            granted: granted(permission),
            new_start: permission == Permission::RecordScreen,
        }
    };
    Permission::ALL.map(shown).into()
}

/// The system asks by itself only the first time. Afterwards the person has to find the switch, so openctrl opens that page.
pub fn lead_to(permission: usize) {
    let Some(permission) = Permission::ALL.get(permission) else {
        return;
    };
    ask(*permission);
    let page = match permission {
        Permission::ControlApps => return, // here the system asks every time, with a button that leads there
        Permission::WatchInput => "Privacy_ListenEvent",
        Permission::RecordScreen => "Privacy_ScreenCapture",
    };
    let page = format!("x-apple.systempreferences:com.apple.preference.security?{page}");
    if let Some(page) = NSURL::URLWithString(&NSString::from_str(&page)) {
        NSWorkspace::sharedWorkspace().openURL(&page);
    }
}

/// Shows the state and asks for what is missing. With `watch`, goes on and shows every change.
pub fn run(watch: bool) {
    let front_app = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier());
    let mut stop = StopWatch::start().ok();
    let mut look = || {
        if stop.is_none() {
            stop = StopWatch::start().ok();
        }
        State {
            granted: Permission::ALL.map(granted),
            stop: stop.as_ref().map(|stop| stop.prove(PROOF_LIMIT)),
            controls_front_app: front_app.is_some_and(can_control),
        }
    };

    let mut state = look();
    println!("{state}");
    for (permission, granted) in Permission::ALL.into_iter().zip(state.granted) {
        if !granted {
            ask(permission);
        }
    }
    if !watch {
        return;
    }
    loop {
        wait(Duration::from_millis(500));
        let next = look();
        if next != state {
            println!("\n{next}");
            state = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_names_each_permission_its_reason_and_what_works() {
        let state = State {
            granted: [true, false, true],
            stop: Some(StopProof::NoEvents),
            controls_front_app: false,
        };
        assert_eq!(
            state.to_string(),
            "\
[yes] Control other apps, so that openctrl can press buttons and type for you.
[no]  Notice the keyboard and mouse, so that pressing Esc twice always stops it.
[yes] Record the screen, so that the AI you chose can see what you ask about.
Stop: does not work. macOS passes no keys on.
The app in front: cannot be controlled."
        );
    }

    #[test]
    fn a_password_field_is_not_reported_as_a_fault() {
        assert_eq!(
            stop_text(Some(StopProof::SecureInput)),
            "waits, because a password is being typed somewhere."
        );
        // Not "works": nothing runs yet that Esc could stop.
        assert_eq!(
            stop_text(Some(StopProof::Works)),
            "openctrl can see the stop keys."
        );
        assert_eq!(stop_text(None), "macOS does not allow it.");
    }
}
