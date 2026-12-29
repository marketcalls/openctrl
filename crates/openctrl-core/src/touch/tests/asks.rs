//! A window that asks something: where to save a letter, or whether to save it at all.

use super::*;

const LETTER: WindowId = WindowId(0);
const QUESTION: WindowId = WindowId(9);

/// The question lies over the letter, with these buttons.
fn asking(buttons: &[&str]) -> Desk {
    let buttons: Vec<_> = buttons.iter().map(|it| (Role::Button, *it)).collect();
    Desk {
        window: QUESTION.0,
        dialog: true,
        ..Desk::new(controls(&buttons))
    }
}

fn window(id: WindowId, dialog: bool) -> Window {
    Window {
        id,
        dialog,
        ..Desk::default().window()
    }
}

#[test]
fn save_presses_the_button_of_the_window_that_asks() {
    for buttons in [
        &["Cancel", "New Folder", "Save"][..],
        &["Save", "Don\u{2019}t Save", "Cancel"],
    ] {
        let mut desk = asking(buttons);
        // It closes, and the letter is in front again.
        desk.then = Some((1, window(LETTER, false)));
        assert_eq!(says("save", &mut desk), done("Saved"));
        assert_eq!(desk.pressed(), ["Save"]);
        assert!(matches!(desk.did[..], [Action::Press(_)]), "{:?}", desk.did);
    }
    // There is a file with this name already.
    let mut desk = asking(&["Cancel", "Save"]);
    desk.then = Some((1, window(WindowId(10), true)));
    assert_eq!(says("save", &mut desk), wants(ASKS));
}

/// A question that loses something says so on its button or around it, and the rules know that.
#[test]
fn the_button_for_save_is_pressed_by_the_same_rules_as_a_click() {
    let ask = |action: &Action, target: &Target, _: &Told| {
        assert!(matches!(action, Action::Press(_)));
        fake::ask(action, target, "Sure?")
    };
    let mut desk = asking(&["Cancel", "Save"]);
    let said = carry_out(&read("save").unwrap(), &mut desk, Some(System::Mac), &ask);
    assert_eq!(said, Touched::Over(Outcome::Refused));
    assert!(desk.did.is_empty());
}

/// Then nobody knows which one is meant, and the keys are judged as before.
#[test]
fn without_one_button_for_it_nothing_is_guessed() {
    let mut off = asking(&["Cancel", "Save"]);
    off.controls[1].enabled = false;
    let mut page = asking(&["Cancel", "Save"]);
    page.dialog = false;
    for mut desk in [
        asking(&["Cancel", "Save as\u{2026}", "Don\u{2019}t Save"]),
        asking(&["Save", "Save"]),
        off,
        page,
    ] {
        says("save", &mut desk);
        assert!(matches!(desk.did[..], [Action::Key(..)]), "{:?}", desk.did);
    }
}

/// Whoever only listens would go on, and nothing is saved.
#[test]
fn nothing_is_called_done_while_the_same_question_is_open() {
    for text in ["save", "close this window"] {
        for buttons in [&["Cancel", "Save"][..], &["Cancel"], &["Close window"]] {
            let mut desk = asking(buttons);
            assert_eq!(says(text, &mut desk), wants(ASKS), "{text} {buttons:?}");
        }
    }
}

#[test]
fn a_question_is_answered_with_click_and_the_name_of_the_button() {
    assert!(ASKS.contains("Say \u{201c}click\u{201d}"), "{ASKS}");
    let buttons = ["Save", "Don\u{2019}t Save", "Cancel", "Replace", "Leave"];
    for (text, name) in [
        ("click save", "Save"),
        ("click don't save", "Don\u{2019}t Save"),
        ("click cancel", "Cancel"),
        ("click replace", "Replace"),
        ("click leave", "Leave"),
    ] {
        let mut desk = asking(&buttons);
        says(text, &mut desk);
        assert_eq!(desk.pressed(), [name], "{text}");
    }
}
