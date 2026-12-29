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
