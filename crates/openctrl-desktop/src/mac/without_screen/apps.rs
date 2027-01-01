//! Which app is meant, and what comes of opening and closing one.

use super::*;
use crate::mac::system::Listed;
use crate::press;
use openctrl_core::Address;
use openctrl_core::action::{Dial, Direction};
use openctrl_core::folder::Folder;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

const OTHER: u32 = fake::APP + 1_000_000;

/// An empty folder of its own for each test.
fn folder(name: &str) -> PathBuf {
    let name = format!("openctrl-{name}-{}", std::process::id());
    let folder = env::temp_dir().join(name);
    fs::create_dir_all(&folder).unwrap();
    folder.canonicalize().unwrap()
}

fn installed(name: &str, path: impl Into<PathBuf>) -> App {
    App {
        name: name.into(),
        path: path.into(),
    }
}

/// Whoever speaks into the room then may be anybody.
#[test]
fn nothing_is_read_or_done_while_the_computer_is_locked() {
    let (mut desk, _) = Desk::new("AXButton One");
    desk.mac.only = None;
    fake::other_app(OTHER, "Notes");
    let look = desk.look();
    let close = Action::CloseApp("Notes".into());
    let target = desk.mac.find(&close, &look).unwrap();
    fake::is_locked(true);
    let signal = Signal::default();
    let locked = Err(Trouble::Locked);
    assert_eq!(desk.mac.act(approve(&close, &target), &signal), locked);
    assert_eq!(
        desk.mac.look(false).map(|it| it.number),
        Err(Trouble::Locked)
    );
    let open = Address::read("example.com").unwrap().unwrap();
    let louder = Action::Adjust(Dial::Louder);
    let scroll = Action::Scroll {
        control: None,
        direction: Direction::Down,
        pages: 1.0,
    };
    let folder = Action::OpenFolder(Folder::Downloads);
    for action in [close.clone(), Action::OpenUrl(open), folder, louder, scroll] {
        let found = desk.mac.find(&action, &look).map(|it| it.app.name);
        assert_eq!(found, Err(Trouble::Locked), "{action:?}");
    }
    assert_eq!(desk.sent(), [""; 0]);
    fake::is_locked(false);
    assert_eq!(desk.look().front.pid, fake::APP);
    assert!(desk.mac.find(&close, &look).is_ok());
}

#[test]
fn the_display_stays_on_from_the_first_look_of_a_task_until_its_end() {
    let (mut desk, _) = Desk::new("AXButton One");
    assert!(!desk.mac.session.stays_awake());
    desk.look();
    assert!(desk.mac.session.stays_awake());
    desk.mac.person_left();
    assert!(!desk.mac.session.stays_awake(), "nobody watches it");
    desk.look();
    assert!(desk.mac.session.stays_awake(), "the task goes on");
    fake::is_locked(true);
    assert!(desk.mac.look(false).is_err());
    assert!(!desk.mac.session.stays_awake(), "a dark lock screen");
}

