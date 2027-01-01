//! Pointing at something, and moving something with the mouse.

use super::*;
use crate::person::tests::{asked, pretend};
use openctrl_core::hands::PersonDid;
use openctrl_core::screen::NEEDS_POINTER;

const BOARD: &str = "
AXList Open
  AXGroup
    AXStaticText =Call Sam
AXList Finished
AXButton Delete";

/// A card at 50 50, a list to its right with its middle at 450 200, and a button below.
fn board() -> (Desk, Vec<Element>) {
    let (desk, drawn) = Desk::new(BOARD);
    lay_out(&drawn);
    (desk, drawn)
}

fn lay_out(drawn: &[Element]) {
    lay(&drawn[0], (0.0, 0.0), (200.0, 400.0));
    lay(&drawn[1], (20.0, 40.0), (60.0, 20.0));
    lay(&drawn[2], (20.0, 40.0), (60.0, 20.0));
    lay(&drawn[3], (350.0, 0.0), (200.0, 400.0));
    lay(&drawn[4], (0.0, 500.0), (100.0, 40.0));
}

fn lay(element: &Element, (x, y): (f64, f64), (width, height): (f64, f64)) {
    fake::set(element, "AXPosition", Value::Point(x, y));
    fake::set(element, "AXSize", Value::Size(width, height));
}

/// Something new that lies over the rest.
fn cover(window: &Element, drawn: &[Element], place: (f64, f64)) {
    let buy = fake::draw(window, "AXButton Buy");
    lay_out(drawn);
    lay(&buy[0], place, (40.0, 30.0));
}

/// The names of what nobody can see.
fn hidden(desk: &mut Desk) -> Vec<String> {
    let look = desk.look();
    hidden_since(desk, &look)
}

fn hidden_since(desk: &mut Desk, look: &Look) -> Vec<String> {
    let all: Vec<_> = look.controls.iter().map(|it| it.id).collect();
    let hidden = desk.mac.out_of_sight(look, &all);
    let is_hidden = |it: &&Control| hidden.contains(&it.id);
    let hidden = look.controls.iter().filter(is_hidden);
    hidden.map(|it| it.name.clone()).collect()
}

/// Draws this over the button "Delete" at 0 500, which is 100 wide and 40 high.
fn over_the_button(kind: &str, place: (f64, f64), size: (f64, f64)) -> (Desk, Vec<Element>) {
    let (desk, drawn) = board();
    let over = fake::draw(&desk.app.window, kind);
    lay_out(&drawn);
    lay(&over[0], place, size);
    (desk, drawn)
}

/// Browsers go on listing what a banner covers.
#[test]
fn what_a_banner_covers_is_out_of_sight() {
    assert_eq!(hidden(&mut board().0), [""; 0]);
    let (mut desk, _) = over_the_button("AXButton Accept", (0.0, 495.0), (120.0, 60.0));
    assert_eq!(hidden(&mut desk), ["Delete"]);
    // One can still see it beside something small, whether that lies in its middle or not.
    for place in [(30.0, 505.0), (0.0, 505.0)] {
        let (mut desk, _) = over_the_button("AXButton Accept", place, (40.0, 30.0));
        assert_eq!(hidden(&mut desk), [""; 0], "{place:?}");
    }
    // The ground of a page covers nothing, whatever the app says about it.
    let (mut desk, _) = over_the_button("AXScrollArea", (0.0, 495.0), (120.0, 60.0));
    assert_eq!(hidden(&mut desk), [""; 0]);
}

#[test]
fn what_belongs_to_a_control_does_not_cover_it() {
    // An icon in it.
    let (mut desk, drawn) = board();
    let icon = fake::draw(&drawn[4], "AXImage");
    lay_out(&drawn);
    lay(&icon[0], (0.0, 500.0), (100.0, 40.0));
    assert_eq!(hidden(&mut desk), [""; 0]);
    // The group around it, if the app only names that.
    let (mut desk, drawn) = board();
    let look = desk.look();
    lay(&drawn[2], (600.0, 600.0), (10.0, 10.0));
    lay(&drawn[1], (20.0, 40.0), (60.0, 20.0));
    assert_eq!(hidden_since(&mut desk, &look), [""; 0]);
}

