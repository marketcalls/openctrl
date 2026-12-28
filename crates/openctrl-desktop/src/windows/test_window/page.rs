//! A web page in the window, as far as others can tell: what a browser shows says that it is a document and what its address is.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, IUnknown, Interface, PCWSTR, Result, implement, w};

pub const CLASS: PCWSTR = w!("openctrl-test-page");
pub const ADDRESS: &str = "https://shop.example.com/order";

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

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        if pattern == UIA_ValuePatternId {
            let value: IValueProvider = Address.into();
            return value.cast();
        }
        // Nothing went wrong, and there is nothing.
        Err(windows::core::Error::empty())
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match property {
            _ if property == UIA_ControlTypePropertyId => UIA_DocumentControlTypeId.0.into(),
            _ if property == UIA_NamePropertyId => BSTR::from("Your order").into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        // SAFETY: the window lives as long as the app.
        unsafe { UiaHostProviderFromHwnd(HWND(self.0 as *mut _)) }
    }
}

/// The value of a page is its address.
#[implement(IValueProvider)]
struct Address;

impl IValueProvider_Impl for Address_Impl {
    fn SetValue(&self, _: &PCWSTR) -> Result<()> {
        Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            UIA_E_INVALIDOPERATION.cast_signed(),
        )))
    }

    fn Value(&self) -> Result<BSTR> {
        Ok(BSTR::from(ADDRESS))
    }

    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(true.into())
    }
}
