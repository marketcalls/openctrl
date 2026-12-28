//! An empty area that tells what the mouse does in it, as the sheet of a drawing app.

use super::say;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub const CLASS: PCWSTR = w!("openctrl-test-sheet");
/// The left button is down, as Windows says it with every movement.
const HELD: usize = 1;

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
    let place = second.0 as u32;
    let (x, y) = ((place & 0xffff) as u16 as i16, (place >> 16) as u16 as i16);
    let tell = |what: &str| say("sheet", &format!("{what} {x} {y}"));
    // SAFETY: every call is about this window, which belongs to this thread.
    unsafe {
        match message {
            WM_LBUTTONDOWN => {
                SetCapture(window);
                tell("down");
            }
            WM_MOUSEMOVE if first.0 & HELD != 0 => tell("held"),
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                tell("up");
            }
            _ => return DefWindowProcW(window, message, first, second),
        }
    }
    LRESULT(0)
}