/// A row can be wider than its window, and only the part in the window counts.
#[test]
fn what_is_covered_as_far_as_the_window_goes_is_out_of_sight() {
    let (mut desk, drawn) = over_the_button("AXButton Accept", (0.0, 495.0), (800.0, 60.0));
    lay(&drawn[4], (0.0, 500.0), (4000.0, 40.0));
    assert_eq!(hidden(&mut desk), ["Delete"]);
}

#[test]
fn an_entry_of_a_menu_counts_beside_its_window_but_not_beside_the_display() {
    let (mut desk, drawn) = board();
    let menu = fake::draw(
        &desk.app.window,
        "AXMenu\n  AXMenuItem Red\n  AXMenuItem Blue",
    );
    lay_out(&drawn);
    lay(&menu[0], (200.0, 550.0), (100.0, 600.0));
    lay(&menu[1], (200.0, 690.0), (100.0, 20.0));
    lay(&menu[2], (200.0, 900.0), (100.0, 20.0));
    let look = desk.look();
    let red = look.controls.iter().find(|it| it.name == "Red").unwrap();
    assert!(red.in_menu);
    assert_eq!(hidden_since(&mut desk, &look), ["Blue"]);
}

/// The numbers do not wait for an app that needs long.
#[test]
fn whoever_does_not_answer_in_time_counts_as_seen() {
    let (mut desk, _) = over_the_button("AXButton Accept", (0.0, 0.0), (900.0, 900.0));
    let look = desk.look();
    assert!(hidden_since(&mut desk, &look).len() > 2);
    fake::when_asked(&desk.app.window, "AXChildren", || {
        std::thread::sleep(Duration::from_millis(350));
    });
    // Only the first one was asked about.
    let hidden = hidden_since(&mut desk, &look);
    assert!(hidden.len() < 2, "{hidden:?}");
}

fn to_finished(look: &Look) -> Action {
    Action::Drag {
        from: id(look, "Call Sam"),
        to: id(look, "Finished"),
    }
}

/// Everything about the button and the last place.
fn ends(sent: &[String]) -> Vec<&str> {
    let is_end = |it: &&String| !it.starts_with("drag");
    sent.iter().filter(is_end).map(String::as_str).collect()
}

#[test]
fn a_card_is_moved_to_another_list_in_small_parts() {
    let (mut desk, _) = board();
    let look = desk.look();
    let action = to_finished(&look);
    let target = desk.mac.find(&action, &look).unwrap();
    // The rules judge where it goes as well.
    assert_eq!(target.control.as_ref().unwrap().name, "Call Sam");
    assert_eq!(target.drop.as_ref().unwrap().name, "Finished");
    assert_eq!(desk.run(&look, action), Ok(None));
    let sent = desk.sent();
    assert_eq!(ends(&sent), ["down 50 50", "up 450 200"]);
    assert!(sent.len() > 20, "{sent:?}");
    let places: Vec<(f32, f32)> = sent.iter().map(|it| place(it)).collect();
    let steps = places.windows(2).map(|it| (it[1].0 - it[0].0).abs());
    assert!(steps.fold(0.0, f32::max) <= 20.0, "{sent:?}");
}

fn place(sent: &str) -> (f32, f32) {
    let mut words = sent.split(' ').skip(1).map(|it| it.parse().unwrap());
    (words.next().unwrap(), words.next().unwrap())
}

#[test]
fn a_card_or_a_list_that_something_else_covers_is_left_alone() {
    // Over the card, and over the list.
    for over in [(40.0, 40.0), (440.0, 190.0)] {
        let (mut desk, drawn) = board();
        let look = desk.look();
        let action = to_finished(&look);
        let target = desk.mac.find(&action, &look).unwrap();
        cover(&desk.app.window, &drawn, over);
        let done = desk.mac.act(approve(&action, &target), &Signal::default());
        assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
        assert_eq!(desk.sent(), [""; 0]);
    }
}

