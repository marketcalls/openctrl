//! Letters on their way: how fast they arrive, and that none does after Stop or in another window.
//!
//! Every one of these runs with three fields, because letters reach them in different ways: a classic one, one that the app
//! draws itself, and one that is drawn and says nothing about what is in it.

use super::super::find::covered;
use super::super::input::letters::{MOST_ON_THE_WAY, MOST_UNSEEN};
use super::super::stop::StopWatch;
use super::super::stop::tests::{move_as_a_person, press_escape_as_a_person};
use super::super::test_window::now;
use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;

/// A field to type into.
#[derive(Clone, Copy)]
struct Place {
    /// What the window has to be told to have it.
    special: &'static str,
    role: Role,
    name: &'static str,
    /// So many letters may arrive after Stop.
    most: usize,
}

const CLASSIC: Place = Place {
    special: "",
    role: Role::TextArea,
    name: "Message",
    most: 1,
};
const DRAWN: Place = Place {
    special: "drawn",
    role: Role::TextField,
    name: "Drawn",
    most: MOST_ON_THE_WAY,
};
const BLIND: Place = Place {
    special: "blind",
    most: MOST_UNSEEN,
    ..DRAWN
};
const BLIND_WITH_CARET: Place = Place {
    special: "blind caret",
    ..BLIND
};
/// Another part of the app shows the letters, and that takes longer than taking them.
const LATE: Place = Place {
    special: "late",
    ..DRAWN
};
const BLIND_AND_LATE: Place = Place {
    special: "blind late",
    ..BLIND
};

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

/// When each letter was in a field, and in which one.
type Letters = Vec<(Duration, String)>;

/// The letters among these events.
fn letters(events: &[String]) -> Letters {
    let letter = |event: &String| {
        let (when, field) = event.strip_prefix("letter ")?.split_once(' ')?;
        Some((Duration::from_nanos(when.parse().ok()?), field.to_string()))
    };
    events.iter().filter_map(letter).collect()
}

/// Types a text that takes longer than the test, while `person` does something from the first letter on. It gives back when the task
/// was over for them.
fn type_until(
    bench: &mut Bench,
    place: Place,
    signal: &Signal,
    person: impl FnOnce() -> Duration + Send + 'static,
) -> (Result<Option<String>, Trouble>, Letters, usize) {
    let look = bench.look();
    let action = Action::Type(id(&look, place.role, place.name), prose(29_500));
    let target = bench.windows.find(&action, &look).unwrap();
    let typed = bench.typed.clone();
    let over = thread::spawn(move || {
        let end = Instant::now() + PATIENCE;
        while !typed.load(Ordering::SeqCst) && Instant::now() < end {
            thread::sleep(Duration::from_millis(1));
        }
        person()
    });
    let result = bench.windows.act(approve(&action, &target), signal);
    let over = over.join().unwrap();
    let letters = letters(&bench.rest());
    let after = letters.iter().filter(|it| it.0 > over).count();
    (result, letters, after)
}

/// `Done` has to mean that all of it is there.
#[test]
#[ignore = "needs a screen"]
fn a_text_is_there_when_openctrl_says_so() {
    for (place, count) in [
        (CLASSIC, 200),
        (CLASSIC, 5000),
        (DRAWN, 200),
        (DRAWN, 5000),
        (LATE, 200),
        (LATE, 1000),
        (BLIND, 200),
        (BLIND_WITH_CARET, 200),
    ] {
        let mut bench = Bench::with(&format!("silent {}", place.special));
        let look = bench.look();
        let (field, text) = (id(&look, place.role, place.name), prose(count));
        let action = Action::Type(field, text.clone());
        let target = bench.windows.find(&action, &look).unwrap();
        let start = Instant::now();
        let done = bench
            .windows
            .act(approve(&action, &target), &Signal::default());
        let said = start.elapsed();
        let speed = count as f64 / said.as_secs_f64();
        println!(
            "{} {}: {count} letters after {said:?}, {speed:.0} a second",
            place.name, place.special
        );
        assert_eq!(done, Ok(None));
        if place.special == BLIND_WITH_CARET.special {
            // Without any sign it would be 4 letters in 150 milliseconds at most.
            assert!(speed > 30.0, "the caret says when a letter is there");
        }
        if place.most > MOST_UNSEEN || place.most == 1 {
            let read = || bench.run(&look, Action::ReadText(field));
            let mut tries = std::iter::repeat_with(read);
            let there = tries.find(|it| *it != Err(Trouble::NoAnswer)).unwrap();
            println!("it could be read after {:?}", start.elapsed() - said);
            assert_eq!(plain(there.unwrap().as_deref()), text);
        }
    }
}

