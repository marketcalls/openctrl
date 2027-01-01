//! Drawing with the mouse in an area of an app.

use super::*;
use openctrl_core::action::Click;
use openctrl_core::drawing::Drawing;

/// The free part begins at 0 100 and is 600 wide and 400 high.
fn sheet() -> (Desk, Vec<Element>) {
    let (desk, drawn) = Desk::new(
        "
AXImage
AXButton Pencil",
    );
    lay_out(&drawn);
    (desk, drawn)
}

fn lay_out(drawn: &[Element]) {
    lay(&drawn[0], (0.0, 100.0), (600.0, 400.0));
    lay(&drawn[1], (0.0, 40.0), (100.0, 40.0));
}

/// A button that comes up over the area.
fn cover(window: &Element, drawn: &[Element], place: (f64, f64)) {
    let buy = fake::draw(window, "AXButton Buy");
    lay_out(drawn);
    lay(&buy[0], place, (40.0, 30.0));
}

fn lay(element: &Element, (x, y): (f64, f64), (width, height): (f64, f64)) {
    fake::set(element, "AXPosition", Value::Point(x, y));
    fake::set(element, "AXSize", Value::Size(width, height));
}

fn draw(look: &Look, lines: &str) -> Action {
    let area = look.controls.iter().find(|it| it.free.is_some());
    Action::Draw(area.unwrap().id, Drawing::read(lines).unwrap())
}

#[test]
fn a_drawing_arrives_line_by_line() {
    let (mut desk, _) = sheet();
    let look = desk.look();
    let two = draw(&look, "M 10 20 h 16 M 50 50 v 8");
    assert_eq!(desk.run(&look, two), Ok(None));
    assert_eq!(
        desk.sent(),
        [
            "down 10 120",
            "drag 18 120",
            "drag 26 120",
            "up 26 120",
            "down 50 150",
            "drag 50 158",
            "up 50 158"
        ]
    );
}

/// Over the same page, the movements of both would come in turn.
#[test]
fn a_drawing_begins_only_when_the_hand_of_the_person_rests() {
    let (mut desk, _) = sheet();
    let look = desk.look();
    let moved = std::time::Instant::now();
    let _hand = crate::person::tests::pretend(openctrl_core::hands::PersonDid {
        moved: Some(moved),
        ..Default::default()
    });
    assert_eq!(desk.run(&look, draw(&look, "M 10 20 h 8")), Ok(None));
    assert!(moved.elapsed() >= Duration::from_millis(300));
    assert_eq!(desk.sent(), ["down 10 120", "drag 18 120", "up 18 120"]);
}

/// The rules have to know that the point is on a sheet, and what is written beside it.
#[test]
fn a_click_at_a_point_of_the_sheet_reaches_the_sheet() {
    let (mut desk, drawn) = Desk::new(
        "
AXImage
AXButton Pencil
AXStaticText =Sign here",
    );
    lay_out(&drawn);
    lay(&drawn[2], (0.0, 510.0), (100.0, 20.0));
    let look = desk.look();
    let how = Click::Once;
    let at = |x, y| Action::ClickAt { x, y, how };
    let target = desk.mac.find(&at(300.0, 300.0), &look).unwrap();
    assert!(target.control.unwrap().free.is_some());
    assert!(target.around.iter().any(|text| text == "Sign here"));
    let target = desk.mac.find(&at(50.0, 60.0), &look).unwrap();
    assert_eq!(target.control.unwrap().name, "Pencil");
}

/// It is no button to the app, and says all the same what it does.
#[test]
fn a_picture_with_a_name_is_known_at_a_point() {
    let (mut desk, drawn) = Desk::new(
        "
AXImage
AXImage Delete
AXImage Upload",
    );
    lay_out(&drawn);
    lay(&drawn[2], (0.0, 510.0), (100.0, 20.0));
    let look = desk.look();
    let (sheet, bin, upload) = ((300.0, 300.0), (50.0, 60.0), (50.0, 520.0));
    let how = Click::Once;
    let click = |(x, y)| Action::ClickAt { x, y, how };
    let target = desk.mac.find(&click(bin), &look).unwrap();
    assert_eq!(
        (target.control, target.names_there),
        (None, vec!["Delete".into()])
    );
    let target = desk.mac.find(&click(sheet), &look).unwrap();
    assert_eq!(target.names_there, [""; 0]);
    let drag = |from, to| Action::DragAt { from, to };
    let target = desk.mac.find(&drag(bin, upload), &look).unwrap();
    assert_eq!(target.names_there, ["Delete", "Upload"]);
}

/// The end of a movement can do more than its beginning.
#[test]
fn a_movement_from_point_to_point_reaches_what_is_at_both() {
    let (mut desk, drawn) = Desk::new(
        "
AXImage
AXButton Pencil
AXStaticText =Sign here",
    );
    lay_out(&drawn);
    lay(&drawn[2], (0.0, 510.0), (100.0, 20.0));
    let look = desk.look();
    let (sheet, pencil) = ((300.0, 300.0), (50.0, 60.0));
    let mut both = |from, to| desk.mac.find(&Action::DragAt { from, to }, &look);
    let there = both(sheet, pencil).unwrap();
    assert!(there.control.unwrap().free.is_some());
    assert_eq!(there.drop.unwrap().name, "Pencil");
    let back = both(pencil, sheet).unwrap();
    assert_eq!(back.control.unwrap().name, "Pencil");
    assert!(back.drop.unwrap().free.is_some());
    assert!(back.around.iter().any(|text| text == "Sign here"));
    let out = both(sheet, (300.0, 99_999.0));
    assert!(matches!(out, Err(Trouble::Failed(_))), "{out:?}");
}

