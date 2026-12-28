//! Watching for the stop keys, and proof that the watching works.
//!
//! macOS can leave a watcher without any events while every permission check still looks fine. So before a task starts, openctrl
//! sends itself a harmless key event with a marker, and looks whether the watcher sees it.

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use openctrl_core::screen::Signal;
use openctrl_core::takeover::Takeover;
use std::cell::{OnceCell, RefCell};
use std::ffi::c_void;
use std::fmt;
use std::process;
use std::ptr::{self, NonNull};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// F20. No keyboard sold today has it, and only its release is sent, so no app reacts.
const TEST_KEY: u16 = 90;
const ESCAPE: i64 = 53;

/// Whether pressing the stop keys would be noticed right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopProof {
    Works,
    /// The system does not pass keys on, although it may claim that it does.
    NoEvents,
    /// Someone is typing a password somewhere. The system hides all keys until that is over.
    SecureInput,
}

/// The system did not let openctrl watch the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopError;

impl fmt::Display for StopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("macOS does not let openctrl watch the keyboard")
    }
}

impl std::error::Error for StopError {}

/// Watches the keyboard on its own thread, without changing or holding back any key.
pub struct StopWatch {
    marker: i64,
    seen: Receiver<()>,
    run_loop: LoopHandle,
    thread: Option<JoinHandle<()>>,
}

/// The event loop of the watcher's thread, kept to end it from outside.
struct LoopHandle(CFRetained<CFRunLoop>);

// SAFETY: used only for `CFRunLoopStop`, which Apple documents as safe to call from other threads.
unsafe impl Send for LoopHandle {}

/// What the watcher needs while it runs.
struct Watcher {
    marker: i64,
    seen: Sender<()>,
    since: Instant,
    /// Only while a task runs.
    takeover: RefCell<Option<Takeover>>,
    tap: OnceCell<CFRetained<CFMachPort>>,
}

impl StopWatch {
    /// Only to prove that the system passes keys on.
    pub fn start() -> Result<StopWatch, StopError> {
        StopWatch::begin(None)
    }

    /// Stops the task when the person presses Escape twice, and pauses it when they take the mouse.
    pub fn for_task(signal: Signal) -> Result<StopWatch, StopError> {
        StopWatch::begin(Some(signal))
    }

    fn begin(task: Option<Signal>) -> Result<StopWatch, StopError> {
        let marker = new_marker();
        let (send_seen, seen) = channel();
        let (send_started, started) = channel();
        let thread = thread::Builder::new()
            .name("stop".into())
            .spawn(move || watch(marker, send_seen, &send_started, task))
            .map_err(|_| StopError)?;
        let run_loop = started.recv().ok().flatten().ok_or(StopError)?;
        Ok(StopWatch {
            marker,
            seen,
            run_loop,
            thread: Some(thread),
        })
    }

    /// Sends the test event and waits at most `limit` for the watcher to see it.
    pub fn prove(&self, limit: Duration) -> StopProof {
        proof(&self.seen, secure_input(), limit, || {
            send_test_event(self.marker);
        })
    }
}

impl Drop for StopWatch {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        // Stopping does nothing if the loop has not begun yet, so ask until it has ended.
        while !thread.is_finished() {
            self.run_loop.0.stop();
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

/// What an event means.
#[derive(Debug, PartialEq)]
enum Seen {
    Test,
    Key {
        escape: bool,
    },
    /// By how many points.
    Mouse(f32),
    Nothing,
}

fn read(kind: CGEventType, marker: i64, ours: i64, key: i64, again: bool, way: f32) -> Seen {
    if marker == ours {
        return match kind {
            CGEventType::KeyUp if key == i64::from(TEST_KEY) => Seen::Test,
            _ => Seen::Nothing,
        };
    }
    match kind {
        CGEventType::KeyDown if !again => Seen::Key {
            escape: key == ESCAPE,
        },
        CGEventType::MouseMoved
        | CGEventType::LeftMouseDragged
        | CGEventType::RightMouseDragged => Seen::Mouse(way),
        _ => Seen::Nothing,
    }
}

/// Different for every run, and never 0, which is what a real key has.
fn new_marker() -> i64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64);
    let mixed = nanos ^ (u64::from(process::id()) << 32);
    ((mixed >> 1) | 1) as i64
}