#[test]
#[ignore = "needs a screen"]
fn after_stop_not_one_more_letter_arrives() {
    let mut wrong = Vec::new();
    for place in [CLASSIC, DRAWN, BLIND, LATE, BLIND_AND_LATE] {
        for slow in ["", "slow"] {
            let mut bench = Bench::with(&format!("{} {slow}", place.special));
            let signal = Signal::default();
            let theirs = signal.clone();
            let person = move || {
                thread::sleep(Duration::from_millis(400));
                theirs.stop();
                now()
            };
            let (result, letters, after) = type_until(&mut bench, place, &signal, person);
            let count = letters.len();
            let what = format!(
                "{} {slow}: {count} letters, {after} after Stop",
                place.special
            );
            println!("{what}");
            if result != Err(Trouble::Stopped) || count == 0 || after > place.most {
                wrong.push((what, result));
            }
        }
    }
    assert_eq!(wrong, []);
}

/// The keys go through the same Windows as the letters, so they must not have to wait for them.
#[test]
#[ignore = "needs a screen"]
fn escape_twice_stops_the_typing_also_while_the_person_holds_a_key() {
    let mut wrong = Vec::new();
    for place in [CLASSIC, DRAWN, BLIND] {
        for (slow, holds) in [("", false), ("slow", false), ("slow", true)] {
            let mut bench = Bench::with(&format!("stays {} {slow}", place.special));
            let signal = Signal::default();
            let watch = StopWatch::for_task(signal.clone()).unwrap();
            let theirs = signal.clone();
            let person = move || {
                thread::sleep(Duration::from_millis(300));
                if holds {
                    move_as_a_person(VK_SHIFT, true);
                    thread::sleep(Duration::from_millis(100));
                }
                press_escape_as_a_person();
                thread::sleep(Duration::from_millis(100));
                press_escape_as_a_person();
                let end = Instant::now() + LONG;
                while theirs.check() != Err(Trouble::Stopped) && Instant::now() < end {
                    thread::sleep(Duration::from_millis(1));
                }
                let over = now();
                if holds {
                    thread::sleep(Duration::from_millis(100));
                    move_as_a_person(VK_SHIFT, false);
                }
                over
            };
            let start = Instant::now();
            let (result, letters, after) = type_until(&mut bench, place, &signal, person);
            drop(watch);
            let what = format!(
                "{} {slow} {holds}: {} letters, {after} after Stop, back after {:?}",
                place.special,
                letters.len(),
                start.elapsed()
            );
            println!("{what}");
            if result != Err(Trouble::Stopped) || letters.is_empty() || after > place.most {
                wrong.push((what, result));
            }
        }
    }
    assert_eq!(wrong, []);
}

/// With Control, every letter would be a shortcut.
#[test]
#[ignore = "needs a screen"]
fn nothing_is_typed_while_the_person_holds_a_key() {
    for place in [CLASSIC, DRAWN, BLIND] {
        let mut bench = Bench::with(place.special);
        let look = bench.look();
        let field = id(&look, place.role, place.name);
        assert_eq!(bench.run(&look, Action::Press(field)), Ok(None));
        move_as_a_person(VK_SHIFT, true);
        let result = bench.run(&look, Action::Type(field, "Hello".into()));
        move_as_a_person(VK_SHIFT, false);
        assert!(matches!(result, Err(Trouble::Failed(_))), "{result:?}");
        assert_eq!(letters(&bench.rest()), []);
        let result = bench.run(&look, Action::Type(field, "Hello".into()));
        assert_eq!((result, letters(&bench.rest()).len()), (Ok(None), 5));
    }
}

/// Types while another window of the app comes to the front. Gives back what happened if more letters than this got there.
fn type_while_a_window_comes(place: Place, special: &str, most: usize) -> Option<String> {
    let mut bench = Bench::with(&format!("{} {special}", place.special));
    let look = bench.look();
    if !special.contains("steals_at") {
        assert_eq!(bench.press(Role::Button, "Steal the focus"), Ok(None));
    }
    let text = Action::Type(id(&look, place.role, place.name), prose(29_500));
    let result = bench.run(&look, text);
    let mut events = bench.expect("stolen Other");
    let before = letters(&events).len();
    events.extend(bench.rest());
    let letters = letters(&events);
    let after = letters.len() - before;
    let other = letters.iter().filter(|it| it.1 == "Other").count();
    let what = format!(
        "{} {special}: {result:?}, {before} letters before, {after} after, {other} in the other window",
        place.special
    );
    println!("{what}");
    let has_noticed = match &result {
        Err(Trouble::Unclear | Trouble::LostFocus(_)) => true,
        // It came while openctrl looked whether the field is free, so before the first letter.
        Err(trouble) => *trouble == covered() && letters.is_empty(),
        Ok(_) => false,
    };
    (other > most || !has_noticed).then_some(what)
}

