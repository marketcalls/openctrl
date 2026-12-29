//! What both systems say about an app that should close.

use std::time::Duration;

/// What closing gives back if the app is still there and wants to know something first, such as what to do with unsaved work.
pub const ASKS: &str = "asks";

/// The person would click in whatever is in front.
pub const ASKS_BEHIND: &str = "It asks something before it closes, but its question is behind other windows. Open the app to see it.";

/// At most this long until the system has ended an app that is not asked.
pub const ENDS: Duration = Duration::from_secs(3);

/// It may hang, and then only this helps.
pub fn still_open(name: &str) -> String {
    format!(
        "The app was asked to close, but it is still open. To end it without saving, say \u{201c}force quit {name}\u{201d}."
    )
}
