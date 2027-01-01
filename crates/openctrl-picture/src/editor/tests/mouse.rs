//! Everything with the mouse alone.

use super::*;
use openctrl_core::editor::{Form, Layer};

const REACH: f32 = 6.0;

fn take(editor: &mut Editor, tool: Tool) {
    does(editor, Order::Take(tool));
}

/// Presses at the first place, goes over the others and lets go.
fn pull(editor: &mut Editor, places: &[(f32, f32)], straight: bool) -> Option<Done> {
    editor.press(point(places[0].0, places[0].1), REACH, false);
    for (x, y) in &places[1..] {
        editor.drag(point(*x, *y), straight);
    }
    editor.release()
}

fn click(editor: &mut Editor, x: f32, y: f32) -> Option<Done> {
    pull(editor, &[(x, y)], false)
}

/// With snapping off, so that every place is exact.
fn exact(mut editor: Editor) -> Editor {
    does(&mut editor, Order::Snap(false));
    editor
}

fn grip(editor: &Editor, grip: Grip) -> (f32, f32) {
    let frame = &editor.frames()[0];
    let found = frame.grips.iter().find(|(it, _)| *it == grip);
    let place = found.unwrap_or_else(|| panic!("no {grip:?}")).1;
    (place.x, place.y)
}

#[test]
fn every_tool_draws_while_the_button_is_down() {
    for tool in Tool::ALL.into_iter().filter(|tool| tool.leaves_a_mark()) {
        let mut editor = exact(page(1.0));
        take(&mut editor, tool);
        editor.press(point(50.0, 70.0), REACH, false);
        editor.drag(point(100.0, 90.0), false);
        editor.drag(point(200.0, 180.0), false);
        assert_eq!(count(&editor), 1, "{tool:?}");
        assert!(!editor.can_undo());
        assert_eq!(editor.release(), Some(Done::Changed(tool.name().into())));
        assert_eq!(mark(&editor, 1).kind.tool(), tool);
        assert_eq!(editor.chosen(), [mark(&editor, 1).id]);
        all_inside(&editor);
        does(&mut editor, Order::Undo(1));
        assert_eq!(count(&editor), 0);
        assert!(!editor.can_undo());
    }
}

#[test]
fn a_tool_goes_back_after_one_use_and_stays_after_it_was_taken_twice() {
    let mut editor = page(1.0);
    take(&mut editor, Tool::Steps);
    click(&mut editor, 100.0, 300.0);
    assert_eq!(editor.tool(), Tool::Move);
    take(&mut editor, Tool::Steps);
    take(&mut editor, Tool::Steps);
    click(&mut editor, 200.0, 300.0);
    click(&mut editor, 300.0, 400.0);
    assert_eq!(editor.tool(), Tool::Steps);
    let numbers: Vec<u32> = editor
        .sheet()
        .marks
        .iter()
        .map(|it| it.style.number)
        .collect();
    assert_eq!(numbers, [1, 2, 3]);
}

#[test]
fn a_click_puts_what_has_a_size_of_its_own() {
    for tool in [Tool::Text, Tool::Steps, Tool::Symbol, Tool::Bubble] {
        let mut editor = empty();
        take(&mut editor, tool);
        assert!(click(&mut editor, 400.0, 300.0).is_some(), "{tool:?}");
        assert!(to_area(&bounds(&editor, 1), point(400.0, 300.0)) < 60.0);
    }
    // The others only go around something that is there.
    for tool in [
        Tool::Shape,
        Tool::Hide,
        Tool::Arrow,
        Tool::Marker,
        Tool::Magnify,
    ] {
        let mut editor = page(1.0);
        take(&mut editor, tool);
        assert_eq!(click(&mut editor, 700.0, 500.0), None);
        assert_eq!(count(&editor), 0);
        let save = SAVE.center();
        assert!(click(&mut editor, save.x, save.y).is_some(), "{tool:?}");
        assert_eq!(count(&editor), 1);
    }
}

#[test]
fn straight_keeps_45_degrees_or_the_shape() {
    let mut editor = exact(empty());
    take(&mut editor, Tool::Arrow);
    pull(&mut editor, &[(100.0, 100.0), (300.0, 110.0)], true);
    let (from, to) = ends(mark(&editor, 1));
    assert!(near(from.y, to.y) && to.x > 290.0);
    take(&mut editor, Tool::Line);
    pull(&mut editor, &[(100.0, 100.0), (200.0, 190.0)], true);
    let (from, to) = ends(mark(&editor, 2));
    assert!(near(to.x - from.x, to.y - from.y));
    take(&mut editor, Tool::Shape);
    pull(&mut editor, &[(100.0, 100.0), (300.0, 180.0)], true);
    let area = bounds(&editor, 3);
    assert!(near(area.width, 80.0) && near(area.height, 80.0));
    all_inside(&editor);
}

