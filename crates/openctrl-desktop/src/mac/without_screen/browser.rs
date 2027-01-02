//! Windows of a browser that hold no page, such as the one to save a file.

use super::*;
use openctrl_core::action::Position;
use openctrl_core::screen::Beyond;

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

/// Otherwise an AI takes the first screen for the whole page and names the wrong flight as the cheapest one.
#[test]
fn a_page_says_where_it_goes_on() {
    let lines: String = (0..30)
        .map(|it| format!("    AXStaticText =Line {it}\n"))
        .collect();
    let (mut desk, drawn) = Desk::new(&format!("AXScrollArea\n  AXWebArea Flights\n{lines}"));
    let view = Place {
        x: 0.0,
        y: 100.0,
        width: 500.0,
        height: 300.0,
    };
    let put = |element: &Element, place: Place| {
        let (x, y) = (place.x.into(), place.y.into());
        fake::set(element, "AXPosition", Value::Point(x, y));
        let size = Value::Size(place.width.into(), place.height.into());
        fake::set(element, "AXSize", size);
    };
    fake::set(&drawn[1], "AXURL", fake::text(HOME));
    // As a person scrolls down.
    for (scrolled, above, below) in [
        (0.0, false, true),
        (200.0, true, true),
        (300.0, true, false),
    ] {
        put(&drawn[0], view);
        put(&drawn[1], view);
        for (number, line) in (0u8..).zip(&drawn[2..]) {
            let place = Place {
                x: 10.0,
                y: view.y + 20.0 * f32::from(number) - scrolled,
                width: 200.0,
                height: 20.0,
            };
            put(line, place);
        }
        let look = desk.look();
        let page = look
            .controls
            .iter()
            .find(|it| it.name == "Flights")
            .unwrap();
        assert_eq!(page.beyond, Beyond { above, below }, "{scrolled}");
        let others = look.controls.iter().filter(|it| it.beyond.is_any());
        assert_eq!(others.count(), 1);
        // There it is all of it.
        let all = desk.run(&look, Action::ReadText(page.id)).unwrap().unwrap();
        assert!(all.contains("Line 0") && all.contains("Line 29"), "{all}");
    }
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

/// A Mac calls every minimized window a dialog. It is no question about the page in front, so it must not pass for that page.
#[test]
fn a_minimized_window_does_not_get_the_address_of_another_page() {
    let (mut desk, window) = browser(Some(HOME));
    let away = fake::window_behind(fake::APP, "Somebody's account");
    fake::draw(&away, "AXToolbar\n  AXTextField Address=secret.example");
    fake::set(&away, "AXMinimized", Value::Flag(true));
    fake::set(&away, "AXSubrole", fake::text("AXDialog"));
    let app = Element::app(fake::APP);
    fake::set(&app, "AXMainWindow", Value::One(window.clone()));
    fake::set(&app, "AXWindows", Value::Many(vec![window, away]));
    let look = desk.look();
    assert_eq!(look.others.len(), 1, "{:?}", look.others);
    assert_eq!(look.others[0].address, Some(Err(Unreadable)));
    // The rules judge by the same whether it may come back.
    let back = Action::FocusWindow(look.others[0].id);
    let target = desk.mac.find(&back, &look).unwrap();
    assert_eq!(target.window.unwrap().address, Some(Err(Unreadable)));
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

// Windows that the browser draws itself

const START: &str = "
AXToolbar
  AXButton New tab
  AXTextField Smart search field
AXGroup
  AXLink Weather";
const EMPTY: &str = "about:blank";

/// A browser that shows its pages at once, with this in its window.
fn drawn_by_the_browser(drawing: &str) -> (Desk, Vec<Element>) {
    let (desk, drawn) = Desk::new(drawing);
    desk.app.is_browser();
    (desk, drawn)
}

fn verdict(desk: &mut Desk, look: &Look, action: &Action) -> Verdict {
    let told = Told {
        words: Some("Please do that.".into()),
        ..Told::default()
    };
    let target = desk.mac.find(action, look).unwrap();
    Rules::default().judge(action, &target, &told)
}

#[test]
fn the_start_page_that_a_browser_draws_itself_is_an_empty_page() {
    let (mut desk, drawn) = drawn_by_the_browser(START);
    let look = desk.look();
    assert_eq!(
        look.window.as_ref().unwrap().address,
        Some(Ok(EMPTY.into()))
    );
    let (new, field) = (id(&look, "New tab"), id(&look, "Smart search field"));
    let half = Action::Arrange(look.window.as_ref().unwrap().id, Position::Left);
    let text = |text: &str| Action::Type(field, text.into());
    for action in [Action::Press(new), half, text("example.com\n")] {
        let verdict = verdict(&mut desk, &look, &action);
        assert!(matches!(verdict, Verdict::Go(_)), "{action:?}: {verdict:?}");
    }
    // It is still a browser, so what is typed into this field is still judged as an address.
    for address in ["javascript:alert(1)\n", "https://example.bank/\n"] {
        let verdict = verdict(&mut desk, &look, &text(address));
        assert!(!matches!(verdict, Verdict::Go(_)), "{address}: {verdict:?}");
    }
    // Typed, and not sent yet.
    desk.app.focus(&drawn[2]);
    fake::set(&drawn[2], "AXValue", fake::text("example.com"));
    assert_eq!(address(&mut desk), Some(Ok(EMPTY.into())));
}

/// Its picture would go to the AI, although nobody knows what is on it.
#[test]
fn a_page_that_is_only_missing_stays_hidden() {
    let hidden = Some(Err(Unreadable));
    // It is on its way, or its process hangs.
    let (mut desk, drawn) = drawn_by_the_browser(START);
    assert_eq!(address(&mut desk), Some(Ok(EMPTY.into())));
    fake::set(&drawn[2], "AXValue", fake::text("example.com"));
    assert_eq!(address(&mut desk), hidden);
    // From then on the text no longer comes from an empty page.
    desk.app.focus(&drawn[2]);
    assert_eq!(address(&mut desk), hidden);

    let (mut desk, drawn) = drawn_by_the_browser(START);
    fake::answer(&drawn[3], "AXRole", Err(Failed::NoAnswer));
    assert_eq!(address(&mut desk), hidden);

    // There the browser hides its own controls.
    let (mut desk, _) = drawn_by_the_browser("AXGroup\n  AXButton Pause");
    fake::set(&desk.app.window, "AXFullScreen", Value::Flag(true));
    assert_eq!(address(&mut desk), hidden);
}

#[test]
fn a_window_with_settings_of_a_browser_can_be_moved_and_asks_before_a_change() {
    let (mut desk, _) = drawn_by_the_browser("AXToolbar\n  AXButton Tabs\nAXCheckBox Show icons");
    let look = desk.look();
    let half = Action::Arrange(look.window.as_ref().unwrap().id, Position::Left);
    assert!(matches!(verdict(&mut desk, &look, &half), Verdict::Go(_)));
    let change = Action::Press(id(&look, "Show icons"));
    let asked = verdict(&mut desk, &look, &change);
    assert!(matches!(asked, Verdict::Ask(_)), "{asked:?}");
    // What the rules say about such a page counts for such a window too.
    fake::set(&desk.app.window, "AXTitle", fake::text("Passwords"));
    let look = desk.look();
    let change = Action::Press(id(&look, "Show icons"));
    let refused = verdict(&mut desk, &look, &change);
    assert!(matches!(refused, Verdict::Never(_)), "{refused:?}");
}

#[test]
fn a_question_over_a_window_that_the_browser_draws_itself_belongs_to_that_window() {
    let (mut desk, _) = drawn_by_the_browser(START);
    fake::draw(&question("Close all tabs"), "AXButton Cancel");
    assert_eq!(address(&mut desk), Some(Ok(EMPTY.into())));
}

/// Some browsers show their page only a moment after they were asked for it. They draw their settings as a page, too.
#[test]
fn a_browser_that_shows_its_page_late_and_shows_none_stays_hidden() {
    for file in [
        "Frameworks/Some Engine.framework/Resources/icudtl.dat",
        "MacOS/XUL",
    ] {
        let name = format!("openctrl-late-{}", std::process::id());
        let folder = env::temp_dir().join(name);
        let app = folder.join("Page Reader.app/Contents");
        std::fs::create_dir_all(app.join(file).parent().unwrap()).unwrap();
        std::fs::write(app.join(file), "").unwrap();
        for drawing in [START, "AXButton Reload"] {
            let (mut desk, _) = drawn_by_the_browser(drawing);
            fake::runs(fake::APP, app.join("MacOS/Page Reader"));
            desk.mac = command(&folder);
            assert_eq!(address(&mut desk), Some(Err(Unreadable)), "{file}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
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

/// Its page can have been closed, exchanged or put to sleep since it was asked. Without its address nothing works there.
#[test]
fn a_browser_whose_page_is_gone_is_asked_once_more_in_each_command() {
    let (mut desk, folder) = sleeping_browser("gone");
    desk.look();
    next_command(&mut desk, &folder);
    let page = desk.app.window.many("AXChildren").remove(0);
    fake::set(&desk.app.window, "AXChildren", Value::Many(Vec::new()));
    let once = ["set AXManualAccessibility"];
    assert_eq!(address(&mut desk), Some(Err(Unreadable)));
    assert_eq!(desk.sent(), once, "the first look does not wait");
    let back = Value::Many(vec![page.clone()]);
    fake::set(&page, "AXURL", fake::text("https://example.com/"));
    fake::set_after(
        Duration::from_millis(300),
        &desk.app.window,
        "AXChildren",
        back,
    );
    let there = address(&mut desk);
    assert_eq!(there, Some(Ok("https://example.com/".into())));
    assert_eq!(desk.sent(), [once, once].concat());
    fake::set(&desk.app.window, "AXChildren", Value::Many(Vec::new()));
    let start = Instant::now();
    for _ in 0..3 {
        desk.look();
    }
    assert!(start.elapsed() < Duration::from_millis(900));
    assert_eq!(desk.sent(), [once, once].concat(), "only once");
    std::fs::remove_dir_all(folder).unwrap();
}

/// The newest one does not know the first switch, and obeys the second one only after two seconds.
#[test]
fn a_browser_that_takes_two_seconds_to_wake_up_is_waited_for() {
    let (mut desk, folder) = sleeping_browser("slow");
    let page = desk.app.window.many("AXChildren").remove(0);
    let children = page.get("AXChildren").unwrap();
    fake::set(&page, "AXChildren", Value::Many(Vec::new()));
    fake::set_after(Duration::from_millis(3200), &page, "AXChildren", children);
    let look = desk.look();
    assert!(look.controls.iter().any(|it| it.name == "Your list"));
    std::fs::remove_dir_all(folder).unwrap();
}
