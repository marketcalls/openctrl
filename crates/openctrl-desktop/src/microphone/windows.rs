//! What only Windows can say about a microphone: its name and how it is connected.

use super::{Kind, Permission};
use std::path::PathBuf;
use std::sync::Once;
use windows::Security::Authorization::AppCapabilityAccess::{
    AppCapability, AppCapabilityAccessStatus,
};
use windows::Win32::Devices::FunctionDiscovery::{
    PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName,
};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2,
    IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoIncrementMTAUsage, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{HSTRING, Interface, Result};

pub const SETTINGS: &str = "ms-settings:privacy-microphone";

/// Keeps the part of the system that knows the devices in memory. `cpal` holds on to it from whichever thread was first, and it
/// would vanish together with that thread.
pub fn prepare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: takes nothing, and is never undone.
        let _ = unsafe { CoIncrementMTAUsage() };
    });
}

pub fn describe(_device: &cpal::Device, id: &str) -> Option<(String, Kind)> {
    let properties = properties(id).ok()?;
    let text = |key| {
        // SAFETY: `key` is a constant of the system.
        let value = unsafe { properties.GetValue(key) }.ok()?;
        Some(value.to_string()).filter(|text| !text.is_empty())
    };
    let name = text(&PKEY_Device_FriendlyName).unwrap_or_else(|| "Microphone".into());
    let kind = text(&PKEY_Device_EnumeratorName).map_or(Kind::Unknown, |by| kind(&by));
    Some((name, kind))
}

fn properties(id: &str) -> Result<IPropertyStore> {
    // SAFETY: `prepare` made this part of the system ready for every thread.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices
            .GetDevice(&HSTRING::from(id))?
            .OpenPropertyStore(STGM_READ)
    }
}

/// How loud the speakers are at this moment. Below this nobody hears anything.
const SILENT: f32 = 0.000_5;

pub fn computer_plays() -> bool {
    prepare();
    // SAFETY: `prepare` made this part of the system ready for every thread, and only a number is read.
    let peak = unsafe {
        let devices: Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL);
        devices
            .and_then(|devices| devices.GetDefaultAudioEndpoint(eRender, eMultimedia))
            .and_then(|speaker| speaker.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None))
            .and_then(|meter| meter.GetPeakValue())
    };
    peak.is_ok_and(|peak| peak > SILENT) // without speakers nothing plays
}

/// The programs that record right now, from any microphone. Windows knows no other name for them.
pub fn recorders() -> Vec<(u32, Option<String>)> {
    prepare();
    let microphones = || -> Result<Vec<IMMDevice>> {
        // SAFETY: `prepare` made this part of the system ready for every thread.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let all = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            Ok((0..all.GetCount()?)
                .filter_map(|at| all.Item(at).ok())
                .collect())
        }
    };
    let microphones = microphones().unwrap_or_default();
    // One that has just been pulled out must not hide the others.
    let recorders = microphones
        .iter()
        .flat_map(|it| recorders_of(it).unwrap_or_default());
    recorders.map(|pid| (pid, None)).collect()
}

fn recorders_of(microphone: &IMMDevice) -> Result<Vec<u32>> {
    // SAFETY: as above, and it only reads.
    unsafe {
        let manager: IAudioSessionManager2 = microphone.Activate(CLSCTX_ALL, None)?;
        let all = manager.GetSessionEnumerator()?;
        let recorder = |at| {
            let session = all.GetSession(at).ok()?;
            let is_on = session.GetState().ok()? == AudioSessionStateActive;
            let session = session.cast::<IAudioSessionControl2>().ok()?;
            session.GetProcessId().ok().filter(|_| is_on)
        };
        Ok((0..all.GetCount()?).filter_map(recorder).collect())
    }
}

pub fn tells_who_records() -> bool {
    true
}

/// The file that this process runs.
pub fn file(pid: u32) -> Option<PathBuf> {
    crate::windows::system::program(pid).map(PathBuf::from)
}

/// `by` is the part of the system that found the device.
fn kind(by: &str) -> Kind {
    match by.to_ascii_uppercase().as_str() {
        "HDAUDIO" | "INTELAUDIO" => Kind::BuiltIn,
        "USB" => Kind::Cable,
        // There are several, such as one for music and one for talking.
        by if by.starts_with("BTH") => Kind::Bluetooth,
        "ROOT" | "SW" | "SWD" | "MMDEVAPI" => Kind::Elsewhere,
        _ => Kind::Unknown,
    }
}

pub fn permission() -> Permission {
    let microphone = AppCapability::Create(&HSTRING::from("microphone"));
    meant(microphone.and_then(|it| it.CheckAccess()))
}

/// Only a clear no counts. Older versions of Windows cannot answer, and some new ones ask the person when a recording starts.
fn meant(answer: Result<AppCapabilityAccessStatus>) -> Permission {
    match answer {
        Ok(AppCapabilityAccessStatus::DeniedByUser | AppCapabilityAccessStatus::DeniedBySystem) => {
            Permission::Refused
        }
        _ => Permission::Allowed,
    }
}

pub fn ask(answer: impl Fn(Permission) + Send + 'static) {
    answer(permission());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headset_is_told_from_a_microphone_on_the_desk() {
        for headset in ["BTHENUM", "BTHHFENUM", "BTHLEDevice", "bthhfenum"] {
            assert_eq!(kind(headset), Kind::Bluetooth, "{headset}");
        }
        assert_eq!(kind("HDAUDIO"), Kind::BuiltIn);
        assert_eq!(kind("INTELAUDIO"), Kind::BuiltIn);
        assert_eq!(kind("USB"), Kind::Cable);
        assert_eq!(kind("ROOT"), Kind::Elsewhere);
        assert_eq!(kind("something new"), Kind::Unknown);
    }

    /// The settings show the way to the switch only after a no.
    #[test]
    fn only_a_clear_no_of_windows_is_a_no() {
        use AppCapabilityAccessStatus as Status;
        for no in [Status::DeniedByUser, Status::DeniedBySystem] {
            assert_eq!(meant(Ok(no)), Permission::Refused, "{no:?}");
        }
        for other in [
            Status::Allowed,
            Status::NotDeclaredByApp,
            Status::UserPromptRequired,
        ] {
            assert_eq!(meant(Ok(other)), Permission::Allowed, "{other:?}");
        }
        let unknown = windows::core::Error::from_hresult(windows::core::HRESULT(-1));
        assert_eq!(meant(Err(unknown)), Permission::Allowed);
        // Whatever the answer is here, `ask` could not show a question.
        assert_ne!(permission(), Permission::NotAsked);
    }

    /// Only reads, and a server may have no microphone at all.
    #[test]
    fn openctrl_does_not_record_by_looking_who_does() {
        let own = std::process::id();
        assert!(recorders().iter().all(|(pid, _)| *pid != own));
        let name = |file: Option<PathBuf>| file?.file_name().map(|name| name.to_ascii_lowercase());
        assert_eq!(name(file(own)), name(std::env::current_exe().ok()));
    }

    #[test]
    fn a_microphone_that_is_not_there_has_no_properties() {
        prepare();
        assert!(properties("no such microphone").is_err());
    }
}
