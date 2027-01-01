//! Places and marks that are there twice, or not at all.

use super::*;
use openctrl_core::editor::{Shift, Use};

fn two_saves() -> Editor {
    let things = vec![
        thing("Save", ThingKind::Control, area(300.0, 300.0, 80.0, 24.0)),
        thing("Save", ThingKind::Control, area(20.0, 20.0, 80.0, 24.0)),
        thing("Delete", ThingKind::Control, area(20.0, 90.0, 80.0, 24.0)),
        thing("Delete", ThingKind::Control, area(300.0, 90.0, 80.0, 24.0)),
    ];
    Editor::new(sheet(600, 400, 1.0, things), letters())
}

#[test]
fn what_is_not_there_is_said_and_nothing_is_drawn() {
    let words = refuses(&mut page(1.0), put(Tool::Arrow, named("Invoice")));
    assert_eq!(
        words,
        "I see no Invoice in this picture. Say where it should go, or show the numbers."
    );
    refuses(&mut page(1.0), put(Tool::Arrow, named("")));
    let one_is_missing = At::Each(vec![named("Save"), named("Invoice")]);
    refuses(&mut page(1.0), put(Tool::Arrow, one_is_missing));
    refuses(&mut page(1.0), put(Tool::Arrow, At::Each(Vec::new())));
}

#[test]
fn two_of_the_same_get_numbers_and_the_answer_goes_on() {
    let mut editor = two_saves();
    let order = put(Tool::Arrow, named("Save"));
    let Done::WhichPlace(places) = editor.carry_out(&order) else {
        panic!("no question");
    };
    assert_eq!(places.len(), 2);
    assert_eq!(places[0].x, 20.0);
    assert_eq!(editor.waiting(), places);
    assert_eq!(count(&editor), 0);
    for wrong in [0, 3, usize::MAX] {
        assert!(matches!(editor.answer(wrong), Done::Not(_)));
    }
    assert_eq!(editor.answer(2), Done::Changed("Arrow on Save".into()));
    assert!(to_area(&places[1], ends(mark(&editor, 1)).1) < 0.1);
    assert!(editor.waiting().is_empty());
    assert!(matches!(editor.answer(1), Done::Not(_)));
}

#[test]
fn another_order_gives_the_question_up() {
    let mut editor = two_saves();
    editor.carry_out(&put(Tool::Arrow, named("Save")));
    does(&mut editor, put(Tool::Text, At::Free));
    assert!(editor.waiting().is_empty());
    assert!(matches!(editor.answer(1), Done::Not(_)));
    assert_eq!(count(&editor), 1);
}

#[test]
fn two_questions_in_one_order_come_one_after_the_other() {
    let mut editor = two_saves();
    let at = At::FromTo(Box::new(named("Save")), Box::new(named("Delete")));
    assert!(matches!(
        editor.carry_out(&put(Tool::Arrow, at)),
        Done::WhichPlace(_)
    ));
    assert!(matches!(editor.answer(1), Done::WhichPlace(_)));
    assert!(matches!(editor.answer(2), Done::Changed(_)));
    let (from, to) = ends(mark(&editor, 1));
    assert!(from.x < 110.0 && to.x > 290.0);
}

#[test]
fn a_sentence_goes_on_after_the_answer_and_is_one_step() {
    let mut editor = two_saves();
    let orders = [
        put(Tool::Text, At::Spot(Spot::Bottom)),
        put(Tool::Arrow, named("Save")),
        put(Tool::Shape, named("Save")),
        Order::Use(Use::Copy),
    ];
    let done = editor.carry_out_all(&orders);
    assert!(matches!(done[..], [Done::Changed(_), Done::WhichPlace(_)]));
    // The same name in one sentence is asked only once.
    let done = editor.answer_all(2);
    assert!(matches!(
        done[..],
        [
            Done::Changed(_),
            Done::Changed(_),
            Done::ForTheApp(Use::Copy)
        ]
    ));
    assert_eq!(count(&editor), 3);
    does(&mut editor, Order::Undo(1));
    assert_eq!(count(&editor), 0);
    assert!(!editor.can_undo());
}

/// Or a picture would be sent in which something should have been hidden.
#[test]
fn nothing_is_copied_if_hiding_failed() {
    let mut editor = page(1.0);
    let orders = [put(Tool::Hide, named("Invoice")), Order::Use(Use::Copy)];
    let done = editor.carry_out_all(&orders);
    assert!(matches!(done[..], [Done::Not(_)]));
}

#[test]
fn the_two_dates_are_as_many_as_were_said() {
    let mut editor = two_saves();
    let both = At::Each(vec![named("Save"), named("Save")]);
    does(&mut editor, put(Tool::Marker, both));
    assert_eq!(count(&editor), 2);
    assert!(bounds(&editor, 1).x < bounds(&editor, 2).x);
}

