//! What only the Mac can say about a microphone: how it is connected, and whether openctrl may use it.

use super::{Kind, Permission};
use block2::RcBlock;
use cpal::traits::DeviceTrait;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaType, AVMediaTypeAudio};
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertySelector,
    kAudioDevicePropertyDeviceIsRunningSomewhere, kAudioDevicePropertyTransportType,
    kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE,
    kAudioDeviceTransportTypeBuiltIn, kAudioDeviceTransportTypeDisplayPort,
    kAudioDeviceTransportTypeFireWire, kAudioDeviceTransportTypeHDMI, kAudioDeviceTransportTypePCI,
    kAudioDeviceTransportTypeThunderbolt, kAudioDeviceTransportTypeUSB,
    kAudioDeviceTransportTypeUnknown, kAudioHardwareNoError,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyProcessObjectList,
    kAudioHardwarePropertyTranslateUIDToDevice, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject, kAudioObjectUnknown,
    kAudioProcessPropertyBundleID, kAudioProcessPropertyIsRunningInput,
    kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyPID,
};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_foundation::{NSBundle, NSString, ns_string};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{self, NonNull};

pub const SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";

pub fn prepare() {}

pub fn describe(device: &cpal::Device, id: &str) -> Option<(String, Kind)> {
    let name = device.description().ok()?.name().to_owned();
    Some((name, transport(id).map_or(Kind::Unknown, kind)))
}

#[allow(non_upper_case_globals)]
fn kind(transport: u32) -> Kind {
    match transport {
        kAudioDeviceTransportTypeBuiltIn => Kind::BuiltIn,
        kAudioDeviceTransportTypeBluetooth | kAudioDeviceTransportTypeBluetoothLE => {
            Kind::Bluetooth
        }
        kAudioDeviceTransportTypeUSB
        | kAudioDeviceTransportTypeThunderbolt
        | kAudioDeviceTransportTypePCI
        | kAudioDeviceTransportTypeFireWire
        | kAudioDeviceTransportTypeHDMI
        | kAudioDeviceTransportTypeDisplayPort => Kind::Cable,
        kAudioDeviceTransportTypeUnknown => Kind::Unknown,
        // A phone, a program, several devices taken together, or something new
        _ => Kind::Elsewhere,
    }
}

fn transport(id: &str) -> Option<u32> {
    let id = CFString::from_str(id);
    let id: *const CFString = &*id;
    let device: AudioObjectID = property(
        kAudioObjectSystemObject as AudioObjectID,
        kAudioHardwarePropertyTranslateUIDToDevice,
        Some(&id),
    )?;
    if device == kAudioObjectUnknown {
        return None;
    }
    property(device, kAudioDevicePropertyTransportType, None)
}

/// Programs that only have a player open, but are silent, do not count.
pub fn computer_plays() -> bool {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let own = std::process::id();
    let programs = numbers(system, kAudioHardwarePropertyProcessObjectList);
    let Some(programs) = programs else {
        // Before macOS 14.2. Our own microphone can be a part of the same device, so this may say yes too often.
        let speaker = property(system, kAudioHardwarePropertyDefaultOutputDevice, None);
        let runs = |id| property(id, kAudioDevicePropertyDeviceIsRunningSomewhere, None);
        return speaker.and_then(runs) == Some(1);
    };
    programs.into_iter().any(|program| {
        property(program, kAudioProcessPropertyIsRunningOutput, None) == Some(1)
            && property(program, kAudioProcessPropertyPID, None) != Some(own)
    })
}

/// The programs that play something right now.
pub fn players() -> Vec<u32> {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let programs = numbers(system, kAudioHardwarePropertyProcessObjectList).unwrap_or_default();
    let plays =
        |program: &u32| property(*program, kAudioProcessPropertyIsRunningOutput, None) == Some(1);
    let playing = programs.into_iter().filter(plays);
    playing
        .filter_map(|it| property(it, kAudioProcessPropertyPID, None))
        .collect()
}

/// The programs that record right now, with what the system knows them by. None before macOS 14.2, which does not tell.
pub fn recorders() -> Vec<(u32, Option<String>)> {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let programs = numbers(system, kAudioHardwarePropertyProcessObjectList).unwrap_or_default();
    let records =
        |program: &u32| property(*program, kAudioProcessPropertyIsRunningInput, None) == Some(1);
    let describe = |program| {
        let pid = property(program, kAudioProcessPropertyPID, None)?;
        Some((pid, name(program, kAudioProcessPropertyBundleID)))
    };
    let recording = programs.into_iter().filter(records);
    recording.filter_map(describe).collect()
}

/// From macOS 14.2 on.
pub fn tells_who_records() -> bool {
    let system = kAudioObjectSystemObject as AudioObjectID;
    numbers(system, kAudioHardwarePropertyProcessObjectList).is_some()
}

/// The file that this process runs.
pub fn file(pid: u32) -> Option<PathBuf> {
    crate::mac::system::program(pid)
}

fn name(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Option<String> {
    let address = AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut text: *mut CFString = ptr::null_mut();
    let mut size = size_of_val(&text) as u32;
    // SAFETY: every pointer is valid during the call, and `size` says how much room there is.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut text).cast(),
        )
    };
    let text = NonNull::new(text).filter(|_| status == kAudioHardwareNoError)?;
    // SAFETY: the system gives a text that belongs to whoever asked.
    Some(unsafe { CFRetained::from_raw(text) }.to_string())
}

