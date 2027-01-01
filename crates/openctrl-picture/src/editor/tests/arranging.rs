//! Moving, size, turning, order, lining up and groups.

use super::*;
use openctrl_core::editor::{Amount, Crop, Form, Layer, LineUp, Shift};

/// Three boxes of 40 by 20 at different places.
fn boxes() -> Editor {
    let mut editor = empty();
    for (x, y) in [(100.0, 100.0), (200.0, 150.0), (500.0, 300.0)] {
        does(
            &mut editor,
            put(Tool::Shape, At::Area(area(x, y, 40.0, 20.0))),
        );
    }
    editor
}

fn number(number: usize) -> Which {
    Which::Numbers(vec![number])
}

fn places(editor: &Editor) -> Vec<(f32, f32)> {
    let all = (1..=count(editor)).map(|at| bounds(editor, at));
    all.map(|area| (area.x.round(), area.y.round())).collect()
}

#[test]
fn a_step_and_a_little_step() {
    for scale in SCALES {
        let side = |points: f32| (points * scale) as u32;
        let mut editor = Editor::new(
            sheet(side(800.0), side(600.0), scale, Vec::new()),
            letters(),
        );
        does(&mut editor, put(Tool::Shape, At::Spot(Spot::Middle)));
        let start = bounds(&editor, 1);
        does(
            &mut editor,
            Order::Move(Which::Chosen, Shift::Steps(Side::Left, 1.0)),
        );
        let whole = start.x - bounds(&editor, 1).x;
        does(
            &mut editor,
            Order::Move(Which::Chosen, Shift::Steps(Side::Right, 0.5)),
        );
        assert!(near(bounds(&editor, 1).x, start.x - whole / 2.0));
        assert!(near(whole, 40.0 * scale));
        does(
            &mut editor,
            Order::Move(Which::Chosen, Shift::By(3.0, -2.0)),
        );
        assert!(near(bounds(&editor, 1).y, start.y - 2.0 * scale));
    }
}

#[test]
fn nothing_is_moved_out_of_the_picture() {
    let mut editor = boxes();
    let far = [1e9, f32::MAX, 1e9];
    for (side, by) in [Side::Left, Side::Below, Side::Right].into_iter().zip(far) {
        does(&mut editor, Order::Move(number(1), Shift::Steps(side, by)));
        all_inside(&editor);
    }
    let corner = bounds(&editor, 1);
    assert!(near(corner.right(), 800.0) && near(corner.bottom(), 600.0));
    for nowhere in [
        Shift::Steps(Side::Right, 1.0),
        Shift::Steps(Side::Left, f32::NAN),
        Shift::By(f32::INFINITY, 0.0),
    ] {
        refuses(&mut editor, Order::Move(number(1), nowhere));
    }
}

#[test]
fn an_arrow_moved_to_cancel_points_to_cancel() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put_with(
            Tool::Arrow,
            named("Save"),
            vec![Setting::Color(Color::BLUE)],
        ),
    );
    let words = does(
        &mut editor,
        Order::Move(Which::Chosen, Shift::To(named("Cancel"))),
    );
    assert_eq!(words, "Arrow is moved to Cancel");
    let (from, to) = ends(mark(&editor, 1));
    assert!(to_area(&CANCEL, to) < 0.1 && to_area(&CANCEL, from) > 20.0);
    assert_eq!(mark(&editor, 1).style.color, Color::BLUE);
    does(&mut editor, put(Tool::Shape, named("Save")));
    does(
        &mut editor,
        Order::Move(Which::Chosen, Shift::To(named("Price 20"))),
    );
    let around = bounds(&editor, 2);
    assert_eq!(around.with(&PRICE), around);
}

#[test]
fn moved_to_a_corner_it_keeps_its_size() {
    let mut editor = boxes();
    let old = bounds(&editor, 3);
    let to = Shift::To(At::Spot(Spot::TopLeft));
    does(&mut editor, Order::Move(number(3), to));
    let new = bounds(&editor, 3);
    assert!(near(new.width, old.width) && new.x < 30.0 && new.y < 30.0);
    let to = Shift::To(At::Point(point(400.0, 400.0)));
    does(&mut editor, Order::Move(number(3), to));
    assert_eq!(bounds(&editor, 3).center(), point(400.0, 400.0));
}

