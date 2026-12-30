//! Waiting for a text. It sends nothing, so whatever is in front now is the right place to look.

use super::*;

fn done() -> Action {
    Action::WaitFor("Done".into(), SHORT)
}

#[test]
fn what_an_earlier_step_opened_is_where_openctrl_waits() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    let look = desk.look();
    fake::draw(&fake::window("Second"), "AXStaticText =Done");
    let target = desk.mac.find(&done(), &look).unwrap();
    // The rules judge the place that is really looked at.
    assert_eq!(target.window.unwrap().title, "Second");
    assert_eq!(desk.run(&look, done()), Ok(None));
}

#[test]
fn a_window_that_changes_while_openctrl_begins_to_wait_is_no_reason_to_give_up() {
    let (mut desk, drawn) = Desk::new("AXSheet\n  AXStaticText =Working");
    let look = desk.look();
    let target = desk.mac.find(&done(), &look).unwrap();
    fake::set(&drawn[1], "AXValue", fake::text("Done"));
    fake::set(&desk.app.window, "AXTitle", fake::text("All done"));
    let waited = desk.mac.act(approve(&done(), &target), &Signal::default());
    assert_eq!(waited, Ok(None));
}

#[test]
fn an_app_that_has_no_window_yet_is_waited_for() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    let look = desk.look();
    let app = desk.app.app.clone();
    fake::answer(&app, "AXFocusedWindow", Err(Failed::Unknown));
    let target = desk.mac.find(&done(), &look).unwrap();
    assert_eq!(target.window, None);
    fake::when_asked(&app, "AXMainWindow", || {
        fake::draw(&fake::window("First"), "AXStaticText =Done");
    });
    let waited = desk.mac.act(approve(&done(), &target), &Signal::default());
    assert_eq!(waited, Ok(None));
}

/// What does something still needs the window that it was meant for.
#[test]
fn only_waiting_goes_along_with_what_is_in_front() {
    let (mut desk, _) = Desk::new("AXButton Save");
    let look = desk.look();
    fake::draw(&fake::window("Second"), "AXButton Save");
    let scroll = Action::Scroll {
        control: None,
        direction: openctrl_core::action::Direction::Down,
        pages: 1.0,
    };
    for action in [Action::Press(id(&look, "Save")), scroll, to_the_trash()] {
        let found = desk.mac.find(&action, &look);
        assert_eq!(found, Err(Trouble::LostFocus("Second".into())));
    }
}

/// It sends and changes nothing, and some pages never look the same twice.
#[test]
fn a_page_that_changes_all_the_time_can_be_scrolled() {
    let drawing = "AXSheet\n  AXScrollArea List\n    AXStaticText =Price 11\n  AXButton Buy";
    let (mut desk, drawn) = Desk::new(drawing);
    let look = desk.look();
    let scroll = |control| Action::Scroll {
        control,
        direction: openctrl_core::action::Direction::Down,
        pages: 1.0,
    };
    let list = id(&look, "List");
    let buy = Action::Press(id(&look, "Buy"));
    for (action, price) in [(scroll(None), 12), (scroll(Some(list)), 13), (buy, 14)] {
        let is_scroll = matches!(action, Action::Scroll { .. });
        let target = desk.mac.find(&action, &look).unwrap();
        let price = fake::text(&format!("Price {price}"));
        fake::set(&drawn[2], "AXValue", price);
        let done = desk.mac.act(approve(&action, &target), &Signal::default());
        assert_eq!(done != Err(Trouble::Gone), is_scroll, "{action:?}");
    }
}

#[test]
fn a_page_that_nobody_can_name_stays_hidden_while_openctrl_waits() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    desk.app.is_browser();
    let look = desk.look();
    fake::draw(&fake::window("Page"), "AXWebArea\n  AXStaticText =Done");
    let target = desk.mac.find(&done(), &look).unwrap();
    assert_eq!(
        target.window.as_ref().unwrap().address,
        Some(Err(Unreadable))
    );
    let told = Told {
        words: Some("Wait until it is done.".into()),
        ..Told::default()
    };
    let verdict = Rules::default().judge(&done(), &target, &told);
    assert!(matches!(verdict, Verdict::Never(_)));
}

/// The word that was just typed into the search is no result.
#[test]
fn what_stands_in_the_field_with_the_focus_is_not_waited_for() {
    let page = "AXTextField Search=bank card\nAXTextField Answer=Done\nAXStaticText =No results";
    let (mut desk, drawn) = Desk::new(page);
    desk.app.focus(&drawn[0]);
    assert!(!wait_while(&mut desk, "bank", SHORT, |_| {}));
    // Some pages show in a field what came out.
    assert!(wait_while(&mut desk, "Done", SHORT, |_| {}));
    assert!(wait_while(&mut desk, "search", SHORT, |_| {}));
    let result = drawn[2].clone();
    let comes = move |_: &Desk| fake::set(&result, "AXValue", fake::text("Your bank card"));
    assert!(wait_while(&mut desk, "bank", SHORT, comes));
}

