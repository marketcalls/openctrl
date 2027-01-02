//! Undo, redo, the original, and whether there is something to save.

use super::*;
use openctrl_core::editor::{Crop, Effect, Shift};

#[test]
fn every_change_can_be_taken_back_and_done_again() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let orders = [
        put(Tool::Shape, named("Cancel")),
        set(Which::Chosen, Setting::Color(Color::BLUE)),
        Order::Move(Which::Chosen, Shift::By(5.0, 5.0)),
        Order::Rotate(Which::Chosen, 10.0),
        Order::Repeat(Which::Chosen),
        Order::Group(Which::All, true),
        Order::Fix(Which::All, true),
        Order::Delete(Which::Numbers(vec![1])),
        Order::Effect(Effect::Border, Vec::new()),
        Order::TakeOff(Effect::Border),
        Order::Crop(Crop::To(At::Area(area(100.0, 100.0, 500.0, 400.0)))),
        Order::Original,
    ];
    for order in orders {
        let before = editor.now.clone();
        does(&mut editor, order.clone());
        let after = editor.now.clone();
        assert!(!after.looks_like(&before.sheet), "{order:?}");
        assert!(editor.can_undo() && !editor.can_redo());
        does(&mut editor, Order::Undo(1));
        assert!(editor.now.looks_like(&before.sheet), "{order:?}");
        assert_eq!(editor.chosen(), before.chosen);
        does(&mut editor, Order::Redo(1));
        assert!(editor.now.looks_like(&after.sheet), "{order:?}");
    }
}

#[test]
fn several_steps_at_once_and_no_further_than_there_are() {
    let mut editor = page(1.0);
    for _ in 0..3 {
        does(&mut editor, put(Tool::Text, At::Free));
    }
    assert_eq!(does(&mut editor, Order::Undo(2)), "2 steps are taken back");
    assert_eq!(count(&editor), 1);
    does(&mut editor, Order::Undo(usize::MAX));
    refuses(&mut editor, Order::Undo(1));
    assert!(!editor.can_undo());
    does(&mut editor, Order::Redo(usize::MAX));
    assert_eq!(count(&editor), 3);
    refuses(&mut editor, Order::Redo(1));
}

#[test]
fn something_new_ends_what_can_come_again() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Text, At::Free));
    does(&mut editor, Order::Undo(1));
    does(&mut editor, Order::Take(Tool::Arrow));
    assert!(editor.can_redo());
    does(&mut editor, put(Tool::Arrow, named("Save")));
    assert!(!editor.can_redo());
}

#[test]
fn undo_in_a_sentence_takes_back_what_was_before_it() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let done = editor.carry_out_all(&[Order::Undo(1), put(Tool::Shape, named("Save"))]);
    assert_eq!(done.len(), 2);
    assert_eq!(count(&editor), 1);
    assert!(matches!(mark(&editor, 1).kind, Kind::Shape(_)));
    does(&mut editor, Order::Undo(1));
    assert_eq!(count(&editor), 0);
}

#[test]
fn a_number_is_never_given_to_two_marks() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Text, At::Free));
    let old = mark(&editor, 1).id;
    does(&mut editor, Order::Undo(1));
    does(&mut editor, put(Tool::Text, At::Free));
    assert_ne!(mark(&editor, 1).id, old);
}

#[test]
fn the_original_always_comes_back() {
    let mut editor = page(1.0);
    let first = editor.sheet().clone();
    refuses(&mut editor, Order::Original);
    does(&mut editor, put(Tool::Steps, named("Save")));
    does(
        &mut editor,
        Order::Crop(Crop::To(At::Area(area(0.0, 0.0, 400.0, 400.0)))),
    );
    does(&mut editor, Order::Original);
    assert!(editor.now.looks_like(&first));
    assert_eq!(editor.sheet().things.len(), 3);
    does(&mut editor, put(Tool::Steps, named("Save")));
    assert_eq!(mark(&editor, 1).style.number, 1);
    does(&mut editor, Order::Undo(2));
    assert_eq!(count(&editor), 1);
}

/// It was cropped yesterday, and today the window opened with that.
#[test]
fn the_original_is_what_was_taken_and_not_what_was_opened() {
    let mut editor = page(1.0);
    let taken = editor.sheet().clone();
    let crop = Crop::To(At::Area(area(0.0, 0.0, 400.0, 400.0)));
    does(&mut editor, Order::Crop(crop));
    let mut editor = Editor::new(editor.sheet().clone(), letters());
    refuses(&mut editor, Order::Original);
    editor.know_original(taken.clone());
    does(&mut editor, Order::Original);
    assert!(editor.now.looks_like(&taken));
    does(&mut editor, Order::Undo(1));
    assert_eq!(editor.sheet().ground.width(), 400);
}

#[test]
fn it_is_known_whether_there_is_something_to_save() {
    let mut editor = page(1.0);
    assert!(!editor.changed());
    does(&mut editor, put(Tool::Arrow, named("Save")));
    assert!(editor.changed());
    editor.saved();
    assert!(!editor.changed());
    does(&mut editor, Order::LetGo);
    does(&mut editor, Order::Take(Tool::Text));
    assert!(!editor.changed());
    does(&mut editor, Order::Undo(1));
    assert!(editor.changed());
    does(&mut editor, Order::Redo(1));
    assert!(!editor.changed());
}
