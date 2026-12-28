//! Watching for the stop keys, and proof that the watching works.
//!
//! macOS can leave a watcher without any events while every permission check still looks fine. So before a task starts, openctrl
//! sends itself a harmless key event with a marker, and looks whether the watcher sees it.

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use std::cell::OnceCell;
use std::ffi::c_void;
use std::fmt;
use std::process;
use std::ptr::{self, NonNull};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// F20. No keyboard sold today has it, and only its release is sent, so no app reacts.
const TEST_KEY: u16 = 90;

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
    tap: OnceCell<CFRetained<CFMachPort>>,
}

impl StopWatch {
    pub fn start() -> Result<StopWatch, StopError> {
        let marker = new_marker();
        let (send_seen, seen) = channel();
        let (send_started, started) = channel();
        let thread = thread::Builder::new()
            .name("stop".into())
            .spawn(move || watch(marker, send_seen, &send_started))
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

fn is_our_test_event(marker: i64, this_run: i64) -> bool {
    marker == this_run
}

/// Different for every run, and never 0, which is what a real key has.
fn new_marker() -> i64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64);
    let mixed = nanos ^ (u64::from(process::id()) << 32);
    ((mixed >> 1) | 1) as i64
}

fn watch(marker: i64, seen: Sender<()>, started: &Sender<Option<LoopHandle>>) {
    let watcher = Watcher {
        marker,
        seen,
        tap: OnceCell::new(),
    };
    let keys = (1 << CGEventType::KeyDown.0) | (1 << CGEventType::KeyUp.0);
    // SAFETY: `on_event` has the right shape, and `watcher` lives until the loop below has ended.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            keys,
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
    let marker = CGEvent::integer_value_field(
        Some(unsafe { event.as_ref() }),
        CGEventField::EventSourceUserData,
    );
    if is_our_test_event(marker, watcher.marker) {
        let _ = watcher.seen.send(());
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
        let this_run = 4711;
        assert!(is_our_test_event(4711, this_run));
        assert!(!is_our_test_event(4712, this_run), "marker of another run");
        assert!(!is_our_test_event(0, this_run), "a key pressed by a person");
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

    #[test]
    #[ignore = "needs the permissions to control apps and to watch input"]
    fn stop_works_on_this_computer() {
        let watch = StopWatch::start().unwrap();
        for _ in 0..3 {
            assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        }
    }
}
