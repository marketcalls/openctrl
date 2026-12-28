//! A question that the app draws inside its own window, as many apps of today do. The window stays switched on, and only what the
//! app tells others about itself says that this is a dialog.

use super::name;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BSTR, IUnknown, PCWSTR, Result, implement, w};

pub const CLASS: PCWSTR = w!("openctrl-test-question");
pub const QUESTION: usize = 119;

pub fn register() {
    let about = WNDCLASSW {
        lpfnWndProc: Some(on_message),
        lpszClassName: CLASS,
        ..WNDCLASSW::default()
    };
    // SAFETY: the function has the right shape, and the name is a constant.
    assert_ne!(unsafe { RegisterClassW(&about) }, 0);
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    // SAFETY: every call is about this window, which belongs to this thread.
    unsafe {
        if message == WM_GETOBJECT && second.0 as i32 == UiaRootObjectId {
            let told: IRawElementProviderSimple = Told(window.0 as usize).into();
            return UiaReturnRawElementProvider(window, first, second, &told);
        }
        DefWindowProcW(window, message, first, second)
    }
}

/// What it says about itself.
#[implement(IRawElementProviderSimple)]
struct Told(usize);

impl IRawElementProviderSimple_Impl for Told_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        // Nothing went wrong, and there is nothing.
        Err(windows::core::Error::empty())
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match property {
            _ if property == UIA_ControlTypePropertyId => UIA_PaneControlTypeId.0.into(),
            _ if property == UIA_NamePropertyId => name(QUESTION).into(),
            _ if property == UIA_IsDialogPropertyId => true.into(),
            // Older versions of Windows do not know the one above.
            _ if property == UIA_AriaRolePropertyId => BSTR::from("dialog").into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        // SAFETY: the window lives as long as the app.
        unsafe { UiaHostProviderFromHwnd(HWND(self.0 as *mut _)) }
    }
}
