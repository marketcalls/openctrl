//! Letters on their way: how fast they arrive, and that none does after Stop or in another window.
//!
//! Every one of these runs with three fields, because letters reach them in different ways: a classic one, one that the app
//! draws itself, and one that is drawn and says nothing about what is in it.

use super::super::test_window::now;
use super::*;

/// So many letters may be on their way to an app at any moment.
const MOST_ON_THE_WAY: usize = 20;

/// The special words for the window, and the field to type into.
const FIELDS: [(&str, Role, &str); 3] = [
    ("", Role::TextArea, "Message"),
    ("drawn", Role::TextField, "Drawn"),
    ("blind", Role::TextField, "Drawn"),
];

/// As a person would write it, so that no part of it is the same as the one before.
fn prose(letters: usize) -> String {
    let words = [
        "the",
        "offer",
        "for",
        "Riverside",
        "is",
        "ready",
        "and",
        "we",
        "met",
    ];
    let text = (0..).flat_map(|it| format!("{} {it} ", words[it % words.len()]).into_bytes());
    String::from_utf8(text.take(letters).collect()).unwrap()
}

/// The letters among these events: when each was in a field, and in which one.
fn letters(events: &[String]) -> Vec<(Duration, String)> {
    let letter = |event: &String| {
        let (when, field) = event.strip_prefix("letter ")?.split_once(' ')?;
        Some((Duration::from_nanos(when.parse().ok()?), field.to_string()))
    };
    events.iter().filter_map(letter).collect()
}

fn in_field(letters: &[(Duration, String)], name: &str) -> usize {
    letters.iter().filter(|it| it.1 == name).count()
}

#[test]
#[ignore = "needs a screen"]
fn how_fast_letters_arrive() {
    for (special, role, name) in FIELDS
        .into_iter()
        .chain([("late", Role::TextField, "Drawn")])
    {
        for count in [200, 5000] {
            let mut bench = Bench::with(&format!("silent {special}"));
            let look = bench.look();
            let text = prose(count);
            let action = Action::Type(id(&look, role, name), text.clone());
            let target = bench.windows.find(&action, &look).unwrap();
            let start = Instant::now();
            let done = bench
                .windows
                .act(approve(&action, &target), &Signal::default());
            let said = start.elapsed();
            assert_eq!(done, Ok(None), "{special} {name}");
            let read = Action::ReadText(id(&look, role, name));
            let mut there = 0;
            while special != "blind" && there < count && start.elapsed() < PATIENCE * 4 {
                // An app that is still busy with the letters may not answer.
                let now = bench.run(&look, read.clone()).ok().flatten();
                there = now.map_or(there, |it| it.chars().count());
            }
            let speed = count as f64 / said.as_secs_f64();
            println!(
                "{name} {special}: {count} letters, done after {said:?} ({speed:.0} a second), all there after {:?}",
                start.elapsed()
            );
        }
    }
}

#[test]
#[ignore = "needs a screen"]
fn after_stop_not_one_more_letter_arrives() {
    for (special, role, name) in FIELDS {
        for slow in ["", "slow"] {
            let mut bench = Bench::with(&format!("{special} {slow}"));
            let look = bench.look();
            let signal = Signal::default();
            let person = signal.clone();
            let action = Action::Type(id(&look, role, name), prose(29_500));
            let target = bench.windows.find(&action, &look).unwrap();
            let stopped = thread::spawn(move || {
                thread::sleep(Duration::from_millis(400));
                person.stop();
                now()
            });
            let result = bench.windows.act(approve(&action, &target), &signal);
            let stopped = stopped.join().unwrap();
            assert_eq!(result, Err(Trouble::Stopped));
            let letters = letters(&bench.rest());
            let after = letters.iter().filter(|it| it.0 > stopped).count();
            println!(
                "{name} {special} {slow}: {} letters, {after} of them after Stop",
                letters.len()
            );
            assert!(!letters.is_empty());
            assert!(after <= MOST_ON_THE_WAY, "{after}");
        }
    }
}

