//! Hands keys and clicks over to Windows, and asks what the keyboard and the pointer are doing.

use super::input::{Button, Event, Input, marker};
use super::points::{Area, on_square};
use openctrl_core::screen::Trouble;
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL,
};

/// All events of one input at once, so that nothing gets in between.
pub fn post(input: &Input) -> Result<(), Trouble> {
    let displays = displays();
    let events: Vec<INPUT> = input.iter().map(|it| event(*it, displays)).collect();
    // SAFETY: the list is valid, and the size is that of one of its entries.
    let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) } as usize;
    match sent {
        _ if sent == events.len() => Ok(()),
        0 => Err(Trouble::NotPermitted(
            "Windows takes no keys and clicks from apps right now, for example because the screen is locked.".into(),
        )),
        _ => Err(Trouble::Unclear),
    }
}

/// All displays together, in pixels.
fn displays() -> Area {
    // SAFETY: only reads numbers.
    let [left, top, width, height] = [
        SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
        SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN,
    ]
    .map(|it| unsafe { GetSystemMetrics(it) });
    Area {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn event(event: Event, displays: Area) -> INPUT {
    let up = |down: bool| {
        if down {
            KEYBD_EVENT_FLAGS(0)
        } else {
            KEYEVENTF_KEYUP
        }
    };
    match event {
        Event::Key {
            code,
            extended,
            down,
        } => {
            let extended = if extended {
                KEYEVENTF_EXTENDEDKEY
            } else {
                KEYBD_EVENT_FLAGS(0)
            };
            // SAFETY: only looks up a number. Games and remote desktops look at this one.
            let scan = unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VK_TO_VSC) } as u16;
            keyboard(code, scan, extended | up(down))
        }
        Event::Letter { unit, down } => keyboard(0, unit, KEYEVENTF_UNICODE | up(down)),
        Event::Move { x, y } => {
            let (x, y) = on_square((x, y), displays);
            let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
            mouse(x, y, 0, flags)
        }
        Event::Mouse { button, down } => {
            // For a person who has swapped the buttons, Windows swaps these again.
            // SAFETY: only reads a state.
            let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
            let left = (button == Button::Left) != swapped;
            let flags = match (left, down) {
                (true, true) => MOUSEEVENTF_LEFTDOWN,
                (true, false) => MOUSEEVENTF_LEFTUP,
                (false, true) => MOUSEEVENTF_RIGHTDOWN,
                (false, false) => MOUSEEVENTF_RIGHTUP,
            };
            mouse(0, 0, 0, flags)
        }
        // Away from the person is up for the wheel, so down is below zero. To the right is above zero.
        Event::Wheel { down, right: 0 } => mouse(0, 0, -down, MOUSEEVENTF_WHEEL),
        Event::Wheel { right, .. } => mouse(0, 0, right, MOUSEEVENTF_HWHEEL),
    }
}

fn keyboard(code: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: marker(),
            },
        },
    }
}

fn mouse(x: i32, y: i32, turned: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x,
                dy: y,
                mouseData: turned.cast_unsigned(),
                dwFlags: flags,
                time: 0,
                dwExtraInfo: marker(),
            },
        },
    }
}

/// Moves nothing. Windows lets only the program with the last input bring a window to the front.
pub fn take_part() {
    let nothing = mouse(0, 0, 0, MOUSEEVENTF_MOVE);
    // SAFETY: as in `post`.
    unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
}

/// Whether the person holds a key that would turn typing into shortcuts.
pub fn is_person_holding() -> bool {
    let held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN];
    // SAFETY: only reads a state.
    held.iter()
        .any(|it| unsafe { GetAsyncKeyState(i32::from(it.0)) } < 0)
}

/// Whether the app has taken in everything that it was sent before.
pub fn has_kept_up(window: HWND, limit: std::time::Duration) -> bool {
    let limit = limit.as_millis() as u32;
    // SAFETY: this message means nothing to any window.
    let answered = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            limit,
            None,
        )
    };
    answered.0 != 0
}

pub fn pointer() -> Option<(i32, i32)> {
    let mut point = POINT::default();
    // SAFETY: `point` is a valid place for the answer.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some((point.x, point.y))
}

/// The key for a character on the keyboard that this thread of an app uses, and whether it needs Shift. Nothing if it needs
/// more than that.
pub fn on_keyboard(thread: u32) -> impl Fn(char) -> Option<(u16, bool)> {
    // SAFETY: only asks. An unknown thread gives the usual keyboard.
    let layout = unsafe { GetKeyboardLayout(thread) };
    move |character| {
        let mut units = [0; 2];
        let [unit] = character.encode_utf16(&mut units) else {
            return None;
        };
        // SAFETY: only looks up a number.
        let found = unsafe { VkKeyScanExW(*unit, layout) };
        let [code, held] = found.to_le_bytes();
        (found != -1 && held <= 1).then_some((u16::from(code), held == 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_on_the_keyboard_and_other_signs_may_not_be() {
        let keyboard = on_keyboard(0);
        assert_eq!(keyboard('a'), Some((0x41, false)));
        assert_eq!(keyboard('👋'), None);
    }

    #[test]
    fn every_event_carries_the_mark() {
        let all = [
            Event::Key {
                code: 0x41,
                extended: false,
                down: true,
            },
            Event::Letter {
                unit: 0x41,
                down: false,
            },
        ];
        for one in all {
            // SAFETY: both are events of the keyboard.
            assert_eq!(
                unsafe { event(one, displays()).Anonymous.ki }.dwExtraInfo,
                marker()
            );
        }
        for one in [
            Event::Move { x: 1, y: 1 },
            Event::Wheel {
                down: 120,
                right: 0,
            },
        ] {
            // SAFETY: both are events of the mouse.
            assert_eq!(
                unsafe { event(one, displays()).Anonymous.mi }.dwExtraInfo,
                marker()
            );
        }
    }
}
