//! Watching for the stop keys, and proof that the watching works.
//!
//! Windows takes a watcher off without a word if it was slow a few times, and shows it nothing at all while an app that runs as
//! administrator is in front. So before a task starts, openctrl sends itself a harmless key event with a marker, and looks
//! whether the watcher sees it. While a task runs, the watcher puts itself back every second.

use super::hook::{Hook, LOOK_AGAIN, Mouse};
use super::input::marker;
use super::notice::{Event, Held, Seen, TEST_KEY, press};
use super::person::reached;
use super::system::count_in_pixels;
use crate::person::{self, Watched};
use crate::press::Watching;
use openctrl_core::escape::EscapeTwice;
use openctrl_core::screen::Signal;
use std::cell::RefCell;
use std::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop,
};
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLKHF_LOWER_IL_INJECTED, LLMHF_INJECTED, LLMHF_LOWER_IL_INJECTED, MSG, MSLLHOOKSTRUCT,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
    WM_XBUTTONDOWN, WM_XBUTTONUP,
};

/// How often the watcher puts itself back.
const RENEWED: u32 = 1000;

/// Whether pressing the stop keys would be noticed right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopProof {
    Works,
    /// Windows passes no keys on. An app that runs as administrator may be in front.
    NoEvents,
    /// Windows asks for a password or a permission, or the screen is locked. It hides all keys until that is over.
    SecureInput,
}

/// The system did not let openctrl watch the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopError;

impl fmt::Display for StopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Windows does not let openctrl watch the keyboard")
    }
}

impl std::error::Error for StopError {}

/// Watches the keyboard on its own thread, without changing or holding back any key.
pub struct StopWatch {
    seen: Receiver<()>,
    /// Of the watcher, kept to end it from outside.
    number: u32,
    thread: Option<JoinHandle<()>>,
}

/// What the watcher needs while it runs.
struct Watcher {
    seen: Sender<()>,
    since: Instant,
    /// Only while a task or a recording runs.
    escape: Option<EscapeTwice>,
    /// Only for a task.
    presses: Option<Watching>,
    /// The same.
    hands: Option<person::Watching>,
    held: Held,
}

thread_local! {
    /// Windows gives the functions below nothing to know their watcher by, but always calls them on its thread.
    static WATCHER: RefCell<Option<Watcher>> = const { RefCell::new(None) };
}

impl StopWatch {
    /// Only to prove that the system passes keys on.
    pub fn start() -> Result<StopWatch, StopError> {
        StopWatch::begin(Watched::Nobody)
    }

    /// Stops the task when the person presses Escape twice, and notes when their hands are at the mouse or the keyboard.
    pub fn for_task(signal: Signal) -> Result<StopWatch, StopError> {
        StopWatch::begin(Watched::Task(signal))
    }

    /// Ends the recording when the person presses Escape twice. Nothing else of what they do is noted.
    pub fn for_recording(signal: Signal) -> Result<StopWatch, StopError> {
        StopWatch::begin(Watched::Recording(signal))
    }

    fn begin(watched: Watched) -> Result<StopWatch, StopError> {
        let (send_seen, seen) = channel();
        let (send_started, started) = channel();
        let thread = thread::Builder::new()
            .name("stop".into())
            .spawn(move || watch(send_seen, &send_started, &watched))
            .map_err(|_| StopError)?;
        let number = started.recv().ok().flatten().ok_or(StopError)?;
        Ok(StopWatch {
            seen,
            number,
            thread: Some(thread),
        })
    }

    /// Sends the test event and waits at most `limit` for the watcher to see it.
    pub fn prove(&self, limit: Duration) -> StopProof {
        proof(&self.seen, secure_input(), limit, send_test_event)
    }
}

impl Drop for StopWatch {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        while !thread.is_finished() {
            // SAFETY: the thread has had a list for messages since before `begin` returned.
            let _ = unsafe { PostThreadMessageW(self.number, WM_QUIT, WPARAM(0), LPARAM(0)) };
            thread::sleep(Duration::from_millis(1));
        }
        let _ = thread.join();
    }
}