#[test]
fn drawing_out_of_the_picture_ends_at_its_edge() {
    for straight in [false, true] {
        for tool in Tool::ALL.into_iter().filter(|tool| tool.leaves_a_mark()) {
            let mut editor = page(1.0);
            take(&mut editor, tool);
            let far = [(780.0, 20.0), (900.0, -300.0), (1e9, -1e9), (f32::NAN, 0.0)];
            pull(&mut editor, &far, straight);
            all_inside(&editor);
        }
    }
}

#[test]
fn straight_never_leads_out_of_the_picture() {
    for tool in [Tool::Arrow, Tool::Pen, Tool::Shape] {
        for y in (0..300).step_by(7) {
            let mut editor = exact(empty());
            take(&mut editor, tool);
            pull(&mut editor, &[(750.0, 200.0), (800.0, y as f32)], true);
            all_inside(&editor);
        }
    }
}

#[test]
fn drawing_can_begin_beside_the_picture_but_a_click_there_puts_nothing() {
    for tool in [Tool::Arrow, Tool::Pen, Tool::Shape, Tool::Marker] {
        let mut editor = exact(empty());
        take(&mut editor, tool);
        pull(&mut editor, &[(-50.0, -30.0), (100.0, 120.0)], false);
        assert_eq!(count(&editor), 1);
        all_inside(&editor);
    }
    let mut editor = empty();
    take(&mut editor, Tool::Text);
    assert_eq!(click(&mut editor, -50.0, 100.0), None);
    assert_eq!(count(&editor), 0);
}

#[test]
fn a_mark_is_moved_and_that_is_one_step() {
    let mut editor = exact(page(1.0));
    take(&mut editor, Tool::Shape);
    pull(&mut editor, &[(100.0, 400.0), (200.0, 450.0)], false);
    let way = [(100.0, 412.0), (130.0, 422.0), (150.0, 432.0)];
    assert!(pull(&mut editor, &way, false).is_some());
    same_area(&bounds(&editor, 1), &area(150.0, 420.0, 100.0, 50.0));
    does(&mut editor, Order::Undo(1));
    same_area(&bounds(&editor, 1), &area(100.0, 400.0, 100.0, 50.0));
    // Straight down, and not beyond the edge.
    pull(&mut editor, &[(100.0, 412.0), (110.0, 2000.0)], true);
    same_area(&bounds(&editor, 1), &area(100.0, 550.0, 100.0, 50.0));
}

#[test]
fn a_click_chooses_and_changes_nothing() {
    let mut editor = page(1.0);
    for name in ["Save", "Cancel"] {
        let form = vec![Setting::Form(Form::Box)];
        does(&mut editor, put_with(Tool::Shape, named(name), form));
    }
    let edge = |editor: &Editor, number| {
        let area = bounds(editor, number);
        (area.x + 1.0, area.y + 1.0)
    };
    let (one, other) = (edge(&editor, 1), edge(&editor, 2));
    let can_undo = |editor: &Editor| editor.history.can_go_back();
    does(&mut editor, Order::Undo(2));
    does(&mut editor, Order::Redo(2));
    assert_eq!(click(&mut editor, one.0, one.1), None);
    assert_eq!(editor.chosen(), [mark(&editor, 1).id]);
    editor.press(point(other.0, other.1), REACH, true);
    editor.release();
    assert_eq!(editor.chosen().len(), 2);
    editor.press(point(one.0, one.1), REACH, true);
    editor.release();
    assert_eq!(editor.chosen(), [mark(&editor, 2).id]);
    click(&mut editor, 700.0, 500.0);
    assert!(editor.chosen().is_empty() && can_undo(&editor));
}

#[test]
fn a_frame_chooses_all_that_it_touches() {
    let mut editor = page(1.0);
    for name in ["Save", "Cancel", "Price 20"] {
        does(&mut editor, put(Tool::Shape, named(name)));
    }
    editor.press(point(200.0, 200.0), REACH, false);
    editor.drag(point(430.0, 300.0), false);
    assert_eq!(editor.band(), Some(area(200.0, 200.0, 230.0, 100.0)));
    assert_eq!(editor.release(), None);
    assert_eq!(editor.band(), None);
    assert_eq!(editor.chosen().len(), 2);
}