#[test]
fn a_dot_is_a_click() {
    let (mut desk, _) = sheet();
    let look = desk.look();
    let dot = draw(&look, "M 10 20 h 0");
    assert_eq!(desk.run(&look, dot), Ok(None));
    assert_eq!(desk.sent(), ["down 10 120", "up 10 120"]);
}

#[test]
fn a_drawing_goes_along_with_its_window() {
    let (mut desk, drawn) = sheet();
    let look = desk.look();
    let line = draw(&look, "M 10 20 h 8");
    lay(&desk.app.window, (30.0, 40.0), (900.0, 900.0));
    lay(&drawn[0], (30.0, 140.0), (600.0, 400.0));
    lay(&drawn[1], (30.0, 80.0), (100.0, 40.0));
    assert_eq!(desk.run(&look, line), Ok(None));
    assert_eq!(desk.sent(), ["down 40 160", "drag 48 160", "up 48 160"]);
}

#[test]
fn nothing_is_drawn_where_something_else_is_by_now() {
    // At the first point of a line, and at the last one.
    for place in [(0.0, 110.0), (90.0, 110.0)] {
        let (mut desk, drawn) = sheet();
        let look = desk.look();
        let line = draw(&look, "M 10 20 h 100");
        let target = desk.mac.find(&line, &look).unwrap();
        cover(&desk.app.window, &drawn, place);
        let done = desk.mac.act(approve(&line, &target), &Signal::default());
        assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
        assert_eq!(desk.sent(), [""; 0]);
    }
}

/// As the colors of a tool that was chosen a moment ago. Without this, the first line would be there and the second not.
#[test]
fn a_drawing_that_no_longer_fits_is_not_begun() {
    let (mut desk, drawn) = sheet();
    let look = desk.look();
    let lines = draw(&look, "M 200 20 h 50 M 20 300 h 60");
    cover(&desk.app.window, &drawn, (30.0, 390.0));
    let done = desk.run(&look, lines);
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    assert_eq!(desk.sent(), [""; 0]);
    // The rest of the area is as good as before.
    let look = desk.look();
    assert_eq!(desk.run(&look, draw(&look, "M 100 20 h 8")), Ok(None));
}

/// The button comes up while the first line is being drawn, at the beginning of the second one or at its end.
#[test]
fn half_a_drawing_is_not_drawn_again() {
    for place in [(0.0, 290.0), (90.0, 290.0)] {
        let (mut desk, drawn) = sheet();
        let look = desk.look();
        let two = draw(&look, "M 10 20 h 8 M 10 200 h 100");
        let window = desk.app.window.clone();
        fake::when_sent(1, move || cover(&window, &drawn, place));
        assert_eq!(desk.run(&look, two), Err(Trouble::Unclear), "{place:?}");
        assert_eq!(desk.sent(), ["down 10 120", "drag 18 120", "up 18 120"]);
    }
}

#[test]
fn stop_ends_it_and_lets_go_of_the_button() {
    let (mut desk, _) = sheet();
    let look = desk.look();
    let line = draw(&look, "M 10 20 h 400 M 10 90 h 8");
    let target = desk.mac.find(&line, &look).unwrap();
    let signal = Signal::default();
    let stopped = signal.clone();
    fake::when_sent(2, move || stopped.stop());
    let done = desk.mac.act(approve(&line, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert_eq!(
        desk.sent(),
        ["down 10 120", "drag 18 120", "drag 26 120", "up 26 120"]
    );
}

#[test]
fn another_window_in_front_ends_it_and_lets_go_of_the_button() {
    let (mut desk, _) = sheet();
    let look = desk.look();
    let line = draw(&look, "M 10 20 h 400");
    let target = desk.mac.find(&line, &look).unwrap();
    fake::when_sent(1, || drop(fake::window("Buy this")));
    let done = desk.mac.act(approve(&line, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::Unclear));
    assert_eq!(desk.sent(), ["down 10 120", "drag 18 120", "up 18 120"]);
}

#[test]
fn one_draws_only_in_an_empty_area() {
    let (mut desk, _) = sheet();
    let look = desk.look();
    let lines = Drawing::read("M 1 1 h 8").unwrap();
    let over = Action::Draw(id(&look, "Pencil"), lines);
    let found = desk.mac.find(&over, &look);
    assert!(matches!(found, Err(Trouble::Failed(_))), "{found:?}");

    let wide = draw(&look, "M 10 20 h 600");
    let found = desk.mac.find(&wide, &look);
    let Err(Trouble::Failed(why)) = found else {
        panic!("{found:?}")
    };
    assert!(why.contains("600 by 400"), "{why}");
}

#[test]
fn what_stands_beside_the_area_is_judged_too() {
    let (mut desk, drawn) = Desk::new(
        "
AXGroup
  AXStaticText =Sign here
  AXImage
AXStaticText =Something else",
    );
    lay(&drawn[0], (0.0, 100.0), (600.0, 460.0));
    lay(&drawn[1], (0.0, 100.0), (100.0, 40.0));
    lay(&drawn[2], (0.0, 160.0), (600.0, 400.0));
    let look = desk.look();
    let line = draw(&look, "M 10 20 h 8");
    let target = desk.mac.find(&line, &look).unwrap();
    assert_eq!(target.around, ["Sign here"]);
}
