//! What can be recorded on this computer.

use super::{Trouble, system};
use crate::microphone::{self, Microphone, Permission};
use openctrl_core::film::Source;

/// Each with its own answer, because the person can also record without the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct There {
    pub screen: May,
    pub voice: May,
    /// Empty if there are none. They are listed also if openctrl may not use them yet.
    pub microphones: Vec<Microphone>,
    pub computer: May,
    pub camera: May,
    pub cameras: Vec<Camera>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum May {
    Yes,
    /// The system asks the person when it is used for the first time.
    AsksFirst,
    /// Why not, in words for the person.
    No(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Camera {
    /// Stays the same when it is plugged in again, so it can be kept in the settings.
    pub id: String,
    /// As the system calls it. It may contain the name of its owner, so it belongs in no log.
    pub name: String,
    /// The one that is used if the person chose none.
    pub is_default: bool,
}

/// Opens nothing and asks nobody. It asks the system about every device, so not on the UI thread.
pub fn what_is_there() -> There {
    let microphones = microphone::list().unwrap_or_default();
    There {
        screen: system::may_record_the_screen(),
        voice: may_use(
            Source::Voice,
            microphone::permission(),
            !microphones.is_empty(),
        ),
        microphones,
        computer: system::may_record_the_computer(),
        camera: system::may_use_the_camera(),
        cameras: system::cameras(),
    }
}

/// Lets the system ask the person for the camera, and gives the answer on some other thread. Asks nothing if it has asked before. For
/// my voice this is [`microphone::ask`], and for the screen [`permissions::ask`](crate::permissions::ask).
pub fn ask_for_the_camera(answer: impl Fn(May) + Send + 'static) {
    #[cfg(target_os = "macos")]
    system::ask_for_the_camera(answer);
    // Windows has one switch for all apps of this kind, and asks nobody.
    #[cfg(not(target_os = "macos"))]
    answer(system::may_use_the_camera());
}

/// A microphone or a camera.
pub(super) fn may_use(source: Source, permission: Permission, is_connected: bool) -> May {
    match permission {
        Permission::Refused => May::No(Trouble::NotAllowed(source).to_string()),
        _ if !is_connected => May::No(Trouble::Missing(source).to_string()),
        Permission::Allowed => May::Yes,
        Permission::NotAsked => May::AsksFirst,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What it says about this computer depends on the computer, so only the rule is tested.
    #[test]
    fn a_device_needs_to_be_there_and_to_be_allowed() {
        for (source, name) in [(Source::Voice, "microphone"), (Source::Camera, "camera")] {
            let may = |permission, is_connected| may_use(source, permission, is_connected);
            assert_eq!(may(Permission::Allowed, true), May::Yes);
            assert_eq!(may(Permission::NotAsked, true), May::AsksFirst);
            for (permission, is_connected, word) in [
                (Permission::Refused, true, "settings"),
                (Permission::Refused, false, "settings"),
                (Permission::Allowed, false, "connected"),
            ] {
                let May::No(why) = may(permission, is_connected) else {
                    panic!("{permission:?} {is_connected}");
                };
                assert!(why.contains(word) && why.contains(name), "{why}");
            }
        }
    }
}