#[test]
fn the_front_one_is_hit_and_an_empty_box_only_if_nothing_else_is_there() {
    let mut editor = empty();
    let box_of = |x: f32, width: f32| At::Area(area(x, 100.0, width, 100.0));
    does(
        &mut editor,
        put(Tool::Symbol, At::Point(point(200.0, 150.0))),
    );
    does(&mut editor, put(Tool::Shape, box_of(100.0, 200.0)));
    does(&mut editor, Order::LetGo);
    let ids: Vec<MarkId> = editor.sheet().marks.iter().map(|it| it.id).collect();
    assert_eq!(editor.hit(point(200.0, 150.0), 2.0), Hit::Mark(ids[0]));
    assert_eq!(editor.hit(point(120.0, 150.0), 2.0), Hit::Mark(ids[1]));
    assert_eq!(editor.hit(point(100.0, 150.0), 2.0), Hit::Mark(ids[1]));
    assert_eq!(editor.hit(point(90.0, 150.0), 2.0), Hit::Nothing);
    let full = Setting::Inside(Some(Color::WHITE));
    does(&mut editor, set(Which::Numbers(vec![2]), full));
    assert_eq!(editor.hit(point(200.0, 150.0), 2.0), Hit::Mark(ids[1]));
    does(
        &mut editor,
        Order::Layer(Which::Numbers(vec![2]), Layer::Back),
    );
    assert_eq!(editor.hit(point(200.0, 150.0), 2.0), Hit::Mark(ids[0]));
    assert_eq!(editor.hit(point(f32::NAN, 0.0), 2.0), Hit::Nothing);
}

#[test]
fn a_fixed_mark_stays_where_it_is() {
    let mut editor = exact(empty());
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(100.0, 100.0, 80.0, 60.0))),
    );
    does(&mut editor, Order::Fix(Which::Chosen, true));
    assert_eq!(
        pull(&mut editor, &[(100.0, 120.0), (300.0, 300.0)], false),
        None
    );
    same_area(&bounds(&editor, 1), &area(100.0, 100.0, 80.0, 60.0));
    assert!(editor.frames()[0].grips.is_empty());
}

#[test]
fn a_corner_is_pulled_and_the_other_one_stays() {
    for scale in SCALES {
        let side = |points: f32| (points * scale) as u32;
        let mut editor = exact(Editor::new(
            sheet(side(800.0), side(600.0), scale, Vec::new()),
            letters(),
        ));
        does(
            &mut editor,
            put(Tool::Shape, At::Area(area(100.0, 100.0, 80.0, 60.0))),
        );
        let from = grip(&editor, Grip::BottomRight);
        pull(&mut editor, &[from, (240.0, 300.0)], false);
        same_area(&bounds(&editor, 1), &area(100.0, 100.0, 140.0, 200.0));
        let from = grip(&editor, Grip::TopLeft);
        pull(&mut editor, &[from, (170.0, -50.0)], true);
        let area = bounds(&editor, 1);
        assert!(near(area.right(), 240.0) && near(area.bottom(), 300.0));
        assert!(near(area.height / area.width, 200.0 / 140.0));
        // Beyond the other corner it stays small, and is not turned over.
        let from = grip(&editor, Grip::TopLeft);
        pull(&mut editor, &[from, (700.0, 590.0)], false);
        let small = bounds(&editor, 1);
        assert!(small.width > 1.0 && near(small.right(), 240.0));
    }
}

#[test]
fn the_opposite_corner_of_a_turned_box_does_not_move() {
    let mut editor = exact(empty());
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(300.0, 200.0, 120.0, 80.0))),
    );
    does(&mut editor, Order::Rotate(Which::Chosen, 30.0));
    let (from, stays) = (
        grip(&editor, Grip::BottomRight),
        grip(&editor, Grip::TopLeft),
    );
    let to = (from.0 + 40.0, from.1 + 30.0);
    pull(&mut editor, &[from, to], false);
    let (is, other) = (
        grip(&editor, Grip::BottomRight),
        grip(&editor, Grip::TopLeft),
    );
    assert!((other.0 - stays.0).abs() < 0.1 && (other.1 - stays.1).abs() < 0.1);
    assert!((is.0 - to.0).abs() < 0.1 && (is.1 - to.1).abs() < 0.1);
}