/// Nothing if this macOS does not know the property.
fn numbers(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Option<Vec<u32>> {
    let address = AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut size = 0_u32;
    // SAFETY: every pointer is valid during the call.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        )
    };
    if status != kAudioHardwareNoError {
        return None;
    }
    let mut numbers = vec![0_u32; size as usize / size_of::<u32>()];
    let mut size = size_of_val(&numbers[..]) as u32;
    // SAFETY: every pointer is valid during the call, and `size` says how much room there is.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut numbers[..]).cast(),
        )
    };
    // It can have become shorter between the two questions.
    numbers.truncate(size as usize / size_of::<u32>());
    (status == kAudioHardwareNoError).then_some(numbers)
}

/// All properties that are read here are one number of 32 bits.
fn property(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    about: Option<&*const CFString>,
) -> Option<u32> {
    let address = AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut value = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: every pointer is valid during the call, and `size` says how much room there is.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            about.map_or(0, |about| size_of_val(about) as u32),
            about.map_or(ptr::null(), |about| ptr::from_ref(about).cast::<c_void>()),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == kAudioHardwareNoError).then_some(value)
}

pub fn permission() -> Permission {
    // SAFETY: a constant of the system.
    permission_for(unsafe { AVMediaTypeAudio })
}

/// Also for the camera, because the system has one answer for each of the two: `AVMediaTypeAudio` and `AVMediaTypeVideo`.
pub fn permission_for(kind: Option<&AVMediaType>) -> Permission {
    let Some(kind) = kind else {
        return Permission::Refused;
    };
    // SAFETY: the only two kinds that this call takes are sound and pictures, and nobody gives it another one.
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(kind) };
    match status {
        AVAuthorizationStatus::Authorized => Permission::Allowed,
        AVAuthorizationStatus::NotDetermined => Permission::NotAsked,
        _ => Permission::Refused,
    }
}

pub fn ask(answer: impl Fn(Permission) + Send + 'static) {
    let reason = ns_string!("NSMicrophoneUsageDescription");
    // SAFETY: a constant of the system.
    ask_for(unsafe { AVMediaTypeAudio }, reason, answer);
}

/// `reason` is the entry in which the app has written down why it asks.
pub fn ask_for(
    kind: Option<&AVMediaType>,
    reason: &NSString,
    answer: impl Fn(Permission) + Send + 'static,
) {
    let now = permission_for(kind);
    let (Permission::NotAsked, true, Some(kind)) = (now, can_ask(reason), kind) else {
        answer(now);
        return;
    };
    let block = RcBlock::new(move |allowed: Bool| {
        answer(match allowed.as_bool() {
            true => Permission::Allowed,
            false => Permission::Refused,
        });
    });
    // SAFETY: the system calls the block once, on another thread, and what it holds may go there.
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(kind, &block) };
}

/// The system ends an app that asks without having written down why. A program in a terminal asks in the name of the terminal.
fn can_ask(reason: &NSString) -> bool {
    let bundle = NSBundle::mainBundle();
    let reason = bundle.objectForInfoDictionaryKey(reason);
    bundle.bundleIdentifier().is_none() || reason.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::traits::HostTrait;
    use objc2_core_audio::{
        kAudioDeviceTransportTypeAggregate, kAudioDeviceTransportTypeContinuityCaptureWireless,
        kAudioDeviceTransportTypeVirtual,
    };

    #[test]
    fn a_headset_is_told_from_a_microphone_on_the_desk() {
        assert_eq!(kind(kAudioDeviceTransportTypeBluetooth), Kind::Bluetooth);
        assert_eq!(kind(kAudioDeviceTransportTypeBluetoothLE), Kind::Bluetooth);
        assert_eq!(kind(kAudioDeviceTransportTypeBuiltIn), Kind::BuiltIn);
        assert_eq!(kind(kAudioDeviceTransportTypeUSB), Kind::Cable);
        for elsewhere in [
            kAudioDeviceTransportTypeAggregate,
            kAudioDeviceTransportTypeContinuityCaptureWireless,
            kAudioDeviceTransportTypeVirtual,
        ] {
            assert_eq!(kind(elsewhere), Kind::Elsewhere);
        }
    }

    /// Loudspeakers too, because not every Mac has a microphone.
    #[test]
    fn the_system_says_how_each_device_is_connected() {
        for device in cpal::default_host().devices().unwrap() {
            let id = device.id().unwrap();
            assert!(transport(id.id()).is_some());
            let (name, _) = describe(&device, id.id()).unwrap();
            assert!(!name.is_empty());
        }
    }

    #[test]
    fn a_microphone_that_is_not_there_has_no_connection() {
        assert_eq!(transport("no such microphone"), None);
    }

    /// Only reads. What runs on this Mac right now is not for a test to say.
    #[test]
    fn the_system_names_the_programs_that_use_sound() {
        let system = kAudioObjectSystemObject as AudioObjectID;
        let programs = numbers(system, kAudioHardwarePropertyProcessObjectList).unwrap_or_default();
        let named = programs.iter().filter(|program| {
            assert!(property(**program, kAudioProcessPropertyIsRunningInput, None).is_some());
            name(**program, kAudioProcessPropertyBundleID).is_some()
        });
        assert!(programs.is_empty() || named.count() > 0);
        assert_eq!(name(system, kAudioProcessPropertyBundleID), None);
        let own = std::process::id();
        assert!(recorders().iter().all(|(pid, _)| *pid != own));
        assert_eq!(file(own), std::env::current_exe().ok());
    }

    /// Only reads, so nobody is asked.
    #[test]
    fn the_state_of_the_permission_can_be_read() {
        assert_eq!(permission(), permission());
    }
}
