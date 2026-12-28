//! The icon in the menu bar of macOS, or next to the clock on Windows.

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
    Quit,
}
