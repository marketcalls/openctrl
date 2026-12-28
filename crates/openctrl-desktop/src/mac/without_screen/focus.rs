//! Which control has the keyboard, and what openctrl says if it is the wrong one.

use super::*;

#[test]
fn a_button_that_cannot_have_the_focus_is_named_together_with_what_has_it() {
    let (mut desk, drawn) = Desk::new("AXTextField Search=\nAXButton Cancel");
    desk.app.focus(&drawn[0]);
    fake::never_has_the_focus(&drawn[1]);
    let look = desk.look();
    let escape = Action::Key(id(&look, "Cancel"), keys("escape", false));
    let done = desk.run(&look, escape);
    // Nothing came to the front, so the AI must not hear that.
    let Err(Trouble::Failed(why)) = done else {
        panic!("{done:?}")
    };
    assert!(
        why.contains("\u{201c}Cancel\u{201d} cannot have the keyboard"),
        "{why}"
    );
    assert!(why.contains("\u{201c}Search\u{201d} has it"), "{why}");
    assert_eq!(desk.sent(), [""; 0]);
}

#[test]
fn what_is_in_a_field_is_not_told_as_its_name() {
    let (mut desk, drawn) = Desk::new("AXTextArea =Dear Sam\nAXButton Cancel");
    desk.app.focus(&drawn[0]);
    fake::never_has_the_focus(&drawn[1]);
    let look = desk.look();
    let escape = Action::Key(id(&look, "Cancel"), keys("escape", false));
    let done = desk.run(&look, escape);
    let Err(Trouble::Failed(why)) = done else {
        panic!("{done:?}")
    };
    assert!(why.contains("Cancel") && !why.contains("Dear"), "{why}");
}

#[test]
fn another_window_that_takes_the_focus_is_still_named_as_that() {
    let (mut desk, drawn) = Desk::new("AXTextField Search=\nAXButton Cancel");
    desk.app.focus(&drawn[0]);
    let look = desk.look();
    let escape = Action::Key(id(&look, "Cancel"), keys("escape", false));
    let target = desk.mac.find(&escape, &look).unwrap();
    fake::never_has_the_focus(&drawn[1]);
    // After the control was found again, and before its focus is asked for.
    let app = desk.app.app.clone();
    fake::when_asked(
        &Element::whole_system(),
        "AXFocusedApplication",
        move || {
            fake::draw(&fake::window("Buy this"), "AXButton Buy");
            fake::set(&app, "AXFocusedUIElement", Value::One(app.clone()));
        },
    );
    let done = desk.mac.act(approve(&escape, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::LostFocus("Buy this".into())));
    assert_eq!(desk.sent(), [""; 0]);
}

/// The system hides all keys as soon as a password field has the focus, and that pauses a task. Half a password helps nobody.
#[test]
fn a_task_does_not_pause_in_the_middle_of_a_password() {
    let (mut desk, drawn) = Desk::new("AXTextField Password=");
    fake::set(&drawn[0], "AXSubrole", fake::text("AXSecureTextField"));
    let look = desk.look();
    let types = Rc::new(Cell::new(false));
    let seen = types.clone();
    fake::when_sent(1, move || seen.set(crate::stop::types_secret()));
    let password = Action::Type(id(&look, "Password"), "open sesame".into());
    assert_eq!(desk.run(&look, password), Ok(None));
    assert!(types.get());
}
