//! Windows of a browser that hold no page, such as the one to save a file.

use super::*;

const SAVE: &str = "
AXStaticText =Save this page
AXTextField Save As=page.pdf
AXButton Cancel
AXButton Save";
const HOME: &str = "https://example.com/list";

/// A browser that shows a page with this address, and the window with the page.
fn browser(address: Option<&str>) -> (Desk, Element) {
    let (desk, drawn) = Desk::new("AXWebArea\n  AXStaticText =Your list\n  AXButton Print");
    desk.app.is_browser();
    if let Some(address) = address {
        fake::set(&drawn[0], "AXURL", fake::text(address));
    }
    let window = desk.app.window.clone();
    (desk, window)
}

/// Hangs on this window and comes to the front.
fn sheet_on(window: &Element) -> Element {
    let sheet = fake::draw(window, "AXSheet").remove(0);
    let app = Element::app(fake::APP);
    fake::set(&app, "AXFocusedWindow", Value::One(sheet.clone()));
    sheet
}

/// A window of its own that comes to the front and has to be answered.
fn question(title: &str) -> Element {
    let app = Element::app(fake::APP);
    let behind = app.one("AXFocusedWindow").unwrap();
    fake::set(&app, "AXMainWindow", Value::One(behind));
    let window = fake::window(title);
    fake::set(&window, "AXSubrole", fake::text("AXDialog"));
    window
}

fn address(desk: &mut Desk) -> Option<Result<String, Unreadable>> {
    desk.look().window.unwrap().address
}

#[test]
fn a_window_to_save_a_page_is_no_page_with_a_hidden_address() {
    let (mut desk, window) = browser(Some(HOME));
    fake::draw(&sheet_on(&window), SAVE);
    let look = desk.look();
    // It belongs to the page below it, so the rules for that page still count.
    assert_eq!(look.window.as_ref().unwrap().address, Some(Ok(HOME.into())));
    for name in ["Save As", "Cancel", "Save"] {
        id(&look, name);
    }
    let cancel = Action::Press(id(&look, "Cancel"));
    assert_eq!(desk.run(&look, cancel), Ok(None));
    assert_eq!(desk.sent(), ["AXPress"]);
}

#[test]
fn a_question_in_a_window_of_its_own_belongs_to_the_page_behind_it() {
    let (mut desk, _) = browser(Some(HOME));
    fake::draw(&question("Print"), "AXButton Cancel\nAXButton Print");
    assert_eq!(address(&mut desk), Some(Ok(HOME.into())));
}

#[test]
fn a_question_over_a_page_that_nobody_can_name_stays_hidden() {
    let (mut desk, window) = browser(None);
    fake::draw(&sheet_on(&window), SAVE);
    assert_eq!(address(&mut desk), Some(Err(Unreadable)));

    let (mut desk, _) = browser(None);
    fake::draw(&question("Print"), "AXButton Print");
    assert_eq!(address(&mut desk), Some(Err(Unreadable)));
}

#[test]
fn a_question_with_a_page_in_it_needs_the_address_of_that_page() {
    let (mut desk, window) = browser(Some(HOME));
    let sheet = sheet_on(&window);
    fake::draw(&sheet, "AXWebArea\n  AXStaticText =Your account");
    assert_eq!(address(&mut desk), Some(Err(Unreadable)));
}

/// It could be a page, and what is inside it would be shown as part of the question.
#[test]
fn what_does_not_say_what_it_is_shows_nothing_of_what_is_inside() {
    let (mut desk, window) = browser(Some(HOME));
    let sheet = sheet_on(&window);
    let drawn = fake::draw(&sheet, "AXWebArea\n  AXButton Pay\nAXButton Cancel");
    fake::answer(&drawn[0], "AXSubrole", Err(Failed::NoAnswer));
    let look = desk.look();
    id(&look, "Cancel");
    let pay = look.controls.iter().find(|it| it.name == "Pay");
    assert_eq!(pay, None);
}

#[test]
fn a_question_without_any_page_behind_it_is_like_that_of_any_other_app() {
    let (mut desk, _) = Desk::new(SAVE);
    desk.app.is_browser();
    fake::set(&desk.app.window, "AXSubrole", fake::text("AXDialog"));
    assert_eq!(address(&mut desk), None);
}

/// Some browsers show their page only a moment after they were asked for it.
#[test]
fn a_window_that_is_no_question_and_shows_no_page_stays_hidden() {
    let (mut desk, _) = Desk::new("AXButton Reload");
    desk.app.is_browser();
    assert_eq!(address(&mut desk), Some(Err(Unreadable)));
}

// Asking a browser for its controls

/// Its files say that it waits to be asked.
fn sleeping_browser(name: &str) -> (Desk, std::path::PathBuf) {
    let folder = env::temp_dir().join(format!("openctrl-{name}-{}", std::process::id()));
    let app = folder.join("Page Reader.app/Contents");
    let engine = app.join("Frameworks/Some Engine.framework/Resources");
    std::fs::create_dir_all(&engine).unwrap();
    std::fs::write(engine.join("icudtl.dat"), "").unwrap();
    let (mut desk, _) = Desk::new("AXWebArea\n  AXStaticText =Your list");
    desk.app.is_browser();
    fake::runs(fake::APP, app.join("MacOS/Page Reader"));
    desk.mac = command(&folder);
    (desk, folder)
}

/// The one before has ended by then.
fn next_command(desk: &mut Desk, folder: &std::path::Path) {
    desk.mac = Mac::new(&env::temp_dir().join("openctrl-no-notes"));
    desk.mac = command(folder);
}

/// Every command begins with a new one.
fn command(folder: &std::path::Path) -> Mac {
    let mut mac = Mac::new(&folder.join("asked"));
    mac.only = Some(fake::APP);
    mac
}

#[test]
fn a_browser_stays_awake_from_one_command_to_the_next() {
    let (mut desk, folder) = sleeping_browser("awake");
    desk.look();
    assert_eq!(desk.sent(), ["set AXManualAccessibility"]);
    for _ in 0..3 {
        next_command(&mut desk, &folder);
        desk.look();
    }
    // Neither switched off in between nor asked again.
    assert_eq!(desk.sent(), ["set AXManualAccessibility"]);
    // After a crash the next start still finds out what to put back.
    let notes = std::fs::read_to_string(folder.join("asked")).unwrap();
    assert!(notes.contains("AXManualAccessibility"), "{notes}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_browser_that_shows_nothing_is_waited_for_only_once() {
    let (mut desk, folder) = sleeping_browser("empty");
    let page = desk.app.window.many("AXChildren").remove(0);
    fake::set(&page, "AXChildren", Value::Many(Vec::new()));
    desk.look();
    next_command(&mut desk, &folder);
    let start = Instant::now();
    desk.look();
    assert!(start.elapsed() < Duration::from_millis(500));
    std::fs::remove_dir_all(folder).unwrap();
}
