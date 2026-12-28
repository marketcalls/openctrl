//! The windows of all apps, and putting one of them somewhere else.

use super::*;
use openctrl_core::action::Position;

const NOTES: u32 = fake::APP + 1_000_000;
const PLACE: Place = Place {
    x: 100.0,
    y: 100.0,
    width: 600.0,
    height: 500.0,
};

fn at(x: f32, y: f32) -> Place {
    Place { x, y, ..PLACE }
}

/// One of this app at this place. The first one of an app is the one in front of its others.
fn window(pid: u32, title: &str, place: Place) -> Element {
    let window = fake::window_behind(pid, title);
    move_to(&window, place);
    let app = Element::app(pid);
    let mut windows = app.many("AXWindows");
    windows.push(window.clone());
    fake::set(&app, "AXWindows", Value::Many(windows));
    window
}

fn move_to(window: &Element, place: Place) {
    let (x, y) = (place.x.into(), place.y.into());
    let size = Value::Size(place.width.into(), place.height.into());
    fake::set(window, "AXPosition", Value::Point(x, y));
    fake::set(window, "AXSize", size);
}

fn others(desk: &mut Desk) -> Vec<String> {
    let others = desk.look().others;
    others.into_iter().map(|it| it.title).collect()
}

/// The app in front with the window A, and Notes behind it.
fn screen() -> Desk {
    let (mut desk, _) = Desk::new("");
    desk.mac.only = None;
    desk.app.is_app("com.example.things");
    fake::other_app(NOTES, "Notes");
    let front = window(fake::APP, "A", PLACE);
    let app = desk.app.app.clone();
    fake::set(&app, "AXFocusedWindow", Value::One(front));
    desk
}

#[test]
fn the_window_behind_the_front_one_comes_first_whatever_its_app_is() {
    let mut desk = screen();
    window(fake::APP, "B", at(300.0, 200.0));
    window(NOTES, "N", at(200.0, 150.0));
    fake::lists(&[
        (fake::APP, PLACE),
        (NOTES, at(200.0, 150.0)),
        (fake::APP, at(300.0, 200.0)),
    ]);
    assert_eq!(others(&mut desk), ["N", "B"]);
}

/// Two that fill the screen can only be told apart by the order in which their app names them.
#[test]
fn windows_at_the_same_place_keep_the_order_of_their_app() {
    let mut desk = screen();
    window(fake::APP, "B", PLACE);
    window(NOTES, "N", PLACE);
    window(NOTES, "M", PLACE);
    fake::lists(&[
        (fake::APP, PLACE),
        (NOTES, PLACE),
        (fake::APP, PLACE),
        (NOTES, PLACE),
    ]);
    assert_eq!(others(&mut desk), ["N", "B", "M"]);
}

/// The app and the system do not always agree about the edge of a window.
#[test]
fn a_window_with_an_unknown_place_is_not_lost() {
    let mut desk = screen();
    window(NOTES, "N", at(200.0, 150.0));
    let away = window(NOTES, "Away", at(0.0, 0.0));
    fake::set(&away, "AXMinimized", Value::Flag(true));
    window(NOTES, "Elsewhere", at(900.0, 900.0));
    fake::lists(&[(fake::APP, PLACE), (NOTES, at(190.0, 140.0))]);
    assert_eq!(others(&mut desk), ["N", "Elsewhere"]);
}

/// The front window with this size, put on the right half. The display is 1000 wide and begins at 0 30.
fn put_right(narrowest: f64, slow: Duration) -> Place {
    let (mut desk, _) = Desk::new("");
    move_to(&desk.app.window, PLACE);
    let look = desk.look();
    fake::moves_slowly(slow);
    fake::stays_as_wide_as(narrowest);
    let window = look.window.unwrap().id;
    let look = desk.look();
    let right = Action::Arrange(window, Position::Right);
    assert_eq!(desk.run(&look, right), Ok(None), "{narrowest} {slow:?}");
    let window = desk.app.window.clone();
    // Whatever is still on its way.
    thread::sleep(slow * 2);
    read::place(window.get("AXPosition").ok(), window.get("AXSize").ok())
}

