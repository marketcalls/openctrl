//! Watching for the stop keys, and proof that the watching works.
//!
//! macOS can leave a watcher without any events while every permission check still looks fine. So before a task starts, openctrl
//! sends itself a harmless key event with a marker, and looks whether the watcher sees it.

use crate::apps;
use crate::mac::marker;
use crate::mac::person::{leads_elsewhere, reached};
use crate::person::{self, Hand, Watched};
use crate::press::{Press, Watching};
use objc2_core_foundation::{
    CFMachPort, CFNumber, CFRetained, CFRunLoop, CFRunLoopRunResult, CFString, CFType,
    kCFRunLoopCommonModes, kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
    CGSessionCopyCurrentDictionary,
};
use openctrl_core::escape::EscapeTwice;
use openctrl_core::screen::Signal;
use std::cell::{OnceCell, RefCell};
use std::ffi::c_void;
use std::fmt;
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// F20. No keyboard sold today has it, and only its release is sent, so no app reacts.
const TEST_KEY: u16 = 90;
const ESCAPE: i64 = 53;
/// How often a running task looks whether the system still passes keys on. Nothing tells when that changes.
const ASK: Duration = Duration::from_millis(250);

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
    /// Only while a task or a recording runs.
    escape: RefCell<Option<EscapeTwice>>,
    /// Only for a task.
    presses: Option<Watching>,
    /// The same.
    hands: Option<person::Watching>,
    tap: OnceCell<CFRetained<CFMachPort>>,
}

impl Watcher {
    /// Only Escape does something to the task. Whoever uses the mouse goes on, and so does openctrl.
    fn take(&self, seen: Seen) {
        match seen {
            Seen::Test => {
                let _ = self.seen.send(());
            }
            Seen::Key { escape } => {
                if let Some(twice) = &mut *self.escape.borrow_mut() {
                    twice.key(escape, self.since.elapsed());
                }
            }
            Seen::Nothing => {}
        }
    }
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
        // The same as on every key and click of a task, or those would look like the person's.
        let marker = marker();
        let (send_seen, seen) = channel();
        let (send_started, started) = channel();
        let thread = thread::Builder::new()
            .name("stop".into())
            .spawn(move || watch(marker, send_seen, &send_started, &watched))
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
    Key { escape: bool },
    Nothing,
}

fn read(kind: CGEventType, marker: i64, ours: i64, key: i64, again: bool) -> Seen {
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
        _ => Seen::Nothing,
    }
}

/// Whether something is pressed with this event, and by whom. `source` is the process that made it, and 0 for a device.
///
/// A mouse button counts also when it is let go, because a click does something only then.
fn press(kind: CGEventType, ours: bool, again: bool, source: i64) -> Option<Press> {
    let is_program = ours || source != 0;
    match kind {
        // A key that the person has held since before says nothing about now.
        CGEventType::KeyDown if again && !is_program => None,
        CGEventType::KeyDown
        | CGEventType::LeftMouseDown
        | CGEventType::LeftMouseUp
        | CGEventType::RightMouseDown
        | CGEventType::RightMouseUp
        | CGEventType::OtherMouseDown
        | CGEventType::OtherMouseUp => Some(match is_program {
            true => Press::Program,
            false => Press::Person,
        }),
        _ => None,
    }
}

/// What the hands of the person do with an event that openctrl did not make. Nothing of it does anything to the task.
fn hand(kind: CGEventType, event: &CGEvent) -> Option<Hand> {
    let field = |field| CGEvent::integer_value_field(Some(event), field);
    let place = || CGEvent::location(Some(event));
    Some(match kind {
        CGEventType::KeyDown => Hand::Types {
            switches: leads_elsewhere(
                field(CGEventField::KeyboardEventKeycode),
                CGEvent::flags(Some(event)),
            ),
        },
        CGEventType::MouseMoved
        | CGEventType::LeftMouseDragged
        | CGEventType::RightMouseDragged
        | CGEventType::OtherMouseDragged => Hand::Moves((place().x as i32, place().y as i32)),
        CGEventType::ScrollWheel => Hand::Turns,
        CGEventType::LeftMouseDown
        | CGEventType::LeftMouseUp
        | CGEventType::RightMouseDown
        | CGEventType::RightMouseUp
        | CGEventType::OtherMouseDown
        | CGEventType::OtherMouseUp => Hand::Clicks(reached(
            (place().x as f32, place().y as f32),
            field(CGEventField::MouseEventWindowUnderMousePointerThatCanHandleThisEvent),
        )),
        _ => return None,
    })
}