#[test]
fn nothing_is_moved_to_a_list_that_is_another_one_by_now() {
    let (mut desk, drawn) = board();
    let look = desk.look();
    let action = to_finished(&look);
    let target = desk.mac.find(&action, &look).unwrap();
    fake::set(&drawn[3], "AXTitle", fake::text("Delete for ever"));
    let done = desk.mac.act(approve(&action, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::Gone));
    assert_eq!(desk.mac.find(&action, &look), Err(Trouble::Gone));
    assert_eq!(desk.sent(), [""; 0]);
}

/// Then it lies where it was, and not in some list on the way.
#[test]
fn stop_brings_it_back_and_lets_go_of_the_button() {
    let (mut desk, _) = board();
    let look = desk.look();
    let action = to_finished(&look);
    let target = desk.mac.find(&action, &look).unwrap();
    let signal = Signal::default();
    let person = signal.clone();
    fake::when_sent(5, move || person.stop());
    let done = desk.mac.act(approve(&action, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    let sent = desk.sent();
    assert_eq!(ends(&sent), ["down 50 50", "up 50 50"]);
    // The five, and the one that brings it back.
    assert_eq!(sent.len(), 2 + 6, "{sent:?}");
}

#[test]
fn another_window_in_front_ends_it_where_it_began() {
    let (mut desk, _) = board();
    let look = desk.look();
    let action = to_finished(&look);
    let target = desk.mac.find(&action, &look).unwrap();
    fake::when_sent(3, || drop(fake::window("Buy this")));
    let done = desk.mac.act(approve(&action, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::Unclear));
    let sent = desk.sent();
    assert_eq!(ends(&sent), ["down 50 50", "up 50 50"]);
    assert_eq!(sent.len(), 2 + 4, "{sent:?}");
}

/// The system takes over then, and it knows only the pointer of the person. It would let go wherever that is.
#[test]
fn what_the_system_drags_itself_is_given_up_at_once() {
    let (mut desk, _) = board();
    let look = desk.look();
    let action = to_finished(&look);
    let target = desk.mac.find(&action, &look).unwrap();
    fake::when_sent(2, fake::begins_to_drag);
    let done = desk.mac.act(approve(&action, &target), &Signal::default());
    let Err(Trouble::Failed(why)) = done else {
        panic!("{done:?}")
    };
    assert!(why.contains("pointer"), "{why}");
    // Escape before the button, or it would be let go somewhere.
    let sent = desk.sent();
    assert_eq!(sent[3..], ["key 53", "drag 50 50", "up 50 50"]);
}

#[test]
fn whoever_drags_a_file_hears_how_else_it_moves() {
    for (app, has_a_way) in [("com.example.things", false), (files::FILE_MANAGER, true)] {
        let (mut desk, _) = board();
        desk.app.is_app(app);
        let look = desk.look();
        let action = to_finished(&look);
        let target = desk.mac.find(&action, &look).unwrap();
        fake::when_sent(2, fake::begins_to_drag);
        let done = desk.mac.act(approve(&action, &target), &Signal::default());
        let Err(Trouble::Failed(why)) = done else {
            panic!("{done:?}")
        };
        assert_eq!(why.contains("main+alt+v"), has_a_way, "{why}");
        // By this the person gets other words than an AI.
        assert!(why.starts_with(NEEDS_POINTER), "{why}");
    }
}

/// Each frame of a page can belong to somebody else.
#[test]
fn the_page_that_something_is_dropped_on_is_judged_as_well() {
    let (mut desk, drawn) = Desk::new(
        "
AXWebArea
  AXImage Photo
  AXWebArea
    AXGroup Album",
    );
    for (page, address) in [(0, "https://example.com/"), (2, "https://bank.example/")] {
        fake::set(&drawn[page], "AXURL", fake::text(address));
    }
    lay(&drawn[0], (0.0, 0.0), (600.0, 600.0));
    lay(&drawn[1], (20.0, 40.0), (60.0, 20.0));
    lay(&drawn[2], (300.0, 0.0), (200.0, 400.0));
    lay(&drawn[3], (300.0, 0.0), (200.0, 400.0));
    let look = desk.look();
    let action = Action::Drag {
        from: id(&look, "Photo"),
        to: id(&look, "Album"),
    };
    let target = desk.mac.find(&action, &look).unwrap();
    assert_eq!(target.inner_pages, [Ok("https://bank.example/".into())]);
}

/// Down and up at one place is a click, and nobody has judged that.
#[test]
fn moving_something_onto_itself_is_no_click() {
    let (mut desk, _) = board();
    let look = desk.look();
    let delete = id(&look, "Delete");
    let action = Action::Drag {
        from: delete,
        to: delete,
    };
    let done = desk.run(&look, action);
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    assert_eq!(desk.sent(), [""; 0]);
}

#[test]
fn a_control_that_is_switched_off_is_not_moved() {
    let (mut desk, drawn) = board();
    fake::set(&drawn[2], "AXEnabled", Value::Flag(false));
    let look = desk.look();
    let done = desk.run(&look, to_finished(&look));
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    assert_eq!(desk.sent(), [""; 0]);
}

#[test]
fn the_pointer_rests_in_the_middle_of_what_can_be_seen() {
    let (mut desk, drawn) = board();
    // Half of it is out of the window.
    lay(&drawn[4], (860.0, 500.0), (80.0, 40.0));
    let look = desk.look();
    let point = Action::Hover(id(&look, "Delete"));
    assert_eq!(desk.run(&look, point), Ok(None));
    // Nothing is pressed.
    assert_eq!(desk.sent(), ["move 880 520"]);
}

/// The person would pull it away again at once.
#[test]
fn the_pointer_goes_there_only_when_the_hand_of_the_person_rests() {
    let (mut desk, _drawn) = board();
    let look = desk.look();
    let moved = Instant::now();
    let _hand = pretend(PersonDid {
        moved: Some(moved),
        ..PersonDid::default()
    });
    let point = Action::Hover(id(&look, "Delete"));
    assert_eq!(desk.run(&look, point), Ok(None));
    assert!(moved.elapsed() >= Duration::from_millis(300));
    assert_eq!(desk.sent(), ["move 50 520"]);
}

/// They go to one app and one window and carry their own place. So nobody even has to ask what the hand does.
#[test]
fn presses_and_scrolls_do_not_wait_for_the_mouse_of_the_person() {
    let (mut desk, _drawn) = board();
    let look = desk.look();
    let _hand = pretend(PersonDid {
        moved: Some(Instant::now()),
        ..PersonDid::default()
    });
    asked();
    let signal = Signal::default();
    for action in [
        Action::DoubleClick(id(&look, "Delete")),
        Action::RightClick(id(&look, "Delete")),
        Action::Scroll {
            control: Some(id(&look, "Open")),
            direction: openctrl_core::action::Direction::Down,
            pages: 1.0,
        },
    ] {
        let target = desk.mac.find(&action, &look).unwrap();
        assert_eq!(desk.mac.act(approve(&action, &target), &signal), Ok(None));
        let sent = desk.sent();
        assert!(!sent.is_empty(), "{action:?}");
        assert!(!sent.iter().any(|it| it.starts_with("move")), "{sent:?}");
        assert_eq!(asked(), 0, "{action:?}");
    }
}

/// Over the same page, the movements of both would come in turn, and a page takes one without a button for the end of the way.
#[test]
fn a_drag_begins_only_when_the_hand_of_the_person_rests() {
    let (mut desk, _drawn) = board();
    let look = desk.look();
    let moved = Instant::now();
    let _hand = pretend(PersonDid {
        moved: Some(moved),
        ..PersonDid::default()
    });
    assert_eq!(desk.run(&look, to_finished(&look)), Ok(None));
    assert!(moved.elapsed() >= Duration::from_millis(300));
    assert!(ends(&desk.sent()).len() >= 2);
}

#[test]
fn the_pointer_does_not_go_to_something_else_that_lies_there() {
    let (mut desk, drawn) = board();
    let look = desk.look();
    let point = Action::Hover(id(&look, "Delete"));
    let target = desk.mac.find(&point, &look).unwrap();
    cover(&desk.app.window, &drawn, (40.0, 510.0));
    let done = desk.mac.act(approve(&point, &target), &Signal::default());
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");

    let target = desk.mac.find(&Action::Hover(id(&look, "Finished")), &look);
    let signal = Signal::default();
    signal.stop();
    let point = Action::Hover(id(&look, "Finished"));
    let done = desk.mac.act(approve(&point, &target.unwrap()), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert_eq!(desk.sent(), [""; 0]);
}

/// Nobody has judged the button, and the person has not named it.
#[test]
fn a_click_on_a_card_does_not_press_a_button_in_its_middle() {
    let card = |inside: &str| {
        let (desk, drawn) = Desk::new(&format!("AXGroup Kim\n  {inside}"));
        lay(&drawn[0], (0.0, 0.0), (300.0, 90.0));
        lay(&drawn[1], (130.0, 30.0), (40.0, 30.0));
        (desk, drawn)
    };
    for (inside, sent) in [
        ("AXButton Delete", ["down 50 45", "up 50 45"]),
        ("AXLink Profile", ["down 50 45", "up 50 45"]),
        ("AXButton", ["down 50 45", "up 50 45"]),
        // The card and its link are the same thing.
        ("AXLink Kim", ["down 150 45", "up 150 45"]),
        // Names of files can be changed where they stand, and nothing happens by a click there.
        ("AXTextField Name=Kim", ["down 150 45", "up 150 45"]),
        ("AXStaticText =Kim", ["down 150 45", "up 150 45"]),
    ] {
        let (mut desk, _drawn) = card(inside);
        let look = desk.look();
        let is_card = |it: &&Control| it.role == Role::Group && it.name == "Kim";
        let kim = look.controls.iter().find(is_card).expect("the card");
        let press = Action::Press(kim.id);
        assert_eq!(desk.run(&look, press), Ok(None), "{inside}");
        assert_eq!(desk.sent(), sent, "{inside}");
    }
    // The button is all that can be clicked there.
    let (mut desk, drawn) = card("AXButton Delete");
    lay(&drawn[1], (0.0, 0.0), (300.0, 90.0));
    let look = desk.look();
    let kim = id(&look, "Kim");
    for action in [
        Action::Press(kim),
        Action::DoubleClick(kim),
        Action::RightClick(kim),
    ] {
        let Err(Trouble::Failed(why)) = desk.run(&look, action.clone()) else {
            panic!("{action:?}")
        };
        assert!(why.contains("\u{201c}Delete\u{201d} lies on it"), "{why}");
    }
    assert_eq!(desk.sent(), [""; 0]);
    // Pointing at it does nothing by itself, and a list takes a card also where another one lies.
    assert_eq!(desk.run(&look, Action::Hover(kim)), Ok(None));
    assert_eq!(desk.sent(), ["move 150 45"]);
}

/// Many pages begin to move a moment after the wheel. Whoever looks before that sees the old lines and scrolls again.
#[test]
fn after_scrolling_openctrl_waits_until_the_page_moves() {
    let (mut desk, drawn) = board();
    // Under the pointer.
    lay(&drawn[2], (20.0, 180.0), (160.0, 40.0));
    let look = desk.look();
    let down = Action::Scroll {
        control: Some(id(&look, "Open")),
        direction: openctrl_core::action::Direction::Down,
        pages: 0.5,
    };
    let moment = Duration::from_millis(250);
    fake::set_after(moment, &drawn[2], "AXPosition", Value::Point(20.0, -20.0));
    assert_eq!(desk.run(&look, down.clone()), Ok(None));
    assert_eq!(super::super::act::place_of(&drawn[2]).y, -20.0);
    // At the end of the page nothing moves any more.
    let start = Instant::now();
    assert_eq!(desk.run(&look, down), Ok(None));
    assert!(start.elapsed() < Duration::from_secs(2));
}
