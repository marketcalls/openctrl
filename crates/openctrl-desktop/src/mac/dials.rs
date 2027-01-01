//! The sound, the brightness, music and dark mode.

use super::input::marker;
use super::picture;
use super::system::{self, Listed, SMALLEST};
use crate::apps;
use crate::permissions::{Permission, granted};
use crate::screenshot::{self, Whose};
use libc::{RTLD_LAZY, c_void, dlopen, dlsym};
use objc2::AnyThread;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectIsPropertySettable,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector,
    AudioObjectSetPropertyData, kAudioDevicePropertyMute,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
};
use objc2_core_graphics::{
    CGDisplayIsBuiltin, CGError, CGEvent, CGEventField, CGEventTapLocation, CGGetActiveDisplayList,
};
use objc2_foundation::{NSPoint, NSUserDefaults, ns_string};
use openctrl_core::action::Dial;
use openctrl_core::screen::{Place, Signal, Trouble};
use std::path::PathBuf;
use std::ptr::{self, NonNull};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    /// A key of the kind that keyboards have above the numbers, and how often it is pressed.
    Key(u8, u8),
    Mute(bool),
    /// In percent.
    Volume(u8),
    /// There are only keys for it, and they do not say how bright it is.
    Unknown,
    Dark(bool),
    Screenshot,
    OpenScreenshot,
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
        Dial::Volume(percent) => How::Volume(percent.min(100)),
        Dial::Brightness(_) => How::Unknown,
        Dial::DarkMode => How::Dark(true),
        Dial::LightMode => How::Dark(false),
        Dial::Screenshot => How::Screenshot,
        Dial::OpenScreenshot => How::OpenScreenshot,
    }
}

/// Gives back the name of the folder, if it saved something. `screenshot` saves one and says where.
pub fn turn(
    dial: Dial,
    whose: Whose,
    screenshot: impl FnOnce() -> Result<String, Trouble>,
    signal: &Signal,
) -> Result<Option<String>, Trouble> {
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
            if let Some(why) = not_seen(dial, speaker_follows(), has_own_display()) {
                return Err(Trouble::Failed(why.into()));
            }
        }
        How::Mute(off) => mute(off)?,
        How::Volume(percent) => volume(percent)?,
        How::Unknown => {
            let why = "I cannot set the brightness of a Mac to a number. Say \u{201c}brighter\u{201d} or \u{201c}darker\u{201d}.";
            return Err(Trouble::Failed(why.into()));
        }
        How::Dark(dark) => switch_to(dark)?,
        How::Screenshot => return screenshot().map(Some),
        How::OpenScreenshot => apps::show(&crate::screenshot::last(whose)?, signal)?,
    }
    Ok(None)
}

/// What to say if nobody can tell whether the key did anything. It is pressed all the same, because some displays follow it, and
/// some people have a tool that listens to it.
fn not_seen(dial: Dial, speaker_follows: bool, has_own_display: bool) -> Option<&'static str> {
    match dial {
        Dial::Louder | Dial::Quieter if !speaker_follows => Some(
            "I pressed the key for the volume, but this speaker does not say whether it follows. If nothing changed, use the \
             buttons of the speaker or the display.",
        ),
        Dial::Brighter | Dial::Darker if !has_own_display => Some(
            "I pressed the key for the brightness, but not every display follows it. If nothing changed, use the buttons of the \
             display.",
        ),
        _ => None,
    }
}

/// A picture of one window of this app alone, also where another one covers it. Without a place, of its front window.
pub(super) fn photograph(
    pid: u32,
    place: Option<Place>,
    whose: Whose,
    signal: &Signal,
) -> Result<String, Trouble> {
    if !granted(Permission::RecordScreen) {
        return Err(Trouble::NotPermitted("Screen Recording".into()));
    }
    signal.check()?;
    let listed = system::windows();
    let window = match place {
        Some(place) => window_at(&listed, pid, place),
        None => front_window(&listed, pid),
    };
    let window = window.ok_or_else(|| Trouble::Failed(screenshot::NO_WINDOW.into()))?;
    let picture = picture::of_window(window)
        .ok_or_else(|| Trouble::Failed("macOS did not give me a picture of this window.".into()))?;
    save(&[picture], whose)
}

