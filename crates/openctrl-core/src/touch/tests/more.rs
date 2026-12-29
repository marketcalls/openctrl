//! Selecting more than one thing in a list.

use super::*;

fn files() -> Desk {
    Desk::new(controls(&[
        (Role::Row, "invoice.pdf"),
        (Role::Row, "contract.pdf"),
        (Role::Image, "photo.png"),
        (Role::Button, "Contract"),
    ]))
}

#[test]
fn whoever_says_also_keeps_what_is_selected() {
    for (text, id, name) in [
        ("also click invoice", 1, "invoice.pdf"),
        ("also click on the contract", 2, "contract.pdf"),
        ("also press photo", 3, "photo.png"),
        ("also select the contract", 2, "contract.pdf"),
        ("also choose invoice", 1, "invoice.pdf"),
        ("command click invoice", 1, "invoice.pdf"),
    ] {
        let mut desk = files();
        assert_eq!(
            says(text, &mut desk),
            done(&format!("Also selected {name}")),
            "{text}"
        );
        assert_eq!(desk.did, [Action::Also(ControlId(id))], "{text}");
    }
    // Without it, the contract is the button.
    let mut desk = files();
    says("click contract", &mut desk);
    assert_eq!(desk.did, [Action::Press(ControlId(4))]);
}

/// On a Mac such a click opens the menu of the thing.
#[test]
fn a_click_with_control_is_what_it_is_on_this_system() {
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let touch = read("control click invoice").unwrap();
    for (system, action) in [
        (System::Mac, Action::RightClick(ControlId(1))),
        (System::Windows, Action::Also(ControlId(1))),
    ] {
        let mut desk = files();
        carry_out(&touch, &mut desk, Some(system), &go);
        assert_eq!(desk.did, [action]);
    }
}

#[test]
fn one_more_can_be_chosen_by_its_number_if_it_is_in_a_list() {
    let mut desk = files();
    let Touched::Which(which) = says("show numbers", &mut desk) else {
        panic!("no numbers")
    };
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    for (text, did) in [("also click 2", Some(ControlId(2))), ("also click 3", None)] {
        let touch = read_number(text, &which).unwrap();
        desk.did.clear();
        let end = carry_out(&touch, &mut desk, Some(System::Mac), &go);
        let did: Vec<_> = did.into_iter().map(Action::Also).collect();
        assert_eq!(desk.did, did, "{text}: {end:?}");
    }
}

#[test]
fn other_sentences_with_also_are_no_clicks() {
    for text in [
        "also",
        "also click",
        "also select",
        "also send it to sam",
        "also double click it",
        "command",
        "control the lights",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}