/// The rules judge the new place before anything of it is read.
#[test]
fn waiting_ends_when_another_app_comes_to_the_front() {
    let (mut desk, _) = Desk::new("AXStaticText =Working\nAXLink Your order");
    desk.mac.only = None;
    let app = desk.app.app.clone();
    let look = desk.look();
    let wait = Action::WaitFor("Welcome".into(), Duration::from_secs(3));
    let target = desk.mac.find(&wait, &look).unwrap();
    fake::when_asked(&app.clone(), "AXFocusedWindow", move || {
        let other = fake::APP + 1_000_000;
        let reader = fake::other_app(other, "Page Reader");
        let page = fake::window_behind(other, "Shop");
        fake::draw(&page, "AXStaticText =Welcome");
        fake::set(&reader, "AXFocusedWindow", Value::One(page));
        fake::set(&reader, "AXFrontmost", Value::Flag(true));
        fake::set(&app, "AXFrontmost", Value::Flag(false));
        let whole = Element::whole_system();
        fake::set(&whole, "AXFocusedApplication", Value::One(reader));
    });
    let start = Instant::now();
    let waited = desk.mac.act(approve(&wait, &target), &Signal::default());
    assert_eq!(waited, Err(Trouble::LostFocus("Page Reader".into())));
    assert!(start.elapsed() < Duration::from_secs(1), "waited anyway");
    // From the new place it goes on.
    let look = desk.look();
    assert_eq!(look.front.name, "Page Reader");
    assert_eq!(desk.run(&look, wait), Ok(None));
}

#[test]
fn waiting_ends_when_the_computer_is_locked() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    let app = desk.app.app.clone();
    let look = desk.look();
    let wait = Action::WaitFor("Done".into(), Duration::from_secs(3));
    let target = desk.mac.find(&wait, &look).unwrap();
    fake::when_asked(&app, "AXFocusedWindow", || fake::is_locked(true));
    let start = Instant::now();
    let waited = desk.mac.act(approve(&wait, &target), &Signal::default());
    assert_eq!(waited, Err(Trouble::Locked));
    assert!(start.elapsed() < Duration::from_secs(1), "waited anyway");
}

/// Something that takes long goes on behind the window in which the person works.
#[test]
fn a_window_behind_another_app_can_still_be_read() {
    let (mut desk, drawn) = Desk::new(
        "AXStaticText =Exporting
AXButton Cancel
AXTextField Search=done
AXTextField/AXSecureTextField Password=secret",
    );
    desk.mac.only = None;
    let app = desk.app.app.clone();
    let window = desk.look().window.unwrap().id;
    fake::set(&app, "AXFocusedUIElement", Value::One(drawn[2].clone()));
    fake::set(&app, "AXFrontmost", Value::Flag(false));
    let reader = fake::other_app(fake::APP + 1_000_000, "Page Reader");
    fake::set(&reader, "AXFrontmost", Value::Flag(true));
    let whole = Element::whole_system();
    fake::set(&whole, "AXFocusedApplication", Value::One(reader));

    let texts = desk.mac.texts_in(window).unwrap();
    assert!(texts.contains(&"Exporting".into()) && texts.contains(&"Cancel".into()));
    // What somebody has just typed is nothing that the app says.
    assert!(!texts.contains(&"done".into()), "{texts:?}");
    assert!(!texts.contains(&"secret".into()), "{texts:?}");

    fake::set(&drawn[0], "AXValue", fake::text("Finished"));
    let texts = desk.mac.texts_in(window).unwrap();
    assert!(texts.contains(&"Finished".into()) && !texts.contains(&"Exporting".into()));
}

#[test]
fn what_the_same_app_says_in_a_new_window_counts_as_well() {
    let (mut desk, _) = Desk::new("AXStaticText =Exporting");
    let window = desk.look().window.unwrap().id;
    fake::draw(
        &fake::window("Question"),
        "AXStaticText =Export is complete",
    );
    let texts = desk.mac.texts_in(window).unwrap();
    let there = ["Exporting", "Export is complete"];
    assert!(
        there.iter().all(|it| texts.contains(&(*it).into())),
        "{texts:?}"
    );
}

#[test]
fn a_closed_window_and_a_locked_computer_are_told_from_an_empty_one() {
    let (mut desk, _) = Desk::new("AXStaticText =Exporting");
    let window = desk.look().window.unwrap().id;
    assert_eq!(
        desk.mac.texts_in(openctrl_core::screen::WindowId(99)),
        Err(Trouble::Gone)
    );
    fake::is_locked(true);
    assert_eq!(desk.mac.texts_in(window), Err(Trouble::Locked));
    fake::is_locked(false);
    assert!(desk.mac.texts_in(window).is_ok());
    fake::remove(&desk.app.window);
    assert_eq!(desk.mac.texts_in(window), Err(Trouble::Gone));
}