#[test]
fn an_app_that_was_opened_through_a_link_is_known_once_it_is_in_front() {
    let folder = folder("link");
    let (real, link) = (
        folder.join("Real/Page Reader.app"),
        folder.join("Page Reader.app"),
    );
    fs::create_dir_all(real.join("Contents/MacOS")).unwrap();
    symlink(&real, &link).unwrap();
    let (desk, _) = Desk::new("");
    fake::runs(fake::APP, real.join("Contents/MacOS/Page Reader"));
    for path in [&real, &link] {
        let start = Instant::now();
        let there = desk.mac.until_in_front(path, &Signal::default());
        assert_eq!(there, Ok(()));
        assert!(start.elapsed() < Duration::from_secs(1), "{path:?}");
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_app_that_calls_itself_something_else_when_it_runs_is_found() {
    let (mut desk, _) = Desk::new("");
    desk.mac.only = None;
    desk.mac.apps = vec![
        installed(
            "Example Code Editor",
            "/Applications/Example Code Editor.app",
        ),
        installed("Notes", "/Applications/Notes.app"),
    ];
    fake::other_app(OTHER, "Code");
    let program = "/Applications/Example Code Editor.app/Contents/MacOS/Electric";
    fake::runs(OTHER, program);
    let look = desk.look();
    for action in [
        Action::CloseApp("Example Code Editor".into()),
        Action::Photograph("example code editor".into(), None),
        Action::CloseApp("Code".into()),
    ] {
        let target = desk.mac.find(&action, &look);
        assert_eq!(target.map(|it| it.app.pid), Ok(OTHER), "{action:?}");
    }
    // The rules ask if the app that was found has another name than the one that was said.
    let close = Action::CloseApp("Example Code Editor".into());
    let target = desk.mac.find(&close, &look).unwrap();
    assert_eq!(target.app.name, "Example Code Editor");
    let not_running = Err(Trouble::Failed("This app is not running.".into()));
    let notes = desk.mac.find(&Action::CloseApp("Notes".into()), &look);
    assert_eq!(notes, not_running);
}

#[test]
fn whoever_wants_to_close_openctrl_hears_how() {
    let (mut desk, _) = Desk::new("");
    desk.mac.only = None;
    fake::other_app(std::process::id(), "openctrl");
    let look = desk.look();
    let text = "openctrl leaves itself alone. To close it, choose \u{201c}Quit openctrl\u{201d} in its menu.";
    for action in [
        Action::CloseApp("openctrl".into()),
        Action::EndApp("openctrl".into()),
    ] {
        let found = desk.mac.find(&action, &look);
        assert_eq!(found, Err(Trouble::Failed(text.into())));
    }
}

/// A part of an app can be an app of its own, with a name of its own.
#[test]
fn a_helper_is_not_taken_for_its_app() {
    let (mut desk, _) = Desk::new("");
    desk.mac.only = None;
    let path = "/Applications/Example Code Editor.app";
    desk.mac.apps = vec![installed("Example Code Editor", path)];
    fake::other_app(OTHER, "Code");
    fake::runs(OTHER, format!("{path}/Contents/MacOS/Electric"));
    fake::other_app(OTHER + 1_000_000, "Code Helper");
    let helper = "Contents/Frameworks/Code Helper.app/Contents/MacOS/Code Helper";
    fake::runs(OTHER + 1_000_000, format!("{path}/{helper}"));
    let look = desk.look();
    let close = Action::CloseApp("Example Code Editor".into());
    let target = desk.mac.find(&close, &look);
    assert_eq!(target.map(|it| it.app.pid), Ok(OTHER));
}

/// Two of them, and nobody knows which one is meant.
#[test]
fn an_app_that_runs_twice_is_not_closed_at_random() {
    let (mut desk, _) = Desk::new("");
    desk.mac.only = None;
    let path = "/Applications/Example Code Editor.app";
    desk.mac.apps = vec![installed("Example Code Editor", path)];
    for pid in [OTHER, OTHER + 1_000_000] {
        fake::other_app(pid, "Code");
        fake::runs(pid, format!("{path}/Contents/MacOS/Electric"));
    }
    let look = desk.look();
    let close = Action::CloseApp("Example Code Editor".into());
    assert_eq!(desk.mac.find(&close, &look), Err(Trouble::Several));
}

// Closing an app

fn close(desk: &mut Desk, name: &str) -> Result<Option<String>, Trouble> {
    let look = desk.look();
    desk.run(&look, Action::CloseApp(name.into()))
}

fn things() -> Desk {
    let (desk, _) = Desk::new("AXTextArea =Not saved");
    desk.app.is_app("com.example.things");
    desk
}

/// A question about this window that the app shows from now on.
fn asks(window: &Element) -> Element {
    let sheet = fake::draw(window, "AXSheet\n  AXButton Save").remove(0);
    let app = Element::app(fake::APP);
    fake::set(&app, "AXFocusedWindow", Value::One(sheet.clone()));
    sheet
}

#[test]
fn an_app_that_has_ended_is_closed() {
    let mut desk = things();
    fake::when_asked_to_quit(|| fake::has_ended(fake::APP));
    assert_eq!(close(&mut desk, "Things"), Ok(None));
    assert_eq!(desk.sent(), ["quit"]);
}

#[test]
fn an_app_that_asks_whether_to_save_is_not_closed() {
    let mut desk = things();
    let window = desk.app.window.clone();
    fake::when_asked_to_quit(move || drop(asks(&window)));
    assert_eq!(close(&mut desk, "Things"), Ok(Some("asks".into())));

    let mut desk = things();
    fake::when_asked_to_quit(|| {
        fake::set(&fake::window("Things"), "AXModal", Value::Flag(true));
    });
    assert_eq!(close(&mut desk, "Things"), Ok(Some("asks".into())));

    // The question can be a window of its own that only says that it is a dialog.
    let mut desk = things();
    fake::when_asked_to_quit(|| {
        fake::set(&fake::window("Things"), "AXSubrole", fake::text("AXDialog"));
    });
    assert_eq!(close(&mut desk, "Things"), Ok(Some("asks".into())));
}

/// "Click Save" goes to the window in front, whatever that is.
#[test]
fn the_question_of_an_app_that_closes_comes_to_the_front() {
    let mut desk = things();
    let window = desk.app.window.clone();
    let app = Element::app(fake::APP);
    let behind = app.clone();
    fake::when_asked_to_quit(move || {
        asks(&window);
        fake::set(&behind, "AXFrontmost", Value::Flag(false));
    });
    assert_eq!(close(&mut desk, "Things"), Ok(Some("asks".into())));
    assert_eq!(app.flag("AXFrontmost"), Some(true));

    // Some app keeps the front for itself.
    let mut desk = things();
    let window = desk.app.window.clone();
    fake::when_asked_to_quit(move || {
        asks(&window);
        let app = Element::app(fake::APP);
        fake::set(&app, "AXFrontmost", Value::Flag(false));
        fake::never_has_the_focus(&app);
    });
    let Err(Trouble::Failed(why)) = close(&mut desk, "Things") else {
        panic!("nobody can answer it there")
    };
    assert!(why.contains("behind other windows"), "{why}");
}

/// What has come up since then can be a window of the same app.
#[test]
fn the_window_in_front_is_told_without_reading_it() {
    let (mut desk, _) = Desk::new("AXButton Send");
    let place = Place {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 300.0,
    };
    let bar = Place {
        height: 20.0,
        ..place
    };
    fake::lists(&[(7, place), (fake::APP, bar), (fake::APP, place)]);
    let front = desk.mac.in_front();
    assert_eq!(
        front,
        Some(InFront {
            pid: fake::APP,
            window: 3
        })
    );
    // An alert that stands alone is in a layer of its own. A palette is always there and says nothing new.
    let small = Place {
        height: 90.0,
        ..place
    };
    let listed = |number, layer, place| Listed {
        number,
        pid: fake::APP,
        layer,
        place,
    };
    let (menu, alert, palette) = (
        listed(10, 101, small),
        listed(11, 8, small),
        listed(12, 3, small),
    );
    let document = listed(13, 0, place);
    fake::lists_in_layers(vec![menu, alert, palette, document]);
    assert_eq!(desk.mac.in_front().unwrap().window, 11);
    fake::lists_in_layers(vec![menu, palette, document]);
    assert_eq!(desk.mac.in_front().unwrap().window, 13);
}

/// Only then it was the person who went there. A window can also come to the front by itself while they click somewhere else.
#[test]
fn a_click_of_the_person_belongs_to_the_window_that_it_reached() {
    let (mut desk, _) = Desk::new("AXButton Send");
    let window = |x| Place {
        x,
        y: 0.0,
        width: 400.0,
        height: 300.0,
    };
    fake::lists(&[(fake::APP, window(0.0)), (7, window(200.0))]);
    assert_eq!(desk.mac.person_clicked_here(), None, "nobody clicked");
    let now = Instant::now();
    for (place, clicked) in [
        ((10, 10), Some(now)),
        ((300, 10), Some(now)),
        ((500, 10), None),
        ((900, 10), None),
    ] {
        press::tests::pretend_click((now, place));
        assert_eq!(desk.mac.person_clicked_here(), clicked, "{place:?}");
    }
}

/// Does this when the app is asked for its window for the first time after this moment.
fn once_it_is(moment: Instant, then: impl FnOnce() + 'static) {
    fake::when_asked(
        &Element::app(fake::APP),
        "AXFocusedWindow",
        move || match Instant::now() > moment {
            true => then(),
            false => once_it_is(moment, then),
        },
    );
}

/// Such as one that stores a lot of work first.
#[test]
fn an_app_that_takes_long_to_close_is_waited_for() {
    let mut desk = things();
    let end = Instant::now() + Duration::from_secs(5);
    fake::when_asked_to_quit(move || once_it_is(end, || fake::has_ended(fake::APP)));
    assert_eq!(close(&mut desk, "Things"), Ok(None));
    assert_eq!(desk.sent(), ["quit"]);
}

#[test]
fn stop_ends_the_wait_for_an_app_that_closes() {
    let mut desk = things();
    let look = desk.look();
    let action = Action::CloseApp("Things".into());
    let target = desk.mac.find(&action, &look).unwrap();
    let signal = Signal::default();
    let person = signal.clone();
    let start = Instant::now();
    let soon = start + Duration::from_millis(100);
    fake::when_asked_to_quit(move || once_it_is(soon, move || person.stop()));
    let done = desk.mac.act(approve(&action, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn a_question_from_before_says_nothing_about_quitting() {
    let mut desk = things();
    asks(&desk.app.window);
    let open = "The app was asked to close, but it is still open. To end it without saving, say \u{201c}force quit Things\u{201d}.";
    let still_open = Err(Trouble::Failed(open.into()));
    assert_eq!(close(&mut desk, "Things"), still_open);
    assert_eq!(desk.sent(), ["quit"]);

    let mut desk = things();
    asks(&desk.app.window);
    fake::when_asked_to_quit(|| fake::has_ended(fake::APP));
    assert_eq!(close(&mut desk, "Things"), Ok(None));
}

fn end(desk: &mut Desk, name: &str) -> Result<Option<String>, Trouble> {
    let look = desk.look();
    desk.run(&look, Action::EndApp(name.into()))
}

/// It would never take the request to quit.
#[test]
fn an_app_that_hangs_is_ended_without_asking_it() {
    let mut desk = things();
    let end_by = Instant::now() + Duration::from_millis(300);
    fake::when_asked_to_quit(move || once_it_is(end_by, || fake::has_ended(fake::APP)));
    assert_eq!(close(&mut desk, "Things"), Ok(None), "this one answers");

    let mut desk = things();
    fake::when_ended(|| fake::has_ended(fake::APP));
    assert_eq!(end(&mut desk, "Things"), Ok(None));
    assert_eq!(desk.sent(), ["end"], "nothing asks it to quit");
}

#[test]
fn an_app_that_goes_on_although_it_was_ended_is_not_called_ended() {
    let mut desk = things();
    let start = Instant::now();
    assert_eq!(end(&mut desk, "Things"), Err(Trouble::Unclear));
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn stop_counts_before_an_app_is_ended() {
    let mut desk = things();
    let look = desk.look();
    let action = Action::EndApp("Things".into());
    let target = desk.mac.find(&action, &look).unwrap();
    let signal = Signal::default();
    signal.stop();
    let done = desk.mac.act(approve(&action, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert_eq!(desk.sent(), [""; 0]);
}

/// The file manager with these windows, and its desktop, which is no window.
fn file_manager(titles: &[&str]) -> (Desk, Vec<Element>) {
    let (desk, _) = Desk::new("");
    desk.app.is_app(files::FILE_MANAGER);
    let desktop = fake::draw(&desk.app.app, "AXScrollArea Desktop").remove(0);
    let windows = titles.iter().map(|title| {
        let window = fake::window_behind(fake::APP, title);
        let button = fake::draw(&window, "AXButton").remove(0);
        fake::set(&window, "AXCloseButton", Value::One(button));
        window
    });
    let windows: Vec<_> = windows.collect();
    let app = &desk.app.app;
    fake::set(app, "AXWindows", Value::Many(windows.clone()));
    fake::set(app, "AXFocusedWindow", Value::One(desktop));
    (desk, windows)
}

/// The windows that are left once somebody looks again.
fn soon_left(windows: &[Element]) {
    let (app, left) = (Element::app(fake::APP), Value::Many(windows.to_vec()));
    let again = app.clone();
    // It is asked for the windows first, and then whether they are gone.
    fake::when_asked(&app, "AXWindows", move || {
        let asked = again.clone();
        fake::when_asked(&again, "AXWindows", move || {
            fake::set(&asked, "AXWindows", left);
        });
    });
}

#[test]
fn closing_the_file_manager_closes_its_windows_and_nothing_else() {
    let (mut desk, windows) = file_manager(&["Letters", "Pictures"]);
    let look = desk.look();
    let action = Action::CloseApp("Things".into());
    let target = desk.mac.find(&action, &look).unwrap();
    soon_left(&[]);
    let done = desk.mac.act(approve(&action, &target), &Signal::default());
    assert_eq!(done, Ok(None));
    let buttons = windows.iter().map(|it| it.one("AXCloseButton").unwrap());
    let pressed: Vec<_> = buttons.map(|it| ("AXPress".to_string(), it)).collect();
    assert_eq!(desk.app.done(), pressed);
}

#[test]
fn a_file_manager_without_a_window_goes_on_and_says_so() {
    let (mut desk, _) = file_manager(&[]);
    let none = Err(Trouble::Failed("It has no window open.".into()));
    assert_eq!(close(&mut desk, "Things"), none);
    assert_eq!(desk.sent(), [""; 0]);
}

/// Such as one that is still copying.
#[test]
fn a_window_of_the_file_manager_that_stays_is_not_called_closed() {
    let (mut desk, _) = file_manager(&["Copy"]);
    assert_eq!(close(&mut desk, "Things"), Err(Trouble::Unclear));
    assert_eq!(desk.sent(), ["AXPress"]);
}

#[test]
fn stop_counts_before_each_window() {
    let (mut desk, windows) = file_manager(&["Letters", "Pictures"]);
    let look = desk.look();
    let action = Action::CloseApp("Things".into());
    let target = desk.mac.find(&action, &look).unwrap();
    let signal = Signal::default();
    let person = signal.clone();
    fake::when_asked(&windows[1], "AXCloseButton", move || person.stop());
    let done = desk.mac.act(approve(&action, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert!(desk.sent().len() < 2, "{:?}", desk.sent());
}
