//! What openctrl needs from the operating system. On Windows it only opens apps and websites so far.

#[cfg(target_os = "macos")]
pub mod apps;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod hold;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod keys;
pub mod link;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod login;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod microphone;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(target_os = "macos")]
pub mod permissions;
#[cfg(target_os = "macos")]
pub mod stop;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::apps;
