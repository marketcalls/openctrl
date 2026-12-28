//! Watches the keys on Windows with a low-level hook. The system calls it on the thread of the watcher, while that one takes
//! its messages. It sees no keys while the window of an administrator is in front.

use super::{Seen, Watched};
use openctrl_core::hold::{HoldKey, Now};
use openctrl_core::settings::Keys;
use std::cell::{Cell, RefCell};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, LPARAM, LRESULT, WAIT_FAILED, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentThread, SetEvent, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_LBUTTON, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MBUTTON, VK_RBUTTON, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};
use windows::core::{PCWSTR, Result};

/// How often the watcher puts itself back. The system takes one off that answered too late, such as after a long sleep, and says
/// nothing about it.
const RENEWED: Duration = Duration::from_secs(1);

/// Some laptops have no right Control key. The right Alt key is missing on purpose: many keyboards type letters with it, and
/// letting go of it opens the menu of many apps, so the field would lose the caret.
pub const CHOICES: &[HoldKey] = &[
    HoldKey::RightControl,
    HoldKey::Shortcut(Keys::ControlAltSpace),
    HoldKey::Shortcut(Keys::MainShiftSpace),
];

const SHIFT: u8 = 1;
const CONTROL: u8 = 2;
const ALT: u8 = 4;
const WINDOWS: u8 = 8;

const MODIFIERS: [(VIRTUAL_KEY, u8); 8] = [
    (VK_LSHIFT, SHIFT),
    (VK_RSHIFT, SHIFT),
    (VK_LCONTROL, CONTROL),
    (VK_RCONTROL, CONTROL),
    (VK_LMENU, ALT),
    (VK_RMENU, ALT),
    (VK_LWIN, WINDOWS),
    (VK_RWIN, WINDOWS),
];

/// What `read` needs of an event.
#[derive(Clone, Copy)]
struct Event {
    key: VIRTUAL_KEY,
    down: bool,
    /// Which of Shift, Control, Alt and the Windows key are held besides this one.
    held: u8,
}

fn read(key: HoldKey, event: Event) -> Seen {
    match key {
        HoldKey::Shortcut(keys) => read_shortcut(with_space(keys), event),
        _ => read_modifier(code(key), event),
    }
}

/// The system repeats a key that is held. That looks as if it went down again.
fn read_modifier(key: VIRTUAL_KEY, event: Event) -> Seen {
    match (event.key == key, event.down) {
        (true, true) if event.held == 0 => Seen::Down,
        (_, true) => Seen::OtherKey,
        (true, false) => Seen::Up,
        (false, false) => Seen::Nothing,
    }
}

/// The space key with exactly these others.
fn read_shortcut(others: u8, event: Event) -> Seen {
    let modifier = MODIFIERS.iter().find(|(key, _)| *key == event.key);
    let belongs = modifier.is_some_and(|(_, flag)| others & flag != 0);
    match (event.key == VK_SPACE, event.down) {
        (true, true) if event.held == others => Seen::Down,
        (true, true) => Seen::OtherKey,
        (true, false) => Seen::Up,
        (false, true) if belongs => Seen::Nothing,
        (false, true) => Seen::OtherKey,
        (false, false) if event.held & others != others => Seen::Up,
        (false, false) => Seen::Nothing,
    }
}

fn with_space(keys: Keys) -> u8 {
    match keys {
        Keys::AltSpace => ALT,
        Keys::ControlAltSpace => CONTROL | ALT,
        Keys::ShiftAltSpace => SHIFT | ALT,
        Keys::MainShiftSpace => CONTROL | SHIFT,
    }
}

fn code(key: HoldKey) -> VIRTUAL_KEY {
    match key {
        HoldKey::RightCommand => VK_RWIN,
        HoldKey::RightAlt => VK_RMENU,
        HoldKey::RightControl => VK_RCONTROL,
        HoldKey::Shortcut(_) => VK_SPACE,
    }
}

thread_local! {
    /// The system hands nothing of ours to the hook, but it always calls it on the thread that set it.
    static WATCHED: RefCell<Option<Watched>> = const { RefCell::new(None) };
    /// The hook of this thread.
    static HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
}

/// Ends the watcher from another thread.
pub struct Ending(Arc<OwnedHandle>);

impl Ending {
    pub fn end(&self) {
        // SAFETY: the event lives as long as this value.
        let _ = unsafe { SetEvent(HANDLE(self.0.as_raw_handle())) };
    }
}

