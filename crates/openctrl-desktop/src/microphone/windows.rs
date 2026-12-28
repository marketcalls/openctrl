//! What only Windows can say about a microphone: its name and how it is connected.

use super::{Kind, Permission};
use std::sync::Once;
use windows::Win32::Devices::FunctionDiscovery::{
    PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName,
};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoIncrementMTAUsage, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{HSTRING, Result};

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
    Permission::Allowed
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

    #[test]
    fn a_microphone_that_is_not_there_has_no_properties() {
        prepare();
        assert!(properties("no such microphone").is_err());
    }
}