fn proof(
    seen: &Receiver<()>,
    secure_input: bool,
    limit: Duration,
    send: impl FnOnce(),
) -> StopProof {
    if secure_input {
        return StopProof::SecureInput;
    }
    while seen.try_recv().is_ok() {} // from an earlier try
    send();
    match seen.recv_timeout(limit) {
        Ok(()) => StopProof::Works,
        Err(_) => StopProof::NoEvents,
    }
}

fn watch(seen: Sender<()>, started: &Sender<Option<u32>>, watched: &Watched) {
    count_in_pixels();
    let notes_hands = watched.notes_hands();
    WATCHER.set(Some(Watcher {
        seen,
        since: Instant::now(),
        escape: watched.signal().map(EscapeTwice::new),
        presses: notes_hands.then(Watching::begin),
        hands: notes_hands.then(person::Watching::begin),
        held: Held::default(),
    }));
    let mut message = MSG::default();
    // SAFETY: only this thread's own list of messages, which this makes. A busy computer must not make the watcher slow.
    let number = unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        GetCurrentThreadId()
    };
    let Some(mut hooks) = Hooks::set(notes_hands) else {
        let _ = started.send(None);
        return;
    };
    // SAFETY: a timer without a window, which ends with the thread.
    unsafe { SetTimer(None, 0, RENEWED, None) };
    if started.send(Some(number)).is_err() {
        return;
    }
    // SAFETY: `message` is a valid place. Windows calls the functions below while this waits.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            WM_TIMER => hooks.renew(),
            LOOK_AGAIN => hooks.renew_for_the_mouse(),
            _ => {}
        }
    }
    drop(hooks);
    WATCHER.set(None);
}

struct Hooks {
    keys: Hook,
    mouse: Option<Mouse>,
}

impl Hooks {
    fn set(mouse: bool) -> Option<Hooks> {
        let keys = Hook::set(WH_KEYBOARD_LL, Some(on_key))?;
        let mouse = match mouse {
            true => Some(Mouse::watch(Some(on_mouse))?),
            false => None,
        };
        Some(Hooks { keys, mouse })
    }

    fn renew(&mut self) {
        // The new one first, so that there is always one. What both see counts once, because the key is held already.
        if let Some(keys) = Hook::set(WH_KEYBOARD_LL, Some(on_key)) {
            self.keys = keys;
        }
        self.renew_for_the_mouse();
    }

    fn renew_for_the_mouse(&mut self) {
        if let Some(mouse) = &mut self.mouse {
            mouse.renew();
        }
    }
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, event: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: with this code Windows passes the place of an event that lives during this call.
        let key = unsafe { &*(event.0 as *const KBDLLHOOKSTRUCT) };
        let event = match message.0 as u32 {
            WM_KEYDOWN | WM_SYSKEYDOWN => Event::Down(key.vkCode),
            WM_KEYUP | WM_SYSKEYUP => Event::Up(key.vkCode),
            _ => Event::Other,
        };
        let made = key.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED);
        tell(&event, key.dwExtraInfo, made.0 != 0);
    }
    // SAFETY: passes on exactly what came in.
    unsafe { CallNextHookEx(None, code, message, event) }
}

unsafe extern "system" fn on_mouse(code: i32, message: WPARAM, event: LPARAM) -> LRESULT {
    #[cfg(test)]
    tests::wait();
    if code == HC_ACTION as i32 {
        // SAFETY: with this code Windows passes the place of an event that lives during this call.
        let mouse = unsafe { &*(event.0 as *const MSLLHOOKSTRUCT) };
        let pixel = (mouse.pt.x, mouse.pt.y);
        let event = match message.0 as u32 {
            WM_MOUSEMOVE => Event::Moved(pixel),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Event::Turned,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_LBUTTONUP
            | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => Event::Button(pixel),
            _ => Event::Other,
        };
        let made = mouse.flags & (LLMHF_INJECTED | LLMHF_LOWER_IL_INJECTED);
        tell(&event, mouse.dwExtraInfo, made != 0);
    }
    // SAFETY: passes on exactly what came in.
    unsafe { CallNextHookEx(None, code, message, event) }
}

