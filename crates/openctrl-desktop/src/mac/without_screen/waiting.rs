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
