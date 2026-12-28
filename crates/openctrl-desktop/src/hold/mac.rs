//! Watches the keys on the Mac with a listener that cannot change anything, as `stop` does.

use super::{Seen, Watched};
use block2::RcBlock;
use objc2_core_foundation::{
    CFMachPort, CFRetained, CFRunLoop, CFRunLoopRunResult, kCFRunLoopCommonModes,
    kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use openctrl_core::hold::{HoldKey, Now};
use openctrl_core::settings::Keys;
use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

/// A laptop has no right Control key.
pub const CHOICES: &[HoldKey] = &[
    HoldKey::RightCommand,
    HoldKey::RightAlt,
    HoldKey::RightControl,
];

const SPACE: i64 = 49;
const CAPS_LOCK: i64 = 57;

const SHIFT: u64 = CGEventFlags::MaskShift.bits();
const CONTROL: u64 = CGEventFlags::MaskControl.bits();
const OPTION: u64 = CGEventFlags::MaskAlternate.bits();
const COMMAND: u64 = CGEventFlags::MaskCommand.bits();
const FN: u64 = CGEventFlags::MaskSecondaryFn.bits();
const ALL: u64 = SHIFT | CONTROL | OPTION | COMMAND | FN;

/// What `read` needs of an event.
#[derive(Clone, Copy)]
struct Event {
    kind: CGEventType,
    code: i64,
    /// Sent by the system because the key is held.
    again: bool,
    flags: u64,
}

fn read(key: HoldKey, event: Event) -> Seen {
    let clicks = [
        CGEventType::LeftMouseDown,
        CGEventType::RightMouseDown,
        CGEventType::OtherMouseDown,
    ];
    if clicks.contains(&event.kind) {
        return Seen::Click;
    }
    match (modifier(key), key) {
        (Some(modifier), _) => read_modifier(&modifier, event),
        (None, HoldKey::Shortcut(keys)) => read_shortcut(with_space(keys), event),
        (None, _) => Seen::Nothing,
    }
}

fn read_modifier(key: &Modifier, event: Event) -> Seen {
    let has = |bits| event.flags & bits != 0;
    let others = has(ALL & !key.flag) || has(key.other_side);
    let is_down = has(key.this_side) || (has(key.flag) && !has(key.other_side));
    match event.kind {
        CGEventType::KeyDown => Seen::OtherKey,
        CGEventType::FlagsChanged if event.code == key.code => match (is_down, others) {
            (false, _) => Seen::Up,
            (true, false) => Seen::Down,
            (true, true) => Seen::OtherKey,
        },
        CGEventType::FlagsChanged if others || event.code == CAPS_LOCK => Seen::OtherKey,
        _ => Seen::Nothing,
    }
}

/// The space key with exactly these others.
fn read_shortcut(others: u64, event: Event) -> Seen {
    let held = event.flags & ALL;
    match event.kind {
        CGEventType::KeyDown if event.code != SPACE => Seen::OtherKey,
        CGEventType::KeyDown if event.again => Seen::Nothing,
        CGEventType::KeyDown if held == others => Seen::Down,
        CGEventType::KeyDown => Seen::OtherKey,
        CGEventType::KeyUp if event.code == SPACE => Seen::Up,
        CGEventType::FlagsChanged if held & others != others => Seen::Up,
        CGEventType::FlagsChanged if held != others || event.code == CAPS_LOCK => Seen::OtherKey,
        _ => Seen::Nothing,
    }
}

fn with_space(keys: Keys) -> u64 {
    match keys {
        Keys::AltSpace => OPTION,
        Keys::ControlAltSpace => CONTROL | OPTION,
        Keys::ShiftAltSpace => SHIFT | OPTION,
        Keys::MainShiftSpace => COMMAND | SHIFT,
    }
}

/// Ends the watcher from another thread.
pub struct Ending {
    run_loop: LoopHandle,
    over: Arc<AtomicBool>,
}

struct LoopHandle(CFRetained<CFRunLoop>);

// SAFETY: used only for `CFRunLoopPerformBlock` and `CFRunLoopWakeUp`, which Apple documents as safe from other threads.
unsafe impl Send for LoopHandle {}

impl Ending {
    pub fn end(&self) {
        self.over.store(true, Ordering::SeqCst);
        // The loop keeps this until it runs again, so it is not lost if it comes in between.
        let stop = RcBlock::new(|| {
            if let Some(run_loop) = CFRunLoop::current() {
                run_loop.stop();
            }
        });
        // SAFETY: the mode is a constant of the system, and the block needs nothing of this thread.
        unsafe {
            let mode = kCFRunLoopDefaultMode.map(AsRef::as_ref);
            self.run_loop.0.perform_block(mode, Some(&stop));
        }
        self.run_loop.0.wake_up();
    }
}

/// What the system hands back with every event.
struct Watcher {
    watched: RefCell<Watched>,
    /// The key that is held is a real one. A program that gives keys another meaning can also press one that nobody touches.
    physical: Cell<bool>,
    tap: OnceCell<CFRetained<CFMachPort>>,
}

pub fn watch(watched: Watched, started: &Sender<Option<Ending>>) {
    let kinds = [
        CGEventType::KeyDown,
        CGEventType::KeyUp,
        CGEventType::FlagsChanged,
        CGEventType::LeftMouseDown,
        CGEventType::RightMouseDown,
        CGEventType::OtherMouseDown,
    ];
    let kinds = kinds.iter().fold(0, |all, kind| all | (1 << kind.0));
    let watcher = Watcher {
        watched: RefCell::new(watched),
        physical: Cell::new(true),
        tap: OnceCell::new(),
    };
    // SAFETY: `on_event` has the right shape, and `watcher` lives until the loop below has ended.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            kinds,
            Some(on_event),
            ptr::from_ref(&watcher).cast_mut().cast::<c_void>(),
        )
    };
    let source = tap
        .as_deref()
        .and_then(|tap| CFMachPort::new_run_loop_source(None, Some(tap), 0));
    let (Some(tap), Some(source), Some(run_loop)) = (tap, source, CFRunLoop::current()) else {
        let _ = started.send(None);
        return;
    };
    // SAFETY: a constant of the system.
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    let tap = watcher.tap.get_or_init(|| tap);
    let over = Arc::new(AtomicBool::new(false));
    let ending = Ending {
        run_loop: LoopHandle(run_loop),
        over: over.clone(),
    };
    if started.send(Some(ending)).is_ok() {
        while !over.load(Ordering::SeqCst) && listen(watcher.wait()) {
            watcher.check();
        }
    }
    // After this the system cannot call `on_event` any more.
    tap.invalidate();
    watcher.watched.borrow_mut().give_up();
}

