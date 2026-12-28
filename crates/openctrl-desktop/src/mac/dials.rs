//! The sound, the brightness, music and dark mode.

use super::input::marker;
use crate::permissions::{Permission, granted};
use libc::{RTLD_LAZY, c_void, dlopen, dlsym};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectIsPropertySettable,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector,
    AudioObjectSetPropertyData, kAudioDevicePropertyMute,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
};
use objc2_core_graphics::{CGEvent, CGEventField, CGEventTapLocation};
use objc2_foundation::NSPoint;
use openctrl_core::action::Dial;
use openctrl_core::screen::{Signal, Trouble};
use std::ptr::{self, NonNull};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    /// A key of the kind that keyboards have above the numbers, and how often it is pressed.
    Key(u8, u8),
    Mute(bool),
    Dark(bool),
}

fn how(dial: Dial) -> How {
    match dial {
        Dial::Louder => How::Key(0, 2),
        Dial::Quieter => How::Key(1, 2),
        Dial::Brighter => How::Key(2, 2),
        Dial::Darker => How::Key(3, 2),
        Dial::PlayOrPause => How::Key(16, 1),
        Dial::NextTrack => How::Key(17, 1),
        Dial::PreviousTrack => How::Key(18, 1),
        Dial::SoundOff => How::Mute(true),
        Dial::SoundOn => How::Mute(false),
        Dial::DarkMode => How::Dark(true),
        Dial::LightMode => How::Dark(false),
    }
}

pub fn turn(dial: Dial, signal: &Signal) -> Result<Option<String>, Trouble> {
    signal.check()?;
    match how(dial) {
        How::Key(key, times) => {
            if !granted(Permission::ControlApps) {
                return Err(Trouble::NotPermitted("Accessibility".into()));
            }
            for _ in 0..times {
                signal.check()?;
                press(key)?;
            }
        }
        How::Mute(off) => mute(off)?,
        How::Dark(dark) => switch_to(dark)?,
    }
    Ok(None)
}

/// Goes to the system and not to an app, just like the real key.
fn press(key: u8) -> Result<(), Trouble> {
    for down in [true, false] {
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::SystemDefined,
            NSPoint::ZERO,
            NSEventModifierFlags(if down { 0xa00 } else { 0xb00 }),
            0.0,
            0,
            None,
            8, // these keys
            data(key, down),
            -1,
        );
        let event = event.and_then(|it| it.CGEvent());
        let event = event.ok_or_else(|| Trouble::Failed("macOS did not make the event.".into()))?;
        let field = CGEventField::EventSourceUserData;
        CGEvent::set_integer_value_field(Some(&event), field, marker());
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    Ok(())
}

/// What the system expects in such an event.
fn data(key: u8, down: bool) -> isize {
    isize::from(key) << 16 | if down { 0xa00 } else { 0xb00 }
}

fn mute(off: bool) -> Result<(), Trouble> {
    let no_switch = || {
        let why = "The sound of this speaker cannot be switched off from here. Try \u{201c}quieter\u{201d}.";
        Trouble::Failed(why.into())
    };
    let speaker = speaker().ok_or_else(no_switch)?;
    let switch = address(kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput);
    let (mut can_be_set, value) = (0, u32::from(off));
    // SAFETY: all pointers are to values that live longer than the calls, and the size is that of `value`.
    let done = unsafe {
        AudioObjectIsPropertySettable(
            speaker,
            NonNull::from(&switch),
            NonNull::from(&mut can_be_set),
        ) == 0
            && can_be_set != 0
            && AudioObjectSetPropertyData(
                speaker,
                NonNull::from(&switch),
                0,
                ptr::null(),
                size_of::<u32>() as u32,
                NonNull::from(&value).cast(),
            ) == 0
    };
    done.then_some(()).ok_or_else(no_switch)
}

#[cfg(test)]
fn is_mute() -> Option<bool> {
    let switch = address(kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput);
    ask(speaker()?, &switch).map(|it| it != 0)
}