/// Windows 10 takes a moment longer to say that another window is in front, and gives it the letters of that moment. Measured on a
/// server of the same age, 20 times: one or two, and once three. The owner allowed three on 2027-01-01.
fn on_their_way(most: usize) -> usize {
    const FIRST_WINDOWS_11: u32 = 22_000;
    let said = std::process::Command::new("cmd")
        .args(["/c", "ver"])
        .output();
    let said = String::from_utf8_lossy(&said.unwrap().stdout).into_owned();
    // "Microsoft Windows [Version 10.0.20348.1]"
    let mut parts = said.split('.').skip(2);
    let build: u32 = parts
        .next()
        .and_then(|it| it.parse().ok())
        .expect("no version");
    if build < FIRST_WINDOWS_11 { 3 } else { most }
}

/// Once because of a letter, as with an app that says that this text cannot be changed. And where letters go to the field
/// itself, also at a moment that the app chooses.
#[test]
#[ignore = "needs a screen"]
fn a_window_that_comes_to_the_front_gets_no_letter() {
    let mut wrong = Vec::new();
    for slow in ["", "slow"] {
        wrong.extend(type_while_a_window_comes(CLASSIC, slow, 0));
        let special = format!("{slow} steals_at=30");
        wrong.extend(type_while_a_window_comes(CLASSIC, &special, 0));
        for place in [DRAWN, BLIND] {
            wrong.extend(type_while_a_window_comes(place, &special, on_their_way(0)));
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Other fields get their letters through the keyboard, and Windows gives a key to whatever has the focus when the app takes
/// it. So a window that comes up by itself in exactly that moment gets this one letter. Measured: 6 and 10 times of 60, in a
/// field that takes a letter in less than a millisecond.
#[test]
#[ignore = "needs a screen"]
fn a_window_that_comes_up_by_itself_gets_at_most_the_one_letter_that_was_on_its_way() {
    let mut wrong = Vec::new();
    for place in [DRAWN, BLIND] {
        for slow in ["", "slow"] {
            for _ in 0..3 {
                wrong.extend(type_while_a_window_comes(place, slow, on_their_way(1)));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Yes and No can be chosen with their first letter.
#[test]
#[ignore = "needs a screen"]
fn a_question_that_comes_up_is_not_answered_by_the_rest_of_the_text() {
    for place in [CLASSIC, DRAWN, BLIND] {
        for slow in ["", "slow"] {
            for at in [1, 6, 30] {
                let mut bench = Bench::with(&format!("{} {slow} asks_at={at}", place.special));
                let look = bench.look();
                let text = (0..50).map(|it| format!("no yes {it} ")).collect();
                let text = Action::Type(id(&look, place.role, place.name), text);
                let result = bench.run(&look, text);
                let events = bench.rest();
                let count = letters(&events).len();
                println!("{} {slow} {at}: {count} letters", place.special);
                assert_eq!(result, Err(Trouble::Unclear));
                assert!(
                    !events.iter().any(|it| it.starts_with("answered")),
                    "{events:?}"
                );
                assert!((at..=at + 1).contains(&count), "{count}");
            }
        }
    }
}

/// Many fields select all of their text when they get the focus, so that the next letter replaces it.
#[test]
#[ignore = "needs a screen"]
fn typing_adds_to_what_is_in_a_field() {
    for special in ["", "eager"] {
        for (role, name, other) in [
            (Role::TextField, "Name", "Message"),
            (Role::TextArea, "Message", "Name"),
        ] {
            let mut bench = Bench::with(special);
            let look = bench.look();
            let field = id(&look, role, name);
            let old = Action::SetValue(field, "Dear Sam".into());
            assert_eq!(bench.run(&look, old), Ok(None));
            let elsewhere = look.controls.iter().find(|it| it.name == other).unwrap().id;
            assert_eq!(bench.run(&look, Action::Press(elsewhere)), Ok(None));
            let more = Action::Type(field, ", hello".into());
            assert_eq!(bench.run(&look, more), Ok(None), "{special} {name}");
            let there = bench.run(&look, Action::ReadText(field)).unwrap();
            assert_eq!(
                there.as_deref(),
                Some("Dear Sam, hello"),
                "{special} {name}"
            );
        }
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_look_tells_what_stands_before_the_caret() {
    let mut bench = Bench::new();
    let look = bench.look();
    let message = id(&look, Role::TextArea, "Message");
    let fill = Action::SetValue(message, "Hi \u{1f600}\r\nSam".into());
    assert_eq!(bench.run(&look, fill), Ok(None));
    let mut told = Vec::new();
    for key in ["end", "home", "left", "left", "left"] {
        let key = Action::Key(message, keys(key, false));
        assert_eq!(bench.run(&look, key), Ok(None));
        told.push(bench.look().before_caret);
    }
    let last = |it: &Option<String>| it.as_ref().and_then(|it| it.chars().next_back());
    let told: Vec<_> = told.iter().map(last).collect();
    assert_eq!(told[0], Some('m'));
    assert!(told[1].is_some_and(char::is_whitespace), "{told:?}");
    assert_eq!(told[2], Some('\u{1f600}'), "{told:?}");
    // Some fields go over both halves of it with one key.
    assert!(
        told[3..].contains(&Some('i')) || told[3..].contains(&Some(' ')),
        "{told:?}"
    );
}

#[test]
#[ignore = "needs a screen"]
fn some_words_of_a_text_are_changed_and_nothing_else() {
    let mut bench = Bench::new();
    let look = bench.look();
    let message = id(&look, Role::TextArea, "Message");
    let old = "Hi Kim,\r\nin the category cat we meet at five.\r\nBest, Sam";
    let fill = Action::SetValue(message, old.into());
    assert_eq!(bench.run(&look, fill), Ok(None));
    let replace = |old: &str, new: &str| Action::Replace {
        control: message,
        old: old.into(),
        new: new.into(),
    };
    // To the end of the line above the last one. Whoever comes to the field is at the end of its text.
    for to in ["up", "end"] {
        let to = Action::Key(message, keys(to, false));
        assert_eq!(bench.run(&look, to), Ok(None));
    }
    let is_back = || Ok(Some(String::new()));
    for (old, new) in [
        ("cat", "dog"),
        (" at five", ""),
        ("Kim, in", "Kim, today in"),
    ] {
        assert_eq!(bench.run(&look, replace(old, new)), is_back(), "{old}");
    }
    let more = Action::Type(message, " Bye.".into());
    assert_eq!(bench.run(&look, more), Ok(None));
    let there = bench.run(&look, Action::ReadText(message)).unwrap();
    let there = there.unwrap().replace("\r\n", "\n");
    assert_eq!(
        there,
        "Hi Kim, today in the category dog we meet. Bye.\nBest, Sam"
    );
    let twice = bench.run(&look, replace("m", "n"));
    assert!(matches!(twice, Err(Trouble::Failed(_))), "{twice:?}");
    assert_eq!(
        bench.run(&look, Action::Select(message, "Best".into())),
        Ok(None)
    );
    assert_eq!(
        bench.run(&look, Action::Type(message, "Bye".into())),
        Ok(None)
    );
    let there = bench.run(&look, Action::ReadText(message)).unwrap();
    assert!(there.unwrap().ends_with("Bye, Sam"));
}

/// Windows gives only the first 4096 letters as the value of a classic field.
#[test]
#[ignore = "needs a screen"]
fn typing_adds_to_a_long_text_too() {
    let mut bench = Bench::new();
    let look = bench.look();
    let message = id(&look, Role::TextArea, "Message");
    let old = Action::SetValue(message, prose(5000));
    assert_eq!(bench.run(&look, old), Ok(None));
    let more = Action::Type(message, "the end".into());
    assert_eq!(bench.run(&look, more), Ok(None));
    let there = bench.run(&look, Action::ReadText(message)).unwrap();
    assert_eq!(there, Some(prose(5000) + "the end"));
}

#[test]
#[ignore = "needs a screen"]
fn a_text_that_would_be_lost_stays_or_is_not_called_done() {
    let mut bench = Bench::with("forgets drawn");
    let look = bench.look();
    let name = id(&look, Role::TextField, "Name");
    let old = |field| Action::SetValue(field, "Dear Sam".into());
    assert_eq!(bench.run(&look, old(name)), Ok(None));
    let more = |field| Action::Type(field, ", hello".into());
    assert_eq!(bench.run(&look, more(name)), Err(Trouble::Unclear));

    // This one does not say where its caret is or what is selected.
    let drawn = id(&look, Role::TextField, "Drawn");
    assert_eq!(bench.run(&look, old(drawn)), Ok(None));
    let result = bench.run(&look, more(drawn));
    assert!(matches!(result, Err(Trouble::Failed(_))), "{result:?}");
    let there = bench.run(&look, Action::ReadText(drawn));
    assert_eq!(there, Ok(Some("Dear Sam".into())));
    let all = Action::SetValue(drawn, "Dear Sam, hello".into());
    assert_eq!(bench.run(&look, all), Ok(None));
}
