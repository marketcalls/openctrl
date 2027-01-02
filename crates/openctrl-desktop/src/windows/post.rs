//! Hands keys and clicks over to Windows, and asks what the keyboard and the pointer are doing.

use super::input::{self, Button, Event, Input, marker};
use super::points::{Area, on_square};
use super::system::{self, exists};
use openctrl_core::screen::Trouble;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, DLGC_HASSETSEL, DLGC_WANTCHARS, GUI_INMENUMODE, GUI_POPUPMENUMODE,
    GUI_SYSTEMMENUMODE, GUITHREADINFO, GetClipCursor, GetCursorPos, GetGUIThreadInfo,
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SendNotifyMessageW, WM_CHAR,
    WM_GETDLGCODE, WM_NULL,
};

/// All events of one input at once.
pub fn post(input: &Input) -> Result<(), Trouble> {
    let displays = displays();
    let events: Vec<INPUT> = input.iter().map(|it| event(*it, displays)).collect();
    let _pinned = pressed_at(input).and_then(Pinned::at);
    // SAFETY: the list is valid, and the size is that of one of its entries.
    let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) } as usize;
    match sent {
        _ if sent == events.len() => Ok(()),
        0 => Err(Trouble::NotPermitted(
            "Windows takes no keys and clicks from apps right now, for example because the screen is locked.".into(),
        )),
        _ => {
            for event in input::left_down(&input[..sent]) {
                let release = self::event(event, displays);
                // SAFETY: as above.
                unsafe { SendInput(&[release], size_of::<INPUT>() as i32) };
            }
            Err(Trouble::Unclear)
        }
    }
}

/// Where a button or the wheel does something. All events of one input go to the same place.
fn pressed_at(input: &[Event]) -> Option<(i32, i32)> {
    input.iter().find_map(|it| match it {
        Event::Mouse { at, .. } | Event::Wheel { at, .. } => Some(*at),
        _ => None,
    })
}

/// Until this is dropped, no movement of the mouse takes the pointer away from one pixel.
///
/// Microsoft says that nothing comes in between the events of one `SendInput`. But on Windows 10 a movement of the person does, about
/// once in 500 presses while the mouse moves. Then the press lands where their mouse is, although it carries its own place, and that
/// can be another window. See number 21 in docs/audit/windows/faults.md.
pub struct Pinned {
    /// An app can have set limits of its own, such as a game.
    before: RECT,
}

impl Pinned {
    /// Nothing if Windows does not allow it. Then a press still carries its place, which is nearly always enough.
    pub fn at((x, y): (i32, i32)) -> Option<Pinned> {
        let only = RECT {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
        };
        let mut before = RECT::default();
        // SAFETY: both areas are valid places.
        unsafe { GetClipCursor(&mut before).and_then(|()| ClipCursor(Some(&only))) }.ok()?;
        Some(Pinned { before })
    }
}

