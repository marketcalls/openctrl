//! "Close this" and "make the video full screen", which mean something else from window to window.

use super::strokes::keys;
use super::*;
use crate::command::{Meaning, understand};

fn carried_out(system: System, text: &str, desk: &mut Desk) -> Touched {
    let Meaning::Touch(touch) = understand(text, &[]) else {
        panic!("{text}");
    };
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    carry_out(&touch, desk, Some(system), &go)
}

/// Whoever reads a page and says "close this" would be rid of all the others beside it otherwise.
#[test]
fn close_this_closes_one_page_and_elsewhere_the_window() {
    let one = || controls(&[(Role::Link, "News")]);
    for (system, desk, pressed, said) in [
        (
            System::Mac,
            Desk::browser(one()),
            "main w",
            "Closed the tab",
        ),
        (
            System::Windows,
            Desk::browser(one()),
            "main w",
            "Closed the tab",
        ),
        (System::Mac, Desk::new(one()), "main w", "Closed the window"),
        (
            System::Windows,
            Desk::new(one()),
            "alt f4",
            "Closed the window",
        ),
    ] {
        let mut desk = desk;
        assert_eq!(carried_out(system, "close this", &mut desk), done(said));
        assert_eq!(desk.did, [keys(pressed, 1)], "{system:?}");
    }
    // The button in its corner, if the app shows one.
    let mut desk = Desk::new(controls(&[
        (Role::TextArea, "Note"),
        (Role::Button, "Close window"),
    ]));
    assert_eq!(
        carried_out(System::Mac, "close this", &mut desk),
        done("Closed the window")
    );
    assert_eq!(desk.did, [Action::Press(ControlId(2))]);
}

#[test]
fn what_was_not_saved_is_asked_about() {
    let mut desk = Desk::new(controls(&[(Role::TextArea, "Note")]));
    let asks = Window {
        id: WindowId(9),
        dialog: true,
        ..desk.window()
    };
    desk.then = Some((1, asks));
    assert_eq!(
        carried_out(System::Mac, "close this", &mut desk),
        wants(ASKS)
    );
}

#[test]
fn a_video_gets_large_by_the_button_of_its_player() {
    for name in [
        "Full screen",
        "Full screen (f)",
        "Enter full screen",
        "Fullscreen",
    ] {
        let all = controls(&[(Role::Button, "Pause (k)"), (Role::Button, name)]);
        let mut desk = Desk::browser(all);
        let end = carried_out(System::Mac, "make the video full screen", &mut desk);
        assert!(
            matches!(end, Touched::Over(Outcome::Done(_))),
            "{name}: {end:?}"
        );
        assert_eq!(desk.did, [Action::Press(ControlId(2))], "{name}");
    }
    // Nobody is asked which of the two it is.
    let two = [(Role::Button, "Full screen"), (Role::Button, "Full screen")];
    let mut desk = Desk::browser(controls(&two));
    let end = carried_out(System::Mac, "make the video full screen", &mut desk);
    assert_eq!(end, Touched::Nothing);
    // It is large already, or the player hides its buttons. Then the AI looks.
    for name in ["Exit full screen (f)", "Full screen apps", "Pause"] {
        let mut desk = Desk::browser(controls(&[(Role::Button, name)]));
        let end = carried_out(System::Mac, "make the video full screen", &mut desk);
        assert_eq!(end, Touched::Nothing, "{name}");
        assert!(desk.did.is_empty());
    }
}