/// The list begins with the one in front. Bars and other things that are no window of their own can also be in another layer.
pub(super) fn front_window(listed: &[Listed], pid: u32) -> Option<u32> {
    first_window(listed, pid, &[0])
}

/// The one that stands there, or nearest to it: the app and the system do not always agree about the edge of a window. In any
/// layer, because a small video can stay above all other windows.
fn window_at(listed: &[Listed], pid: u32, place: Place) -> Option<u32> {
    let far = |it: &Listed| {
        let ways = [
            it.place.x - place.x,
            it.place.y - place.y,
            it.place.width - place.width,
            it.place.height - place.height,
        ];
        ways.iter().map(|way| way.abs()).sum::<f32>()
    };
    let all = listed.iter().filter(|it| it.pid == pid && is_large(it));
    let nearest = all.min_by(|a, b| far(a).total_cmp(&far(b)));
    nearest.map(|it| it.number)
}

/// The same, or an alert that stands alone above it. Palettes have a layer between them, and they are there all the time.
pub(super) fn window_with_the_keys(listed: &[Listed], pid: u32) -> Option<u32> {
    const ALERTS: i64 = 8;
    first_window(listed, pid, &[0, ALERTS])
}

fn first_window(listed: &[Listed], pid: u32, layers: &[i64]) -> Option<u32> {
    let is_one = |it: &&Listed| it.pid == pid && layers.contains(&it.layer) && is_large(it);
    listed.iter().find(is_one).map(|it| it.number)
}

pub(super) fn is_large(window: &Listed) -> bool {
    window.place.width >= SMALLEST && window.place.height >= SMALLEST
}

/// Into the folder where the system itself puts them.
pub(super) fn save(pictures: &[Vec<u8>], whose: Whose) -> Result<String, Trouble> {
    screenshot::save(&folder(), &now(), pictures, whose)
}

/// Where this Mac puts the screenshots that somebody takes with its own keys.
pub fn folder() -> PathBuf {
    let settings = NSUserDefaults::initWithSuiteName(
        NSUserDefaults::alloc(),
        Some(ns_string!("com.apple.screencapture")),
    );
    let chosen = settings.and_then(|it| it.stringForKey(ns_string!("location")));
    let home = std::env::home_dir().unwrap_or_default();
    let chosen = chosen.map(|it| match it.to_string().strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(it.to_string()),
    });
    chosen
        .filter(|it| it.is_dir())
        .unwrap_or_else(|| home.join("Desktop"))
}

/// By the clock of this Mac.
pub fn now() -> [i32; 6] {
    // SAFETY: both are valid places, and all zeros are a valid time.
    let now = unsafe {
        let (seconds, mut now) = (libc::time(ptr::null_mut()), std::mem::zeroed::<libc::tm>());
        libc::localtime_r(&seconds, &mut now);
        now
    };
    [
        now.tm_year + 1900,
        now.tm_mon + 1,
        now.tm_mday,
        now.tm_hour,
        now.tm_min,
        now.tm_sec,
    ]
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
    let is_set = set(speaker, kAudioDevicePropertyMute, u32::from(off));
    is_set.then_some(()).ok_or_else(no_switch)
}

/// The common volume of a speaker. Many have one for the left and one for the right, and the system keeps those in balance.
const COMMON_VOLUME: AudioObjectPropertySelector = u32::from_be_bytes(*b"vmvc");

fn volume(percent: u8) -> Result<(), Trouble> {
    let is_set = speaker().is_some_and(|speaker| {
        let is_set = set(speaker, COMMON_VOLUME, f32::from(percent) / 100.0);
        if is_set && percent > 0 {
            // Whoever names a volume wants to hear something. A speaker without this switch is never off.
            set(speaker, kAudioDevicePropertyMute, 0_u32);
        }
        is_set
    });
    let why = "The volume of this speaker cannot be set from here. If it is in a display, use the buttons of the display.";
    is_set
        .then_some(())
        .ok_or_else(|| Trouble::Failed(why.into()))
}