/// Until something happens or the time is over. False if there is nothing left to listen to.
fn listen(wait: Option<Duration>) -> bool {
    let seconds = wait.map_or(A_DAY, |wait| wait.as_secs_f64());
    // SAFETY: a constant of the system.
    let result = CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, seconds, true);
    result != CFRunLoopRunResult::Finished
}

/// While no key is held, only an event or the end wakes the thread.
const A_DAY: f64 = 86_400.0;

impl Watcher {
    fn wait(&self) -> Option<Duration> {
        let watched = self.watched.borrow();
        watched.wait(watched.now())
    }

    fn check(&self) {
        let mut watched = self.watched.borrow_mut();
        let now = watched.now();
        watched.check(now, |key| Now {
            down: is_down(key, self.physical.get()),
            password: secure_input(),
        });
    }

    fn saw(&self, event: Event) {
        let mut watched = self.watched.borrow_mut();
        let now = watched.now();
        watched.saw(now, |key| {
            let seen = read(key, event);
            if seen == Seen::Down {
                self.physical.set(is_down(key, true));
            }
            seen
        });
    }
}

unsafe extern "C-unwind" fn on_event(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    watcher: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: `watch` passes its own watcher and keeps it alive while the loop runs.
    let watcher = unsafe { &*watcher.cast::<Watcher>() };
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        // What was missed meanwhile shows in the next check.
        if let Some(tap) = watcher.tap.get() {
            CGEvent::tap_enable(tap, true);
        }
        return event.as_ptr();
    }
    // SAFETY: the system passes a valid event for all other kinds.
    let given = Some(unsafe { event.as_ref() });
    watcher.saw(Event {
        kind,
        code: CGEvent::integer_value_field(given, CGEventField::KeyboardEventKeycode),
        again: CGEvent::integer_value_field(given, CGEventField::KeyboardEventAutorepeat) != 0,
        flags: CGEvent::flags(given).bits(),
    });
    event.as_ptr()
}

