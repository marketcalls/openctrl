//! Entries of a list that the app calls a text, a picture or a group.

use super::*;

fn entries(names: &[(Role, &str)]) -> Vec<Control> {
    let mut all = controls(names);
    for control in &mut all {
        control.in_list = true;
    }
    all
}

/// An open list of countries and some files, below a label that belongs to no list.
fn lists() -> Desk {
    let mut all = entries(&[
        (Role::Text, "Country"),
        (Role::Text, "India"),
        (Role::Text, "Indonesia"),
        (Role::Image, "photo.png"),
        (Role::Group, "Invoices"),
        (Role::Text, "Off"),
        (Role::Group, ""),
        (Role::Heading, "Files"),
    ]);
    all[0].in_list = false;
    all[5].enabled = false;
    Desk::new(all)
}

fn numbers(desk: &mut Desk) -> Numbered {
    match says("show numbers", desk) {
        Touched::Which(which) => which,
        other => panic!("{other:?}"),
    }
}

fn names_of(which: &Numbered) -> Vec<&str> {
    let Numbered::Controls(controls) = which else {
        panic!("{which:?}")
    };
    controls.iter().map(|it| it.name.as_str()).collect()
}

#[test]
fn every_entry_of_a_list_has_a_number() {
    let mut desk = lists();
    let which = numbers(&mut desk);
    let all = ["India", "Indonesia", "photo.png", "Invoices"];
    assert_eq!(names_of(&which), all);
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    for (text, action) in [
        ("1", Action::Press(ControlId(2))),
        ("double click 3", Action::DoubleClick(ControlId(4))),
        ("also click 4", Action::Also(ControlId(5))),
    ] {
        desk.did.clear();
        let touch = read_number(text, &which).unwrap();
        carry_out(&touch, &mut desk, Some(System::Mac), &go);
        assert_eq!(desk.did, [action], "{text}");
    }
}

/// The box of an entry and the link in it do the same.
#[test]
fn an_entry_with_a_link_of_its_name_has_one_number() {
    let mut all = entries(&[(Role::Link, "Report"), (Role::Group, "Report")]);
    all[0].in_list = false;
    all[1].place = Place {
        width: 700.0,
        height: 50.0,
        ..all[0].place
    };
    let mut desk = Desk::new(all);
    let Numbered::Controls(which) = numbers(&mut desk) else {
        panic!("no numbers")
    };
    assert_eq!(which.len(), 1);
    assert_eq!(which[0].role, Role::Link);
    // A star beside the name of a mail is something else than the mail.
    desk.controls[0].name = "Star".into();
    assert_eq!(numbers(&mut desk).places().len(), 2);
}

#[test]
fn an_entry_of_a_list_is_selected_by_its_name() {
    for (text, pressed) in [
        ("select India", "India"),
        ("choose photo.png", "photo.png"),
        ("pick invoices", "Invoices"),
    ] {
        let mut desk = lists();
        assert_eq!(says(text, &mut desk), done(&format!("Pressed {pressed}")));
        assert_eq!(desk.pressed(), [pressed]);
    }
    // A label is nothing to choose, and what is off cannot be chosen.
    for text in [
        "select country",
        "select off",
        "select files",
        "select indo",
    ] {
        let mut desk = lists();
        assert_eq!(says(text, &mut desk), Touched::Nothing, "{text}");
        assert!(desk.did.is_empty(), "{text}");
    }
}

/// A list can hold commands, too.
#[test]
fn what_an_entry_does_is_judged_like_a_click() {
    let rules = |action: &Action, target: &Target, told: &Told| {
        Rules::default().judge(action, target, told)
    };
    for role in [Role::Text, Role::Group, Role::Image] {
        for name in ["Delete account", "Send", "Pay"] {
            let mut desk = Desk::new(entries(&[(role, name)]));
            let touch = read(&format!("select {name}")).unwrap();
            let end = carry_out(&touch, &mut desk, Some(System::Mac), &rules);
            assert_eq!(end, Touched::Over(Outcome::Refused), "{role:?} {name}");
            assert!(desk.did.is_empty(), "{name}");
        }
    }
}
