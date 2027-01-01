//! The icon in the menu bar of macOS, or next to the clock on Windows.

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use mac::MenuBar;
#[cfg(target_os = "windows")]
pub use windows::MenuBar;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuChoice {
    Open,
    /// Takes one.
    Picture,
    /// The person chooses what is recorded, and nothing is before they start it.
    Video,
    /// Shows all pictures and videos.
    Pictures,
    Settings,
    Updates,
    Quit,
}

/// Every choice that the person makes in the menu.
pub struct MenuChoices(UnboundedReceiver<MenuChoice>);

impl MenuChoices {
    pub async fn next(&mut self) -> Option<MenuChoice> {
        self.0.next().await
    }
}