/// Whether the system says so. `physical` asks about the real key.
fn is_down(key: HoldKey, physical: bool) -> bool {
    let state = match physical {
        true => CGEventSourceStateID::HIDSystemState,
        false => CGEventSourceStateID::CombinedSessionState,
    };
    let (code, side) = match modifier(key) {
        Some(modifier) => (modifier.code, modifier.this_side),
        None => (SPACE, 0),
    };
    let flags = CGEventSource::flags_state(state).bits();
    CGEventSource::key_state(state, code as u16) || flags & side != 0
}

fn secure_input() -> bool {
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }
    // SAFETY: takes nothing and only reads a state.
    unsafe { IsSecureEventInputEnabled() != 0 }
}

/// A key that writes nothing by itself. `this_side` and `other_side` are the bits that tell the right one from the left one.
struct Modifier {
    code: i64,
    flag: u64,
    this_side: u64,
    other_side: u64,
}

fn modifier(key: HoldKey) -> Option<Modifier> {
    let (code, flag, this_side, other_side) = match key {
        HoldKey::RightCommand => (54, COMMAND, 0x10, 0x08),
        HoldKey::RightAlt => (61, OPTION, 0x40, 0x20),
        HoldKey::RightControl => (62, CONTROL, 0x2000, 0x01),
        HoldKey::Shortcut(_) => return None,
    };
    Some(Modifier {
        code,
        flag,
        this_side,
        other_side,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Instant;

    // As the system numbers them. The lowest bits of the flags tell left from right.
    const C: i64 = 8;
    const LEFT_COMMAND: i64 = 55;
    const RIGHT_COMMAND: i64 = 54;
    const LEFT_SHIFT: i64 = 56;
    const LEFT_OPTION: i64 = 58;
    const RIGHT_OPTION: i64 = 61;
    const RIGHT_CONTROL: i64 = 62;

    fn flags(code: i64, flags: u64) -> Event {
        Event {
            kind: CGEventType::FlagsChanged,
            code,
            again: false,
            flags,
        }
    }

    fn key(kind: CGEventType, code: i64, flags: u64) -> Event {
        Event {
            kind,
            code,
            again: false,
            flags,
        }
    }

    #[test]
    fn a_right_key_goes_down_and_up() {
        for (key, code, down) in [
            (HoldKey::RightCommand, RIGHT_COMMAND, COMMAND | 0x10),
            (HoldKey::RightAlt, RIGHT_OPTION, OPTION | 0x40),
            (HoldKey::RightControl, RIGHT_CONTROL, CONTROL | 0x2000),
        ] {
            assert_eq!(read(key, flags(code, down)), Seen::Down, "{key:?}");
            assert_eq!(read(key, flags(code, 0)), Seen::Up, "{key:?}");
        }
        // Some keyboards from other makers do not tell left from right in the flags.
        let plain = flags(RIGHT_COMMAND, COMMAND);
        assert_eq!(read(HoldKey::RightCommand, plain), Seen::Down);
    }

    #[test]
    fn the_left_key_is_another_key() {
        let left = flags(LEFT_COMMAND, COMMAND | 0x08);
        assert_eq!(read(HoldKey::RightCommand, left), Seen::OtherKey);
        let released_with_left_held = flags(RIGHT_COMMAND, COMMAND | 0x08);
        let seen = read(HoldKey::RightCommand, released_with_left_held);
        assert_eq!(seen, Seen::Up);
    }

    #[test]
    fn the_key_together_with_another_one_is_a_shortcut() {
        let command = COMMAND | 0x10;
        for event in [
            key(CGEventType::KeyDown, C, command),
            flags(LEFT_SHIFT, command | SHIFT | 0x02),
            flags(LEFT_COMMAND, command | 0x08),
            flags(CAPS_LOCK, command),
            // The other one was held first.
            flags(RIGHT_COMMAND, command | SHIFT | 0x02),
            flags(RIGHT_COMMAND, command | 0x08),
        ] {
            let seen = read(HoldKey::RightCommand, event);
            assert_eq!(seen, Seen::OtherKey, "{} {:x}", event.code, event.flags);
        }
        let click = key(CGEventType::LeftMouseDown, 0, command);
        assert_eq!(read(HoldKey::RightCommand, click), Seen::Click);
    }

    #[test]
    fn letting_go_of_another_key_means_nothing() {
        let command = COMMAND | 0x10;
        for event in [
            key(CGEventType::KeyUp, C, command),
            flags(LEFT_SHIFT, command),
        ] {
            assert_eq!(read(HoldKey::RightCommand, event), Seen::Nothing);
        }
    }

    /// Caps Lock stays on for hours.
    #[test]
    fn caps_lock_that_is_on_changes_nothing() {
        let on = CGEventFlags::MaskAlphaShift.bits();
        let down = flags(RIGHT_COMMAND, COMMAND | 0x10 | on);
        assert_eq!(read(HoldKey::RightCommand, down), Seen::Down);
    }

    #[test]
    fn the_shortcut_of_the_bar_is_held_until_one_of_its_keys_is_up() {
        let bar = HoldKey::Shortcut(Keys::AltSpace);
        let option = OPTION | 0x20;
        let space = key(CGEventType::KeyDown, SPACE, option);
        assert_eq!(read(bar, flags(LEFT_OPTION, option)), Seen::Nothing);
        assert_eq!(read(bar, space), Seen::Down);
        let again = Event {
            again: true,
            ..space
        };
        assert_eq!(read(bar, again), Seen::Nothing);
        assert_eq!(read(bar, flags(LEFT_OPTION, 0)), Seen::Up);
        let up = key(CGEventType::KeyUp, SPACE, 0);
        assert_eq!(read(bar, up), Seen::Up);
    }

    #[test]
    fn other_shortcuts_with_the_space_key_are_not_this_one() {
        let bar = HoldKey::Shortcut(Keys::AltSpace);
        for others in [0, COMMAND, OPTION | SHIFT, OPTION | CONTROL] {
            let space = key(CGEventType::KeyDown, SPACE, others);
            assert_eq!(read(bar, space), Seen::OtherKey, "{others:x}");
        }
        for (keys, wanted) in [
            (Keys::ControlAltSpace, CONTROL | OPTION),
            (Keys::ShiftAltSpace, SHIFT | OPTION),
            (Keys::MainShiftSpace, COMMAND | SHIFT),
        ] {
            let space = key(CGEventType::KeyDown, SPACE, wanted);
            assert_eq!(read(HoldKey::Shortcut(keys), space), Seen::Down);
            assert_eq!(read(bar, space), Seen::OtherKey);
        }
        let held = flags(LEFT_SHIFT, OPTION | SHIFT);
        assert_eq!(read(bar, held), Seen::OtherKey);
        let letter = key(CGEventType::KeyDown, C, OPTION);
        assert_eq!(read(bar, letter), Seen::OtherKey);
    }

    /// A loop like the one of the watcher, but with a port that nobody uses instead of the keyboard.
    #[test]
    fn the_end_is_never_missed() {
        for round in 0..200 {
            let (send, started) = channel();
            let thread = thread::spawn(move || {
                // SAFETY: a port without a callback needs nothing else.
                let port = unsafe { CFMachPort::new(None, None, ptr::null_mut(), ptr::null_mut()) };
                let source = CFMachPort::new_run_loop_source(None, port.as_deref(), 0).unwrap();
                let run_loop = CFRunLoop::current().unwrap();
                // SAFETY: a constant of the system.
                run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
                let over = Arc::new(AtomicBool::new(false));
                let ending = Ending {
                    run_loop: LoopHandle(run_loop),
                    over: over.clone(),
                };
                send.send(ending).unwrap();
                while !over.load(Ordering::SeqCst) && listen(None) {}
                over.load(Ordering::SeqCst)
            });
            let ending = started.recv().unwrap();
            if round % 2 == 0 {
                thread::sleep(Duration::from_micros(round * 5));
            }
            ending.end();
            let end = Instant::now() + Duration::from_secs(5);
            while !thread.is_finished() {
                assert!(Instant::now() < end, "still listening in round {round}");
                thread::sleep(Duration::from_micros(100));
            }
            assert!(thread.join().unwrap(), "it stopped by itself");
        }
    }

    #[test]
    fn a_loop_with_nothing_to_listen_to_ends() {
        assert!(!thread::spawn(|| listen(None)).join().unwrap());
    }

    /// Reads a state and nothing else, so it asks for no permission.
    #[test]
    fn a_key_that_nobody_holds_is_up() {
        assert!(!is_down(HoldKey::RightControl, true));
        assert!(!is_down(HoldKey::RightControl, false));
    }
}