#[test]
fn a_window_that_glides_to_its_place_is_waited_for() {
    let half = Place {
        x: 500.0,
        y: 30.0,
        width: 500.0,
        height: 700.0,
    };
    for slow in [0, 200] {
        assert_eq!(put_right(0.0, Duration::from_millis(slow)), half, "{slow}");
    }
}

#[test]
fn a_wide_window_reaches_over_the_middle_and_not_over_the_edge() {
    for slow in [0, 200] {
        let place = put_right(560.0, Duration::from_millis(slow));
        assert_eq!((place.x, place.width), (440.0, 560.0), "{slow}");
    }
}

// While a window of openctrl itself is in front

/// The settings of openctrl over the app, and Notes behind both.
fn under_settings() -> (Desk, Vec<Element>) {
    let (mut desk, drawn) = Desk::new("AXTextArea Message=\nAXButton Send");
    desk.mac.only = None;
    desk.app.is_app("com.example.things");
    fake::other_app(NOTES, "Notes");
    let us = fake::other_app(std::process::id(), "openctrl");
    fake::set(&desk.app.app, "AXFrontmost", Value::Flag(false));
    let whole = Element::whole_system();
    fake::set(&whole, "AXFocusedApplication", Value::One(us));
    let all = Place {
        x: 0.0,
        y: 0.0,
        width: 900.0,
        height: 900.0,
    };
    fake::lists(&[(std::process::id(), PLACE), (fake::APP, all), (NOTES, all)]);
    (desk, drawn)
}

#[test]
fn behind_the_settings_of_openctrl_the_next_app_counts_as_the_one_in_front() {
    let (mut desk, _) = under_settings();
    assert_eq!(system::front_pid(), Some(fake::APP));
    let look = desk.look();
    assert_eq!(look.front.pid, fake::APP);
    id(&look, "Send");
}

#[test]
fn the_app_comes_to_the_front_before_anything_is_sent_to_it() {
    let (mut desk, drawn) = under_settings();
    let look = desk.look();
    assert_eq!(desk.sent(), [""; 0]);
    let send = Action::Press(id(&look, "Send"));
    let target = desk.mac.find(&send, &look).unwrap();
    // To look for it changes nothing.
    assert_eq!(desk.sent(), [""; 0]);
    let app = desk.app.app.clone();
    let done = desk.mac.act(approve(&send, &target), &Signal::default());
    assert_eq!(done, Ok(None));
    assert_eq!(app.flag("AXFrontmost"), Some(true));
    let last = desk.app.done().pop().unwrap();
    assert_eq!(last, ("AXPress".into(), drawn[1].clone()));

    let (mut desk, _) = under_settings();
    let look = desk.look();
    let send = Action::Press(id(&look, "Send"));
    let target = desk.mac.find(&send, &look).unwrap();
    let signal = Signal::default();
    signal.stop();
    let done = desk.mac.act(approve(&send, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert_eq!(desk.sent(), [""; 0]);
}

#[test]
fn without_openctrl_in_front_no_app_is_taken_for_the_front_one() {
    let (_desk, _) = under_settings();
    let notes = Element::app(NOTES);
    let whole = Element::whole_system();
    fake::set(&whole, "AXFocusedApplication", Value::One(notes));
    assert_eq!(system::front_pid(), Some(NOTES));
    fake::answer(&whole, "AXFocusedApplication", Err(Failed::NoAnswer));
    assert_eq!(system::front_pid(), None);
}

/// Such as the window to open a file, which another process shows. It has the keyboard without ever being the front app.
#[test]
fn an_app_that_only_has_the_keyboard_is_left_as_it_is() {
    let (mut desk, _) = Desk::new("");
    desk.mac.only = None;
    fake::set(&desk.app.app, "AXFrontmost", Value::Flag(false));
    let helper = fake::other_app(NOTES, "Helper");
    let panel = window(NOTES, "Open", PLACE);
    fake::draw(&panel, "AXButton Cancel");
    fake::set(&helper, "AXFocusedWindow", Value::One(panel));
    let whole = Element::whole_system();
    fake::set(&whole, "AXFocusedApplication", Value::One(helper.clone()));
    let look = desk.look();
    let cancel = Action::Press(id(&look, "Cancel"));
    assert_eq!(desk.run(&look, cancel), Ok(None));
    assert_eq!(desk.sent(), ["AXPress"]);
}
