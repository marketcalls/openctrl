//! Whether the person is at their computer, and that it does not lock itself while openctrl works for them.

#[cfg(any(target_os = "macos", target_os = "windows", test))]
use openctrl_core::screen::Trouble;

/// Whether the system shows its lock screen, or somebody else is signed in at this moment. Who only speaks into the room then may
/// be anybody.
pub fn is_locked() -> bool {
    #[cfg(test)]
    if let Some(locked) = pretend::LOCKED.get() {
        return locked;
    }
    system::is_locked()
}

/// Whether the display is off, so most likely nobody is there. An open microphone would keep the computer from going to sleep.
pub fn is_dark() -> bool {
    system::is_dark()
}

/// Keeps the display on for as long as this lives. Speech and the steps of openctrl are no input for the system, so it would lock
/// the computer in the middle of the work. When openctrl ends in any other way, the system forgets this by itself.
pub struct StayAwake {
    /// Nothing if the system did not want to. Then it is as before.
    _held: Option<system::Held>,
}

impl StayAwake {
    #[expect(clippy::new_without_default, reason = "it does something")]
    pub fn new() -> StayAwake {
        StayAwake {
            _held: system::Held::new(),
        }
    }
}

/// For a task.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
#[derive(Default)]
pub(crate) struct Session {
    awake: Option<StayAwake>,
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
impl Session {
    /// Asked before every look and every step. The display may go dark behind the lock, also when a task waits there all night.
    pub fn is_open(&mut self) -> Result<(), Trouble> {
        if is_locked() {
            self.awake = None;
            return Err(Trouble::Locked);
        }
        self.awake.get_or_insert_with(StayAwake::new);
        Ok(())
    }

    /// Until the next look or step.
    pub fn person_left(&mut self) {
        self.awake = None;
    }

    #[cfg(all(test, target_os = "macos"))]
    pub fn stays_awake(&self) -> bool {
        self.awake.is_some()
    }
}

#[cfg(target_os = "macos")]
mod system {
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};
    use objc2_core_graphics::{CGDisplayIsAsleep, CGMainDisplayID, CGSessionCopyCurrentDictionary};

    pub fn is_dark() -> bool {
        CGDisplayIsAsleep(CGMainDisplayID())
    }

    /// Without an answer the system has no screen at all, and then every step fails by itself.
    pub fn is_locked() -> bool {
        let session = CGSessionCopyCurrentDictionary();
        session.is_some_and(|session| {
            // SAFETY: documented as a dictionary with texts as keys.
            says_locked(unsafe { session.cast_unchecked::<CFString, CFType>() })
        })
    }

    fn says_locked(session: &CFDictionary<CFString, CFType>) -> bool {
        let says = |name| {
            let answer = session.get(&CFString::from_static_str(name))?;
            Some(answer.downcast_ref::<CFBoolean>()?.as_bool())
        };
        // The first one is there only while it is locked.
        says("CGSSessionScreenIsLocked") == Some(true)
            || says("kCGSSessionOnConsoleKey") == Some(false)
    }

    /// The number of a request that the system keeps until this is dropped.
    pub struct Held(u32);

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMAssertionCreateWithName(
            kind: &CFString,
            level: u32,
            why: &CFString,
            number: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(number: u32) -> i32;
    }

    const ON: u32 = 255;

