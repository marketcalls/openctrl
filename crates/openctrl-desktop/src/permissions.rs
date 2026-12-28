//! The three things a person has to allow.

use objc2_application_services::{
    AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions, AXUIElement,
    kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGPreflightListenEventAccess, CGPreflightScreenCaptureAccess, CGRequestListenEventAccess,
    CGRequestScreenCaptureAccess,
};
use std::ptr::{self, NonNull};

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
