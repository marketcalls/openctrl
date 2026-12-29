//! What both systems say about an app that should close.

use openctrl_core::screen::{FILE_MANAGERS, Running};
use std::time::Duration;

/// What closing gives back if the app is still there and wants to know something first, such as what to do with unsaved work.
pub const ASKS: &str = "asks";

/// The person would click in whatever is in front.
pub const ASKS_BEHIND: &str = "It asks something before it closes, but its question is behind other windows. Open the app to see it.";

/// At most this long until the system has ended an app that is not asked.
pub const ENDS: Duration = Duration::from_secs(3);

/// About an app that a browser made out of a website.
pub fn runs_inside(browser: &str) -> String {
    format!(
        "It runs inside {browser}, so openctrl cannot end it alone. Say \u{201c}force quit {browser}\u{201d} to end everything \
         that is open there."
    )
}

/// It may hang, and then only one thing helps, if openctrl does that with this app. `browser` is the one that it runs in, if it was
/// made out of a website.
pub fn still_open(app: &Running, browser: Option<&str>) -> String {
    let then = match browser {
        Some(browser) => runs_inside(browser),
        None if FILE_MANAGERS.contains(&app.id.as_str()) => {
            "It also shows your desktop, so openctrl does not end it.".into()
        }
        None => format!(
            "To end it without saving, say \u{201c}force quit {}\u{201d}.",
            app.name
        ),
    };
    format!("The app was asked to close, but it is still open. {then}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Advice that openctrl then refuses to follow only sends them in a circle.
    #[test]
    fn only_what_openctrl_would_end_is_said() {
        let app = |name: &str, id: &str| Running {
            name: name.into(),
            id: id.into(),
            pid: 7,
        };
        let begins = "The app was asked to close, but it is still open.";
        for (app, browser, then) in [
            (
                app("Notes", "notes.exe"),
                None,
                "To end it without saving, say \u{201c}force quit Notes\u{201d}.",
            ),
            (
                app("Folders", "explorer.exe"),
                None,
                "It also shows your desktop, so openctrl does not end it.",
            ),
            (
                app("Chat", "browser.exe"),
                Some("Browser"),
                "It runs inside Browser, so openctrl cannot end it alone. Say \u{201c}force quit Browser\u{201d} to end \
                 everything that is open there.",
            ),
        ] {
            assert_eq!(still_open(&app, browser), format!("{begins} {then}"));
        }
    }
}
