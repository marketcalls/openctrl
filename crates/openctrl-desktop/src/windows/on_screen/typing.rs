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
fn what_makes_a_classic_field_slow() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Controls::{EM_REPLACESEL, EM_SETSEL};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::HSTRING;
    for (length, role, name) in [
        (0, Role::TextArea, "Message"),
        (5000, Role::TextArea, "Message"),
        (0, Role::TextField, "Name"),
        (200, Role::TextField, "Name"),
    ] {
        let mut bench = Bench::with("silent");
        let look = bench.look();
        let field = id(&look, role, name);
        bench
            .run(&look, Action::SetValue(field, prose(length)))
            .unwrap();
        bench.run(&look, Action::Type(field, "a".into())).unwrap();
        bench.windows.settle(LONG);
        let thread = system::thread_and_process(bench.handle).0;
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        unsafe { GetGUIThreadInfo(thread, &mut info) }.unwrap();
        let field = info.hwndFocus;
        unsafe {
            SendMessageW(
                field,
                EM_SETSEL,
                Some(WPARAM(100_000)),
                Some(LPARAM(100_000)),
            )
        };
        let hand_over = |what: &str| {
            let start = Instant::now();
            for letter in "abcdefghij".repeat(5).encode_utf16() {
                let letter = Some(WPARAM(letter.into()));
                unsafe { SendMessageW(field, WM_CHAR, letter, Some(LPARAM(1))) };
            }
            println!(
                "{name} {length} {what}: 50 letters one by one in {:?}",
                start.elapsed()
            );
            let start = Instant::now();
            let text = HSTRING::from("abcdefghijabcdefghij");
            for _ in 0..5 {
                let text = Some(LPARAM(text.as_ptr() as isize));
                unsafe { SendMessageW(field, EM_REPLACESEL, Some(WPARAM(1)), text) };
            }
            println!(
                "{name} {length} {what}: 5 times 20 letters in {:?}",
                start.elapsed()
            );
        };
        hand_over("while openctrl listens");
        bench.windows = Windows::only(bench.app.id());
        thread::sleep(A_WHILE * 2);
        hand_over("while nobody listens");
        unsafe {
            let _ = ShowWindow(bench.handle, SW_MINIMIZE);
        }
        thread::sleep(A_WHILE);
        hand_over("while nobody listens or looks");
    }
}