#[test]
fn bigger_and_smaller_around_the_middle() {
    for tool in [
        Tool::Arrow,
        Tool::Pen,
        Tool::Shape,
        Tool::Symbol,
        Tool::Text,
        Tool::Bubble,
        Tool::Steps,
        Tool::Magnify,
        Tool::Hide,
    ] {
        let mut editor = page(1.0);
        let at = || At::Area(area(300.0, 250.0, 60.0, 60.0));
        does(&mut editor, put_with(tool, at(), words("Hi")));
        let old = bounds(&editor, 1);
        does(
            &mut editor,
            Order::Resize(Which::Chosen, Amount::Steps(1.0)),
        );
        let new = bounds(&editor, 1);
        assert!(new.width > old.width, "{tool:?}: {old:?} {new:?}");
        does(&mut editor, Order::Resize(Which::Chosen, Amount::To(50.0)));
        assert!(bounds(&editor, 1).width < new.width, "{tool:?}");
        for wild in [1e9, f32::INFINITY, 0.0, -5.0, 1e9] {
            editor.carry_out(&Order::Resize(Which::Chosen, Amount::To(wild)));
            all_inside(&editor);
            assert!(bounds(&editor, 1).width > 0.5, "{tool:?} {wild}");
        }
    }
}

#[test]
fn a_turned_mark_stays_in_the_picture() {
    let mut editor = empty();
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(0.0, 0.0, 300.0, 20.0))),
    );
    does(&mut editor, Order::Rotate(Which::Chosen, 90.0));
    assert!(near(bounds(&editor, 1).width, 20.0));
    all_inside(&editor);
    does(&mut editor, Order::Rotate(Which::Chosen, -450.0));
    assert!(near(mark(&editor, 1).turned, 0.0));
    refuses(&mut editor, Order::Rotate(Which::Chosen, f32::NAN));
}

#[test]
fn what_hides_something_is_not_turned() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Hide, named("Save")));
    does(&mut editor, put(Tool::Steps, named("Save")));
    for one in [1, 2] {
        refuses(&mut editor, Order::Rotate(number(one), 30.0));
    }
    does(&mut editor, put(Tool::Shape, named("Save")));
    let hidden = bounds(&editor, 1);
    does(&mut editor, Order::Rotate(Which::All, 30.0));
    same_area(&bounds(&editor, 1), &hidden);
    assert!(near(mark(&editor, 3).turned, 30.0));
}

#[test]
fn what_is_too_long_when_it_is_turned_gets_smaller() {
    let mut editor = empty();
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(0.0, 0.0, 800.0, 20.0))),
    );
    does(&mut editor, Order::Rotate(Which::Chosen, 90.0));
    let area = bounds(&editor, 1);
    assert!(near(area.height, 600.0) && near(area.width, 15.0));
}

#[test]
fn what_was_cut_off_stays_where_it_is_when_it_changes() {
    let mut editor = empty();
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(100.0, 100.0, 200.0, 100.0))),
    );
    let crop = Crop::To(At::Area(area(200.0, 0.0, 600.0, 600.0)));
    does(&mut editor, Order::Crop(crop));
    does(&mut editor, set(Which::Chosen, Setting::Color(Color::BLUE)));
    same_area(&bounds(&editor, 1), &area(-100.0, 100.0, 200.0, 100.0));
}

#[test]
fn a_turned_arrow_has_its_ends_elsewhere() {
    let mut editor = empty();
    let at = At::FromTo(
        Box::new(At::Point(point(100.0, 300.0))),
        Box::new(At::Point(point(300.0, 300.0))),
    );
    does(&mut editor, put(Tool::Arrow, at));
    does(&mut editor, Order::Rotate(Which::Chosen, 90.0));
    let (from, to) = ends(mark(&editor, 1));
    assert!(near(from.x, 200.0) && near(from.y, 200.0) && near(to.y, 400.0));
    assert_eq!(mark(&editor, 1).turned, 0.0);
}

#[test]
fn several_turn_together() {
    let mut editor = boxes();
    does(&mut editor, Order::Rotate(Which::All, 180.0));
    let centers: Vec<Point> = (1..=3).map(|at| bounds(&editor, at).center()).collect();
    assert!(centers[0].x > centers[1].x && centers[1].x > centers[2].x);
}

#[test]
fn front_and_back() {
    let mut editor = boxes();
    let ids = |editor: &Editor| -> Vec<u32> {
        editor.sheet().marks.iter().map(|mark| mark.id.0).collect()
    };
    let first = ids(&editor);
    does(&mut editor, Order::Layer(number(1), Layer::Forward));
    assert_eq!(ids(&editor), [first[1], first[0], first[2]]);
    does(&mut editor, Order::Layer(number(1), Layer::Front));
    assert_eq!(ids(&editor), [first[0], first[2], first[1]]);
    does(&mut editor, Order::Layer(number(3), Layer::Backward));
    does(&mut editor, Order::Layer(number(2), Layer::Back));
    assert_eq!(ids(&editor), [first[1], first[0], first[2]]);
    refuses(&mut editor, Order::Layer(number(1), Layer::Back));
    refuses(&mut editor, Order::Layer(number(3), Layer::Forward));
    refuses(&mut editor, Order::Layer(Which::All, Layer::Front));
}

