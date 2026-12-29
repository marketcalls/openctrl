//! What is only about the window in front asks no other app for its windows.

use super::*;

#[test]
fn a_command_for_the_window_in_front_asks_no_other_app() {
    let page = || {
        let mut desk = Desk::browser(controls(&[(Role::Button, "Save"), (Role::List, "News")]));
        desk.controls[1].focused = true;
        desk.moves = 2;
        desk
    };
    for text in [
        "click save",
        "select save",
        "press down three times",
        "scroll to the bottom",
        "go back",
        "close the tab",
        "show numbers",
        "show grid",
    ] {
        let mut desk = page();
        let end = says(text, &mut desk);
        assert_ne!(end, Touched::Nothing, "{text}");
        assert!(desk.looked > 0, "{text}");
        assert_eq!(desk.looked_around, 0, "{text}");
    }
}