pub fn watch(watched: Watched, started: &Sender<Option<Ending>>) {
    WATCHED.set(Some(watched));
    let (Ok(over), Ok(hook)) = (new_event(), set_hook()) else {
        let _ = started.send(None);
        return;
    };
    HOOK.set(Some(hook));
    // Every key on this computer waits for this thread, also while speech is being recognized. And the system removes a hook
    // that answers too late.
    // SAFETY: concerns only this thread.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    if started.send(Some(Ending(over.clone()))).is_ok() {
        let mut renewed = Instant::now();
        while listen(&over, RENEWED.saturating_sub(renewed.elapsed())) {
            if renewed.elapsed() >= RENEWED {
                renew();
                renewed = Instant::now();
            }
            check();
        }
    }
    if let Some(hook) = HOOK.take() {
        take_off(hook);
    }
    if let Some(mut watched) = WATCHED.take() {
        watched.give_up();
    }
}

fn new_event() -> Result<Arc<OwnedHandle>> {
    // SAFETY: a new event without a name, which belongs to nobody else.
    let event = unsafe {
        let event = CreateEventW(None, true, false, PCWSTR::null())?;
        OwnedHandle::from_raw_handle(event.0)
    };
    Ok(Arc::new(event))
}

fn set_hook() -> Result<HHOOK> {
    // SAFETY: `on_key` has the right shape, and is part of this program for as long as it runs.
    unsafe {
        let program = GetModuleHandleW(PCWSTR::null())?;
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), Some(program.into()), 0)
    }
}

/// The new one first, so that there is always one. What both see counts once, because the key is held already.
fn renew() {
    if let Ok(hook) = set_hook()
        && let Some(old) = HOOK.replace(Some(hook))
    {
        take_off(old);
    }
}

