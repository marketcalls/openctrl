//! What a person has to allow. On Windows that is nothing: every app may see and press the others, except those that run as
//! administrator. The questions are the same as on the other systems, so that whoever asks need not know that.

use super::system;
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// See and press the controls of other apps.
    ControlApps,
    /// Notice the stop keys and the mouse.
    WatchInput,
    /// Take screenshots.
    RecordScreen,
}

impl Permission {
    pub const ALL: [Permission; 3] = [
        Permission::ControlApps,
        Permission::WatchInput,
        Permission::RecordScreen,
    ];
}

/// Always, see above. Whether the stop keys work right now is another question, see `stop`.
pub fn granted(_: Permission) -> bool {
    true
}

/// There is nothing to ask for.
pub fn ask(_: Permission) {}

pub fn wait(time: Duration) {
    thread::sleep(time);
}

/// Whether openctrl can read and work this app. Not if it runs as administrator.
pub fn can_control(pid: i32) -> bool {
    u32::try_from(pid).is_ok_and(|pid| !system::is_gone(pid) && !system::is_above_us(pid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_of_the_person_can_be_controlled_and_a_missing_one_cannot() {
        assert!(can_control(std::process::id() as i32));
        assert!(!can_control(i32::MAX - 3));
        assert!(!can_control(-1));
    }
}