#[test]
fn a_mark_is_meant_by_its_number_its_tool_or_its_words() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, put(Tool::Arrow, named("Cancel")));
    does(
        &mut editor,
        put_with(Tool::Text, At::Free, words("Click here")),
    );
    let chosen = |editor: &mut Editor, which| {
        does(editor, Order::Choose(which));
        let list = editor.list();
        let chosen = list.iter().filter(|it| it.chosen).map(|it| it.number);
        chosen.collect::<Vec<_>>()
    };
    let arrow = |nth| Which::Tool(Tool::Arrow, nth);
    assert_eq!(chosen(&mut editor, Which::Numbers(vec![3, 1, 3])), [1, 3]);
    assert_eq!(chosen(&mut editor, arrow(Nth::Number(2))), [2]);
    assert_eq!(chosen(&mut editor, arrow(Nth::Last)), [2]);
    assert_eq!(chosen(&mut editor, Which::Tool(Tool::Text, Nth::Only)), [3]);
    assert_eq!(chosen(&mut editor, Which::Saying("click".into())), [3]);
    assert_eq!(chosen(&mut editor, Which::AllOf(Tool::Arrow)), [1, 2]);
    assert_eq!(chosen(&mut editor, Which::All), [1, 2, 3]);
    assert_eq!(
        chosen(&mut editor, Which::AllOfColor(Color::RED)),
        [1, 2, 3]
    );
    for nobody in [
        Which::Numbers(vec![4]),
        Which::Numbers(vec![0]),
        Which::Numbers(Vec::new()),
        arrow(Nth::Number(0)),
        arrow(Nth::Number(3)),
        Which::Tool(Tool::Bubble, Nth::Only),
        Which::Saying("invoice".into()),
        Which::Saying(String::new()),
        Which::AllOfColor(Color::GREEN),
    ] {
        refuses(&mut editor, Order::Choose(nobody));
    }
}

#[test]
fn the_arrow_is_asked_about_if_there_are_two() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, put(Tool::Arrow, named("Cancel")));
    let delete = Order::Delete(Which::Tool(Tool::Arrow, Nth::Only));
    let Done::WhichMark(marks) = editor.carry_out(&delete) else {
        panic!("no question");
    };
    assert_eq!(marks.len(), 2);
    assert_eq!(editor.waiting().len(), 2);
    let second = marks[1];
    assert!(matches!(editor.answer(1), Done::Changed(_)));
    assert_eq!(editor.sheet().marks[0].id, second);
    assert_eq!(count(&editor), 1);
}

#[test]
fn it_is_what_is_chosen_or_was_put_last() {
    let mut editor = page(1.0);
    refuses(&mut editor, Order::Delete(Which::Chosen));
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, put(Tool::Shape, named("Cancel")));
    let blue = |editor: &mut Editor| {
        does(editor, set(Which::Chosen, Setting::Color(Color::BLUE)));
    };
    blue(&mut editor);
    assert_eq!(mark(&editor, 1).style.color, Color::RED);
    assert_eq!(mark(&editor, 2).style.edge, Some(Color::BLUE));
    does(&mut editor, Order::LetGo);
    assert!(editor.chosen().is_empty());
    does(&mut editor, Order::Delete(Which::Chosen));
    assert!(matches!(mark(&editor, 1).kind, Kind::Arrow { .. }));
    does(
        &mut editor,
        Order::Move(Which::Numbers(vec![1]), Shift::Steps(Side::Left, 1.0)),
    );
    does(&mut editor, Order::Delete(Which::Chosen));
    assert_eq!(count(&editor), 0);
}

#[test]
fn the_words_on_a_mark_are_a_place_too() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put_with(Tool::Text, At::Spot(Spot::TopRight), words("Look here")),
    );
    does(&mut editor, put(Tool::Arrow, named("look here")));
    let (_, to) = ends(mark(&editor, 2));
    assert!(to_area(&bounds(&editor, 1), to) < 0.1);
}

#[test]
fn the_list_says_what_each_mark_is() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, put(Tool::Steps, named("Cancel")));
    does(
        &mut editor,
        put_with(Tool::Text, At::Free, words("Click\n here")),
    );
    does(&mut editor, put(Tool::Hide, named("Price 20")));
    does(&mut editor, put(Tool::Shape, named("Cancel")));
    does(&mut editor, put(Tool::Simplify, At::Everything));
    let list = editor.list();
    let names: Vec<_> = list
        .iter()
        .map(|it| (it.number, it.tool, it.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            (1, Tool::Arrow, "Save"),
            (2, Tool::Steps, "1"),
            (3, Tool::Text, "Click here"),
            (4, Tool::Hide, "Black out"),
            (5, Tool::Shape, "Cancel"),
            (6, Tool::Simplify, ""),
        ]
    );
    assert_eq!(list[0].color, Some(Color::RED));
    assert_eq!(list[5].color, None);
    assert!(list[5].chosen && !list[0].chosen);
}

#[test]
fn what_the_app_has_to_do_comes_back_to_it() {
    let mut editor = page(1.0);
    let orders = [
        (Order::Use(Use::Print), Done::ForTheApp(Use::Print)),
        (Order::AddPicture(Some(2)), Done::AddPicture(Some(2))),
        (Order::Zoom(None), Done::Zoom(None)),
    ];
    for (order, done) in orders {
        assert_eq!(editor.carry_out(&order), done);
    }
    assert!(!editor.can_undo());
}