fn take_off(hook: HHOOK) {
    // SAFETY: set by this thread. One that is gone already only gives an error.
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

/// Until something happens or the time is over, at most so long. False if the watcher has to end.
fn listen(over: &OwnedHandle, most: Duration) -> bool {
    let wait = WATCHED.with_borrow(|watched| {
        let watched = watched.as_ref()?;
        watched.wait(watched.now())
    });
    let wait = wait.map_or(most, |wait| wait.min(most));
    let wait = (wait + Duration::from_millis(1)).as_millis() as u32;
    let over = HANDLE(over.as_raw_handle());
    // SAFETY: the event lives until after the call.
    let woken = unsafe {
        MsgWaitForMultipleObjectsEx(Some(&[over]), wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
    };
    if woken == WAIT_OBJECT_0 || woken == WAIT_FAILED {
        return false;
    }
    let mut message = MSG::default();
    // Taking the messages is what lets the system call the hook.
    // SAFETY: `message` is valid for writing.
    while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {}
    true
}

fn check() {
    WATCHED.with_borrow_mut(|watched| {
        let Some(watched) = watched else { return };
        let now = watched.now();
        if watched.wait(now).is_none() {
            return;
        }
        if was_clicked() {
            watched.saw(now, |_| Seen::Click);
        }
        watched.check(now, |key| Now {
            down: is_down(code(key)),
            password: false,
        });
    });
}

unsafe extern "system" fn on_key(action: i32, kind: WPARAM, data: LPARAM) -> LRESULT {
    if action == HC_ACTION as i32 {
        // SAFETY: with this action the system passes such a value, which is valid until the end of the call.
        let key = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
        let key = VIRTUAL_KEY(key.vkCode as u16);
        let event = Event {
            key,
            down: matches!(kind.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
            held: held_besides(key),
        };
        WATCHED.with(|watched| {
            if let Ok(mut watched) = watched.try_borrow_mut()
                && let Some(watched) = watched.as_mut()
            {
                saw(watched, event);
            }
        });
    }
    // SAFETY: hands on exactly what came in, so nothing is held back.
    unsafe { CallNextHookEx(None, action, kind, data) }
}

fn saw(watched: &mut Watched, event: Event) {
    let now = watched.now();
    if watched.wait(now).is_none() {
        was_clicked(); // forgets the clicks from before
    }
    watched.saw(now, |key| read(key, event));
}

fn held_besides(key: VIRTUAL_KEY) -> u8 {
    let others = MODIFIERS.iter().filter(|(other, _)| *other != key);
    let held = others.filter(|(other, _)| is_down(*other));
    held.fold(0, |all, (_, flag)| all | flag)
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: only reads a state.
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

/// Whether a mouse button is down or was since the last call. A hook for the mouse would slow down every movement, and for this
/// it is enough if another program sometimes makes the system forget a short click.
fn was_clicked() -> bool {
    let buttons = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON];
    // SAFETY: only reads a state.
    let states = buttons.map(|button| unsafe { GetAsyncKeyState(button.0.into()) });
    states.iter().any(|state| *state != 0)
}

#[cfg(test)]
mod tests {
    use super::super::HoldWatch;
    use super::*;
    use crate::windows::stop::tests::move_as_a_person;
    use openctrl_core::hold::Change;
    use std::sync::mpsc::channel;
    use std::thread;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_C, VK_ESCAPE};

    fn event(key: VIRTUAL_KEY, down: bool, held: u8) -> Event {
        Event { key, down, held }
    }

    #[test]
    fn the_right_control_key_goes_down_and_up() {
        let key = HoldKey::RightControl;
        assert_eq!(read(key, event(VK_RCONTROL, true, 0)), Seen::Down);
        assert_eq!(read(key, event(VK_RCONTROL, false, 0)), Seen::Up);
        assert_eq!(read(key, event(VK_LCONTROL, true, 0)), Seen::OtherKey);
        assert_eq!(read(key, event(VK_LCONTROL, false, 0)), Seen::Nothing);
    }

    #[test]
    fn the_key_together_with_another_one_is_a_shortcut() {
        let key = HoldKey::RightControl;
        for shortcut in [
            event(VK_C, true, CONTROL),
            event(VK_ESCAPE, true, CONTROL),
            event(VK_LSHIFT, true, CONTROL),
            // The other one was held first.
            event(VK_RCONTROL, true, SHIFT),
            event(VK_RCONTROL, true, CONTROL),
        ] {
            assert_eq!(read(key, shortcut), Seen::OtherKey, "{}", shortcut.key.0);
        }
        assert_eq!(read(key, event(VK_C, false, CONTROL)), Seen::Nothing);
    }

    #[test]
    fn a_shortcut_with_space_is_held_until_one_of_its_keys_is_up() {
        let key = HoldKey::Shortcut(Keys::ControlAltSpace);
        let both = CONTROL | ALT;
        assert_eq!(read(key, event(VK_LMENU, true, CONTROL)), Seen::Nothing);
        assert_eq!(read(key, event(VK_SPACE, true, both)), Seen::Down);
        assert_eq!(read(key, event(VK_LMENU, false, CONTROL)), Seen::Up);
        assert_eq!(read(key, event(VK_SPACE, false, 0)), Seen::Up);
        for held in [0, ALT, CONTROL, both | SHIFT, both | WINDOWS] {
            let space = event(VK_SPACE, true, held);
            assert_eq!(read(key, space), Seen::OtherKey, "{held}");
        }
        assert_eq!(read(key, event(VK_LSHIFT, true, both)), Seen::OtherKey);
        assert_eq!(read(key, event(VK_C, true, both)), Seen::OtherKey);
    }

    /// Windows does so with a watcher that answers too late, such as after a long sleep, and tells nobody.
    #[test]
    #[ignore = "sends keys, so only while nobody uses the computer"]
    fn the_key_for_speech_still_works_after_windows_has_taken_the_watcher_off() {
        let (send, told) = channel();
        let mut is_first = true;
        let watch = HoldWatch::start(&[HoldKey::RightControl], move |_, change| {
            // This runs on the thread of the watcher.
            if std::mem::take(&mut is_first) {
                take_off(HOOK.get().unwrap());
            }
            let _ = send.send(change);
        });
        let watch = watch.unwrap();
        let hold = || {
            move_as_a_person(VK_RCONTROL, true);
            let change = told.recv_timeout(Duration::from_secs(1));
            move_as_a_person(VK_RCONTROL, false);
            change
        };
        assert_eq!(hold(), Ok(Change::Begin));
        thread::sleep(Duration::from_millis(1500));
        while told.try_recv().is_ok() {} // the end of the first time
        let again = hold();
        assert!(watch.is_watching());
        assert_eq!(again, Ok(Change::Begin));
    }

    #[test]
    fn each_shortcut_of_the_bar_has_its_own_keys() {
        for (keys, held) in [
            (Keys::AltSpace, ALT),
            (Keys::ControlAltSpace, CONTROL | ALT),
            (Keys::ShiftAltSpace, SHIFT | ALT),
            (Keys::MainShiftSpace, CONTROL | SHIFT),
        ] {
            let space = event(VK_SPACE, true, held);
            assert_eq!(read(HoldKey::Shortcut(keys), space), Seen::Down);
        }
    }
}
