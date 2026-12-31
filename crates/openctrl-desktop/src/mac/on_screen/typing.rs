//! Keys that wait, because the app is slower than openctrl. How the pretend app in `fake` lets them wait is only a guess at
//! what macOS and real apps do, so this is the proof.

use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// So many letters go out as one key, and only one key may be on its way.
const MOST_ON_THE_WAY: usize = 20;

unsafe extern "C" {
    /// The clock that the test app writes down with everything that happens to it.
    fn mach_absolute_time() -> u64;
}

fn now() -> u64 {
    // SAFETY: only reads a clock.
    unsafe { mach_absolute_time() }
}

/// As long as this lives, the app gets on only now and then.
struct Slowed {
    over: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Slowed {
    fn new(app: u32) -> Slowed {
        let over = Arc::new(AtomicBool::new(false));
        let is_over = over.clone();
        let tell = move |what: &str| {
            let app = app.to_string();
            let done = Command::new("/bin/kill").args([what, &app]).status();
            assert!(done.unwrap().success());
        };
        let thread = thread::spawn(move || {
            while !is_over.load(Ordering::SeqCst) {
                tell("-STOP");
                thread::sleep(Duration::from_millis(30));
                tell("-CONT");
                thread::sleep(Duration::from_millis(2));
            }
        });
        Slowed {
            over,
            thread: Some(thread),
        }
    }
}

impl Drop for Slowed {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// As a person would write it, so that no part of it is the same as the one before.
fn prose(letters: usize) -> String {
    let words = ["the", "offer", "for", "Riverside", "is", "ready"];
    let text = (0..).flat_map(|it| format!("{} {it} ", words[it % words.len()]).into_bytes());
    String::from_utf8(text.take(letters).collect()).unwrap()
}

/// When this field changed, and how many letters were in it then.
fn changes(events: &[String], name: &str) -> Vec<(u64, usize)> {
    let number = |line: &str, name: &str| {
        let (_, rest) = line.split_once(&format!(r#""{name}":"#))?;
        let end = rest.find(|it: char| !it.is_ascii_digit())?;
        rest[..end].parse::<u64>().ok()
    };
    let changed = events.iter().filter(|it| says(it, "changed", name));
    let change = |it: &String| Some((number(it, "ticks")?, number(it, "chars")? as usize));
    changed.filter_map(change).collect()
}

/// Nobody can call back the key that was already on its way when the window came. After it, nothing may arrive.
pub(super) fn at_most_one_key(events: &[String], name: &str) {
    let changes = changes(events, name);
    println!("{} keys arrived in {name}", changes.len());
    let is_small = changes.iter().all(|it| it.1 <= MOST_ON_THE_WAY);
    assert!(changes.len() <= 1 && is_small, "{changes:?}");
}

/// What came of a long text if the person stops after this time: how many letters were there before and how many came later.
fn stopped_after(time: Duration, slow: bool) -> (usize, usize) {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let action = Action::Type(id(&look, Role::TextArea, "Message"), prose(20_000));
    let target = desk.mac.find(&action, &look).unwrap();
    let slowed = slow.then(|| Slowed::new(desk.app.id()));
    let signal = Signal::default();
    let person = signal.clone();
    let stopped = thread::spawn(move || {
        thread::sleep(time);
        person.stop();
        now()
    });
    let result = desk.mac.act(approve(&action, &target), &signal);
    let stopped = stopped.join().unwrap();
    drop(slowed);
    let changes = changes(&desk.rest(), "Message");
    let count = |at: Option<&(u64, usize)>| at.map_or(0, |it| it.1);
    let before = count(changes.iter().rfind(|it| it.0 <= stopped));
    let after = count(changes.last()) - before;
    println!("slow {slow}: {result:?}, {before} letters before Stop and {after} after it");
    assert_eq!(result, Err(Trouble::Stopped));
    (before, after)
}

#[test]
#[ignore = "needs a screen"]
fn after_stop_only_one_key_arrives_however_slow_the_app_is() {
    for slow in [false, true] {
        // How long a slowed app takes until the first letter is chance. Stop has to come after it, but it always has to work.
        let has_begun = [700, 1400, 2800, 5600].into_iter().any(|time| {
            let (before, after) = stopped_after(Duration::from_millis(time), slow);
            assert!(after <= MOST_ON_THE_WAY, "{after}");
            before > 0
        });
        assert!(has_begun);
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_text_is_there_when_openctrl_says_so() {
    for (slow, count) in [(false, 200), (false, 5000), (true, 200)] {
        let mut desk = Desk::new(&[]);
        let look = desk.look();
        let message = id(&look, Role::TextArea, "Message");
        let action = Action::Type(message, prose(count));
        let target = desk.mac.find(&action, &look).unwrap();
        let slowed = slow.then(|| Slowed::new(desk.app.id()));
        let start = Instant::now();
        let done = desk.mac.act(approve(&action, &target), &Signal::default());
        let took = start.elapsed();
        drop(slowed);
        let speed = count as f64 / took.as_secs_f64();
        println!("slow {slow}: {count} letters after {took:?}, {speed:.0} a second");
        assert_eq!(done, Ok(None));
        let there = desk.run(&look, Action::ReadText(message));
        assert_eq!(there, Ok(Some(prose(count))));
    }
}

/// What openctrl answers when nothing was sent, because the app did not say in time whether the field is still there.
const NOT_BEGUN: [Trouble; 2] = [Trouble::Gone, Trouble::Slow];

/// Types a long text while another window comes to the front, and tells what came of it.
fn typed_while_a_window_comes() -> Trouble {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let action = Action::Type(id(&look, Role::TextArea, "Message"), prose(20_000));
    assert_eq!(desk.press(Role::Button, "Steal the focus"), Ok(None));
    let target = desk.mac.find(&action, &look).unwrap();
    let slowed = Slowed::new(desk.app.id());
    let result = desk.mac.act(approve(&action, &target), &Signal::default());
    drop(slowed);
    let mut events = desk.expect("stolen", "Other");
    events.extend(desk.rest());
    at_most_one_key(&events, "Other");
    let trouble = result.unwrap_err();
    if NOT_BEGUN.contains(&trouble) {
        assert_eq!(changes(&events, "Message"), []);
    }
    trouble
}

#[test]
#[ignore = "needs a screen"]
fn a_window_that_comes_to_the_front_of_a_slow_app_gets_at_most_one_key() {
    // Often the slowed app does not even answer whether the field is still there. Then openctrl does not begin at all.
    let mut tries = (0..8).map(|_| typed_while_a_window_comes());
    let begun = tries.find(|it| !NOT_BEGUN.contains(it));
    let has_noticed = matches!(begun, Some(Trouble::Unclear | Trouble::LostFocus(_)));
    assert!(has_noticed, "{begun:?}");
}