impl Drop for Pinned {
    fn drop(&mut self) {
        // SAFETY: the area is a valid place.
        let _ = unsafe { ClipCursor(Some(&self.before)) };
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
    let there = |at, turned, flags| {
        let (x, y) = on_square(at, displays);
        let moves = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        mouse(x, y, turned, moves | flags)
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
        Event::Move { x, y } => there((x, y), 0, MOUSE_EVENT_FLAGS(0)),
        Event::Mouse { button, down, at } => {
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
            there(at, 0, flags)
        }
        // Away from the person is up for the wheel, so down is below zero. To the right is above zero.
        Event::Wheel { down, right: 0, at } => there(at, -down, MOUSEEVENTF_WHEEL),
        Event::Wheel { right, at, .. } => there(at, right, MOUSEEVENTF_HWHEEL),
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

/// Whether the person holds anything that would make something else of a press with the pointer.
pub fn is_anything_held() -> bool {
    is_person_holding() || is_button_held()
}

/// Whether any key or button is down, whichever it is.
pub fn holds_anything() -> bool {
    // SAFETY: only reads a state. The first numbers are the buttons of the mouse, and the last one is no key.
    (1..0xff).any(|it| unsafe { GetAsyncKeyState(it) } < 0)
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

/// Whether the person holds a button of the mouse. Every click of openctrl lets go of it within the same input.
pub fn is_button_held() -> bool {
    let held = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON];
    // SAFETY: only reads a state.
    held.iter()
        .any(|it| unsafe { GetAsyncKeyState(i32::from(it.0)) } < 0)
}

/// Where Windows would give the next key. Windows itself knows that, so no app has to be asked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NextKey {
    front: Option<HWND>,
    /// The part of the window, if it is a window of its own.
    pub focus: HWND,
    /// A letter would choose something from it.
    menu: bool,
}

impl NextKey {
    /// Whether it goes to the part of this app window that hands it on to the page. Right after the app has come to the front, the
    /// window around that part still has it for a moment.
    pub fn is_for_the_page_in(&self, window: HWND) -> bool {
        let hands_on = || system::class(self.focus).starts_with("Chrome_WidgetWin_");
        let is_a_part = self.focus != window && system::root(self.focus) == window;
        !self.menu && is_a_part && hands_on()
    }

    pub fn now() -> NextKey {
        let mut told = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..GUITHREADINFO::default()
        };
        // SAFETY: `told` is a valid place for the answer. Without a thread it is about the one in front.
        let _ = unsafe { GetGUIThreadInfo(0, &mut told) };
        let menus = GUI_INMENUMODE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE;
        NextKey {
            front: system::foreground(),
            focus: told.hwndFocus,
            menu: told.flags & menus != Default::default(),
        }
    }
}

/// Sends this message and waits for the answer. Nothing if there is none in time.
fn ask(window: HWND, message: u32, limit: Duration) -> Option<usize> {
    let (limit, mut answer) = (limit.as_millis() as u32, 0);
    let (how, into) = (SMTO_ABORTIFHUNG, Some(&raw mut answer));
    // SAFETY: the messages of this module carry nothing, and `answer` is a valid place.
    let answered =
        unsafe { SendMessageTimeoutW(window, message, WPARAM(0), LPARAM(0), how, limit, into) };
    (answered.0 != 0).then_some(answer)
}

/// Whether the app answers. It answers before it takes the keys that wait, so this says nothing about those. See [`has_taken`].
pub fn has_kept_up(window: HWND, limit: Duration) -> bool {
    ask(window, WM_NULL, limit).is_some()
}

/// Waits until the window has taken a key or a click of so many events.
///
/// An app asks Windows for one thing after the other, and each time it first answers what it was asked. So between two answers
/// it gets on by at least one thing, if there is one. A letter makes three: the key goes down, the letter, and the key goes up.
/// After more answers than there can be things, nothing is left. Measured: the answer after the letter comes when the app is
/// done with it, and from the fourth on they take no time.
pub fn has_taken(window: HWND, events: usize, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    (0..events * 2 + 4).all(|_| {
        let left = end.saturating_duration_since(Instant::now());
        // Whatever waits for a window that is gone waits for nothing.
        !left.is_zero() && has_kept_up(window, left) || !exists(window)
    })
}

/// Whether this window is a field that takes letters as messages, as the classic ones do. It has to say so itself.
pub fn takes_letters(field: HWND) -> bool {
    let wanted = DLGC_WANTCHARS | DLGC_HASSETSEL;
    let says = ask(field, WM_GETDLGCODE, super::uia::ANSWER);
    says.is_some_and(|it| it as u32 & wanted == wanted)
}

/// Gives a half of a letter to the field itself. It gets there or nowhere, whatever comes to the front, and is there when this
/// comes back.
pub fn hand_over(field: HWND, unit: u16, limit: Duration) -> Result<(), Trouble> {
    // SAFETY: the message carries the letter and how often it was typed. If it leads to a question, the field answers this only
    // after that, so nobody waits for the answer.
    unsafe { SendNotifyMessageW(field, WM_CHAR, WPARAM(unit.into()), LPARAM(1)) }
        .map_err(|_| Trouble::Gone)?;
    // An app takes what it is sent in order.
    has_kept_up(field, limit)
        .then_some(())
        .ok_or(Trouble::Unclear)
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
            assert_eq!(
                // SAFETY: both are events of the keyboard.
                unsafe { event(one, displays()).Anonymous.ki }.dwExtraInfo,
                marker()
            );
        }
        for one in [
            Event::Move { x: 1, y: 1 },
            Event::Wheel {
                down: 120,
                right: 0,
                at: (1, 1),
            },
        ] {
            assert_eq!(
                // SAFETY: both are events of the mouse.
                unsafe { event(one, displays()).Anonymous.mi }.dwExtraInfo,
                marker()
            );
        }
    }

    /// A button or a turn without a place would be wherever the hand of the person has just moved the pointer.
    #[test]
    fn a_button_and_the_wheel_go_to_their_place_in_one_event() {
        let (x, y) = on_square((7, 9), displays());
        let at = (7, 9);
        let button = Button::Left;
        let all = [true, false].map(|down| Event::Mouse { button, down, at });
        let turns = [(120, 0), (0, 120)].map(|(down, right)| Event::Wheel { down, right, at });
        for one in all.into_iter().chain(turns) {
            // SAFETY: all of them are events of the mouse.
            let sent = unsafe { event(one, displays()).Anonymous.mi };
            assert_eq!((sent.dx, sent.dy), (x, y), "{one:?}");
            let there = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
            assert_eq!(sent.dwFlags & there, there, "{one:?}");
            assert_ne!(sent.dwFlags, there, "{one:?}");
        }
    }
}