fn watch(
    marker: i64,
    seen: Sender<()>,
    started: &Sender<Option<LoopHandle>>,
    task: Option<Signal>,
) {
    let mut kinds = vec![CGEventType::KeyDown, CGEventType::KeyUp];
    if task.is_some() {
        kinds.push(CGEventType::MouseMoved);
        kinds.push(CGEventType::LeftMouseDragged);
        kinds.push(CGEventType::RightMouseDragged);
    }
    let kinds = kinds.iter().fold(0, |all, kind| all | (1 << kind.0));
    let watcher = Watcher {
        marker,
        seen,
        since: Instant::now(),
        takeover: RefCell::new(task.map(|signal| Takeover::new(signal, Duration::ZERO))),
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
    if started.send(Some(LoopHandle(run_loop))).is_ok() {
        CFRunLoop::run();
    }
    // After this the system cannot call `on_event` any more.
    tap.invalidate();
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
        if let Some(tap) = watcher.tap.get() {
            CGEvent::tap_enable(tap, true);
        }
        return event.as_ptr();
    }
    // SAFETY: the system passes a valid event for all other kinds.
    let field = |field| CGEvent::integer_value_field(Some(unsafe { event.as_ref() }), field);
    let way =
        field(CGEventField::MouseEventDeltaX).abs() + field(CGEventField::MouseEventDeltaY).abs();
    let seen = read(
        kind,
        field(CGEventField::EventSourceUserData),
        watcher.marker,
        field(CGEventField::KeyboardEventKeycode),
        field(CGEventField::KeyboardEventAutorepeat) != 0,
        way as f32,
    );
    let now = watcher.since.elapsed();
    let mut takeover = watcher.takeover.borrow_mut();
    match (seen, &mut *takeover) {
        (Seen::Test, _) => {
            let _ = watcher.seen.send(());
        }
        (Seen::Key { escape }, Some(takeover)) => takeover.key(escape, now),
        (Seen::Mouse(way), Some(takeover)) => takeover.mouse(way, now),
        _ => {}
    }
    event.as_ptr()
}

fn send_test_event(marker: i64) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let event = CGEvent::new_keyboard_event(source.as_deref(), TEST_KEY, false);
    CGEvent::set_integer_value_field(event.as_deref(), CGEventField::EventSourceUserData, marker);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
}

fn secure_input() -> bool {
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }
    // SAFETY: takes nothing and only reads a state.
    unsafe { IsSecureEventInputEnabled() != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    #[test]
    fn only_our_own_test_event_counts() {
        let test = |marker| {
            read(
                CGEventType::KeyUp,
                marker,
                4711,
                TEST_KEY.into(),
                false,
                0.0,
            )
        };
        assert_eq!(test(4711), Seen::Test);
        assert_eq!(test(4712), Seen::Nothing, "marker of another run");
        assert_eq!(test(0), Seen::Nothing, "a key pressed by a person");
    }

    #[test]
    fn keys_and_movements_of_the_person_are_told_apart() {
        let key = |code, again| read(CGEventType::KeyDown, 0, 4711, code, again, 0.0);
        assert_eq!(key(53, false), Seen::Key { escape: true });
        assert_eq!(key(53, true), Seen::Nothing, "held down");
        assert_eq!(key(0, false), Seen::Key { escape: false });
        assert_eq!(
            read(CGEventType::KeyUp, 0, 4711, 53, false, 0.0),
            Seen::Nothing
        );
        for kind in [CGEventType::MouseMoved, CGEventType::LeftMouseDragged] {
            assert_eq!(read(kind, 0, 4711, 0, false, 7.5), Seen::Mouse(7.5));
        }
    }

    /// Otherwise openctrl would stop itself as soon as it presses Escape twice.
    #[test]
    fn what_openctrl_does_itself_is_not_the_person() {
        for kind in [CGEventType::KeyDown, CGEventType::MouseMoved] {
            assert_eq!(read(kind, 4711, 4711, 53, false, 7.5), Seen::Nothing);
        }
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
    fn an_event_in_time_means_it_works() {
        let (send, seen) = channel();
        let proof = proof(&seen, false, Duration::from_secs(1), || {
            send.send(()).unwrap();
        });
        assert_eq!(proof, StopProof::Works);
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

    /// Presses Escape, so only while nobody uses the computer.
    #[test]
    #[ignore = "needs the permissions to control apps and to watch input"]
    fn escape_twice_stops_a_task_on_this_computer() {
        let signal = Signal::default();
        let watch = StopWatch::for_task(signal.clone()).unwrap();
        assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        for expected in [Ok(()), Err(openctrl_core::screen::Trouble::Stopped)] {
            for down in [true, false] {
                let event = CGEvent::new_keyboard_event(None, 53, down);
                CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
            }
            thread::sleep(Duration::from_millis(100));
            assert_eq!(signal.check(), expected);
        }
    }

    #[test]
    #[ignore = "needs the permissions to control apps and to watch input"]
    fn stop_works_on_this_computer() {
        let watch = StopWatch::start().unwrap();
        for _ in 0..3 {
            assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        }
    }
}