/// Once at a moment that the app chooses, and once because of a letter, as with an app that says that this text cannot be changed.
#[test]
#[ignore = "needs a screen"]
fn a_window_that_comes_to_the_front_gets_no_letter() {
    let mut wrong = 0;
    for (special, role, name) in FIELDS {
        for slow in ["", "slow"] {
            for at in ["", "steals_at=30"] {
                let mut bench = Bench::with(&format!("{special} {slow} {at}"));
                let look = bench.look();
                if at.is_empty() {
                    assert_eq!(bench.press(Role::Button, "Steal the focus"), Ok(None));
                }
                let result = bench.run(&look, Action::Type(id(&look, role, name), prose(29_500)));
                let mut events = bench.expect("stolen Other");
                let before = letters(&events).len();
                events.extend(bench.rest());
                let letters = letters(&events);
                let other = in_field(&letters, "Other");
                println!(
                    "{name} {special} {slow} {at}: {result:?}, {before} letters before, {} after, {other} in the other window",
                    letters.len() - before
                );
                assert!(
                    matches!(result, Err(Trouble::Unclear | Trouble::LostFocus(_))),
                    "{result:?}"
                );
                wrong += other;
            }
        }
    }
    assert_eq!(wrong, 0);
}

#[test]
#[ignore = "needs a screen"]
fn what_a_question_costs() {
    use super::super::input::{Event, typing};
    use super::super::keys::pieces;
    use super::super::post::{has_kept_up, post};
    use super::super::uia::Uia;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let uia = Uia::new().unwrap();
    let median = |mut what: Box<dyn FnMut() + '_>| {
        let mut times: Vec<_> = (0..21)
            .map(|_| {
                let start = Instant::now();
                what();
                start.elapsed().as_micros()
            })
            .collect();
        times.sort_unstable();
        (times[10], times[20])
    };
    for (special, role, name) in [
        ("", Role::TextArea, "Message"),
        ("slow", Role::TextArea, "Message"),
        ("drawn", Role::TextField, "Drawn"),
        ("drawn slow", Role::TextField, "Drawn"),
        ("late", Role::TextField, "Drawn"),
    ] {
        let mut bench = Bench::with(&format!("silent {special}"));
        let look = bench.look();
        let field = id(&look, role, name);
        assert_eq!(
            bench.run(&look, Action::SetValue(field, prose(5000))),
            Ok(None)
        );
        assert_eq!(bench.run(&look, Action::Type(field, "a".into())), Ok(None));
        thread::sleep(A_WHILE);
        println!("--- {name} {special}");
        let window = bench.handle;
        let element = uia.focus().unwrap();
        println!("focus {:?}", median(Box::new(|| drop(uia.focus()))));
        println!(
            "content {:?}",
            median(Box::new(|| drop(element.content(40_000))))
        );
        println!(
            "null {:?}",
            median(Box::new(|| drop(has_kept_up(window, LONG))))
        );
        println!(
            "front {:?}",
            median(Box::new(|| drop(system::front_window())))
        );
        println!(
            "held {:?}",
            median(Box::new(|| drop(unsafe { GetAsyncKeyState(0x10) })))
        );
        let thread = system::thread_and_process(window).0;
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        println!(
            "thread {:?}",
            median(Box::new(|| drop(unsafe {
                GetGUIThreadInfo(thread, &mut info)
            })))
        );
        println!(
            "focus window {:?}, element {:?}, caret {:?} {:?}",
            info.hwndFocus,
            element.handle(),
            info.hwndCaret,
            info.rcCaret
        );
        let code = unsafe { SendMessageW(info.hwndFocus, WM_GETDLGCODE, None, None) };
        println!("says it wants {:#x}", code.0);
        for letter in ["b", "c", "d"] {
            let input: Vec<Event> = typing(&pieces(letter)).concat();
            let start = Instant::now();
            post(&input).unwrap();
            let sent = start.elapsed().as_micros();
            let probes: Vec<_> = (0..12)
                .map(|_| {
                    let start = Instant::now();
                    has_kept_up(window, LONG);
                    start.elapsed().as_micros()
                })
                .collect();
            println!("sent in {sent}, then {probes:?}");
            thread::sleep(Duration::from_millis(100));
        }
        let start = Instant::now();
        for letter in "abcdefghij".repeat(10).encode_utf16() {
            unsafe {
                SendMessageW(
                    info.hwndFocus,
                    WM_CHAR,
                    Some(WPARAM(letter.into())),
                    Some(LPARAM(1)),
                )
            };
        }
        println!("100 letters handed over in {:?}", start.elapsed());
        let start = Instant::now();
        for letter in "abcdefghij".repeat(5).chars() {
            post(&typing(&pieces(&letter.to_string())).concat()).unwrap();
            for _ in 0..8 {
                has_kept_up(window, LONG);
            }
        }
        println!(
            "50 letters as keys with 8 questions each in {:?}",
            start.elapsed()
        );
        println!("{:?}", bench.windows.settle(LONG));
    }
}
