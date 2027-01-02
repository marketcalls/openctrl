//! What openctrl needs from the operating system.

#[cfg(target_os = "macos")]
pub mod apps;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod closing;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod film;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod hands;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod hold;
/// In tests also on the other systems, because half of it only computes.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
pub mod keep;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod keys;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod language;
pub mod link;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod login;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod microphone;
#[cfg(target_os = "macos")]
pub mod permissions;
/// In tests also on the other systems, because what the watcher of Windows makes of a movement only computes.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
mod person;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod playing;
mod press;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod projects;
#[cfg(any(target_os = "macos", target_os = "windows", test))]
mod screenshot;
/// Also on the other systems in tests, because it only computes.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
mod seen;
pub mod session;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod slides;
#[cfg(target_os = "macos")]
pub mod stop;
/// Also on the other systems in tests, because a part of it only computes.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
pub mod taking;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod video;
/// In tests also on the other systems, because half of it only computes.
#[cfg(any(target_os = "windows", test))]
pub mod windows;
pub use press::{Press, last_press};
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use screenshot::on_screenshot;
#[cfg(target_os = "windows")]
pub use windows::{apps, permissions, stop};
