//! What is only about the window in front asks no other app for its windows.

use super::*;

#[test]
fn a_command_for_the_window_in_front_asks_no_other_app() {
    let page = || {
        let mut desk = Desk::browser(controls(&[(Role::Button, "Save"), (Role::List, "News")]));
        desk.controls[1].focused = true;
        desk.moves = 2;
        desk
    };
    for text in [
        "click save",
        "select save",
        "press down three times",
        "scroll to the bottom",
        "go back",
        "close the tab",
        "show numbers",
        "show grid",
    ] {
        let mut desk = page();
        let end = says(text, &mut desk);
        assert_ne!(end, Touched::Nothing, "{text}");
        assert!(desk.looked > 0, "{text}");
        assert_eq!(desk.looked_around, 0, "{text}");
    }
}

#[test]
fn writing_asks_no_other_app_either() {
    let told = Told {
        words: Some("as I said".into()),
        spoken: true,
        ..Told::default()
    };
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    for (caret, text) in [
        (None, "type hello"),
        (None, "type hello new line good morning"),
        (Some(3), "replace Sam with Kim"),
        (None, "replace Sam with Kim"),
    ] {
        let mut desk = writing("Dear Sam");
        desk.caret = caret;
        let touch = read(text).unwrap();
        let end = carry_out_as_told(&touch, &mut desk, Some(System::Mac), &go, &told);
        assert!(matches!(end, Touched::Over(Outcome::Done(_))), "{text}");
        assert!(desk.looked > 0, "{text}");
        assert_eq!(desk.looked_around, 0, "{text}");
    }
    // The next words belong behind a text that was just typed.
    let mut desk = writing("");
    says("type Dear Sam", &mut desk);
    says("replace Sam with Kim", &mut desk);
    assert!(matches!(desk.did.last(), Some(Action::Key(..))));
    assert_eq!(desk.looked_around, 0);
}

/// Whoever says it once more would only be refused.
#[test]
fn a_window_that_stays_closed_does_not_ask_to_be_spoken_to_again() {
    let hears = |id: &'static str, on_it: &[(Role, &str)]| {
        let mut desk = Desk::new(controls(on_it));
        desk.app = id;
        let told = Told {
            words: Some("click send".into()),
            said_to: Some(InFront { pid: 7, window: 5 }),
            ..Told::default()
        };
        let judge = |action: &Action, target: &Target, told: &Told| {
            crate::safety::Rules::default().judge(action, target, told)
        };
        let touch = read("click send").unwrap();
        let end = carry_out_as_told(&touch, &mut desk, Some(System::Mac), &judge, &told);
        assert!(desk.did.is_empty());
        let Touched::Over(Outcome::Said(why)) = end else {
            panic!("{end:?}");
        };
        why
    };
    let allows = [(Role::Button, "Allow")];
    let why = hears("com.apple.UserNotificationCenter", &allows);
    assert!(why.starts_with("Only you can answer"), "{why}");
    // These they can answer.
    let restarts = [(Role::Button, "Cancel"), (Role::Button, "Restart")];
    for (id, on_it) in [
        ("com.apple.loginwindow", restarts),
        ("com.example.notes", restarts),
        ("com.apple.Terminal", restarts),
    ] {
        let why = hears(id, &on_it);
        assert!(why.ends_with("if you mean this window."), "{id}: {why}");
    }
}

/// They said it to the window that they saw then.
#[test]
fn nothing_is_done_in_a_window_that_came_up_by_itself() {
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let hears = |text: &str, before: Option<InFront>, desk: &mut Desk| {
        let told = Told {
            words: Some(text.into()),
            said_to: before,
            ..Told::default()
        };
        let touch = read(text).unwrap();
        carry_out_as_told(&touch, desk, Some(System::Mac), &go, &told)
    };
    let page = || {
        let mut desk = Desk::new(controls(&[
            (Role::TextArea, "Body"),
            (Role::Button, "Send"),
            (Role::Row, "Milk"),
        ]));
        desk.controls[0].focused = true;
        desk.controls[0].value = Some("Dear Sam".into());
        desk.window = 5;
        desk
    };
    let notes = Some(InFront { pid: 1, window: 5 });
    let said = |why: &str| {
        let text = format!("{why}\nSay it once more if you mean this window.");
        Touched::Over(Outcome::Said(text))
    };
    for text in [
        "press enter",
        "close the window",
        "type hello",
        "replace Sam with Kim",
        "click send",
        "select milk",
        "go to the top",
    ] {
        let mut desk = page();
        desk.calendar = true;
        let end = hears(text, notes, &mut desk);
        assert_eq!(end, said("Calendar came to the front."), "{text}");
        // A message of the same app.
        let mut asks = page();
        (asks.window, asks.dialog) = (6, true);
        let end = hears(text, notes, &mut asks);
        assert_eq!(end, said("Notes shows a new window."), "{text}");
        assert_eq!([desk.did, asks.did], [[], []], "{text}");
        // It was there before, it is only another window of the same app, or nobody knows.
        for (window, dialog, before) in [(5, true, notes), (6, false, notes), (6, true, None)] {
            let mut desk = page();
            (desk.window, desk.dialog) = (window, dialog);
            let end = hears(text, before, &mut desk);
            assert!(!desk.did.is_empty(), "{text} {end:?}");
        }
    }
    // Whoever wants to see the numbers wants to see them here.
    let mut desk = page();
    desk.calendar = true;
    let end = hears("show numbers", notes, &mut desk);
    assert!(matches!(end, Touched::Which(_)), "{end:?}");
    // Their number is there for what it stands on, and that is looked for by itself.
    let told = Told {
        said_to: Some(InFront { pid: 1, window: 4 }),
        ..Told::default()
    };
    let mut desk = page();
    desk.dialog = true;
    let row = Touch::Numbered(Box::new(desk.controls[2].clone()), How::Press);
    carry_out_as_told(&row, &mut desk, Some(System::Mac), &go, &told);
    assert_eq!(desk.did.len(), 1);
}

#[test]
fn a_key_is_not_pressed_again_in_another_window() {
    let presses = |text: &str, change: fn(&mut Desk)| {
        let mut desk = writing("Dear Sam");
        desk.after_the_first = Some(change);
        (says(text, &mut desk), desk.did.len())
    };
    let stopped = |why: &str| {
        let text = format!("{why}\nI stopped after 1 of 3 times.");
        Touched::Over(Outcome::Said(text))
    };
    let calendar = |desk: &mut Desk| desk.calendar = true;
    let dialog = |desk: &mut Desk| (desk.window, desk.dialog) = (9, true);
    let next_window = |desk: &mut Desk| desk.window = 9;
    for key in ["backspace", "enter", "escape", "down"] {
        let text = format!("press {key} three times");
        let end = stopped("Calendar came to the front.");
        assert_eq!(presses(&text, calendar), (end, 1), "{text}");
        assert_eq!(presses(&text, next_window).1, 3, "{text}");
    }
    let end = stopped("Notes shows a new window.");
    assert_eq!(presses("press enter three times", dialog), (end, 1));
    // Whoever says it three times wants everything closed.
    assert_eq!(presses("press escape three times", dialog).1, 3);
}
