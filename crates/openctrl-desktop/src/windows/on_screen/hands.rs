//! openctrl works while the hand of a person is at the mouse. The person is this test: what it sends carries no mark, so for the
//! watcher of the stop keys it is somebody else.

use super::super::input::{Button, Event, clicks};
use super::super::person::reached;
use super::super::post::{Pinned, post};
use super::super::stop::StopWatch;
use super::*;
use crate::person::{did, last_click_into};
use openctrl_core::hands::PersonDid;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};

fn mouse_as_a_person((dx, dy): (i32, i32), flags: MOUSE_EVENT_FLAGS) {
    let event = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                dwFlags: flags,
                ..MOUSEINPUT::default()
            },
        },
    };
    // SAFETY: the list is valid, and the size is that of one of its entries.
    assert_eq!(unsafe { SendInput(&[event], size_of::<INPUT>() as i32) }, 1);
}

/// Moves the mouse until it is dropped.
struct Hand {
    over: Arc<AtomicBool>,
    /// Gives back the longest time between two movements. On a busy computer that can be longer than a hand that rests.
    thread: Option<thread::JoinHandle<Duration>>,
}

impl Hand {
    /// To and fro.
    fn moves() -> Hand {
        let mut ways = [40, -25, -40, 25].into_iter().cycle();
        Hand::does(move || {
            let way = ways.next().unwrap_or_default();
            mouse_as_a_person((way, way / 2), MOUSEEVENTF_MOVE);
        })
    }

    /// From one of these pixels to the next, as a pen or a remote desktop does. For the way of an input through Windows it makes no
    /// difference that these carry the mark of openctrl.
    fn jumps(pixels: Vec<(i32, i32)>) -> Hand {
        let mut pixels = pixels.into_iter().cycle();
        Hand::does(move || {
            let (x, y) = pixels.next().unwrap_or_default();
            let _ = post(&vec![Event::Move { x, y }]);
        })
    }

    fn does(mut it: impl FnMut() + Send + 'static) -> Hand {
        let over = Arc::new(AtomicBool::new(false));
        let ends = over.clone();
        let thread = thread::spawn(move || {
            let (mut last, mut longest) = (Instant::now(), Duration::ZERO);
            while !ends.load(Ordering::SeqCst) {
                it();
                longest = longest.max(last.elapsed());
                last = Instant::now();
                thread::sleep(Duration::from_millis(3));
            }
            longest
        });
        Hand {
            over,
            thread: Some(thread),
        }
    }

