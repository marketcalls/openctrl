//! Code goes into a field in one piece, over the clipboard, and the person gets back what they had copied.

use super::act::Done;
use super::*;

const CODE: &str = "def total(rows):\n    if not rows:\n        return 0\n\treturn sum(rows)\n";
const COPIED: &str = "what the person had copied";

/// Closes every bracket, as editors do.
fn an_editor(value: &str) -> (Desk, Vec<Element>) {
    let (desk, all) = Desk::new(&format!("AXTextArea Script={value}\nAXTextField Name="));
    desk.app.makes(|it| it.replace('(', "()"));
    fake::has_copied(COPIED);
    (desk, all)
}

fn type_into(desk: &mut Desk, name: &str, text: &str) -> Done {
    let look = desk.look();
    desk.run(&look, Action::Type(id(&look, name), text.into()))
}

#[test]
fn code_arrives_as_it_was_written_and_the_clipboard_is_given_back() {
    let (mut desk, all) = an_editor("");
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert_eq!(content(&all[0]), CODE);
    assert_eq!(fake::copied(), COPIED);
    // In one piece, so nobody sees half of it.
    assert_eq!(desk.sent().len(), 1, "{:?}", desk.sent());
}

#[test]
fn code_that_replaces_all_of_a_field_goes_the_same_way() {
    let (mut desk, all) = an_editor("old()");
    // It cannot be set as a whole.
    fake::set(&all[0], "AXSelectedTextRange", Value::Range(0, 5));
    fake::takes_quietly(&all[0]);
    let look = desk.look();
    let write = Action::SetValue(id(&look, "Script"), CODE.into());
    assert_eq!(desk.run(&look, write), Ok(None));
    assert_eq!(content(&all[0]), CODE);
    assert_eq!(fake::copied(), COPIED);
}

/// Everything else is typed as before, and nobody touches the clipboard for it.
#[test]
fn only_code_in_a_field_with_several_lines_is_pasted() {
    for (name, text) in [
        ("Script", "Dear Kim,\nsee you on Sunday.\n"),
        ("Script", "total(rows)"),
        ("Name", "total(rows)"),
        ("Name", CODE),
    ] {
        let (mut desk, _) = an_editor("");
        assert_eq!(type_into(&mut desk, name, text), Ok(None), "{text}");
        assert!(desk.sent().iter().any(|it| it.starts_with("typed")));
        assert_eq!(fake::times_copied(), 1, "{text}");
    }
}

/// Then a question of the system would come up, or a password would stay there for good.
#[test]
fn a_clipboard_that_cannot_be_given_back_is_left_alone() {
    let (mut desk, _) = an_editor("");
    fake::keeps_its_clipboard();
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert!(desk.sent().iter().any(|it| it.starts_with("typed")));
    assert_eq!((fake::copied(), fake::times_copied()), (COPIED.into(), 1));
}

/// Otherwise it would paste what the person had copied, which can be anything.
#[test]
fn an_app_that_is_busy_never_gets_what_the_person_had_copied() {
    let (mut desk, all) = an_editor("");
    let look = desk.look();
    let write = Action::Type(id(&look, "Script"), CODE.into());
    let target = desk.mac.find(&write, &look).unwrap();
    desk.app.is_behind(usize::MAX);
    let done = desk.mac.act(approve(&write, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::Unclear));
    desk.app.catch_up();
    assert_eq!(content(&all[0]), CODE);
    fake::time_goes_by();
    assert_eq!(fake::copied(), COPIED);
}

#[test]
fn what_somebody_copies_meanwhile_stays() {
    let (mut desk, all) = an_editor("");
    fake::when_pasted(|| fake::has_copied("something new"));
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert_eq!(content(&all[0]), CODE);
    assert_eq!(fake::copied(), "something new");
}

#[test]
fn an_empty_clipboard_is_empty_again() {
    let (mut desk, all) = an_editor("");
    fake::has_copied("");
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert_eq!(
        (content(&all[0]), fake::copied()),
        (CODE.into(), String::new())
    );
}

#[test]
fn nothing_is_pasted_after_stop_or_into_another_field() {
    let (mut desk, all) = an_editor("");
    let look = desk.look();
    let write = Action::Type(id(&look, "Script"), CODE.into());
    let target = desk.mac.find(&write, &look).unwrap();
    let signal = Signal::default();
    let person = signal.clone();
    fake::when_lent(move || person.stop());
    let done = desk.mac.act(approve(&write, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert_eq!(
        (content(&all[0]), fake::copied()),
        (String::new(), COPIED.into())
    );

    let (app, name) = (desk.app.app.clone(), all[1].clone());
    fake::when_lent(move || fake::set(&app, "AXFocusedUIElement", Value::One(name)));
    let done = type_into(&mut desk, "Script", CODE);
    assert!(matches!(done, Err(Trouble::LostFocus(_))), "{done:?}");
    assert_eq!(
        (content(&all[1]), fake::copied()),
        (String::new(), COPIED.into())
    );
}