/// Whether the volume keys can do anything for the speaker that is used now.
fn speaker_follows() -> bool {
    speaker().is_some_and(|speaker| can_set(speaker, COMMON_VOLUME))
}

fn can_set(speaker: AudioObjectID, what: AudioObjectPropertySelector) -> bool {
    let what = address(what, kAudioObjectPropertyScopeOutput);
    let mut can_be_set = 0;
    // SAFETY: both pointers are to values that live longer than the call.
    let error = unsafe {
        AudioObjectIsPropertySettable(
            speaker,
            NonNull::from(&what),
            NonNull::from(&mut can_be_set),
        )
    };
    error == 0 && can_be_set != 0
}

/// Whether the display of this Mac itself is on, and not only one that is connected to it.
fn has_own_display() -> bool {
    const MOST: u32 = 16;
    let (mut displays, mut count) = ([0; MOST as usize], 0);
    // SAFETY: the system writes at most `MOST` numbers, and how many there are.
    let error = unsafe { CGGetActiveDisplayList(MOST, displays.as_mut_ptr(), &raw mut count) };
    let displays = displays.iter().take(count as usize);
    error == CGError::Success && displays.copied().any(CGDisplayIsBuiltin)
}

/// Whether the speaker took it. Only for what is one number of four bytes, whole or not.
fn set<T: Copy>(speaker: AudioObjectID, what: AudioObjectPropertySelector, value: T) -> bool {
    let can_be_set = can_set(speaker, what);
    let what = address(what, kAudioObjectPropertyScopeOutput);
    // SAFETY: all pointers are to values that live longer than the call, and the size is that of `value`.
    unsafe {
        can_be_set
            && AudioObjectSetPropertyData(
                speaker,
                NonNull::from(&what),
                0,
                ptr::null(),
                size_of::<T>() as u32,
                NonNull::from(&value).cast(),
            ) == 0
    }
}