#[test]
fn letters_and_circles_grow_at_their_corner() {
    for tool in [Tool::Text, Tool::Symbol, Tool::Steps] {
        let mut editor = exact(empty());
        does(
            &mut editor,
            put_with(tool, At::Spot(Spot::Middle), words("Hi")),
        );
        let (old, size) = (bounds(&editor, 1), mark(&editor, 1).style.size);
        let from = grip(&editor, Grip::BottomRight);
        pull(&mut editor, &[from, (from.0 + 60.0, from.1 + 60.0)], false);
        let new = bounds(&editor, 1);
        assert!(mark(&editor, 1).style.size > size, "{tool:?}");
        assert!(
            (new.x - old.x).abs() < 0.5 && (new.y - old.y).abs() < 0.5,
            "{tool:?}"
        );
    }
}

#[test]
fn a_text_gets_narrower_at_its_side() {
    let mut editor = exact(empty());
    let long = words("one two three four five six");
    does(
        &mut editor,
        put_with(Tool::Text, At::Point(point(100.0, 300.0)), long),
    );
    does(
        &mut editor,
        set(
            Which::Chosen,
            Setting::Size(openctrl_core::editor::Amount::To(40.0)),
        ),
    );
    let size = mark(&editor, 1).style.size;
    let from = grip(&editor, Grip::Right);
    // The grip is 6 beside the letters, so that it covers none of them.
    pull(&mut editor, &[from, (100.0 + 60.0 + 6.0, from.1)], false);
    let Kind::Text { at, width } = mark(&editor, 1).kind else {
        panic!("no text");
    };
    assert!(near(width.unwrap(), 60.0) && near(at.x, 100.0));
    assert_eq!(mark(&editor, 1).style.size, size);
}

#[test]
fn ends_and_the_bend_of_an_arrow() {
    let mut editor = exact(empty());
    take(&mut editor, Tool::Arrow);
    pull(&mut editor, &[(100.0, 300.0), (300.0, 300.0)], false);
    let end = grip(&editor, Grip::End);
    pull(&mut editor, &[end, (400.0, 310.0)], true);
    assert!(near(ends(mark(&editor, 1)).1.y, 300.0));
    let start = grip(&editor, Grip::Start);
    pull(&mut editor, &[start, (100.0, 200.0)], false);
    assert_eq!(ends(mark(&editor, 1)).0, point(100.0, 200.0));
    let bend = grip(&editor, Grip::Bend);
    pull(&mut editor, &[bend, (250.0, 100.0)], false);
    assert!(mark(&editor, 1).style.curved);
    assert_eq!(grip(&editor, Grip::Bend), (250.0, 100.0));
    // Back on the straight line it is straight again.
    let (from, to) = ends(mark(&editor, 1));
    let middle = ((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    pull(&mut editor, &[(250.0, 100.0), middle], false);
    assert!(!mark(&editor, 1).style.curved);
}

#[test]
fn a_curve_stays_in_the_picture_however_far_it_is_pulled() {
    let mut editor = exact(empty());
    take(&mut editor, Tool::Arrow);
    pull(&mut editor, &[(100.0, 30.0), (300.0, 100.0)], false);
    let bend = grip(&editor, Grip::Bend);
    pull(&mut editor, &[bend, (120.0, 0.0)], false);
    assert!(mark(&editor, 1).style.curved);
    all_inside(&editor);
    let start = grip(&editor, Grip::Start);
    pull(&mut editor, &[start, (100.0, 0.0)], false);
    all_inside(&editor);
}

#[test]
fn a_bubble_can_be_moved_without_what_it_points_to() {
    let mut editor = exact(page(1.0));
    does(
        &mut editor,
        put_with(Tool::Bubble, named("Save"), words("Hi")),
    );
    let aim = grip(&editor, Grip::Aim);
    let center = bounds(&editor, 1).center();
    let to = (center.x - 30.0, center.y + 60.0);
    pull(&mut editor, &[(center.x, center.y), to], false);
    assert_eq!(grip(&editor, Grip::Aim), aim);
    pull(&mut editor, &[aim, (60.0, 90.0)], false);
    assert_eq!(grip(&editor, Grip::Aim), (60.0, 90.0));
}

#[test]
fn a_mark_is_turned_at_its_grip() {
    let mut editor = exact(empty());
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(300.0, 200.0, 120.0, 80.0))),
    );
    let from = grip(&editor, Grip::Rotate);
    assert!(near(from.0, 360.0) && from.1 < 200.0);
    pull(&mut editor, &[from, (600.0, 240.0)], false);
    assert!(near(mark(&editor, 1).turned, 90.0));
    let from = grip(&editor, Grip::Rotate);
    pull(&mut editor, &[from, (600.0, 260.0)], true);
    assert!(near(mark(&editor, 1).turned, 90.0));
}

