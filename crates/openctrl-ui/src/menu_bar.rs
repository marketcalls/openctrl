//! The icon in the menu bar of macOS, or next to the clock on Windows.

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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
    /// The same item, while one runs.
    StopRecording,
    /// Shows all pictures and videos.
    Pictures,
    Settings,
    Updates,
    Quit,
}

/// The item for videos. There is never more than one recording, so it ends the one that runs.
#[derive(Clone, Default)]
struct ForVideo(Arc<AtomicBool>);

impl ForVideo {
    fn records(&self, now: bool) {
        self.0.store(now, Ordering::Relaxed);
    }

    fn choice(&self) -> MenuChoice {
        match self.0.load(Ordering::Relaxed) {
            true => MenuChoice::StopRecording,
            false => MenuChoice::Video,
        }
    }

    fn name(&self) -> &'static str {
        match self.choice() {
            MenuChoice::StopRecording => "Stop recording",
            _ => "Record a video",
        }
    }
}

/// Every choice that the person makes in the menu.
pub struct MenuChoices(UnboundedReceiver<MenuChoice>);

impl MenuChoices {
    pub async fn next(&mut self) -> Option<MenuChoice> {
        self.0.next().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_does_what_it_says() {
        let item = ForVideo::default();
        let is = || (item.name(), item.choice());
        assert_eq!(is(), ("Record a video", MenuChoice::Video));
        item.records(true);
        assert_eq!(is(), ("Stop recording", MenuChoice::StopRecording));
        item.records(false);
        assert_eq!(is(), ("Record a video", MenuChoice::Video));
    }
}
