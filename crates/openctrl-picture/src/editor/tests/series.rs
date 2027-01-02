//! What somebody does bit by bit is one step: pulling a slider, writing words, and a sentence with several orders.

use super::*;
use openctrl_core::editor::{Amount, Form, Shift};

fn width(points: f32) -> Order {
    set(Which::Chosen, Setting::Width(Amount::To(points)))
}

fn write(text: &str) -> Order {
    Order::Set {
        which: Which::Chosen,
        settings: words(text),
    }
}

/// Carries it out as a slider does, and fails if the person would be told why not.
#[track_caller]
fn tries(editor: &mut Editor, order: Order) {
    match editor.try_out(&order) {
        Done::Changed(_) => {}
        Done::Not(why) => assert_eq!(why, "", "{order:?}"),
        other => panic!("{order:?}: {other:?}"),
    }
}

#[test]
fn a_slider_that_is_pulled_is_one_step() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let first = editor.style().width;
    editor.begin_series();
    for points in [9.0, 12.0, 20.0] {
        tries(&mut editor, width(points));
        assert_eq!(editor.style().width, points, "it is seen at once");
        assert!(editor.can_undo());
    }
    editor.end_series();
    does(&mut editor, Order::Undo(1));
    assert_eq!(editor.style().width, first);
    does(&mut editor, Order::Redo(1));
    assert_eq!(editor.style().width, 20.0);
    does(&mut editor, Order::Undo(2));
    assert_eq!(count(&editor), 0);
}

#[test]
fn a_slider_that_comes_back_to_where_it_was_is_no_step_and_says_nothing() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let first = editor.style().width;
    does(&mut editor, width(15.0));
    does(&mut editor, Order::Undo(1));
    editor.begin_series();
    for points in [9.0, first, 12.0, first] {
        tries(&mut editor, width(points));
    }
    editor.end_series();
    assert_eq!(editor.style().width, first);
    assert!(
        editor.can_redo(),
        "what was taken back can still come again"
    );
    does(&mut editor, Order::Redo(1));
    assert_eq!(editor.style().width, 15.0);
}

#[test]
fn each_try_begins_again_and_does_not_add_to_the_one_before() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put(Tool::Symbol, At::Point(point(790.0, 300.0))),
    );
    let first = bounds(&editor, 1);
    editor.begin_series();
    // So large that it has to come in from the edge, and then as small as before.
    for points in [300.0, editor.style().size] {
        let size = Setting::Size(Amount::To(points));
        tries(&mut editor, set(Which::Chosen, size));
    }
    editor.end_series();
    same_area(&bounds(&editor, 1), &first);
}

#[test]
fn a_reason_why_something_cannot_be_done_is_still_told() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let bold = set(Which::Chosen, Setting::Bold(true));
    assert!(matches!(editor.try_out(&bold), Done::Not(why) if !why.is_empty()));
    editor.end_series();
    does(&mut editor, Order::Undo(1));
    assert_eq!(count(&editor), 0, "the refused one was no step");
}

#[test]
fn a_new_text_and_its_words_are_one_step() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, put(Tool::Text, At::Point(point(300.0, 100.0))));
    editor.go_on_with_last_step();
    for text in ["O", "Our", "Our cabin"] {
        tries(&mut editor, write(text));
    }
    // Something about its look in the middle of it belongs to it, too.
    editor.settle();
    tries(&mut editor, set(Which::Chosen, Setting::Color(Color::BLUE)));
    editor.settle();
    tries(&mut editor, write("Our cabin in June"));
    editor.end_series();
    let style = &mark(&editor, 2).style;
    assert_eq!(
        (&style.words[..], style.color),
        ("Our cabin in June", Color::BLUE)
    );
    does(&mut editor, Order::Undo(1));
    assert_eq!(count(&editor), 1);
    does(&mut editor, Order::Redo(1));
    assert_eq!(mark(&editor, 2).style.words, "Our cabin in June");
}

#[test]
fn a_new_text_that_is_given_up_was_never_there() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, Order::Undo(1));
    does(&mut editor, put(Tool::Text, At::Point(point(300.0, 100.0))));
    editor.go_on_with_last_step();
    tries(&mut editor, write("a"));
    tries(&mut editor, write(""));
    editor.give_up_series();
    assert_eq!(count(&editor), 0);
    assert!(!editor.can_undo());
    does(&mut editor, Order::Redo(1));
    assert_eq!(count(&editor), 1, "the arrow comes again");
}

#[test]
fn any_other_order_and_the_mouse_end_a_series() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    editor.begin_series();
    tries(&mut editor, width(20.0));
    does(&mut editor, set(Which::Chosen, Setting::Color(Color::BLUE)));
    does(&mut editor, Order::Undo(1));
    assert_eq!(
        (editor.style().width, editor.style().color),
        (20.0, Color::RED)
    );
    tries(&mut editor, width(9.0));
    editor.press(point(700.0, 500.0), 4.0, false);
    editor.release();
    does(&mut editor, Order::Undo(1));
    assert_eq!(editor.style().width, 20.0);
}

#[test]
fn undo_in_the_middle_of_a_series_takes_all_of_it_back() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let first = editor.style().width;
    editor.begin_series();
    tries(&mut editor, width(20.0));
    does(&mut editor, Order::Undo(1));
    assert_eq!(editor.style().width, first);
}

#[test]
fn the_orders_of_one_sentence_can_be_joined_to_one_step() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let since = editor.steps_done();
    does(&mut editor, put(Tool::Shape, named("Cancel")));
    does(&mut editor, Order::Take(Tool::Move));
    does(
        &mut editor,
        Order::Move(Which::Numbers(vec![2]), Shift::By(5.0, 5.0)),
    );
    editor.join_steps(since);
    does(&mut editor, Order::Undo(1));
    assert_eq!(count(&editor), 1);
    does(&mut editor, Order::Redo(1));
    assert_eq!(count(&editor), 2);
    // Nothing to join.
    editor.join_steps(editor.steps_done());
    editor.join_steps(99);
    assert_eq!(does(&mut editor, Order::Undo(9)), "2 steps are taken back");
}

#[test]
fn several_marks_get_bigger_from_one_corner() {
    let mut editor = page(1.0);
    for x in [100.0, 300.0] {
        let form = vec![Setting::Form(Form::Box)];
        let order = put_with(Tool::Shape, At::Area(area(x, 100.0, 50.0, 40.0)), form);
        does(&mut editor, order);
    }
    does(&mut editor, Order::Choose(Which::All));
    let steps = editor.steps_done();
    let holds = Point { x: 100.0, y: 100.0 };
    for factor in [3.0, 0.5, f32::NAN, 2.0] {
        editor.try_to_size(holds, factor);
    }
    editor.end_series();
    assert_eq!(editor.steps_done(), steps + 1);
    let places: Vec<Area> = editor.frames().iter().map(|frame| frame.area).collect();
    assert_eq!(places[0], area(100.0, 100.0, 100.0, 80.0));
    assert_eq!(places[1], area(500.0, 100.0, 100.0, 80.0));
}
