//! openctrl works while the hand of a person is at the mouse. The person is this test: what it sends carries no mark, so for the
//! watcher of the stop keys it is somebody else.

use super::super::input::{Button, Event, clicks};
use super::super::person::reached;
use super::super::post::post;
use super::super::stop::StopWatch;
use super::super::stop::tests::dawdle;
use super::*;
use crate::person::{did, last_click_into};
use crate::{Press, last_press};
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

/// Windows lets a movement of the person come in between a movement of openctrl and its press only while it asks a program that watches
/// the mouse. So openctrl does not watch it then. Here nobody waits for the hand, and the watcher is slow, as on a busy computer.
#[test]
#[ignore = "needs a screen"]
fn a_press_lands_at_its_place_while_the_mouse_moves() {
    let mut bench = Bench::new();
    let _watch = StopWatch::for_task(Signal::default()).unwrap();
    let _slow = dawdle(Duration::from_millis(5));
    let look = bench.windows.look(true).unwrap();
    let free = control(&look, Role::Text, "Waiting").place;
    let scale = system::scale(bench.handle);
    let place = scale.pixel(free.x + free.width / 2.0, free.y + free.height / 2.0);
    // All of them lie in the window of this test, so a press that goes astray does nothing either.
    let around = [(30, 0), (-20, 10), (0, 15), (25, -5)].map(|(x, y)| (place.0 + x, place.1 + y));
    for (how, hand) in [
        ("like a mouse", Hand::moves()),
        ("like a pen", Hand::jumps(around.to_vec())),
    ] {
        let mut off = Vec::new();
        for _ in 0..100 {
            post(&clicks(Button::Left, place, 1)).unwrap();
            // Nobody watched, and still no program can answer a question of openctrl this way.
            assert_eq!(last_press(), Press::Program);
            let others = bench.expect("up window");
            let at = others.iter().find_map(|it| {
                let (x, y) = it.strip_prefix("at ")?.split_once(' ')?;
                Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?))
            });
            let (x, y) = at.expect("the window tells where it was pressed");
            off.push((x - place.0).abs().max((y - place.1).abs()));
        }
        drop(hand);
        let farthest = off.iter().max().copied().unwrap_or_default();
        let beside = off.iter().filter(|it| **it > 0).count();
        println!(
            "{how}: {beside} of 100 presses beside their place, the farthest by {farthest} pixels"
        );
        assert_eq!(beside, 0, "{how}");
    }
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
    for n in 0..6 {
        let there = system::at(inside).map(|it| {
            (
                system::number(it),
                system::class(it),
                system::title(it),
                system::thread_and_process(it),
            )
        });
        println!("TRY {n}: at {inside:?} is {there:?}, wanted {window}, area {area:?}");
        if there.is_some_and(|it| it.0 == window) {
            break;
        }
        thread::sleep(Duration::from_millis(500));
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

/// Only for trying.
#[test]
#[ignore = "needs a screen"]
fn where_presses_land() {
    use super::super::hook::HOW;
    use std::collections::BTreeMap;
    for round in 1..=3 {
        for (what, is_watched, how, slow, many) in [
            ("nobody watches", false, 0, 0, 300),
            ("nobody watches, pinned", false, 2, 0, 300),
            ("watched as before", true, 0, 0, 300),
            ("lets go", true, 1, 0, 300),
            ("pinned", true, 2, 0, 300),
            ("watched as before, slow", true, 0, 5, 60),
            ("lets go, slow", true, 1, 5, 60),
            ("pinned, slow", true, 2, 5, 60),
        ] {
            let mut bench = Bench::new();
            let _watch = is_watched.then(|| StopWatch::for_task(Signal::default()).unwrap());
            let _slow = dawdle(Duration::from_millis(slow));
            HOW.store(how, Ordering::SeqCst);
            let look = bench.windows.look(true).unwrap();
            let free = control(&look, Role::Text, "Waiting").place;
            let scale = system::scale(bench.handle);
            let place = scale.pixel(free.x + free.width / 2.0, free.y + free.height / 2.0);
            let around =
                [(30, 0), (-20, 10), (0, 15), (25, -5)].map(|(x, y)| (place.0 + x, place.1 + y));
            for which in ["a mouse", "a pen", "both"] {
                let _mouse = (which != "a pen").then(Hand::moves);
                let _pen = (which != "a mouse").then(|| Hand::jumps(around.to_vec()));
                let mut off = BTreeMap::<String, usize>::new();
                let mut times = Vec::new();
                for _ in 0..many {
                    let began = Instant::now();
                    post(&clicks(Button::Left, place, 1)).unwrap();
                    times.push(began.elapsed());
                    let mut got = Vec::new();
                    while let Ok(line) = bench.events.recv_timeout(Duration::from_secs(1)) {
                        let is_over = line == "up window";
                        got.push(line);
                        if is_over {
                            break;
                        }
                    }
                    let at = got.iter().find_map(|it| {
                        let (x, y) = it.strip_prefix("at ")?.split_once(' ')?;
                        Some((
                            x.parse::<i32>().ok()? - place.0,
                            y.parse::<i32>().ok()? - place.1,
                        ))
                    });
                    let it = match at {
                        Some((0, 0)) if got.iter().any(|it| it == "up window") => "there".into(),
                        Some(at) => format!("{at:?}, {got:?}"),
                        None => format!("elsewhere, {got:?}"),
                    };
                    *off.entry(it).or_default() += 1;
                }
                times.sort_unstable();
                let (all, most) = (times.len(), times[times.len() - 1]);
                println!(
                    "TRY round {round}, {what}, {which}: {off:?} of {many}, one took {:?} in the middle and {most:?} at most",
                    times[all / 2]
                );
            }
            HOW.store(1, Ordering::SeqCst);
        }
    }
}
