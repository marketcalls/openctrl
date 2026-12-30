//! Selecting more than one thing in a list.

use super::*;

const ICONS: &str = "
AXList Files
  AXList
    AXImage letter.txt
    AXImage photo.png
    AXImage invoice.pdf
AXButton Delete";

fn row(look: &Look, name: &str) -> ControlId {
    let is_it = |it: &&Control| it.role == Role::Row && it.name.contains(name);
    look.controls.iter().find(is_it).unwrap().id
}

/// The names of what a command would be done to, and what the person is asked before it.
fn bin(desk: &mut Desk) -> (Vec<String>, String) {
    let look = desk.look();
    let target = desk.mac.find(&to_the_trash(), &look).unwrap();
    let told = Told {
        words: Some("Tidy up.".into()),
        ..Told::default()
    };
    match Rules::default().judge(&to_the_trash(), &target, &told) {
        Verdict::Ask(question) => (target.selected, question.about),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_second_file_is_added_and_a_question_about_deleting_names_both() {
    let (mut desk, files) = Desk::new(FILES);
    desk.app.focus(&files[0]);
    fake::set(
        &files[0],
        "AXSelectedRows",
        Value::Many(vec![files[1].clone()]),
    );
    let look = desk.look();
    // The row, and the name in it.
    for photo in [row(&look, "photo"), id(&look, "photo.png")] {
        assert_eq!(desk.run(&look, Action::Also(photo)), Ok(None));
        let rows = files[0].many("AXSelectedRows");
        assert_eq!(rows, [files[1].clone(), files[7].clone()]);
    }
    // The second time there was nothing to do.
    assert_eq!(desk.sent(), ["set AXSelectedRows"]);
    let (selected, about) = bin(&mut desk);
    assert_eq!(selected, ["letter.txt", "photo.png"]);
    assert!(
        about.contains("letter.txt") && about.contains("photo.png"),
        "{about}"
    );
}

/// An icon is only a picture for the system. Without this, nobody could give it a number.
#[test]
fn an_icon_is_known_as_an_entry_of_its_list() {
    let (mut desk, _) = Desk::new(ICONS);
    let look = desk.look();
    let entries = look.controls.iter().filter(|it| it.in_list);
    let entries: Vec<_> = entries.map(|it| (it.role, it.name.as_str())).collect();
    let icons = ["letter.txt", "photo.png", "invoice.pdf"];
    assert_eq!(entries, icons.map(|it| (Role::Image, it)));
}

/// The list inside of the list is a part of the folder. What else is in it says nothing about this file.
#[test]
fn the_other_files_are_not_the_row_of_an_icon() {
    let (mut desk, _) = Desk::new(ICONS);
    let look = desk.look();
    let icons = look.controls.iter().filter(|it| it.role == Role::Image);
    let rows: Vec<_> = icons.map(|it| it.row.as_deref()).collect();
    assert_eq!(rows, [None, None, None]);
}

/// Icons are in no rows. There it is a click with Command held.
#[test]
fn a_second_icon_is_added_with_a_click() {
    let (mut desk, icons) = Desk::new(ICONS);
    desk.app.focus(&icons[1]);
    fake::set(
        &icons[1],
        "AXSelectedChildren",
        Value::Many(vec![icons[2].clone()]),
    );
    let look = desk.look();
    let invoice = id(&look, "invoice.pdf");
    for _ in 0..2 {
        assert_eq!(desk.run(&look, Action::Also(invoice)), Ok(None));
        let now = icons[1].many("AXSelectedChildren");
        assert_eq!(now, [icons[2].clone(), icons[4].clone()]);
    }
    assert_eq!(desk.sent().len(), 2, "one click, down and up");
    assert_eq!(bin(&mut desk).0, ["letter.txt", "invoice.pdf"]);
}

/// Otherwise the next step would copy or delete too little, and nobody would notice.
#[test]
fn a_list_that_lets_go_of_the_first_one_is_no_success() {
    let (mut desk, files) = Desk::new(FILES);
    let (list, photo) = (files[0].clone(), files[7].clone());
    fake::set(&list, "AXSelectedRows", Value::Many(vec![files[1].clone()]));
    let look = desk.look();
    let also = Action::Also(row(&look, "photo"));
    let target = desk.mac.find(&also, &look).unwrap();
    // It takes only one.
    fake::takes_only_the_last(&list);
    let end = desk.mac.act(approve(&also, &target), &Signal::default());
    assert_eq!(list.many("AXSelectedRows"), [photo]);
    let Err(Trouble::Failed(why)) = end else {
        panic!("{end:?}")
    };
    assert!(why.contains("did not select it together"), "{why}");
}

#[test]
fn only_things_in_a_list_can_be_added() {
    let (mut desk, _) = Desk::new(&format!("{FILES}\nAXImage Logo\nAXButton Save"));
    let look = desk.look();
    for name in ["Logo", "Save", "Delete"] {
        let end = desk.run(&look, Action::Also(id(&look, name)));
        assert!(matches!(end, Err(Trouble::Failed(_))), "{name}: {end:?}");
    }
    assert!(desk.sent().is_empty());
}

/// What the list shows in the field for the start.
fn now(desk: &mut Desk) -> String {
    let look = desk.look();
    let starts = id(&look, "starts");
    let field = look.controls.iter().find(|it| it.id == starts).unwrap();
    assert_eq!(field.role, Role::TextField);
    field.value.clone().unwrap()
}

/// The system's own field for a date and a time is no field for text: it takes a moment, and says nothing if it does not.
#[test]
fn a_date_is_shown_and_set_as_a_date() {
    let (mut desk, all) = Desk::new("AXDateTimeArea starts\nAXDateTimeArea\nAXButton Save");
    let starts = &all[0];
    let shows = |words: &str| fake::set(starts, "AXValue", dates::read(words, 0.0).unwrap());
    shows("2027-01-15 13:00");
    assert_eq!(now(&mut desk), "2027-01-15 13:00");

    type Way = fn(ControlId, &str) -> Action;
    let ways: [Way; 2] = [
        |field, text| Action::SetValue(field, text.into()),
        |field, text| Action::Type(field, text.into()),
    ];
    for way in ways {
        for (wanted, becomes) in [
            ("14:00", "2027-01-15 14:00"),
            ("2 pm", "2027-01-15 14:00"),
            ("2027-02-03", "2027-02-03 13:00"),
            ("Feb 3, 2027 at 9:30", "2027-02-03 09:30"),
            ("2027-01-15 13:00", "2027-01-15 13:00"),
        ] {
            shows("2027-01-15 13:00");
            let look = desk.look();
            let before = desk.sent().len();
            let done = desk.run(&look, way(id(&look, "starts"), wanted));
            // An app hears of every date that is set, also if it is the same.
            let times = usize::from(becomes != "2027-01-15 13:00");
            assert_eq!(desk.sent().len() - before, times, "{wanted}");
            assert_eq!(
                (done, now(&mut desk)),
                (Ok(None), becomes.into()),
                "{wanted}"
            );
        }
        for wanted in ["tomorrow", "", "14", "2027-02-30", "14:00\n"] {
            shows("2027-01-15 13:00");
            let look = desk.look();
            let done = desk.run(&look, way(id(&look, "starts"), wanted));
            let Err(Trouble::Failed(why)) = done else {
                panic!("{wanted}: {done:?}")
            };
            assert!(why.contains("2027-01-15 14:00"), "{why}");
            assert_eq!(now(&mut desk), "2027-01-15 13:00", "{wanted}");
        }
    }
    assert!(
        desk.sent().iter().all(|it| it == "set AXValue"),
        "{:?}",
        desk.sent()
    );
}

#[test]
fn a_part_of_a_date_is_replaced_and_a_date_that_stays_is_reported() {
    let (mut desk, all) = Desk::new("AXDateTimeArea starts");
    let before = dates::read("2027-01-15 13:00", 0.0).unwrap();
    fake::set(&all[0], "AXValue", before.clone());
    let look = desk.look();
    let later = Action::Replace {
        control: id(&look, "starts"),
        old: "13:00".into(),
        new: "15:30".into(),
    };
    assert_eq!(desk.run(&look, later), Ok(None));
    assert_eq!(now(&mut desk), "2027-01-15 15:30");

    let look = desk.look();
    fake::takes_quietly(&all[0]);
    let done = desk.run(&look, Action::SetValue(id(&look, "starts"), "8:00".into()));
    assert!(
        matches!(&done, Err(Trouble::Failed(why)) if why.contains("another")),
        "{done:?}"
    );
}