#[cfg(test)]
fn loudness() -> Option<f32> {
    let what = address(COMMON_VOLUME, kAudioObjectPropertyScopeOutput);
    ask(speaker()?, &what).map(|it| f32::from_bits(it) * 100.0)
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
    use super::super::taking::MacCamera;
    use super::*;
    use openctrl_core::safety::Rules;

    /// A key does nothing for the speaker in a television, or for most displays of other makers, and nobody hears of it.
    #[test]
    fn a_key_that_may_have_done_nothing_is_not_called_done() {
        use Dial::{Brighter, Darker, Louder, NextTrack, PlayOrPause, Quieter};
        for dial in [Louder, Quieter] {
            for has_own_display in [true, false] {
                assert_eq!(not_seen(dial, true, has_own_display), None, "{dial:?}");
                let why = not_seen(dial, false, has_own_display).unwrap();
                assert!(why.contains("speaker"), "{why}");
            }
        }
        for dial in [Brighter, Darker] {
            for speaker_follows in [true, false] {
                assert_eq!(not_seen(dial, speaker_follows, true), None, "{dial:?}");
                let why = not_seen(dial, speaker_follows, false).unwrap();
                assert!(why.contains("display"), "{why}");
            }
        }
        for dial in [PlayOrPause, NextTrack] {
            assert_eq!(not_seen(dial, false, false), None, "{dial:?}");
        }
    }

    #[test]
    fn what_has_two_states_is_set_and_not_switched() {
        // The mute key switches. Pressed for "mute" while it is quiet already, it would turn the sound on.
        assert_eq!(how(Dial::SoundOff), How::Mute(true));
        assert_eq!(how(Dial::SoundOn), How::Mute(false));
        assert_eq!(how(Dial::DarkMode), How::Dark(true));
        assert_eq!(how(Dial::LightMode), How::Dark(false));
        assert_eq!(how(Dial::Volume(40)), How::Volume(40));
        // One press can hardly be heard, but the next song comes only once.
        assert!(matches!(how(Dial::Louder), How::Key(_, 2)));
        assert!(matches!(how(Dial::NextTrack), How::Key(_, 1)));
        assert!(matches!(how(Dial::PlayOrPause), How::Key(_, 1)));
    }

    #[test]
    fn a_number_for_the_brightness_is_refused_and_says_what_works() {
        let nothing = || panic!("nobody asked for a picture");
        let done = turn(
            Dial::Brightness(40),
            Whose::Person,
            nothing,
            &Signal::default(),
        );
        let Err(Trouble::Failed(why)) = done else {
            panic!("{done:?}")
        };
        assert!(why.contains("\u{201c}darker\u{201d}"), "{why}");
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
    fn the_front_window_of_an_app_is_its_first_real_one() {
        let window = |number, pid, layer, side| Listed {
            number,
            pid,
            layer,
            place: Place {
                width: side,
                height: side,
                ..Place::default()
            },
        };
        let listed = [
            window(1, 7, 25, 300.0),
            window(2, 8, 0, 300.0),
            window(3, 7, 0, 20.0),
            window(4, 7, 0, 300.0),
            window(5, 7, 0, 300.0),
        ];
        assert_eq!(front_window(&listed, 7), Some(4));
        assert_eq!(front_window(&listed, 9), None);
    }

    /// A message stands above the windows, and a small video above everything.
    #[test]
    fn a_window_that_was_looked_at_is_found_in_any_layer() {
        let window = |number, pid, layer, x: f32, width: f32| Listed {
            number,
            pid,
            layer,
            place: Place {
                x,
                y: 50.0,
                width,
                height: 200.0,
            },
        };
        let listed = [
            window(1, 7, 25, 0.0, 30.0),
            window(2, 7, 3, 900.0, 320.0),
            window(3, 8, 0, 100.0, 300.0),
            window(4, 7, 8, 100.0, 300.0),
            window(5, 7, 0, 0.0, 800.0),
            window(6, 7, 0, 0.0, 800.0),
        ];
        let find = |place: &Listed| window_at(&listed, 7, place.place);
        assert_eq!(find(&listed[3]), Some(4));
        assert_eq!(find(&listed[1]), Some(2));
        assert_eq!(find(&listed[4]), Some(5), "the one in front of the two");
        // Not exactly there.
        assert_eq!(find(&window(0, 7, 0, 98.0, 303.0)), Some(4));
        // Never a bar, however near it is.
        assert_eq!(find(&window(0, 7, 0, 0.0, 30.0)), Some(4));
        assert_eq!(window_at(&listed, 9, listed[3].place), None);
        // Two of the same size, one below the other.
        let mut two = [window(1, 7, 0, 0.0, 300.0), window(2, 7, 0, 0.0, 300.0)];
        two[1].place.y = 400.0;
        assert_eq!(window_at(&two, 7, two[1].place), Some(2));
    }

    #[test]
    #[ignore = "takes a picture of the screen"]
    fn the_screenshot_shows_every_display_in_full() {
        let nothing_hidden = Rules::default();
        let (signal, mut camera) = (Signal::default(), MacCamera);
        let look = || Err(Trouble::NoAnswer);
        let pictures = screenshot::of_screen(true, &nothing_hidden, &signal, &mut camera, look);
        let pictures = pictures.expect("a picture");
        assert!(!pictures.is_empty());
        for png in pictures {
            assert!(
                png.starts_with(b"\x89PNG") && png.len() > 10_000,
                "{}",
                png.len()
            );
            if let Some(folder) = std::env::var_os("SCREENSHOT_TO") {
                screenshot::save(folder.as_ref(), &now(), &[png], Whose::Person).unwrap();
            }
        }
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
    #[ignore = "changes the sound of this Mac for a moment"]
    fn the_volume_goes_to_a_number_and_back() {
        let before = loudness().expect("this speaker cannot tell");
        let was_off = is_mute();
        let done = volume(20);
        let (now, is_off) = (loudness(), is_mute());
        volume(before.round() as u8).unwrap();
        if was_off == Some(true) {
            mute(true).unwrap();
        }
        assert_eq!(done, Ok(()));
        assert!(now.is_some_and(|it| (it - 20.0).abs() < 4.0), "{now:?}");
        assert_ne!(is_off, Some(true));
    }

    #[test]
    fn a_key_goes_down_and_up() {
        // As the system itself reports the key for play.
        assert_eq!((data(16, true), data(16, false)), (0x10_0a00, 0x10_0b00));
    }
}