/// Only Escape does something to the task. Whoever uses the mouse goes on, and so does openctrl.
///
/// `made` is whether Windows says that a program made it. No program can take that back. For the question who has pressed something,
/// that counts. What the hands of the person do can come from such a program as well, such as one that controls this computer from afar.
fn tell(event: &Event, marked: usize, made: bool) {
    WATCHER.with_borrow_mut(|watcher| {
        let Some(watcher) = watcher else { return };
        let now = watcher.since.elapsed();
        let ours = marked == marker();
        let seen = watcher.held.read(event, ours, now);
        if let Some(presses) = &watcher.presses
            && let Some(press) = press(event, &seen, made)
        {
            presses.note(press);
        }
        if let Some(hands) = watcher.hands.as_ref().filter(|_| !ours)
            && let Some(hand) = watcher.held.hand(event, reached)
        {
            hands.sees(hand);
        }
        match seen {
            Seen::Test => {
                let _ = watcher.seen.send(());
            }
            Seen::Key { escape } => {
                if let Some(twice) = &mut watcher.escape {
                    twice.key(escape, now);
                }
            }
            Seen::Nothing => {}
        }
    });
}

/// Only the release of the key.
fn send_test_event() {
    let event = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(TEST_KEY),
                wScan: 0,
                dwFlags: KEYEVENTF_KEYUP,
                time: 0,
                dwExtraInfo: marker(),
            },
        },
    };
    // SAFETY: the list is valid, and the size is that of one of its entries.
    unsafe { SendInput(&[event], size_of::<INPUT>() as i32) };
}