    impl Held {
        pub fn new() -> Option<Held> {
            let kind = CFString::from_static_str("PreventUserIdleDisplaySleep");
            // The person can read it in the list of the system.
            let why = CFString::from_static_str("openctrl listens or works");
            let mut number = 0;
            // SAFETY: both texts live longer than the call, and the number has a place to go.
            let answer = unsafe { IOPMAssertionCreateWithName(&kind, ON, &why, &raw mut number) };
            (answer == 0).then_some(Held(number))
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: the number came from the system and is given back once.
            unsafe { IOPMAssertionRelease(self.0) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use objc2_core_foundation::CFRetained;
        use std::ptr::NonNull;

        #[test]
        fn a_locked_screen_and_somebody_else_at_the_computer_count_as_locked() {
            let locked = |entries: &[(&'static str, bool)]| {
                let names: Vec<_> = entries.iter().map(|it| CFString::from_str(it.0)).collect();
                let names: Vec<_> = names.iter().map(|it| &**it).collect();
                let values: Vec<&CFType> = entries
                    .iter()
                    .map(|it| CFBoolean::new(it.1).as_ref())
                    .collect();
                says_locked(&CFDictionary::from_slices(&names, &values))
            };
            let here = ("kCGSSessionOnConsoleKey", true);
            assert!(!locked(&[here]));
            assert!(!locked(&[]));
            assert!(!locked(&[here, ("CGSSessionScreenIsLocked", false)]));
            assert!(locked(&[here, ("CGSSessionScreenIsLocked", true)]));
            assert!(locked(&[("kCGSSessionOnConsoleKey", false)]));
        }

        #[test]
        fn the_display_stays_on_until_it_is_let_go() {
            unsafe extern "C" {
                fn IOPMAssertionCopyProperties(number: u32) -> Option<NonNull<CFDictionary>>;
            }
            let is_held = |number| {
                // SAFETY: the system gives a dictionary of its own, or nothing.
                let found = unsafe { IOPMAssertionCopyProperties(number) };
                found
                    // SAFETY: whoever copies something owns it.
                    .map(|it| unsafe { CFRetained::from_raw(it) })
                    .is_some()
            };
            let held = Held::new().unwrap();
            let number = held.0;
            assert!(is_held(number));
            drop(held);
            assert!(!is_held(number));
        }
    }
}

#[cfg(target_os = "windows")]
mod system {
    use std::ffi::c_void;
    use std::sync::Once;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Power::{
        DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING, PowerClearRequest,
        PowerCreateRequest, PowerRequestDisplayRequired, PowerSetRequest,
        PowerSettingRegisterNotification,
    };
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetUserObjectInformationW, HDESK,
        OpenInputDesktop, UOI_NAME,
    };
    use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    use windows::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
    use windows::Win32::System::Threading::{
        POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE};
    use windows::core::{PWSTR, w};

    static DARK: AtomicBool = AtomicBool::new(false);

    /// Windows does not answer this, but it tells every change, and the state of now as soon as somebody wants to be told.
    pub fn is_dark() -> bool {
        static TOLD: Once = Once::new();
        TOLD.call_once(|| {
            // It lives until the program ends, and so long Windows may tell.
            let who = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
                Callback: Some(display_changed),
                Context: std::ptr::null_mut(),
            }));
            let (what, mut number) = (GUID_CONSOLE_DISPLAY_STATE, std::ptr::null_mut());
            // SAFETY: all of them live longer than the call, and `who` for ever. Without it, the display counts as on.
            let _ = unsafe {
                PowerSettingRegisterNotification(
                    &raw const what,
                    DEVICE_NOTIFY_CALLBACK,
                    HANDLE((&raw mut *who).cast()),
                    &raw mut number,
                )
            };
        });
        DARK.load(Ordering::Relaxed)
    }

    unsafe extern "system" fn display_changed(
        _: *const c_void,
        what: u32,
        setting: *const c_void,
    ) -> u32 {
        if what == PBT_POWERSETTINGCHANGE && !setting.is_null() {
            // SAFETY: for this message it is one of these, and the state is a number that begins at `Data`.
            let state = unsafe {
                let setting = setting.cast::<POWERBROADCAST_SETTING>();
                (&raw const (*setting).Data).cast::<u8>().read()
            };
            DARK.store(state == 0, Ordering::Relaxed); // 1 is on, and 2 is dimmed
        }
        0
    }

    /// The lock screen has a desktop of its own, and so does the question whether a program may change the computer. No other
    /// program may open either.
    pub fn is_locked() -> bool {
        // SAFETY: only asks, and closes what it opened.
        unsafe {
            let shown = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS);
            let Ok(desktop) = shown else {
                return true;
            };
            let name = name(desktop);
            let _ = CloseDesktop(desktop);
            name.is_some_and(|name| !name.eq_ignore_ascii_case("Default"))
        }
    }

    unsafe fn name(desktop: HDESK) -> Option<String> {
        let mut name = [0_u16; 64];
        // SAFETY: the system writes no more than it is told.
        unsafe {
            let (place, size) = (name.as_mut_ptr().cast(), size_of_val(&name) as u32);
            GetUserObjectInformationW(HANDLE(desktop.0), UOI_NAME, Some(place), size, None).ok()?;
        }
        let end = name.iter().position(|it| *it == 0)?;
        Some(String::from_utf16_lossy(&name[..end]))
    }

    /// A request that Windows keeps until this is dropped.
    pub struct Held(HANDLE);

    // SAFETY: a handle belongs to the whole process.
    unsafe impl Send for Held {}

    impl Held {
        pub fn new() -> Option<Held> {
            // The person can read it in the list of Windows, which copies it.
            let why = w!("openctrl listens or works");
            let context = REASON_CONTEXT {
                Version: POWER_REQUEST_CONTEXT_VERSION,
                Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                Reason: REASON_CONTEXT_0 {
                    SimpleReasonString: PWSTR(why.as_ptr().cast_mut()),
                },
            };
            // SAFETY: the text lives for ever, and Windows only reads it.
            unsafe {
                let held = Held(PowerCreateRequest(&raw const context).ok()?);
                PowerSetRequest(held.0, PowerRequestDisplayRequired).ok()?;
                Some(held)
            }
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: the handle is its own, and closed once.
            unsafe {
                let _ = PowerClearRequest(self.0, PowerRequestDisplayRequired);
                let _ = CloseHandle(self.0);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn windows_tells_when_the_display_goes_dark() {
            let tell = |what, state: u8| {
                let setting = POWERBROADCAST_SETTING {
                    PowerSetting: GUID_CONSOLE_DISPLAY_STATE,
                    DataLength: 4,
                    Data: [state],
                };
                // SAFETY: it lives longer than the call.
                unsafe { display_changed(std::ptr::null(), what, (&raw const setting).cast()) };
                DARK.load(Ordering::Relaxed)
            };
            assert!(tell(PBT_POWERSETTINGCHANGE, 0));
            assert!(!tell(PBT_POWERSETTINGCHANGE, 2), "only dimmed");
            assert!(tell(PBT_POWERSETTINGCHANGE, 0));
            assert!(!tell(PBT_POWERSETTINGCHANGE, 1));
            assert!(!tell(0, 0), "something else");
        }

        #[test]
        fn windows_keeps_the_display_on_when_it_is_asked() {
            assert!(Held::new().is_some());
        }
    }
}

/// Not built for this system yet.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    pub struct Held;

    impl Held {
        pub fn new() -> Option<Held> {
            None
        }
    }

    pub fn is_locked() -> bool {
        false
    }

    pub fn is_dark() -> bool {
        false
    }
}

/// Tests neither ask nor lock the computer that they run on.
#[cfg(test)]
pub(crate) mod pretend {
    use std::cell::Cell;

    thread_local! {
        pub static LOCKED: Cell<Option<bool>> = const { Cell::new(None) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_neither_works_nor_keeps_the_display_on_behind_the_lock() {
        let mut session = Session::default();
        for locked in [false, true, true, false] {
            pretend::LOCKED.set(Some(locked));
            let expected = if locked { Err(Trouble::Locked) } else { Ok(()) };
            assert_eq!(session.is_open(), expected);
            assert_eq!(session.awake.is_some(), !locked);
        }
    }

    #[test]
    fn whoever_left_during_a_pause_finds_their_computer_locked() {
        pretend::LOCKED.set(Some(false));
        let mut session = Session::default();
        assert_eq!(session.is_open(), Ok(()));
        session.person_left();
        assert!(session.awake.is_none());
        // The task goes on.
        assert_eq!(session.is_open(), Ok(()));
        assert!(session.awake.is_some());
    }
}