/// The one that is used now.
fn speaker() -> Option<AudioObjectID> {
    let which = address(
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
    );
    ask(kAudioObjectSystemObject.cast_unsigned(), &which).filter(|speaker| *speaker != 0)
}

/// Only for what is one number.
fn ask(object: AudioObjectID, what: &AudioObjectPropertyAddress) -> Option<u32> {
    let (mut answer, mut size) = (0u32, size_of::<u32>() as u32);
    // SAFETY: all pointers are to values that live longer than the call, and the system writes at most `size` bytes.
    let error = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(what),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut answer).cast(),
        )
    };
    (error == 0).then_some(answer)
}

fn address(
    what: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: what,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// macOS has no public way for this. The one that it documents asks the person for control over another app first. This is what
/// its own settings use. If a later macOS no longer has it, the person hears so.
fn switch_to(dark: bool) -> Result<(), Trouble> {
    let failed = || Trouble::Failed("This macOS does not let openctrl change how it looks.".into());
    let set = function(c"SLSSetAppearanceThemeLegacy").ok_or_else(failed)?;
    // SAFETY: takes a truth value and nothing else.
    let set = unsafe { std::mem::transmute::<NonNull<c_void>, extern "C" fn(bool)>(set) };
    set(dark);
    for _ in 0..50 {
        if is_dark() == Some(dark) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(failed())
}

fn is_dark() -> Option<bool> {
    let get = function(c"SLSGetAppearanceThemeLegacy")?;
    // SAFETY: takes nothing and returns a truth value.
    let get = unsafe { std::mem::transmute::<NonNull<c_void>, extern "C" fn() -> bool>(get) };
    Some(get())
}

fn function(name: &std::ffi::CStr) -> Option<NonNull<c_void>> {
    let library = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";
    // SAFETY: both names end with a zero. The library belongs to the system and is loaded in every app with windows.
    unsafe {
        let library = NonNull::new(dlopen(library.as_ptr(), RTLD_LAZY))?;
        NonNull::new(dlsym(library.as_ptr(), name.as_ptr()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_has_two_states_is_set_and_not_switched() {
        // The mute key switches. Pressed for "mute" while it is quiet already, it would turn the sound on.
        assert_eq!(how(Dial::SoundOff), How::Mute(true));
        assert_eq!(how(Dial::SoundOn), How::Mute(false));
        assert_eq!(how(Dial::DarkMode), How::Dark(true));
        assert_eq!(how(Dial::LightMode), How::Dark(false));
        // One press can hardly be heard, but the next song comes only once.
        assert!(matches!(how(Dial::Louder), How::Key(_, 2)));
        assert!(matches!(how(Dial::NextTrack), How::Key(_, 1)));
        assert!(matches!(how(Dial::PlayOrPause), How::Key(_, 1)));
    }

    #[test]
    fn this_macos_can_still_switch_between_light_and_dark() {
        assert!(function(c"SLSSetAppearanceThemeLegacy").is_some());
        assert!(function(c"SLSGetAppearanceThemeLegacy").is_some());
        assert!(function(c"SomethingThatIsNotThere").is_none());
    }

    /// Sets it, looks whether it was set, and puts it back in any case.
    fn try_out(set: impl Fn(bool) -> Result<(), Trouble>, get: impl Fn() -> Option<bool>) {
        let before = get().expect("this Mac cannot tell");
        let results = [set(!before), set(!before)];
        let changed = get();
        let back = set(before);
        assert_eq!((results, changed), ([Ok(()), Ok(())], Some(!before)));
        assert_eq!((back, get()), (Ok(()), Some(before)));
    }

    #[test]
    #[ignore = "changes the look of this Mac for a moment"]
    fn dark_mode_goes_on_and_off() {
        try_out(switch_to, is_dark);
    }

    #[test]
    #[ignore = "changes the sound of this Mac for a moment"]
    fn the_sound_goes_off_and_on() {
        try_out(mute, is_mute);
    }

    #[test]
    fn a_key_goes_down_and_up() {
        // As the system itself reports the key for play.
        assert_eq!((data(16, true), data(16, false)), (0x10_0a00, 0x10_0b00));
    }
}