/// Whether Windows shows something of its own instead of the apps: the lock screen, or a question for a permission.
fn secure_input() -> bool {
    // SAFETY: only asks, and closes what it opened.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            Err(_) => true,
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::input::key;
    use super::super::post::post;
    use super::*;
    use crate::{Press, last_press};
    use openctrl_core::screen::Trouble;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT_MOUSE, KEYBD_EVENT_FLAGS, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEINPUT,
        VK_ESCAPE,
    };

    /// How many thousandths of a second the watcher takes for each event of the mouse.
    static TAKES: AtomicU64 = AtomicU64::new(0);

    pub(super) fn wait() {
        let takes = TAKES.load(Ordering::SeqCst);
        if takes > 0 {
            thread::sleep(Duration::from_millis(takes));
        }
    }

    /// Until this is dropped, the watcher is as slow as on a very busy computer.
    pub fn dawdle(takes: Duration) -> impl Drop {
        struct Dawdles;
        impl Drop for Dawdles {
            fn drop(&mut self) {
                TAKES.store(0, Ordering::SeqCst);
            }
        }
        TAKES.store(takes.as_millis() as u64, Ordering::SeqCst);
        Dawdles
    }

    #[test]
    fn no_event_within_the_limit_means_no_events() {
        let (_send, seen) = channel();
        let start = Instant::now();
        let proof = proof(&seen, false, Duration::from_millis(50), || {});
        assert_eq!(proof, StopProof::NoEvents);
        assert!(start.elapsed() < Duration::from_millis(500));
    }

    #[test]
    fn an_event_from_an_earlier_try_does_not_count() {
        let (send, seen) = channel();
        send.send(()).unwrap();
        let proof = proof(&seen, false, Duration::from_millis(50), || {});
        assert_eq!(proof, StopProof::NoEvents);
    }

    #[test]
    fn secure_input_is_named() {
        let (_send, seen) = channel();
        let sent = Cell::new(false);
        let proof = proof(&seen, true, Duration::from_secs(1), || sent.set(true));
        assert_eq!(proof, StopProof::SecureInput);
        assert!(!sent.get(), "no test event while a password is being typed");
    }

    #[test]
    #[ignore = "sends keys, so only while nobody uses the computer"]
    fn stop_works_on_this_computer() {
        let watch = StopWatch::start().unwrap();
        for _ in 0..3 {
            assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        }
        // Also after it has put itself back.
        thread::sleep(Duration::from_millis(1500));
        assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
    }

    #[test]
    #[ignore = "sends keys, so only while nobody uses the computer"]
    fn escape_twice_stops_a_task_on_this_computer() {
        let signal = Signal::default();
        let watch = StopWatch::for_task(signal.clone()).unwrap();
        assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        for expected in [Ok(()), Err(Trouble::Stopped)] {
            press_escape_as_a_person();
            let end = Instant::now() + Duration::from_secs(1);
            while signal.check() != expected && Instant::now() < end {
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(signal.check(), expected);
            thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    #[ignore = "sends keys, so only while nobody uses the computer"]
    fn openctrls_own_escape_does_not_stop_a_task_on_this_computer() {
        let signal = Signal::default();
        let watch = StopWatch::for_task(signal.clone()).unwrap();
        for _ in 0..2 {
            post(&key(VK_ESCAPE.0)).unwrap();
        }
        // The watcher sees everything in order, so after this it has seen the keys above.
        assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        assert_eq!(signal.check(), Ok(()));
    }

    /// The owner decided it on 2027-01-01: whoever moves the mouse wants openctrl to go on. Nothing is sent here.
    #[test]
    fn no_movement_of_the_mouse_pauses_or_ends_a_task() {
        let signal = Signal::default();
        WATCHER.set(Some(Watcher {
            seen: channel().0,
            since: Instant::now(),
            escape: Some(EscapeTwice::new(signal.clone())),
            // The notes are for all tests at once, so this one leaves them alone.
            presses: None,
            hands: None,
            held: Held::default(),
        }));
        for _ in 0..600 {
            tell(&Event::Moved((3, 4)), 0, false);
            tell(&Event::Turned, 0, false);
            tell(&Event::Button((3, 4)), 0, false);
            assert_eq!(signal.check(), Ok(()));
        }
        // Escape still counts after all of that.
        for _ in 0..2 {
            tell(&Event::Down(VK_ESCAPE.0.into()), 0, false);
            tell(&Event::Moved((5, 6)), 0, false);
            tell(&Event::Up(VK_ESCAPE.0.into()), 0, false);
        }
        assert_eq!(signal.check(), Err(Trouble::Stopped));
        WATCHER.set(None);
    }

    /// What a device presses cannot be tried here, only what a program does. See `notice` for the difference.
    #[test]
    #[ignore = "sends keys and clicks, so only while nobody uses the computer"]
    fn a_press_from_a_program_is_not_taken_for_a_person() {
        let becomes = |wanted: Press| {
            let end = Instant::now() + Duration::from_secs(2);
            while last_press() != wanted && Instant::now() < end {
                thread::sleep(Duration::from_millis(5));
            }
            last_press() == wanted
        };
        // Windows leaves out a watcher that was too slow to answer, and on a busy computer that happens.
        let is_noticed = |way: &dyn Fn()| {
            (0..5).any(|_| {
                way();
                becomes(Press::Program)
            })
        };
        // The middle button does nothing on an empty place, and little anywhere else.
        let click = || {
            for flags in [MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP] {
                let event = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dwFlags: flags,
                            ..MOUSEINPUT::default()
                        },
                    },
                };
                // SAFETY: the list is valid, and the size is that of one of its entries.
                assert_eq!(unsafe { SendInput(&[event], size_of::<INPUT>() as i32) }, 1);
            }
        };
        let watch = StopWatch::for_task(Signal::default()).unwrap();
        assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        assert_eq!(last_press(), Press::Unknown, "the proof is no press");
        let ways: [&dyn Fn(); 3] = [
            &press_escape_as_a_person,
            &|| post(&key(VK_ESCAPE.0)).unwrap(),
            &click,
        ];
        for way in ways {
            assert!(is_noticed(way));
            assert!(becomes(Press::Unknown), "it is forgotten soon");
        }
        assert!(is_noticed(&press_escape_as_a_person));
        drop(watch);
        assert_eq!(last_press(), Press::Unknown);
        press_escape_as_a_person();
        thread::sleep(Duration::from_millis(100));
        assert_eq!(last_press(), Press::Unknown, "nobody watches");
    }

    pub fn press_escape_as_a_person() {
        for down in [true, false] {
            move_as_a_person(VK_ESCAPE, down);
        }
    }

    /// Without the marker.
    pub fn move_as_a_person(key: VIRTUAL_KEY, down: bool) {
        let event = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if down {
                        KEYBD_EVENT_FLAGS(0)
                    } else {
                        KEYEVENTF_KEYUP
                    },
                    ..KEYBDINPUT::default()
                },
            },
        };
        // SAFETY: the list is valid, and the size is that of one of its entries.
        assert_eq!(unsafe { SendInput(&[event], size_of::<INPUT>() as i32) }, 1);
    }
}
