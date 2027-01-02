//! The windows of all apps, and putting one of them somewhere else.

use super::*;
use openctrl_core::action::{Direction, Position};
use openctrl_core::screen::WindowId;

pub const NOTES: u32 = fake::APP + 1_000_000;
const OTHER_DEVICE: u32 = fake::APP + 1_000_001;
pub const OTHER: u32 = fake::APP + 2_000_000;
pub const PLACE: Place = Place {
    x: 100.0,
    y: 100.0,
    width: 600.0,
    height: 500.0,
};

pub fn at(x: f32, y: f32) -> Place {
    Place { x, y, ..PLACE }
}

/// One of this app at this place. The first one of an app is the one in front of its others.
pub fn window(pid: u32, title: &str, place: Place) -> Element {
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
pub fn screen() -> Desk {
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

/// Each of them can take a while to answer, and "scroll down" is only about the one in front.
#[test]
fn whoever_needs_only_the_front_window_does_not_wait_for_other_apps() {
    let mut desk = screen();
    window(NOTES, "N", at(200.0, 150.0));
    fake::lists(&[(fake::APP, PLACE), (NOTES, at(200.0, 150.0))]);
    let front = desk.mac.look_at_front(false).unwrap();
    assert!(front.others.is_empty());
    let all = desk.look();
    assert_eq!(all.others.len(), 1);
    assert_eq!(front.window, all.window);
    assert_eq!(front.controls, all.controls);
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
    put_away(&window(NOTES, "Away", at(0.0, 0.0)));
    window(NOTES, "Elsewhere", at(900.0, 900.0));
    fake::lists(&[(fake::APP, PLACE), (NOTES, at(190.0, 140.0))]);
    assert_eq!(others(&mut desk), ["N", "Elsewhere", "Away"]);
}

fn put_away(window: &Element) {
    fake::set(window, "AXMinimized", Value::Flag(true));
}

/// Whoever minimized a window by voice brings it back by voice.
#[test]
fn a_minimized_window_comes_last_and_can_come_back() {
    let mut desk = screen();
    // The only window of its app. Then the system lists none of that app.
    fake::other_app(OTHER, "Letters");
    put_away(&window(OTHER, "Letter", PLACE));
    put_away(&window(fake::APP, "B", PLACE));
    window(NOTES, "N", at(200.0, 150.0));
    fake::other_app(OTHER + 1, "Hidden");
    window(OTHER + 1, "Nobody sees it", PLACE);
    fake::lists(&[(fake::APP, PLACE), (NOTES, at(200.0, 150.0))]);
    let look = desk.look();
    let told = look
        .others
        .iter()
        .map(|it| (it.title.as_str(), it.minimized));
    let told: Vec<_> = told.collect();
    assert_eq!(told, [("N", false), ("B", true), ("Letter", true)]);
    let b = look.others[1].id;
    let front = desk.app.app.clone();
    let element = desk.mac.windows.element(b).unwrap().clone();
    let back = Action::FocusWindow(b);
    let target = desk.mac.find(&back, &look).unwrap();
    fake::set(&front, "AXFocusedWindow", Value::One(element.clone()));
    let done = desk.mac.act(approve(&back, &target), &Signal::default());
    assert_eq!(done, Ok(None));
    assert_eq!(element.flag("AXMinimized"), Some(false));
}

/// The file manager names it among its windows. "Side by side" would move it.
#[test]
fn the_desktop_is_no_window() {
    let mut desk = screen();
    desk.app.is_app(files::FILE_MANAGER);
    let app = desk.app.app.clone();
    let desktop = fake::draw(&app, "AXScrollArea Desktop").remove(0);
    let windows = app.many("AXWindows").into_iter().chain([desktop]);
    fake::set(&app, "AXWindows", Value::Many(windows.collect()));
    assert_eq!(others(&mut desk), [""; 0]);
}

/// Such as "Do you want to save?". The focus goes to the question, and the window that was asked for is in front all the same.
#[test]
fn a_window_with_a_question_on_it_can_come_to_the_front() {
    let mut desk = screen();
    let behind = window(fake::APP, "Letter", PLACE);
    let look = desk.look();
    let letter = Action::FocusWindow(look.others[0].id);
    let app = desk.app.app.clone();
    let drawn = fake::draw(&behind, "AXSheet\n  AXButton Save\n  AXButton Cancel");
    fake::set(&app, "AXFocusedWindow", Value::One(drawn[0].clone()));
    let start = Instant::now();
    assert_eq!(desk.run(&look, letter.clone()), Ok(None));
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(desk.look().window.unwrap().dialog);
    // A question on another window is something else in front.
    let other = window(fake::APP, "Other", PLACE);
    let drawn = fake::draw(&other, "AXSheet\n  AXButton Save");
    fake::set(&app, "AXFocusedWindow", Value::One(drawn[0].clone()));
    let lost = Err(Trouble::LostFocus("Things".into()));
    assert_eq!(desk.run(&look, letter), lost);
}

/// The front window with this size, put on the right half. The display is 1000 wide and begins at 0 30.
fn put_right(narrowest: f64, slow: Duration) -> Place {
    put(|_| Position::Right, narrowest, slow)
}

fn put(position: impl Fn(WindowId) -> Position, narrowest: f64, slow: Duration) -> Place {
    let (mut desk, _) = Desk::new("");
    move_to(&desk.app.window, PLACE);
    let look = desk.look();
    fake::moves_slowly(slow);
    fake::stays_as_wide_as(narrowest);
    let window = look.window.unwrap().id;
    let look = desk.look();
    let right = Action::Arrange(window, position(window));
    assert_eq!(desk.run(&look, right), Ok(None), "{narrowest} {slow:?}");
    let window = desk.app.window.clone();
    // Whatever is still on its way.
    thread::sleep(slow * 2);
    read::place(window.get("AXPosition").ok(), window.get("AXSize").ok())
}

/// A Mac calls every minimized window a dialog, whatever it was before. Nothing in it waits for an answer.
#[test]
fn a_minimized_window_is_no_dialog() {
    let mut desk = screen();
    let away = window(NOTES, "Away", at(200.0, 150.0));
    put_away(&away);
    fake::set(&away, "AXSubrole", fake::text("AXDialog"));
    fake::lists(&[(fake::APP, PLACE)]);
    let others = desk.look().others;
    assert_eq!(others.len(), 1);
    assert!(others[0].minimized && !others[0].dialog, "{others:?}");
}

/// It has no window on the screen then, so it came after all others, and there is only a moment for all of them.
#[test]
fn an_app_in_front_with_nothing_but_minimized_windows_tells_of_them_first() {
    let mut desk = screen();
    let front = desk.app.app.one("AXFocusedWindow").unwrap();
    put_away(&front);
    fake::answer(&desk.app.app, "AXFocusedWindow", Err(ax::Failed::Unknown));
    window(NOTES, "N", at(200.0, 150.0));
    fake::lists(&[(NOTES, at(200.0, 150.0))]);
    fake::when_asked(&Element::app(NOTES), "AXWindows", || {
        thread::sleep(Duration::from_millis(300))
    });
    let look = desk.look();
    assert_eq!(look.window, None);
    let titles = look.others.iter().map(|it| it.title.as_str());
    assert_eq!(titles.collect::<Vec<_>>(), ["N", "A"]);
}

#[test]
fn a_minimized_window_that_goes_to_one_half_is_shown_there() {
    let mut desk = screen();
    let away = window(fake::APP, "B", PLACE);
    put_away(&away);
    let look = desk.look();
    let right = Action::Arrange(look.others[0].id, Position::Right);
    assert_eq!(desk.run(&look, right), Ok(None));
    assert_eq!(away.flag("AXMinimized"), Some(false));
}

/// The place of the front window after this.
fn arranged(desk: &mut Desk, position: Position) -> (Result<Option<String>, Trouble>, Place) {
    let look = desk.look();
    let window = look.window.as_ref().unwrap().id;
    let done = desk.run(&look, Action::Arrange(window, position));
    let window = &desk.app.window;
    let place = read::place(window.get("AXPosition").ok(), window.get("AXSize").ok());
    (done, place)
}

#[test]
fn a_window_goes_into_full_screen_and_out_of_it_and_only_if_it_is_not_there_yet() {
    let (mut desk, _) = Desk::new("");
    let window = desk.app.window.clone();
    let done = arranged(&mut desk, Position::FullScreen).0;
    assert!(
        matches!(done, Err(Trouble::Failed(_))),
        "it cannot: {done:?}"
    );
    assert!(desk.sent().is_empty());

    fake::set(&window, "AXFullScreen", Value::Flag(false));
    assert_eq!(arranged(&mut desk, Position::NoFullScreen).0, Ok(None));
    assert!(desk.sent().is_empty());
    for _ in 0..2 {
        assert_eq!(arranged(&mut desk, Position::FullScreen).0, Ok(None));
        assert_eq!(window.flag("AXFullScreen"), Some(true));
    }
    assert_eq!(desk.sent(), ["set AXFullScreen"]);

    // Nothing else works there, and the person hears what to say.
    for position in [Position::Left, Position::NextDisplay, Position::Minimized] {
        let Err(Trouble::Failed(why)) = arranged(&mut desk, position).0 else {
            panic!("{position:?}")
        };
        assert!(why.contains("\u{201c}leave full screen\u{201d}"), "{why}");
    }
    assert_eq!(arranged(&mut desk, Position::NoFullScreen).0, Ok(None));
    assert_eq!(window.flag("AXFullScreen"), Some(false));
}

/// Otherwise "leave full screen and put it on the left" would end with a window of any size.
#[test]
fn a_window_that_leaves_full_screen_is_waited_for_until_it_stands_still() {
    let (mut desk, _) = Desk::new("");
    let window = desk.app.window.clone();
    move_to(&window, PLACE);
    fake::set(&window, "AXFullScreen", Value::Flag(true));
    for step in 1..=5_u32 {
        let size = Value::Size(900.0 - 60.0 * f64::from(step), 600.0);
        fake::set_after(Duration::from_millis(100) * step, &window, "AXSize", size);
    }
    let (done, place) = arranged(&mut desk, Position::NoFullScreen);
    assert_eq!((done, place.width), (Ok(None), 600.0));
}

#[test]
fn a_window_goes_to_the_other_display_and_back() {
    let half = Place {
        x: 0.0,
        y: 30.0,
        width: 500.0,
        height: 700.0,
    };
    let (mut desk, _) = Desk::new("");
    move_to(&desk.app.window, half);
    let (done, place) = arranged(&mut desk, Position::NextDisplay);
    let alone = Trouble::Failed("There is no other display.".into());
    assert_eq!((done, place), (Err(alone), half));
    // Above the first one, and as wide.
    fake::has_a_second_display(Place {
        x: 0.0,
        y: -1400.0,
        width: 1000.0,
        height: 1400.0,
    });
    for slow in [0, 200] {
        fake::moves_slowly(Duration::from_millis(slow));
        let there = Place {
            y: -1400.0,
            height: 1400.0,
            ..half
        };
        assert_eq!(
            arranged(&mut desk, Position::NextDisplay),
            (Ok(None), there)
        );
        assert_eq!(arranged(&mut desk, Position::NextDisplay), (Ok(None), half));
    }
}

/// Each on the display that it is on would be as far from each other as possible.
#[test]
fn two_windows_side_by_side_share_the_display_of_the_first_one() {
    let mut desk = screen();
    fake::has_a_second_display(Place {
        x: 1000.0,
        y: -200.0,
        width: 2000.0,
        height: 1400.0,
    });
    let other = window(NOTES, "N", at(1500.0, 100.0));
    fake::lists(&[(fake::APP, PLACE), (NOTES, at(1500.0, 100.0))]);
    let look = desk.look();
    assert_eq!(look.others[0].away, Some(Direction::Right));
    let first = look.window.as_ref().unwrap().id;
    let beside = Action::Arrange(look.others[0].id, Position::RightOf(first));
    assert_eq!(desk.run(&look, beside.clone()), Ok(None));
    let place = read::place(other.get("AXPosition").ok(), other.get("AXSize").ok());
    let right = Place {
        x: 500.0,
        y: 30.0,
        width: 500.0,
        height: 700.0,
    };
    assert_eq!(place, right);
    assert_eq!(desk.look().others[0].away, None);
    // On a display below, on the same side already, and it cannot be moved.
    fake::has_a_second_display(Place {
        x: 0.0,
        y: 730.0,
        width: 1000.0,
        height: 700.0,
    });
    move_to(&other, Place { y: 730.0, ..right });
    fake::moves_slowly(Duration::from_secs(60));
    let look = desk.look();
    assert_eq!(look.others[0].away, Some(Direction::Down));
    let done = desk.run(&look, beside);
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    // The first one was closed meanwhile.
    let gone = Position::RightOf(WindowId(4711));
    let beside = Action::Arrange(look.others[0].id, gone);
    assert_eq!(desk.run(&look, beside), Err(Trouble::Gone));
}

/// The same app can run twice, and then its name says nothing.
#[test]
fn a_picture_of_this_window_is_of_the_app_that_shows_it() {
    let mut desk = screen();
    fake::other_app(OTHER, "Notes");
    window(NOTES, "N", at(200.0, 150.0));
    window(OTHER, "O", at(300.0, 200.0));
    fake::lists(&[
        (fake::APP, PLACE),
        (NOTES, at(200.0, 150.0)),
        (OTHER, at(300.0, 200.0)),
    ]);
    let look = desk.look();
    assert_eq!(look.others.len(), 2);
    let picture = |window| Action::Photograph("Notes".into(), window);
    for window in &look.others {
        let target = desk.mac.find(&picture(Some(window.id)), &look);
        assert_eq!(target.map(|it| it.app.pid), Ok(window.app.pid));
    }
    let any = desk.mac.find(&picture(None), &look);
    assert_eq!(any, Err(Trouble::Several));
    let gone = desk.mac.find(&picture(Some(WindowId(4711))), &look);
    assert_eq!(gone, Err(Trouble::Gone));
}

/// A question hangs on it, and "put this window on the left" means both.
#[test]
fn a_window_goes_somewhere_with_the_question_on_it() {
    let mut desk = screen();
    let letter = window(fake::APP, "Letter", PLACE);
    let app = desk.app.app.clone();
    let sheet = fake::draw(&letter, "AXSheet\n  AXButton Save").remove(0);
    fake::set(&sheet, "AXParent", Value::One(letter.clone()));
    fake::set(&app, "AXFocusedWindow", Value::One(sheet));
    let look = desk.look();
    let question = look.window.as_ref().unwrap();
    assert!(question.dialog);
    let left = Action::Arrange(question.id, Position::Left);
    assert_eq!(desk.run(&look, left), Ok(None));
    let place = read::place(letter.get("AXPosition").ok(), letter.get("AXSize").ok());
    assert_eq!((place.x, place.width), (0.0, 500.0));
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
        let place = put(Position::RightOf, 560.0, Duration::from_millis(slow));
        assert_eq!((place.x, place.width), (440.0, 560.0), "beside {slow}");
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

/// The pointer has gone over to a tablet or another computer, and the keyboard with it. Whoever speaks to this Mac means what
/// it shows.
#[test]
fn while_another_device_has_the_keyboard_the_app_that_can_be_seen_counts() {
    let (mut desk, drawn) = under_settings();
    let everything = Place {
        x: 0.0,
        y: 0.0,
        width: 900.0,
        height: 900.0,
    };
    fake::lists(&[(fake::APP, everything), (NOTES, everything)]);
    let passes_on = fake::other_app(OTHER_DEVICE, "Helper");
    fake::is_called(OTHER_DEVICE, "com.apple.universalcontrol");
    let whole = Element::whole_system();
    fake::set(&whole, "AXFocusedApplication", Value::One(passes_on));
    assert_eq!(system::front_pid(), Some(fake::APP));
    let look = desk.look();
    assert_eq!(look.front.pid, fake::APP);
    let send = Action::Press(id(&look, "Send"));
    let target = desk.mac.find(&send, &look).unwrap();
    let app = desk.app.app.clone();
    let done = desk.mac.act(approve(&send, &target), &Signal::default());
    assert_eq!(done, Ok(None));
    assert_eq!(app.flag("AXFrontmost"), Some(true));
    let last = desk.app.done().pop().unwrap();
    assert_eq!(last, ("AXPress".into(), drawn[1].clone()));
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

/// Notes takes its time, and the browser behind it is not asked any more. Or it is asked and says nothing. Somebody may have hidden
/// the page in it, so whoever takes a picture has to know.
#[test]
fn a_browser_that_could_not_say_what_is_in_it_is_named() {
    const BROWSER: u32 = OTHER;
    type Breaks = fn(&Element, &Element);
    let too_late: Breaks = |_, _| {
        let notes = Element::app(NOTES);
        fake::when_asked(&notes, "AXWindows", || {
            thread::sleep(Duration::from_millis(300))
        });
    };
    let says_nothing: Breaks = |app, _| fake::answer(app, "AXWindows", Err(ax::Failed::NoAnswer));
    let without_a_place: Breaks =
        |_, window| fake::answer(window, "AXPosition", Err(ax::Failed::NoAnswer));
    let without_a_role: Breaks =
        |_, window| fake::answer(window, "AXRole", Err(ax::Failed::NoAnswer));
    for breaks in [
        None,
        Some(too_late),
        Some(says_nothing),
        Some(without_a_place),
        Some(without_a_role),
    ] {
        let mut desk = screen();
        window(NOTES, "N", at(200.0, 150.0));
        let app = fake::other_app(BROWSER, "Browser");
        fake::runs_as_browser(BROWSER);
        let page = window(BROWSER, "Page", at(300.0, 200.0));
        fake::lists(&[
            (fake::APP, PLACE),
            (NOTES, at(200.0, 150.0)),
            (BROWSER, at(300.0, 200.0)),
        ]);
        if let Some(breaks) = breaks {
            breaks(&app, &page);
        }
        let look = desk.look();
        let is_told = look.others.iter().any(|it| it.title == "Page");
        // A busy computer can be too late without all this.
        assert!(!is_told || breaks.is_none());
        let silent: &[u32] = if is_told { &[] } else { &[BROWSER] };
        assert_eq!(look.silent_browsers, silent);
    }
}
