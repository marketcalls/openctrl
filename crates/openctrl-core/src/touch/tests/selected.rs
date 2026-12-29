//! "Delete that", with something selected.

use super::*;

const TEXT: &str = "Hi Sam, see you at five at the station";

fn value(desk: &Desk) -> &str {
    desk.controls[0].value.as_deref().unwrap()
}

/// It was typed by voice, and then a part of it was selected.
fn with_a_part_selected() -> Desk {
    let mut desk = writing("");
    desk.tells_selection = true;
    says(&format!("type {TEXT}"), &mut desk);
    assert_eq!(
        says("select the words at the station", &mut desk),
        done("Selected it")
    );
    desk
}

#[test]
fn delete_that_takes_out_what_is_selected_and_nothing_else() {
    for said in ["delete that", "Remove that."] {
        let mut desk = with_a_part_selected();
        assert_eq!(says(said, &mut desk), done("Took it out"));
        let backspace = Keys {
            key: "backspace".into(),
            ..Keys::default()
        };
        // The caret stays there.
        assert_eq!(desk.did.last(), Some(&Action::Key(ControlId(1), backspace)));
        assert_eq!(value(&desk), "Hi Sam, see you at five ", "{said}");
    }
    // The text goes on behind it, and it can still be taken back.
    let mut desk = with_a_part_selected();
    says("delete that", &mut desk);
    let look = desk.look(false).unwrap();
    assert!(desk.last.as_ref().unwrap().field(&look).is_some());
    assert_eq!(says("delete that", &mut desk), done("Took it out"));
    assert_eq!(value(&desk).trim(), "");
}

/// Somebody selected it by hand, in a text that openctrl has not typed.
#[test]
fn delete_that_works_for_any_selected_words() {
    let mut desk = writing("Dear Kim, hello");
    desk.tells_selection = true;
    desk.marked = Some("Kim".into());
    assert_eq!(says("delete that", &mut desk), done("Took it out"));
    assert_eq!(value(&desk), "Dear , hello");
    // Then nothing is selected, and nothing was typed by voice.
    assert_eq!(says("delete that", &mut desk), Touched::Nothing);
}

#[test]
fn scratch_that_is_always_what_was_typed_last() {
    let mut desk = with_a_part_selected();
    assert_eq!(says("scratch that", &mut desk), done("Took it out"));
    assert_eq!(value(&desk), "");
    // Without anything selected, both mean the same.
    let mut desk = writing("By hand.");
    desk.tells_selection = true;
    says("type Hi Sam", &mut desk);
    assert_eq!(says("delete that", &mut desk), done("Took it out"));
    assert_eq!(value(&desk), "By hand.");
}

/// Not every app says what is selected in it.
#[test]
fn delete_that_deletes_nothing_if_nobody_can_see_what_is_selected() {
    let mut desk = with_a_part_selected();
    desk.tells_selection = false;
    let did = desk.did.len();
    // A copy changes nothing about it.
    for before in [None, Some("copy that")] {
        before.map(|before| says(before, &mut desk));
        match says("delete that", &mut desk) {
            Touched::Over(Outcome::Said(why)) => assert!(why.contains("press backspace"), "{why}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(value(&desk), TEXT);
    }
    assert_eq!(desk.did.len(), did + 1);
    // As soon as the caret has moved, it is about the text again.
    says("press left", &mut desk);
    desk.marked = None;
    assert_eq!(says("delete that", &mut desk), done("Took it out"));
    assert_eq!(value(&desk), "");
}

/// Otherwise the person hears "Changed it", and the wrong name goes out.
#[test]
fn what_stays_the_same_is_not_called_changed() {
    let mut desk = writing("Dear Shrinivas, see you");
    for (said, why) in [
        ("replace Shrinivas with Shrinivas", "letter by letter"),
        ("replace shrinivas with shrinivas", "letter by letter"),
        ("capitalize Shrinivas", "already"),
        ("insert a comma after Shrinivas", "already"),
    ] {
        match says(said, &mut desk) {
            Touched::Over(Outcome::Said(text)) => assert!(text.contains(why), "{said}: {text}"),
            other => panic!("{said}: {other:?}"),
        }
    }
    assert!(desk.did.is_empty());
    let spelled = says("replace Shrinivas with S R I N I V A S", &mut desk);
    assert_eq!(spelled, done("Changed it"));
    assert_eq!(value(&desk), "Dear Srinivas, see you");
}