#[test]
fn lined_up() {
    for (how, wanted) in [
        (
            LineUp::Left,
            [(100.0, 100.0), (100.0, 150.0), (100.0, 300.0)],
        ),
        (
            LineUp::Right,
            [(500.0, 100.0), (500.0, 150.0), (500.0, 300.0)],
        ),
        (
            LineUp::Center,
            [(300.0, 100.0), (300.0, 150.0), (300.0, 300.0)],
        ),
        (
            LineUp::Top,
            [(100.0, 100.0), (200.0, 100.0), (500.0, 100.0)],
        ),
        (
            LineUp::Middle,
            [(100.0, 200.0), (200.0, 200.0), (500.0, 200.0)],
        ),
        (
            LineUp::Bottom,
            [(100.0, 300.0), (200.0, 300.0), (500.0, 300.0)],
        ),
        (
            LineUp::GapsAcross,
            [(100.0, 100.0), (300.0, 150.0), (500.0, 300.0)],
        ),
        (
            LineUp::GapsDown,
            [(100.0, 100.0), (200.0, 200.0), (500.0, 300.0)],
        ),
    ] {
        let mut editor = boxes();
        does(&mut editor, Order::LineUp(Which::All, how));
        assert_eq!(places(&editor), wanted, "{how:?}");
    }
}

#[test]
fn one_alone_lines_up_with_the_picture() {
    let mut editor = boxes();
    does(&mut editor, Order::LineUp(number(1), LineUp::Right));
    assert!(near(bounds(&editor, 1).right(), 800.0));
    let two = Which::Numbers(vec![1, 2]);
    refuses(&mut editor, Order::LineUp(two, LineUp::GapsAcross));
}

#[test]
fn a_group_moves_as_one() {
    let mut editor = boxes();
    does(&mut editor, Order::Group(Which::Numbers(vec![1, 2]), true));
    does(&mut editor, Order::Choose(number(1)));
    assert_eq!(editor.chosen().len(), 2);
    does(&mut editor, Order::Move(number(2), Shift::By(10.0, 0.0)));
    assert_eq!(
        places(&editor),
        [(110.0, 100.0), (210.0, 150.0), (500.0, 300.0)]
    );
    // The group counts as one of the two that line up.
    does(&mut editor, Order::LineUp(Which::All, LineUp::Left));
    assert_eq!(
        places(&editor),
        [(110.0, 100.0), (210.0, 150.0), (110.0, 300.0)]
    );
    does(&mut editor, Order::Group(number(1), false));
    does(&mut editor, Order::Choose(number(1)));
    assert_eq!(editor.chosen().len(), 1);
    refuses(&mut editor, Order::Group(number(1), true));
}

#[test]
fn a_copy_stands_beside_the_old_one() {
    let mut editor = boxes();
    does(&mut editor, Order::Group(Which::Numbers(vec![1, 2]), true));
    does(&mut editor, Order::Repeat(number(1)));
    assert_eq!(count(&editor), 5);
    let list = editor.list();
    assert_eq!(list[3].group, list[4].group);
    assert_ne!(list[3].group, list[0].group);
    assert!(list[3].chosen && list[4].chosen && !list[0].chosen);
    assert!(
        bounds(&editor, 4)
            .shared_with(&bounds(&editor, 1))
            .is_none()
    );
    all_inside(&editor);
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Steps, named("Save")));
    does(&mut editor, Order::Repeat(Which::Chosen));
    assert_eq!(mark(&editor, 2).style.number, 2);
}

#[test]
fn what_fills_the_picture_can_still_be_repeated() {
    let mut editor = empty();
    does(
        &mut editor,
        put_with(Tool::Shape, At::Everything, vec![Setting::Form(Form::Star)]),
    );
    does(&mut editor, Order::Repeat(Which::Chosen));
    assert_eq!(count(&editor), 2);
}

#[test]
fn numbers_follow_when_one_is_deleted() {
    let mut editor = boxes();
    let last = editor.list()[2].id;
    does(&mut editor, Order::Delete(number(1)));
    assert_eq!(editor.list()[1].id, last);
    does(&mut editor, Order::Delete(Which::All));
    assert!(editor.list().is_empty());
    refuses(&mut editor, Order::Delete(Which::All));
}