#[test]
fn a_bubble_is_turned_beside_its_tip() {
    let mut editor = exact(empty());
    // It lies below what it points to, and close to the lower edge of the picture.
    let button = At::Area(area(300.0, 480.0, 100.0, 30.0));
    let below = At::Beside(Box::new(button), Side::Below);
    does(&mut editor, put_with(Tool::Bubble, below, words("Free")));
    let (aim, turn) = (grip(&editor, Grip::Aim), grip(&editor, Grip::Rotate));
    let far = (aim.0 - turn.0).hypot(aim.1 - turn.1);
    assert!(far > 20.0, "{aim:?} {turn:?}");
    pull(&mut editor, &[turn, (turn.0, turn.1 + 60.0)], false).unwrap();
    assert!(mark(&editor, 1).turned != 0.0);
}

#[test]
fn a_straight_stroke_of_the_marker_gets_longer_and_stays_in_its_line() {
    let mut editor = exact(empty());
    let stroke = At::Stroke(vec![point(100.0, 200.0), point(260.0, 200.0)]);
    does(&mut editor, put(Tool::Marker, stroke));
    let broad = mark(&editor, 1).style.width;
    let frame = editor.frames()[0].area;
    same_area(&frame, &area(100.0, 200.0 - broad / 2.0, 160.0, broad));
    let corner = grip(&editor, Grip::BottomRight);
    pull(&mut editor, &[corner, (360.0, 230.0)], false).unwrap();
    same_area(&bounds(&editor, 1), &area(100.0, 200.0, 260.0, 0.0));
    let corner = grip(&editor, Grip::TopLeft);
    pull(&mut editor, &[corner, (60.0, 150.0)], false).unwrap();
    same_area(&bounds(&editor, 1), &area(60.0, 200.0, 300.0, 0.0));
}

#[test]
fn edges_snap_to_what_is_there_and_say_so() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(100.0, 400.0, 50.0, 50.0))),
    );
    editor.press(point(100.0, 412.0), REACH, false);
    editor.drag(point(100.0 + 197.0, 412.0), false);
    assert!(near(bounds(&editor, 1).x, SAVE.x));
    assert!(!editor.guides().is_empty());
    editor.drag(point(200.0, 412.0), false);
    assert!(near(bounds(&editor, 1).x, 200.0));
    editor.release();
    assert!(editor.guides().is_empty());
    does(&mut editor, Order::Snap(false));
    pull(&mut editor, &[(200.0, 412.0), (297.0, 412.0)], false);
    assert!(near(bounds(&editor, 1).x, 297.0));
}

#[test]
fn the_grid_holds_what_is_moved() {
    let mut editor = exact(Editor::new(sheet(800, 600, 2.0, Vec::new()), letters()));
    does(&mut editor, Order::Grid(true));
    assert_eq!(editor.grid(), Some(20.0));
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(100.0, 400.0, 50.0, 50.0))),
    );
    pull(&mut editor, &[(100.0, 412.0), (173.0, 412.0)], false);
    assert!(near(bounds(&editor, 1).x, 180.0));
}

#[test]
fn a_part_is_chosen_cut_or_erased() {
    let mut editor = exact(page(1.0));
    take(&mut editor, Tool::Area);
    does(&mut editor, set(Which::Chosen, Setting::Form(Form::Circle)));
    editor.press(point(100.0, 100.0), REACH, false);
    editor.drag(point(200.0, 180.0), false);
    assert!(editor.chosen_part()[0].len() > 20);
    editor.release();
    assert!(editor.chosen_part()[0].len() > 20);
    assert_eq!(editor.tool(), Tool::Area);
    click(&mut editor, 700.0, 500.0);
    assert!(editor.chosen_part().is_empty());
    take(&mut editor, Tool::Crop);
    assert_eq!(click(&mut editor, 250.0, 200.0), None);
    let done = pull(&mut editor, &[(250.0, 200.0), (600.0, 500.0)], false);
    assert_eq!(done, Some(Done::Changed("Cropped".into())));
    assert_eq!(editor.tool(), Tool::Move);
    assert!(near(editor.sheet().things[0].area.x, 50.0));
    does(&mut editor, Order::Undo(1));
    take(&mut editor, Tool::CutOut);
    editor.press(point(100.0, 110.0), REACH, false);
    editor.drag(point(110.0, 210.0), false);
    // The strip goes all across.
    assert!(near(editor.chosen_part()[0][1].x, 800.0));
    editor.release();
    assert!(near(editor.sheet().things[0].area.y, SAVE.y - 100.0));
    take(&mut editor, Tool::Eraser);
    assert!(pull(&mut editor, &[(10.0, 10.0), (50.0, 50.0)], false).is_some());
}

