//! The three things a person has to allow.

use objc2_application_services::{
    AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions, AXUIElement,
    kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFRetained, CFRunLoop, CFString, CFType, kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGPreflightListenEventAccess, CGPreflightScreenCaptureAccess, CGRequestListenEventAccess,
    CGRequestScreenCaptureAccess,
};
use std::ptr::{self, NonNull};
use std::thread;
use std::time::{Duration, Instant};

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

/// Whether the system says that this is allowed. Never opens a dialog.
///
/// For control of apps this is only a first hint. The newest macOS can say yes when only some apps are allowed, so ask
/// [`can_control`] about the app in question.
pub fn granted(permission: Permission) -> bool {
    match permission {
        // SAFETY: takes nothing and only reads a state.
        Permission::ControlApps => unsafe { AXIsProcessTrusted() },
        Permission::WatchInput => CGPreflightListenEventAccess(),
        Permission::RecordScreen => CGPreflightScreenCaptureAccess(),
    }
}

/// Lets the system ask the person. The answer comes later, or never.
pub fn ask(permission: Permission) {
    match permission {
        Permission::ControlApps => {
            // SAFETY: the option is a constant of the system, and its value is a boolean as documented.
            unsafe {
                let options = CFDictionary::from_slices(
                    &[kAXTrustedCheckOptionPrompt],
                    &[CFBoolean::new(true)],
                );
                AXIsProcessTrustedWithOptions(Some(options.as_opaque()));
            }
        }
        Permission::WatchInput => {
            CGRequestListenEventAccess();
        }
        Permission::RecordScreen => {
            CGRequestScreenCaptureAccess();
        }
    }
}

/// Waits, and meanwhile lets the system say that a permission has changed.
///
/// A program that only sleeps never hears of it, and [`granted`] goes on giving its first answer.
pub fn wait(time: Duration) {
    let end = Instant::now() + time;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        // SAFETY: a constant of the system.
        let mode = unsafe { kCFRunLoopDefaultMode };
        let before = Instant::now();
        CFRunLoop::run_in_mode(mode, left.as_secs_f64(), false);
        if before.elapsed() < Duration::from_millis(1) {
            // Nothing to listen to yet, so it came back at once.
            thread::sleep(left.min(Duration::from_millis(50)));
        }
    }
}

/// Whether openctrl can really read this app, found out by reading one value.
pub fn can_control(pid: i32) -> bool {
    // SAFETY: any number is allowed here. One without a process only makes the read below fail.
    let app = unsafe { AXUIElement::new_application(pid) };
    let mut value: *const CFType = ptr::null();
    // SAFETY: `value` is a valid place for the answer.
    let result = unsafe {
        app.copy_attribute_value(&CFString::from_str("AXRole"), NonNull::from(&mut value))
    };
    if let Some(value) = NonNull::new(value.cast_mut()) {
        // SAFETY: the system hands this value over to the caller, who has to release it.
        drop(unsafe { CFRetained::from_raw(value) });
    }
    result == AXError::Success
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_that_does_not_exist_cannot_be_controlled() {
        assert!(!can_control(i32::MAX));
    }

    #[test]
    fn every_permission_can_be_checked_without_asking() {
        for permission in Permission::ALL {
            // The answer depends on the computer. It must not open a dialog or fail.
            let _ = granted(permission);
        }
    }

    #[test]
    fn waiting_takes_the_whole_time_also_when_the_system_has_nothing_to_tell() {
        let start = Instant::now();
        wait(Duration::from_millis(100));
        assert!(start.elapsed() >= Duration::from_millis(100));
    }

    #[test]
    #[ignore = "needs the permission to control apps"]
    fn a_running_app_can_be_controlled_when_that_is_allowed() {
        assert!(granted(Permission::ControlApps));
        let output = std::process::Command::new("/usr/bin/pgrep")
            .args(["-x", "Finder"])
            .output()
            .unwrap();
        let pid = String::from_utf8(output.stdout).unwrap();
        assert!(can_control(pid.trim().parse().unwrap()));
    }
}
