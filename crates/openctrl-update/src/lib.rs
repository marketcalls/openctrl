//! Finds, checks and installs a new version of openctrl. Nothing here starts by itself: the app says when.

mod archive;
mod handover;
mod list;
mod place;
mod version;
mod web;

pub use handover::{Signs, UPDATED, hand_over, start};
pub use list::{Genuine, News, key, read};
pub use place::{Installed, Previous};
#[cfg(target_os = "macos")]
pub use place::{NotInstalled, not_installed};
pub use version::Version;
pub use web::Web;

/// What this computer is called in the list of a release.
pub const SYSTEM: &str = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    "macos-arm64"
} else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    "windows-x64"
} else {
    ""
};

/// Why there is no new version now. The installed one stays as it is in every case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Offline,
    /// The release page answered, but not with the file.
    Refused,
    /// Not signed by this project, or not what was signed.
    NotOurs,
    /// There is no room on the disk.
    Full,
    /// The new version is fine, but it cannot be put where the old one is.
    CannotReplace,
    /// It was installed and did not run, so the old one is back.
    DidNotStart,
}