#[test]
fn a_part_by_corners_and_by_hand() {
    let mut editor = page(1.0);
    take(&mut editor, Tool::Area);
    editor.choose_area_by(AreaBy::Corners);
    for (x, y) in [(100.0, 100.0), (200.0, 100.0), (150.0, 200.0)] {
        assert_eq!(click(&mut editor, x, y), None);
    }
    assert_eq!(editor.chosen_part()[0].len(), 3);
    click(&mut editor, 102.0, 101.0);
    assert!(editor.now.part.is_some());
    editor.choose_area_by(AreaBy::Hand);
    let around = [
        (300.0, 300.0),
        (400.0, 300.0),
        (380.0, 380.0),
        (310.0, 390.0),
    ];
    pull(&mut editor, &around, false);
    assert_eq!(editor.chosen_part()[0].len(), 4);
}

#[test]
fn a_marker_by_hand_keeps_to_the_line_of_text() {
    let words = (0..4).map(|at| {
        thing(
            "word",
            ThingKind::Word { first: at == 0 },
            area(50.0 + 60.0 * at as f32, 100.0, 50.0, 20.0),
        )
    });
    let mut editor = Editor::new(sheet(400, 300, 1.0, words.collect()), letters());
    take(&mut editor, Tool::Marker);
    pull(
        &mut editor,
        &[(112.0, 104.0), (140.0, 113.0), (210.0, 108.0)],
        false,
    );
    let Kind::Marker(strokes) = &mark(&editor, 1).kind else {
        panic!("no marker");
    };
    assert_eq!(
        strokes[..],
        [vec![point(110.0, 110.0), point(220.0, 110.0)]]
    );
    // Beside the text it stays as it was drawn.
    take(&mut editor, Tool::Marker);
    pull(
        &mut editor,
        &[(50.0, 204.0), (90.0, 213.0), (210.0, 208.0)],
        false,
    );
    assert!(matches!(&mark(&editor, 2).kind, Kind::Marker(all) if all[0].len() == 3));
}

#[test]
fn a_click_on_a_number_is_an_answer() {
    let things = vec![
        thing("Save", ThingKind::Control, area(20.0, 20.0, 80.0, 24.0)),
        thing("Save", ThingKind::Control, area(300.0, 300.0, 80.0, 24.0)),
    ];
    let mut editor = Editor::new(sheet(600, 400, 1.0, things), letters());
    editor.carry_out(&put(Tool::Arrow, named("Save")));
    let done = click(&mut editor, 310.0, 310.0);
    assert_eq!(done, Some(Done::Changed("Arrow on Save".into())));
    assert!(ends(mark(&editor, 1)).1.x >= 300.0);
    editor.carry_out(&put(Tool::Arrow, named("Save")));
    click(&mut editor, 500.0, 100.0);
    assert!(editor.waiting().is_empty());
}

#[test]
fn what_is_cancelled_was_never_there() {
    let mut editor = page(1.0);
    take(&mut editor, Tool::Shape);
    editor.press(point(100.0, 300.0), REACH, false);
    editor.drag(point(200.0, 400.0), false);
    editor.cancel();
    assert_eq!(count(&editor), 0);
    assert_eq!(editor.release(), None);
    // A word during a drag ends it, and nothing is lost.
    editor.press(point(100.0, 300.0), REACH, false);
    editor.drag(point(200.0, 400.0), false);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    assert_eq!(count(&editor), 2);
    does(&mut editor, Order::Undo(1));
    assert_eq!(count(&editor), 1);
}

#[test]
fn letting_go_without_pressing_does_nothing() {
    let mut editor = page(1.0);
    editor.drag(point(10.0, 10.0), false);
    assert_eq!(editor.release(), None);
    editor.press(point(f32::NAN, 10.0), REACH, false);
    assert_eq!(editor.release(), None);
    assert!(!editor.can_undo());
}
