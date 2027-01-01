//! openctrl works while the hand of a person is at the mouse. The person is this test: what it sends carries no mark, so for the
//! watcher of the stop keys it is somebody else.

use super::super::stop::StopWatch;
use super::*;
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

/// Moves the mouse to and fro until it is dropped.
struct Hand {
    over: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Hand {
    fn moves() -> Hand {
        let over = Arc::new(AtomicBool::new(false));
        let ends = over.clone();
        let thread = thread::spawn(move || {
            for way in [40, -25, -40, 25].into_iter().cycle() {
                if ends.load(Ordering::SeqCst) {
                    return;
                }
                mouse_as_a_person((way, way / 2), MOUSEEVENTF_MOVE);
                thread::sleep(Duration::from_millis(3));
            }
        });
        Hand {
            over,
            thread: Some(thread),
        }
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

/// Before, a movement of 24 points paused the task. Now every click still goes where it should, and nothing waits.
#[test]
#[ignore = "needs a screen"]
fn a_hand_that_moves_the_mouse_changes_no_click_and_pauses_nothing() {
    let mut bench = Bench::new();
    let signal = Signal::default();
    let watch = StopWatch::for_task(signal.clone()).unwrap();
    let hand = Hand::moves();
    let look = bench.windows.look(true).unwrap();
    let send = control(&look, Role::Button, "Send").place;
    let (x, y) = (send.x + send.width / 2.0, send.y + send.height / 2.0);
    for how in [Click::Once; 8] {
        let click = Action::ClickAt { x, y, how };
        let done = bench.run_until(&look, click, &signal);
        assert_eq!(done, Ok(None));
        let others = bench.expect("pressed Send");
        let pressed = others.iter().filter(|it| it.starts_with("pressed"));
        assert_eq!(pressed.count(), 0, "{others:?}");
    }
    let name = id(&look, Role::TextField, "Name");
    let typed = Action::Type(name, "Hello".into());
    assert_eq!(bench.run_until(&look, typed, &signal), Ok(None));
    drop(hand);
    println!("{:?}", crate::press::person_did());
    assert_eq!(signal.check(), Ok(()));
    let look = bench.look();
    let value = control(&look, Role::TextField, "Name").value.clone();
    assert_eq!(value.as_deref(), Some("Hello"));
    drop(watch);
    assert_eq!(crate::press::person_did(), PersonDid::default());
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
    let rests = thread::spawn(move || {
        thread::sleep(Duration::from_millis(700));
        drop(hand);
        Instant::now()
    });
    let done = bench.run_until(&look, Action::Drag { from, to }, &signal);
    let (ended, rested) = (Instant::now(), rests.join().unwrap());
    println!(
        "it was over {:?} after the hand",
        ended.duration_since(rested)
    );
    assert_eq!((done, signal.check()), (Ok(None), Ok(())));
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
    assert!(matches!(held, Err(Trouble::Failed(_))), "{held:?}");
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
    let area = system::seen(bench.handle).unwrap();
    let inside = (
        i32::midpoint(area.left, area.right),
        i32::midpoint(area.top, area.bottom),
    );
    // Whatever lies beside it, it is another window.
    let outside = (area.left - 40, inside.1);
    let now = Instant::now();
    for (pixel, clicked) in [(inside, Some(now)), (outside, None)] {
        let _click = crate::press::tests::pretend_click((now, pixel));
        assert_eq!(bench.windows.person_clicked_here(), clicked, "{pixel:?}");
    }
}