    fn rests(mut self) -> Duration {
        self.over.store(true, Ordering::SeqCst);
        let thread = self.thread.take();
        thread.map_or(Duration::ZERO, |it| it.join().unwrap())
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Before, a movement of 24 points paused the task. Now every click still goes where it should, and only waits a moment for the hand.
#[test]
#[ignore = "needs a screen"]
fn a_hand_that_moves_the_mouse_changes_no_click_and_pauses_nothing() {
    let mut bench = Bench::new();
    let signal = Signal::default();
    let watch = StopWatch::for_task(signal.clone()).unwrap();
    let hand = Hand::moves();
    for how in [Click::Once; 3] {
        // A task waits and takes a new picture after each click, too. In the one before it, "Send" has no frame of the keyboard yet.
        bench.windows.settle(LONG);
        let look = bench.windows.look(true).unwrap();
        let send = control(&look, Role::Button, "Send").place;
        let (x, y) = (send.x + send.width / 2.0, send.y + send.height / 2.0);
        let click = Action::ClickAt { x, y, how };
        let began = Instant::now();
        let done = bench.run_until(&look, click, &signal);
        println!("a click took {:?}", began.elapsed());
        assert_eq!(done, Ok(None));
        let others = bench.expect("pressed Send");
        let pressed = others.iter().filter(|it| it.starts_with("pressed"));
        assert_eq!(pressed.count(), 0, "{others:?}");
    }
    let look = bench.look();
    let name = id(&look, Role::TextField, "Name");
    let typed = Action::Type(name, "Hello".into());
    assert_eq!(bench.run_until(&look, typed, &signal), Ok(None));
    drop(hand);
    println!("{:?}", did());
    assert_eq!(signal.check(), Ok(()));
    let look = bench.look();
    let value = control(&look, Role::TextField, "Name").value.clone();
    assert_eq!(value.as_deref(), Some("Hello"));
    drop(watch);
    assert_eq!(did(), PersonDid::default());
}

/// Here nobody waits for the hand. Without `Pinned`, about two of 1,000 presses went astray on Windows 10, by up to 49 pixels, and now
/// and then one went to another window.
#[test]
#[ignore = "needs a screen"]
fn every_press_lands_at_its_place_while_the_mouse_moves() {
    let mut bench = Bench::new();
    let _watch = StopWatch::for_task(Signal::default()).unwrap();
    let look = bench.windows.look(true).unwrap();
    let free = control(&look, Role::Text, "Waiting").place;
    let scale = system::scale(bench.handle);
    let place = scale.pixel(free.x + free.width / 2.0, free.y + free.height / 2.0);
    let around = [(30, 0), (-20, 10), (0, 15), (25, -5)].map(|(x, y)| (place.0 + x, place.1 + y));
    let _hands = (Hand::moves(), Hand::jumps(around.to_vec()));
    let there = format!("at {} {}", place.0, place.1);
    let began = Instant::now();
    for press in 1..=1000 {
        post(&clicks(Button::Left, place, 1)).unwrap();
        let before = bench.expect("up window");
        let at: Vec<_> = before.iter().filter(|it| it.starts_with("at ")).collect();
        assert_eq!(at, [&there], "press {press}");
    }
    println!("1000 presses took {:?}", began.elapsed());
}

/// What the test above needs luck for.
#[test]
#[ignore = "needs a screen"]
fn no_hand_takes_the_pointer_along_while_openctrl_presses() {
    let bench = Bench::new();
    let area = system::seen(bench.handle).unwrap();
    let place = (area.left + 100, area.top + 100);
    let pinned = Pinned::at(place).expect("Windows allows it");
    for _ in 0..3 {
        mouse_as_a_person((40, 20), MOUSEEVENTF_MOVE);
        assert_eq!(pointer(), Some(place));
    }
    // Afterwards it is theirs again.
    drop(pinned);
    mouse_as_a_person((40, 20), MOUSEEVENTF_MOVE);
    assert_ne!(pointer(), Some(place));
}

/// A movement in between would bend its way, so it waits for the hand, and never for long.
#[test]
#[ignore = "needs a screen"]
fn a_drag_waits_for_the_hand_and_then_goes_on() {
    let mut bench = Bench::new();
    let signal = Signal::default();
    let _watch = StopWatch::for_task(signal.clone()).unwrap();
    let look = bench.windows.look(true).unwrap();
    let (from, to) = (
        id(&look, Role::Text, "Waiting"),
        id(&look, Role::Text, "Here"),
    );
    let hand = Hand::moves();
    let end = Instant::now() + LONG;
    while did().moved.is_none() && Instant::now() < end {
        thread::sleep(Duration::from_millis(5));
    }
    // Windows leaves out a watcher that was too slow to answer.
    let is_seen = did().moved.is_some();
    let rests = thread::spawn(move || {
        thread::sleep(Duration::from_millis(700));
        (hand.rests(), Instant::now())
    });
    let began = Instant::now();
    let done = bench.run_until(&look, Action::Drag { from, to }, &signal);
    let ended = Instant::now();
    let (gap, rested) = rests.join().unwrap();
    println!(
        "seen: {is_seen}, longest gap {gap:?}, the drag took {:?}",
        ended - began
    );
    assert_eq!((done, signal.check()), (Ok(None), Ok(())));
    let has_waited = ended > rested || ended - began >= LONG;
    assert!(has_waited || !is_seen || gap > Duration::from_millis(200));
    bench.expect("down window");
    bench.expect("up window");
}

/// A click would let go of what they move, wherever that is.
#[test]
#[ignore = "needs a screen"]
fn nothing_is_clicked_while_the_person_holds_a_button_of_the_mouse() {
    let mut bench = Bench::new();
    let look = bench.windows.look(true).unwrap();
    let send = control(&look, Role::Button, "Send").place;
    let (x, y) = (send.x + send.width / 2.0, send.y + send.height / 2.0);
    let click = Action::ClickAt {
        x,
        y,
        how: Click::Once,
    };
    // The middle button does nothing in this window.
    mouse_as_a_person((0, 0), MOUSEEVENTF_MIDDLEDOWN);
    let held = bench.run(&look, click.clone());
    mouse_as_a_person((0, 0), MOUSEEVENTF_MIDDLEUP);
    assert_eq!(held, Err(Trouble::Held));
    let arrived = bench.rest();
    assert!(
        !arrived.iter().any(|it| it == "pressed Send"),
        "{arrived:?}"
    );
    assert_eq!(bench.run(&look, click), Ok(None));
    bench.expect("pressed Send");
}

/// Only then it was the person who went there, and openctrl may bring its own window back.
#[test]
#[ignore = "needs a screen"]
fn a_click_of_the_person_belongs_to_the_window_that_it_reached() {
    let mut bench = Bench::new();
    let window = system::number(bench.handle);
    let area = system::seen(bench.handle).unwrap();
    let inside = (
        i32::midpoint(area.left, area.right),
        i32::midpoint(area.top, area.bottom),
    );
    // Whatever lies beside it, it is another window.
    let outside = (area.left - 40, inside.1);
    // A window counts as the one in front a moment before it lies over the others.
    let end = Instant::now() + LONG;
    while !reached(inside).windows.contains(&window) && Instant::now() < end {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(reached(inside).windows.contains(&window));
    assert!(!reached(outside).windows.contains(&window));
    let now = Instant::now();
    for (clicked, expected) in [(window, Some(now)), (window + 1, None)] {
        let _click = crate::person::tests::pretend_click(now, clicked);
        assert_eq!(bench.windows.person_clicked_here(), expected);
    }
    // The watcher notes the same at the moment of the click. The middle button does nothing in this window.
    let _watch = StopWatch::for_task(Signal::default()).unwrap();
    let (x, y) = inside;
    // Windows leaves out a watcher that was too slow to answer, and on a busy computer that happens.
    let is_noticed = (0..5).any(|_| {
        post(&vec![Event::Move { x, y }]).unwrap();
        mouse_as_a_person((0, 0), MOUSEEVENTF_MIDDLEDOWN);
        mouse_as_a_person((0, 0), MOUSEEVENTF_MIDDLEUP);
        let end = Instant::now() + LONG;
        while last_click_into(|it| it == window).is_none() && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        last_click_into(|it| it == window).is_some()
    });
    assert!(is_noticed);
}

fn said(window: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW};
    let extra = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    let (thread, process) = system::thread_and_process(window);
    format!(
        "{} {:?} {:?} extra {extra:#x} thread {thread} process {process} {:?} visible {} cloaked {} enabled {} hung {} minimized {} at {:?}",
        system::number(window),
        system::class(window),
        system::title(window),
        system::program(process),
        system::is_visible(window),
        system::is_cloaked(window),
        system::is_enabled(window),
        system::is_hung(window),
        system::is_minimized(window),
        system::outer(window),
    )
}

/// Only for trying.
#[test]
#[ignore = "needs a screen"]
fn what_lies_over_the_window() {
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
        SetWindowPos,
    };
    for round in 0..4 {
        let first = system::foreground().map(said);
        let bench = Bench::new();
        let began = Instant::now();
        let window = bench.handle;
        let area = system::seen(window).unwrap();
        let inside = (
            i32::midpoint(area.left, area.right),
            i32::midpoint(area.top, area.bottom),
        );
        let mut last = (None, None);
        let mut is_there = false;
        while began.elapsed() < LONG {
            let now = (system::at(inside), system::foreground());
            if now != last {
                println!(
                    "TRY round {round} {:?}: at {:?}; front {:?}",
                    began.elapsed(),
                    now.0.map(system::number),
                    now.1.map(system::number)
                );
                last = now;
            }
            is_there = now.0 == Some(window);
            thread::sleep(Duration::from_millis(2));
        }
        if is_there {
            continue;
        }
        println!("TRY COVERED round {round}, before it in front: {first:?}");
        let order = |when: &str| {
            println!(
                "TRY order {when}, at the place: {:?}",
                system::at(inside).map(said)
            );
            for it in system::windows()
                .into_iter()
                .filter(|it| system::is_visible(*it))
                .take(12)
            {
                println!("TRY    {}", said(it));
                if it == window {
                    break;
                }
            }
        };
        order("as it is");
        let none = windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(0);
        let _ = none;
        println!("TRY foreground again: {:?}", unsafe {
            SetForegroundWindow(window)
        });
        thread::sleep(Duration::from_millis(300));
        order("after foreground");
        println!("TRY to the top: {:?}", unsafe { BringWindowToTop(window) });
        thread::sleep(Duration::from_millis(300));
        order("after to the top");
        println!("TRY position: {:?}", unsafe {
            SetWindowPos(
                window,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        });
        thread::sleep(Duration::from_millis(300));
        order("after position");
    }
}