fn watch(marker: i64, seen: Sender<()>, started: &Sender<Option<LoopHandle>>, watched: &Watched) {
    let notes_hands = watched.notes_hands();
    let mut kinds = vec![CGEventType::KeyDown, CGEventType::KeyUp];
    if notes_hands {
        kinds.extend([
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDragged,
            CGEventType::OtherMouseDragged,
            CGEventType::ScrollWheel,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
        ]);
    }
    let kinds = kinds.iter().fold(0, |all, kind| all | (1 << kind.0));
    let watcher = Watcher {
        presses: notes_hands.then(Watching::begin),
        hands: notes_hands.then(person::Watching::begin),
        marker,
        seen,
        since: Instant::now(),
        escape: RefCell::new(watched.signal().map(EscapeTwice::new)),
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
        listen(watched.signal());
    }
    // After this the system cannot call `on_event` any more.
    tap.invalidate();
}

/// Lets the system call `on_event` until the watcher is stopped.
fn listen(task: Option<Signal>) {
    let Some(signal) = task else {
        return CFRunLoop::run();
    };
    let round = |limit: Duration| {
        // SAFETY: a constant of the system.
        let mode = unsafe { kCFRunLoopDefaultMode };
        let ended = CFRunLoop::run_in_mode(mode, limit.as_secs_f64(), false);
        ended == CFRunLoopRunResult::TimedOut
    };
    watch_on(&signal, round, || secure_input() && !types_secret());
}

/// Pauses the task as long as the system hides the keys, because Escape could not stop it then. Only once each time, so that the person
/// can let it go on. `round` waits for so long, and gives back whether the watcher goes on.
fn watch_on(
    signal: &Signal,
    mut round: impl FnMut(Duration) -> bool,
    mut hidden: impl FnMut() -> bool,
) {
    let mut was_hidden = false;
    while round(ASK) {
        let is_hidden = hidden();
        match is_hidden {
            true if !was_hidden => signal.keys_are_hidden(),
            true => {}
            false => signal.keys_are_back(),
        }
        was_hidden = is_hidden;
    }
}

static SECRETS: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn types_secret() -> bool {
    SECRETS.load(Ordering::SeqCst) > 0
}

/// While openctrl itself types into a password field. The system hides the keys then as well, but a pause in the middle would
/// leave half of a password there. So the task pauses only after it.
pub(crate) struct TypingSecret(());

impl TypingSecret {
    pub(crate) fn begin() -> TypingSecret {
        SECRETS.fetch_add(1, Ordering::SeqCst);
        TypingSecret(())
    }
}

