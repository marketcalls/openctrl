//! A field that the app draws itself, as browsers and many apps of today do. To Windows it is an empty window that gets keys,
//! and it tells others only what it wants to.

use super::{Special, name, think, took};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, IUnknown, IUnknownImpl, Interface, PCWSTR, Result, implement, w};

pub const CLASS: PCWSTR = w!("openctrl-test-drawn");
pub const DRAWN: usize = 117;

static TEXT: Mutex<Vec<u16>> = Mutex::new(Vec::new());
/// To the part of the app that shows the letters, if that is another one than the part that gets them.
static LATER: OnceLock<Sender<u16>> = OnceLock::new();

pub fn register(special: Special) {
    let about = WNDCLASSW {
        lpfnWndProc: Some(on_message),
        lpszClassName: CLASS,
        ..WNDCLASSW::default()
    };
    // SAFETY: the function has the right shape, and the name is a constant.
    assert_ne!(unsafe { RegisterClassW(&about) }, 0);
    if special.late {
        let (send, letters) = channel();
        LATER.set(send).unwrap();
        thread::spawn(move || {
            for letter in letters {
                thread::sleep(Duration::from_millis(5));
                add(letter);
            }
        });
    }
}

fn add(letter: u16) {
    think();
    let mut text = TEXT.lock().unwrap();
    text.push(letter);
    if Special::of_this_window().caret {
        // SAFETY: only moves the caret of this thread.
        let _ = unsafe { SetCaretPos(text.len() as i32 % 20 * 7, 0) };
    }
    drop(text);
    took(DRAWN);
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    // SAFETY: every call is about this window, which belongs to this thread.
    unsafe {
        match message {
            WM_GETDLGCODE => return LRESULT((DLGC_WANTCHARS | DLGC_WANTARROWS) as isize),
            WM_LBUTTONDOWN => {
                let _ = SetFocus(Some(window));
            }
            WM_SETFOCUS if Special::of_this_window().caret => {
                CreateCaret(window, None, 1, 16).unwrap();
            }
            WM_KILLFOCUS => {
                // There may be none.
                let _ = DestroyCaret();
            }
            WM_CHAR => {
                let letter = first.0 as u16;
                match LATER.get() {
                    Some(later) => later.send(letter).unwrap(),
                    None => add(letter),
                }
            }
            WM_GETOBJECT if second.0 as i32 == UiaRootObjectId => {
                let told: IRawElementProviderSimple = Told(window.0 as usize).into();
                return UiaReturnRawElementProvider(window, first, second, &told);
            }
            _ => return DefWindowProcW(window, message, first, second),
        }
    }
    LRESULT(0)
}

/// What it says about itself.
#[implement(IRawElementProviderSimple, IValueProvider)]
struct Told(usize);

impl IRawElementProviderSimple_Impl for Told_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        if pattern == UIA_ValuePatternId && !Special::of_this_window().blind {
            return self.as_interface::<IValueProvider>().cast();
        }
        // Nothing went wrong, and there is nothing.
        Err(windows::core::Error::empty())
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match property {
            _ if property == UIA_ControlTypePropertyId => UIA_EditControlTypeId.0.into(),
            _ if property == UIA_NamePropertyId => name(DRAWN).into(),
            _ if property == UIA_IsKeyboardFocusablePropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        // SAFETY: the window lives as long as the app.
        unsafe { UiaHostProviderFromHwnd(HWND(self.0 as *mut _)) }
    }
}

impl IValueProvider_Impl for Told_Impl {
    fn SetValue(&self, text: &PCWSTR) -> Result<()> {
        // SAFETY: Windows passes a text that ends with a zero.
        *TEXT.lock().unwrap() = unsafe { text.as_wide() }.to_vec();
        Ok(())
    }

    fn Value(&self) -> Result<BSTR> {
        Ok(BSTR::from_wide(&TEXT.lock().unwrap()))
    }

    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
}
