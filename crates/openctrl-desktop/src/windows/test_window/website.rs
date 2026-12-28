//! What a browser notes on the window of an app that it made out of a website.

use super::WEBSITE;
use windows::Win32::Foundation::{HWND, PROPERTYKEY};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::SHStrDupW;
use windows::core::{GUID, HSTRING};

pub fn note_on(window: HWND) {
    // SAFETY: the window belongs to this thread. Each text is a copy that belongs to its value.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let about: IPropertyStore = SHGetPropertyStoreForWindow(window).unwrap();
        // How it starts, what it is called, and at the end which entry it belongs to.
        for (pid, text) in [
            (2, "notepad.exe"),
            (4, WEBSITE),
            (5, "Browser._crx_openctrltest"),
        ] {
            let key = PROPERTYKEY {
                fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
                pid,
            };
            about.SetValue(&key, &value(text)).unwrap();
        }
    }
}

unsafe fn value(text: &str) -> PROPVARIANT {
    // SAFETY: the copy is made the way in which the value frees it.
    let copy = unsafe { SHStrDupW(&HSTRING::from(text)) }.unwrap();
    let inside = PROPVARIANT_0_0 {
        vt: VT_LPWSTR,
        Anonymous: PROPVARIANT_0_0_0 { pwszVal: copy },
        ..PROPVARIANT_0_0::default()
    };
    PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(inside),
        },
    }
}