impl Drop for TypingSecret {
    fn drop(&mut self) {
        SECRETS.fetch_sub(1, Ordering::SeqCst);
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
        if let Some(tap) = watcher.tap.get() {
            CGEvent::tap_enable(tap, true);
        }
        return event.as_ptr();
    }
    // SAFETY: the system passes a valid event for all other kinds.
    let field = |field| CGEvent::integer_value_field(Some(unsafe { event.as_ref() }), field);
    let marker = field(CGEventField::EventSourceUserData);
    let again = field(CGEventField::KeyboardEventAutorepeat) != 0;
    let source = field(CGEventField::EventSourceUnixProcessID);
    if let Some(presses) = &watcher.presses
        && let Some(press) = press(kind, marker == watcher.marker, again, source)
    {
        presses.note(press);
    }
    if let Some(hands) = &watcher.hands
        && marker != watcher.marker
        // SAFETY: as above.
        && let Some(hand) = hand(kind, unsafe { event.as_ref() })
    {
        hands.sees(hand);
    }
    let seen = read(
        kind,
        marker,
        watcher.marker,
        field(CGEventField::KeyboardEventKeycode),
        again,
    );
    watcher.take(seen);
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

/// The app for which the system hides all keys at this moment, if it says so.
pub fn who_hides_keys() -> Option<String> {
    let session = CGSessionCopyCurrentDictionary()?;
    // SAFETY: documented as a dictionary with texts as keys.
    let session = unsafe { session.cast_unchecked::<CFString, CFType>() };
    let process = session.get(&CFString::from_static_str("kCGSSessionSecureInputPID"))?;
    let process = process.downcast_ref::<CFNumber>()?.as_i64()?;
    apps::of_process(process.try_into().ok()?).map(|it| it.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::last_press;
    use objc2_core_foundation::CGPoint;
    use objc2_core_graphics::{CGEventFlags, CGMouseButton};
    use openctrl_core::screen::Trouble;
    use std::cell::Cell;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::{Duration, Instant};

    #[test]
    fn only_our_own_test_event_counts() {
        let test = |marker| read(CGEventType::KeyUp, marker, 4711, TEST_KEY.into(), false);
        assert_eq!(test(4711), Seen::Test);
        assert_eq!(test(4712), Seen::Nothing, "marker of another run");
        assert_eq!(test(0), Seen::Nothing, "a key pressed by a person");
    }

    #[test]
    fn keys_and_movements_of_the_person_are_told_apart() {
        let key = |code, again| read(CGEventType::KeyDown, 0, 4711, code, again);
        assert_eq!(key(53, false), Seen::Key { escape: true });
        assert_eq!(key(53, true), Seen::Nothing, "held down");
        assert_eq!(key(0, false), Seen::Key { escape: false });
        assert_eq!(read(CGEventType::KeyUp, 0, 4711, 53, false), Seen::Nothing);
        for kind in HAND {
            assert_eq!(read(kind, 0, 4711, 0, false), Seen::Nothing);
        }
    }

    const HAND: [CGEventType; 3] = [
        CGEventType::MouseMoved,
        CGEventType::LeftMouseDragged,
        CGEventType::ScrollWheel,
    ];

    fn watcher(signal: &Signal) -> Watcher {
        Watcher {
            marker: 4711,
            seen: channel().0,
            since: Instant::now(),
            escape: RefCell::new(Some(EscapeTwice::new(signal.clone()))),
            // The notes are for all tests at once, so this one leaves them alone.
            presses: None,
            hands: None,
            tap: OnceCell::new(),
        }
    }

    /// The events are only made here and go nowhere.
    #[test]
    fn what_the_hands_do_is_told_in_few_words() {
        let key = |code, flags| {
            let event = CGEvent::new_keyboard_event(None, code, true).unwrap();
            CGEvent::set_flags(Some(&event), flags);
            hand(CGEventType::KeyDown, &event)
        };
        let letter = key(0, CGEventFlags::empty());
        assert!(matches!(letter, Some(Hand::Types { switches: false })));
        let next_app = key(48, CGEventFlags::MaskCommand);
        assert!(matches!(next_app, Some(Hand::Types { switches: true })));
        let (at, button) = (CGPoint::new(30.5, 40.0), CGMouseButton::Left);
        let event = CGEvent::new_mouse_event(None, CGEventType::MouseMoved, at, button).unwrap();
        let moved = hand(CGEventType::MouseMoved, &event);
        assert!(matches!(moved, Some(Hand::Moves((30, 40)))));
        assert!(matches!(
            hand(CGEventType::ScrollWheel, &event),
            Some(Hand::Turns)
        ));
        assert!(hand(CGEventType::KeyUp, &event).is_none());
    }

    /// The owner decided it on 2027-01-01: whoever moves the mouse wants openctrl to go on.
    #[test]
    fn no_movement_of_the_mouse_pauses_or_ends_a_task() {
        let signal = Signal::default();
        let watcher = watcher(&signal);
        for kind in HAND.into_iter().cycle().take(600) {
            watcher.take(read(kind, 0, 4711, 0, false));
            assert_eq!(signal.check(), Ok(()));
        }
        // A click is no reason either, and Escape still counts after all of that.
        for kind in [CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
            watcher.take(read(kind, 0, 4711, 0, false));
        }
        assert_eq!(signal.check(), Ok(()));
        for _ in 0..2 {
            watcher.take(read(CGEventType::KeyDown, 0, 4711, ESCAPE, false));
            watcher.take(read(CGEventType::MouseMoved, 0, 4711, 0, false));
        }
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }

    #[test]
    fn a_press_of_a_program_is_told_from_one_of_a_device() {
        let device = |kind| press(kind, false, false, 0);
        let program = |kind| press(kind, false, false, 4712);
        for kind in [
            CGEventType::KeyDown,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::OtherMouseUp,
        ] {
            assert_eq!(device(kind), Some(Press::Person));
            assert_eq!(program(kind), Some(Press::Program));
            assert_eq!(press(kind, true, false, 0), Some(Press::Program), "ours");
        }
        for kind in [CGEventType::KeyUp, CGEventType::MouseMoved] {
            assert_eq!((device(kind), program(kind)), (None, None));
        }
        let held = |source| press(CGEventType::KeyDown, false, true, source);
        assert_eq!(held(0), None, "the person holds it since before");
        assert_eq!(held(4712), Some(Press::Program));
    }

    /// Otherwise openctrl would stop itself as soon as it presses Escape twice.
    #[test]
    fn what_openctrl_does_itself_is_not_the_person() {
        for kind in [CGEventType::KeyDown, CGEventType::MouseMoved] {
            assert_eq!(read(kind, 4711, 4711, 53, false), Seen::Nothing);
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

    /// A task whose watcher is told by `hidden` whether the system hides the keys, and what ends the watcher.
    fn task(hidden: impl Fn() -> bool + Send + 'static) -> (Signal, impl FnOnce()) {
        let signal = Signal::default();
        let (watched, (end, ended)) = (signal.clone(), channel::<()>());
        let thread = thread::spawn(move || {
            let round = |limit| ended.recv_timeout(limit) == Err(RecvTimeoutError::Timeout);
            watch_on(&watched, round, hidden);
        });
        (signal, move || {
            drop(end);
            thread.join().unwrap();
        })
    }

    fn is_soon(signal: &Signal, expected: Result<(), Trouble>) -> bool {
        let end = Instant::now() + Duration::from_secs(1);
        while signal.check() != expected && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        signal.check() == expected
    }

    /// Escape would do nothing from then on.
    #[test]
    fn a_password_field_that_gets_the_focus_pauses_the_task() {
        let hides = Arc::new(AtomicBool::new(false));
        let hidden = hides.clone();
        let (signal, end) = task(move || hidden.load(Ordering::SeqCst));
        thread::sleep(ASK * 2);
        assert_eq!(signal.check(), Ok(()));
        hides.store(true, Ordering::SeqCst);
        assert!(is_soon(&signal, Err(Trouble::Paused)));

        // The person knows that by now, and wants it to go on.
        signal.resume();
        thread::sleep(ASK * 3);
        assert_eq!(signal.check(), Ok(()));
        // The next field is a new reason.
        hides.store(false, Ordering::SeqCst);
        thread::sleep(ASK * 2);
        hides.store(true, Ordering::SeqCst);
        assert!(is_soon(&signal, Err(Trouble::Paused)));
        end();
    }

    /// Nobody has to say "go on" after every password. But whoever said "wait" meanwhile still means it.
    #[test]
    fn the_task_goes_on_by_itself_when_the_password_field_is_left() {
        let hides = Arc::new(AtomicBool::new(true));
        let hidden = hides.clone();
        let (signal, end) = task(move || hidden.load(Ordering::SeqCst));
        for expected in [Ok(()), Err(Trouble::Paused)] {
            hides.store(true, Ordering::SeqCst);
            assert!(is_soon(&signal, Err(Trouble::Paused)));
            if expected.is_err() {
                signal.pause();
            }
            hides.store(false, Ordering::SeqCst);
            thread::sleep(ASK * 2);
            assert!(is_soon(&signal, expected));
        }
        signal.resume();
        assert_eq!(signal.check(), Ok(()));
        end();
    }

    /// The field can get the focus right after the proof that Escape works, before the watcher has asked for the first time.
    #[test]
    fn a_password_field_from_the_very_beginning_pauses_the_task_as_well() {
        let (signal, end) = task(|| true);
        assert!(is_soon(&signal, Err(Trouble::Paused)));
        end();
    }

    #[test]
    fn a_running_task_asks_only_a_few_times_in_a_second() {
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = asked.clone();
        let (signal, end) = task(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            false
        });
        thread::sleep(Duration::from_secs(1));
        end();
        let asked = asked.load(Ordering::SeqCst);
        assert!((2..=6).contains(&asked), "{asked}");
        assert_eq!(signal.check(), Ok(()));
    }

    /// Presses Escape, so only while nobody uses the computer.
    #[test]
    #[ignore = "needs the permissions to control apps and to watch input"]
    fn escape_twice_stops_a_task_on_this_computer() {
        let signal = Signal::default();
        let watch = StopWatch::for_task(signal.clone()).unwrap();
        assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        for expected in [Ok(()), Err(Trouble::Stopped)] {
            for down in [true, false] {
                let event = CGEvent::new_keyboard_event(None, 53, down);
                CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
            }
            thread::sleep(Duration::from_millis(100));
            assert_eq!(signal.check(), expected);
        }
    }

    /// Presses F13, so only while nobody uses the computer.
    #[test]
    #[ignore = "needs the permissions to control apps and to watch input"]
    fn a_key_from_a_program_is_not_taken_for_a_person() {
        let watch = StopWatch::for_task(Signal::default()).unwrap();
        assert_eq!(watch.prove(Duration::from_secs(1)), StopProof::Works);
        assert_eq!(last_press(), Press::Unknown);
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, 105, down);
            CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        }
        let end = Instant::now() + Duration::from_millis(500);
        while last_press() == Press::Unknown && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(last_press(), Press::Program);
        drop(watch);
        assert_eq!(last_press(), Press::Unknown);
    }

    /// Moves nothing and presses only the marked test key.
    #[test]
    #[ignore = "needs the permissions to control apps and to watch input"]
    fn a_recording_notes_nothing_that_the_hands_do_on_this_computer() {
        let recording = StopWatch::for_recording(Signal::default()).unwrap();
        assert_eq!(recording.prove(Duration::from_secs(1)), StopProof::Works);
        assert!(!person::is_watched());
        let _task = StopWatch::for_task(Signal::default()).unwrap();
        assert!(person::is_watched());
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
