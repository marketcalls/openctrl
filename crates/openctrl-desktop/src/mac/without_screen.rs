//! The whole way from a look to an input, through an app that only exists in the test. What changes at the wrong moment is the
//! point here. The same with a real app is in `on_screen`.

use super::fake::{self, Fake};
use super::*;
use ax::Value;
use openctrl_core::action::Keys;
use openctrl_core::safety::{Rules, Told, Verdict};
use openctrl_core::screen::{Field, Role, Unreadable};
use std::cell::Cell;
use std::env;
use std::rc::Rc;

mod apps;
mod browser;
mod calls;
mod clipboard;
mod drawing;
mod focus;
mod menus;
mod more;
mod pointer;
mod rows;
mod screenshots;
mod waiting;
mod windows;

struct Desk {
    app: Fake,
    mac: Mac,
}

impl Desk {
    /// With the menus that an app in English has.
    fn new(drawing: &str) -> (Desk, Vec<Element>) {
        let app = Fake::new();
        app.menu_bar(MENUS);
        let drawn = app.draw(drawing);
        let mut mac = Mac::new(&env::temp_dir().join("openctrl-no-notes"));
        mac.only = Some(fake::APP);
        (Desk { app, mac }, drawn)
    }

    fn look(&mut self) -> Look {
        self.mac.look(false).unwrap()
    }

    fn run(&mut self, look: &Look, action: Action) -> Result<Option<String>, Trouble> {
        let target = self.mac.find(&action, look)?;
        self.mac.act(approve(&action, &target), &Signal::default())
    }

    /// What was sent, without what it went to.
    fn sent(&self) -> Vec<String> {
        self.app.done().into_iter().map(|it| it.0).collect()
    }
}

const MENUS: &str = "
AXMenuBarItem Things
AXMenuBarItem File
  AXMenu
    AXMenuItem Save
    AXMenuItem Move to Trash
AXMenuBarItem View
  AXMenu
    AXMenuItem Bigger";

/// Like the list of a file manager. The name of a file can be changed there, so it stands in a field.
const FILES: &str = "
AXOutline Files
  AXRow
    AXCell
      AXTextField =letter.txt
    AXCell
      AXStaticText =Today
    AXButton Delete
  AXRow
    AXCell
      AXTextField =photo.png
    AXCell
      AXStaticText =Today
    AXButton Delete";

const MAIL: &str = "
AXTextField To=Sam
AXTextField Cc=Kim
AXTextField Subject=Lunch
AXTextArea Message=See you at 5
AXButton Send";

fn approve(action: &Action, target: &Target) -> Approved {
    let told = Told {
        words: Some("Try every control of this app.".into()),
        ..Told::default()
    };
    match Rules::default().judge(action, target, &told) {
        Verdict::Go(approved) => approved,
        Verdict::Ask(question) => question.person_said_yes(),
        Verdict::Never(why) => panic!("the rules do not allow it: {why}"),
    }
}

/// The control with this name or, if it has none, with this content.
fn id(look: &Look, called: &str) -> ControlId {
    let is_it = |it: &&Control| match it.name.as_str() {
        "" => it.value.as_deref() == Some(called),
        name => name == called,
    };
    let found = look.controls.iter().find(is_it);
    found
        .unwrap_or_else(|| panic!("no {called} in {:#?}", look.controls))
        .id
}

fn keys(key: &str, main: bool) -> Keys {
    Keys {
        key: key.into(),
        main,
        ..Keys::default()
    }
}

fn to_the_trash() -> Action {
    Action::Menu(vec!["File".into(), "Move to Trash".into()])
}

// Finding a control again

#[test]
fn the_file_that_moved_up_is_not_taken_for_the_one_that_went_away() {
    let (mut desk, files) = Desk::new(FILES);
    let look = desk.look();
    let letter = id(&look, "letter.txt");
    fake::remove(&files[1]);
    let bin = Action::Key(letter, keys("backspace", true));
    assert_eq!(desk.mac.find(&bin, &look), Err(Trouble::Gone));
}

#[test]
fn a_file_is_not_taken_for_another_one_that_the_app_shows_with_the_same_element() {
    let (mut desk, files) = Desk::new(FILES);
    let look = desk.look();
    let letter = id(&look, "letter.txt");
    fake::set(&files[3], "AXValue", fake::text("photo.png"));
    fake::remove(&files[7]);
    let bin = Action::Key(letter, keys("backspace", true));
    assert_eq!(desk.mac.find(&bin, &look), Err(Trouble::Gone));
    // The button beside the name is not the same one any more either.
    let delete = Action::Press(
        look.controls
            .iter()
            .find(|it| it.name == "Delete")
            .unwrap()
            .id,
    );
    assert_eq!(desk.mac.find(&delete, &look), Err(Trouble::Gone));
}

#[test]
fn a_new_file_above_does_not_get_what_was_meant_for_the_one_that_moved_down() {
    let (mut desk, files) = Desk::new(FILES);
    let look = desk.look();
    let letter = id(&look, "letter.txt");
    let delete = look
        .controls
        .iter()
        .find(|it| it.name == "Delete")
        .unwrap()
        .id;
    let new = fake::draw(
        &files[0],
        "
AXRow
  AXCell
    AXTextField =invoice.pdf
  AXCell
    AXStaticText =Today
  AXButton Delete",
    );
    fake::move_to_the_top(&new[0]);
    let bin = Action::Key(letter, keys("backspace", true));
    let mut find = |action| desk.mac.find(&action, &look).unwrap().control.unwrap();
    assert_eq!(find(bin).value.as_deref(), Some("letter.txt"));
    assert_eq!(
        find(Action::Press(delete)).row.as_deref(),
        Some("letter.txt Today")
    );
    // An app that draws its list again shows it with other elements. Then nothing is certain any more.
    fake::set(&files[0], "AXChildren", Value::Many(Vec::new()));
    fake::draw(
        &files[0],
        &["\nAXRow\n  AXTextField =photo.png", ROW_OF_LETTER].concat(),
    );
    for action in [
        Action::Key(letter, keys("backspace", true)),
        Action::Press(delete),
    ] {
        assert_eq!(desk.mac.find(&action, &look), Err(Trouble::Gone));
    }
}

const ROW_OF_LETTER: &str = "
AXRow
  AXCell
    AXTextField =letter.txt
  AXCell
    AXStaticText =Today
  AXButton Delete";

#[test]
fn a_button_beside_a_file_says_which_file_it_is() {
    let (mut desk, _) = Desk::new(FILES);
    let look = desk.look();
    let mut deletes = look.controls.iter().filter(|it| it.name == "Delete");
    let row = deletes.next().unwrap().row.as_deref();
    assert_eq!(row, Some("letter.txt Today"));
}

#[test]
fn a_long_message_that_moved_up_is_not_deleted_instead() {
    let message = |who: &str| {
        let text = format!("{who} writes: {}", "many words ".repeat(50));
        format!("  AXGroup\n    AXStaticText ={text}\n    AXButton Delete\n")
    };
    for list in ["AXList Messages", "AXGroup"] {
        let drawing = format!("{list}\n{}{}", message("Alice"), message("Bob"));
        let (mut desk, all) = Desk::new(&drawing);
        let look = desk.look();
        let alice = Action::Press(id(&look, "Delete"));
        assert!(desk.mac.find(&alice, &look).is_ok());
        fake::remove(&all[1]);
        let found = desk.mac.find(&alice, &look);
        assert_eq!(found, Err(Trouble::Gone), "{list}");
    }
}

#[test]
fn of_two_buttons_that_nothing_tells_apart_only_the_very_same_one_counts() {
    let (mut desk, all) = Desk::new("AXGroup\n  AXButton Delete\nAXGroup\n  AXButton Delete");
    let look = desk.look();
    let first = Action::Press(id(&look, "Delete"));
    assert!(desk.mac.find(&first, &look).is_ok());
    // Something else stands at its place now, and nothing says what it belongs to.
    fake::remove(&all[0]);
    assert!(desk.mac.find(&first, &look).is_err());
}

#[test]
fn a_control_from_a_look_that_is_long_gone_is_not_looked_for_by_its_name() {
    let (mut desk, _) = Desk::new(MAIL);
    let first = desk.look();
    let send = Action::Press(id(&first, "Send"));
    for _ in 1..LOOKS_KEPT {
        desk.look();
    }
    assert!(desk.mac.find(&send, &first).is_ok());
    desk.look();
    assert_eq!(desk.mac.find(&send, &first), Err(Trouble::Gone));
}

/// A list of mails on a large display, with a tick box, a star and a link for each.
#[test]
fn what_stands_lowest_in_a_full_window_can_be_pressed_too() {
    let mail = |number: u32| {
        format!(
            "AXGroup\n  AXCheckBox Choose {number}\n  AXButton Star {number}\n  AXLink Mail {number}\n"
        )
    };
    let mails: String = (1..=80).map(mail).collect();
    let (mut desk, _) = Desk::new(&mails);
    fake::set(&desk.app.window, "AXSize", Value::Size(900.0, 20_000.0));
    let look = desk.look();
    assert!(!look.cut);
    let last = Action::Press(id(&look, "Star 80"));
    assert_eq!(desk.run(&look, last), Ok(None));
    assert_eq!(desk.sent(), ["AXPress"]);
}

// What is around it

#[test]
fn a_recipient_that_did_not_answer_makes_the_message_incomplete() {
    let (mut desk, mail) = Desk::new(MAIL);
    let look = desk.look();
    let send = Action::Press(id(&look, "Send"));
    let whole = desk.mac.find(&send, &look).unwrap();
    assert!(whole.around.contains(&"Kim".into()));
    assert!(whole.complete && !whole.certain);

    fake::answer(&mail[1], "AXValue", Err(Failed::NoAnswer));
    let half = desk.mac.find(&send, &look).unwrap();
    assert!(!half.around.contains(&"Kim".into()));
    assert!(!half.complete);
}

#[test]
fn a_dialog_whose_text_did_not_answer_is_not_judged_at_all() {
    let dialog = "AXSheet\n  AXStaticText =Delete 3 files?\n  AXButton OK";
    let (mut desk, all) = Desk::new(dialog);
    let look = desk.look();
    let ok = Action::Press(id(&look, "OK"));
    assert!(desk.mac.find(&ok, &look).unwrap().certain);
    fake::answer(&all[1], "AXValue", Err(Failed::NoAnswer));
    assert_eq!(desk.mac.find(&ok, &look), Err(Trouble::NoAnswer));
}

#[test]
fn a_text_that_nobody_can_read_makes_a_dialog_incomplete_but_not_useless() {
    let (mut desk, all) = Desk::new("AXSheet\n  AXStaticText =Delete 3 files?\n  AXButton OK");
    let look = desk.look();
    fake::answer(&all[1], "AXValue", Err(Failed::Unreadable));
    let target = desk
        .mac
        .find(&Action::Press(id(&look, "OK")), &look)
        .unwrap();
    assert!(target.certain && !target.complete);
}

#[test]
fn a_dialog_names_its_empty_boxes() {
    let dialog = "AXSheet\n  AXCheckBox History\n  AXCheckBox Passwords\n  AXButton OK";
    let (mut desk, all) = Desk::new(dialog);
    for (element, ticked) in [(&all[1], true), (&all[2], false)] {
        fake::set(element, "AXValue", Value::Flag(ticked));
    }
    let look = desk.look();
    let ok = Action::Press(id(&look, "OK"));
    let target = desk.mac.find(&ok, &look).unwrap();
    assert_eq!(target.unticked, ["Passwords"]);
    assert_eq!(target.ticked, ["History"]);
}

#[test]
fn a_form_in_a_window_that_is_a_dialog_does_not_hide_the_question() {
    let drawing = "
AXStaticText =Delete your account?
AXForm
  AXTextField Reason=
  AXButton OK";
    let kinds = [
        ("AXSubrole", fake::text("AXDialog")),
        ("AXModal", Value::Flag(true)),
    ];
    for (name, kind) in kinds {
        let (mut desk, _) = Desk::new(drawing);
        fake::set(&desk.app.window, name, kind);
        let look = desk.look();
        assert!(look.window.as_ref().unwrap().dialog);
        let ok = Action::Press(id(&look, "OK"));
        let target = desk.mac.find(&ok, &look).unwrap();
        assert!(target.certain && target.complete);
        assert_eq!(
            target.around[..2],
            ["Things", "Delete your account?"],
            "{name}"
        );
    }
}

#[test]
fn a_dialog_with_more_files_than_openctrl_reads_can_be_used_but_is_not_complete() {
    let (mut desk, all) =
        Desk::new("AXStaticText =Open which one?\nAXOutline Files\nAXButton Open");
    fake::set(&desk.app.window, "AXSubrole", fake::text("AXDialog"));
    let rows = fake::draw(&all[1], &"AXRow\n  AXTextField =letter.txt\n".repeat(300));
    fake::set(
        &all[1],
        "AXVisibleRows",
        Value::Many(vec![rows[0].clone(), rows[2].clone()]),
    );
    fake::set(&all[2], "AXPosition", Value::Point(10.0, 800.0));
    let look = desk.look();
    let target = desk
        .mac
        .find(&Action::Press(id(&look, "Open")), &look)
        .unwrap();
    assert!(target.certain && !target.complete);
    assert!(target.around.contains(&"Open which one?".into()));
}

/// Otherwise an AI says that there is no mail from the landlord, although it only saw the newest ones.
#[test]
fn a_list_says_where_it_goes_on() {
    let rows = "  AXRow\n    AXStaticText =Mail\n".repeat(6);
    // What stands behind the rows is none.
    let drawing = format!("AXTable Mails\n{rows}  AXColumn From\n  AXGroup Header");
    let sides = |visible: std::ops::Range<usize>| {
        let (mut desk, all) = Desk::new(&drawing);
        let visible = visible.map(|it| all[1 + 2 * it].clone()).collect();
        fake::set(&all[0], "AXVisibleRows", Value::Many(visible));
        let look = desk.look();
        let list = look.controls.iter().find(|it| it.name == "Mails").unwrap();
        (list.beyond.above, list.beyond.below)
    };
    assert_eq!(sides(0..2), (false, true));
    assert_eq!(sides(2..4), (true, true));
    assert_eq!(sides(4..6), (true, false));
    assert_eq!(sides(0..6), (false, false));
}

/// The sum of the rows in view is not the total.
#[test]
fn a_long_table_is_read_to_its_end() {
    let row = |at| {
        format!(
            "  AXRow\n    AXCell\n      AXStaticText =Row {at}\n    AXCell\n      AXStaticText =12\n"
        )
    };
    let rows: String = (0..320).map(row).collect();
    let (mut desk, all) = Desk::new(&format!("AXTable Amounts\n{rows}"));
    // In the middle
    let visible = (100..103).map(|it| all[1 + 5 * it].clone()).collect();
    fake::set(&all[0], "AXVisibleRows", Value::Many(visible));
    let look = desk.look();
    let table = id(&look, "Amounts");
    let text = desk.run(&look, Action::ReadText(table)).unwrap().unwrap();
    let lines: Vec<_> = text.lines().skip(1).collect();
    assert_eq!(lines.len(), 320, "{text}");
    assert_eq!((lines[0], lines[319]), ("Row 0 | 12", "Row 319 | 12"));
    // If it does not fit, it begins where the person looks, and what comes next is below it.
    let words = |at| format!("{at} {}", "very long words ".repeat(400));
    for at in 0..320 {
        fake::set(&all[3 + 5 * at], "AXValue", Value::Text(words(at)));
    }
    let look = desk.look();
    let long = Action::ReadText(id(&look, "Amounts"));
    let text = desk.run(&look, long).unwrap().unwrap();
    let lines: Vec<_> = text.lines().collect();
    let first = |at: usize| lines[at].split(' ').next().unwrap_or_default();
    assert_eq!(lines[0], "Amounts");
    assert!(lines[1].contains("left out"), "{}", lines[1]);
    assert_eq!((first(2), first(3), first(4)), ("0", "100", "101"));
    assert_eq!(lines.last(), Some(&"\u{2026}"));
    assert!((50..70).contains(&lines.len()), "{}", lines.len());
    assert!(lines[lines.len() - 2].ends_with(" | 12"));
    // At the limit, what was read stays, and no row is there in part.
    let limits = |by_row| super::read::Limits {
        by_row,
        ..super::read::Limits::new(Duration::from_secs(60), 60, true)
    };
    let read = |by_row| {
        let read = super::read::read(&all[0], None, &limits(by_row)).unwrap();
        let lines = crate::seen::around::reading(&read.nodes, 0);
        (read.complete, lines[1..].to_vec())
    };
    let (is_whole, lines) = read(true);
    assert!(!is_whole);
    assert!((8..12).contains(&lines.len()), "{lines:?}");
    assert!(lines.iter().all(|it| it.ends_with(" | 12")), "{lines:?}");
    // Two looks at a window show the same.
    let (is_whole, lines) = read(false);
    assert!(!is_whole);
    assert_eq!(lines.len(), 3, "{lines:?}");
}

/// "Add these up" is about them. An empty cell does not hold the word "selected".
#[test]
fn the_selected_cells_of_a_sheet_are_known() {
    let drawing = "AXTable Budget\n  AXRow\n    AXCell B2=100\n    AXCell C2\n    AXCell D2=7";
    let (mut desk, all) = Desk::new(drawing);
    for cell in &all[2..4] {
        fake::set(cell, "AXSelected", Value::Flag(true));
    }
    let look = desk.look();
    let cell = |name| look.controls.iter().find(|it| it.name == name).unwrap();
    assert!(cell("B2").selected && cell("C2").selected && !cell("D2").selected);
    assert_eq!(cell("B2").value.as_deref(), Some("100"));
    assert_eq!(cell("C2").value.as_deref().unwrap_or_default(), "");
    let table = Action::ReadText(id(&look, "Budget"));
    let text = desk.run(&look, table).unwrap().unwrap();
    assert!(
        text.contains("B2: 100") && !text.contains("selected"),
        "{text}"
    );
}

/// Not every list says which rows can be seen. It may have no name either, and has to be in the list of controls all the same.
#[test]
fn a_list_goes_on_where_its_rows_are_out_of_view() {
    let rows = "    AXGroup\n      AXStaticText =Mail\n".repeat(6);
    let put = |element: &Element, y: f64, height: f64| {
        fake::set(element, "AXPosition", Value::Point(0.0, y));
        fake::set(element, "AXSize", Value::Size(200.0, height));
    };
    for (kind, role) in [("AXList", Role::List), ("AXTable", Role::Table)] {
        let (mut desk, all) = Desk::new(&format!("AXScrollArea\n  {kind}\n{rows}"));
        put(&all[0], 100.0, 40.0);
        put(&all[1], 80.0, 120.0);
        for (at, parts) in (0u8..).zip(all[2..].chunks(2)) {
            for part in parts {
                put(part, 80.0 + 20.0 * f64::from(at), 20.0);
            }
        }
        let look = desk.look();
        let on = look.controls.iter().filter(|it| it.beyond.is_any());
        let on: Vec<_> = on.collect();
        let [list] = on[..] else { panic!("{on:?}") };
        assert_eq!((list.role, list.name.as_str()), (role, ""));
        assert!(list.beyond.above && list.beyond.below);
    }
}

#[test]
fn a_person_who_is_scrolled_out_of_view_still_gets_the_message() {
    let drawing = "
AXTable To
  AXRow
    AXStaticText =Ann
  AXRow
    AXStaticText =Ben
  AXRow
    AXStaticText =Cleo
AXTextArea Message=At 5
AXButton Send";
    let (mut desk, all) = Desk::new(drawing);
    fake::set(&all[0], "AXVisibleRows", Value::Many(vec![all[3].clone()]));
    assert!(!desk.look().cut);
    let look = desk.look();
    assert!(!look.controls.iter().any(|it| it.name == "Ann"));
    let send = Action::Press(id(&look, "Send"));
    let target = desk.mac.find(&send, &look).unwrap();
    assert!(target.complete);
    let expected = [
        "Things", "To", "Ann", "Ben", "Cleo", "Message", "At 5", "Send",
    ];
    assert_eq!(target.around, expected);
    fake::answer(&all[6], "AXValue", Err(Failed::NoAnswer));
    let target = desk.mac.find(&send, &look).unwrap();
    assert!(!target.complete);
    assert_eq!(
        target.around,
        ["Things", "To", "Ben", "Message", "At 5", "Send"]
    );
}

/// "Gone" would send the AI looking for another button, although this one is still there.
#[test]
fn an_app_that_got_slow_is_not_taken_for_one_that_changed() {
    let (mut desk, mail) = Desk::new(MAIL);
    let look = desk.look();
    let send = Action::Press(id(&look, "Send"));
    let target = desk.mac.find(&send, &look).unwrap();
    let to = mail[1].get("AXValue").unwrap();
    fake::answer(&mail[1], "AXValue", Err(Failed::NoAnswer));
    let result = desk.mac.act(approve(&send, &target), &Signal::default());
    assert_eq!((result, desk.sent().len()), (Err(Trouble::Slow), 0));

    // As soon as it answers again, the same step works.
    fake::set(&mail[1], "AXValue", to);
    let target = desk.mac.find(&send, &look).unwrap();
    let result = desk.mac.act(approve(&send, &target), &Signal::default());
    assert_eq!((result, desk.sent().len()), (Ok(None), 1));
}

/// Nothing was sent yet, so nobody has to be asked what came of it.
#[test]
fn a_dialog_that_got_slow_after_the_yes_gets_nothing() {
    let dialog = "AXSheet\n  AXStaticText =Delete 3 files?\n  AXButton OK";
    let (mut desk, all) = Desk::new(dialog);
    let look = desk.look();
    let ok = Action::Press(id(&look, "OK"));
    let target = desk.mac.find(&ok, &look).unwrap();
    fake::answer(&all[1], "AXValue", Err(Failed::NoAnswer));
    let result = desk.mac.act(approve(&ok, &target), &Signal::default());
    assert_eq!((result, desk.sent().len()), (Err(Trouble::Slow), 0));
}

#[test]
fn a_control_in_a_part_that_does_not_answer_is_not_called_gone() {
    let (mut desk, all) = Desk::new("AXGroup Bar\n  AXButton Save\nAXButton Close");
    let whole = desk.look();
    let save = Action::Press(id(&whole, "Save"));
    fake::answer(&all[0], "AXChildren", Err(Failed::NoAnswer));
    assert_eq!(desk.mac.find(&save, &whole), Err(Trouble::Slow));
    // It is not there, and everything else could be read.
    fake::set(&all[0], "AXChildren", Value::Many(Vec::new()));
    assert_eq!(desk.mac.find(&save, &whole), Err(Trouble::Gone));
}

/// A long list says nothing about how fast the app is.
#[test]
fn only_time_makes_a_reading_late_and_not_its_length() {
    let (desk, _) = Desk::new("AXButton One\nAXButton Two");
    let window = desk.app.window.clone();
    let read = |time, most| read::read(&window, None, &Limits::new(time, most, true)).unwrap();
    let second = Duration::from_secs(1);
    let seen = [(second, 100), (second, 2), (Duration::ZERO, 100)].map(|(time, most)| {
        let read = read(time, most);
        (read.complete, read.cut, read.late)
    });
    let expected = [
        (true, false, false),
        (false, true, false),
        (false, true, true),
    ];
    assert_eq!(seen, expected);
}

/// With an app that never tells everything, "slow" would send the AI back to the same button for ever.
#[test]
fn a_part_that_never_answered_does_not_hide_what_is_gone() {
    let (mut desk, all) = Desk::new("AXButton Save\nAXGroup Bar\n  AXButton Close");
    fake::answer(&all[1], "AXChildren", Err(Failed::NoAnswer));
    let half = desk.look();
    assert!(half.cut);
    let save = Action::Press(id(&half, "Save"));
    fake::set(&all[0], "AXTitle", fake::text("Delete"));
    assert_eq!(desk.mac.find(&save, &half), Err(Trouble::Gone));
}

/// A key or a text takes the place of what is selected, and the rules have to know what gets lost.
#[test]
fn the_rules_hear_what_is_selected_where_a_key_goes() {
    let (mut desk, all) = Desk::new(
        "
AXTextArea Body=Dear Sam, see you at five
AXTextArea Note=Milk
AXTextField Password=open sesame
AXButton Send",
    );
    desk.app.focus(&all[0]);
    fake::set(&all[0], "AXSelectedText", fake::text("see you at five"));
    fake::set(&all[1], "AXSelectedText", fake::text(""));
    fake::set(&all[2], "AXSelectedText", fake::text("sesame"));
    let look = desk.look();
    let (body, note) = (id(&look, "Body"), id(&look, "Note"));
    let mut selected = |action: &Action| desk.mac.find(action, &look).unwrap().selected_text;
    let there = Some("see you at five".to_owned());
    assert_eq!(selected(&Action::Key(body, keys("delete", false))), there);
    assert_eq!(selected(&Action::Type(body, "Hi".into())), there);
    // Not what is selected somewhere else, and never a password.
    assert_eq!(selected(&Action::Key(note, keys("delete", false))), None);
    let password = id(&look, "Password");
    let secret = Action::Key(password, keys("delete", false));
    assert_eq!(selected(&secret), None);
    assert_eq!(selected(&Action::Press(id(&look, "Send"))), None);
}

#[test]
fn a_field_that_did_not_say_what_it_is_for_is_not_read() {
    for name in ["AXSubrole", "AXTitle"] {
        let (mut desk, all) = Desk::new("AXTextField Code=open sesame\nAXButton Send");
        desk.app.focus(&all[0]);
        fake::set(&all[0], "AXSelectedText", fake::text("sesame"));
        assert_eq!(desk.look().selection.as_deref(), Some("sesame"));
        fake::answer(&all[0], name, Err(Failed::NoAnswer));
        let look = desk.look();
        assert!(!format!("{look:?}").contains("sesame"), "{name}");
        let target = desk
            .mac
            .find(&Action::Press(id(&look, "Send")), &look)
            .unwrap();
        assert!(!format!("{target:?}").contains("sesame"), "{name}");
        assert!(!target.complete);
    }
}

#[test]
fn a_yes_for_a_message_counts_although_the_chat_goes_on() {
    let chat = "
AXList Chat
  AXGroup
    AXStaticText =Hi
  AXGroup
    AXStaticText =Lunch?
AXTextArea Message=At 5
AXButton Send";
    let (mut desk, all) = Desk::new(chat);
    let look = desk.look();
    let send = Action::Press(id(&look, "Send"));
    let target = desk.mac.find(&send, &look).unwrap();
    let places = [5, 6].map(|it| all[it].get("AXPosition").unwrap());
    fake::draw(&all[0], "AXGroup\n  AXStaticText =Where?");
    // As in every chat, the message stays where it is.
    for (index, place) in [5, 6].into_iter().zip(places) {
        fake::set(&all[index], "AXPosition", place);
    }
    let result = desk.mac.act(approve(&send, &target), &Signal::default());
    assert_eq!(
        (result, desk.sent()),
        (Ok(None), vec!["AXPress".to_string()])
    );

    // Another message, or one more person, is something else.
    let target = desk.mac.find(&send, &look).unwrap();
    fake::set(&all[5], "AXValue", fake::text("At 6"));
    let result = desk.mac.act(approve(&send, &target), &Signal::default());
    assert_eq!((result, desk.sent().len()), (Err(Trouble::Gone), 1));
}

#[test]
fn the_button_that_return_presses_has_to_say_what_it_is() {
    let (mut desk, mail) = Desk::new(MAIL);
    let look = desk.look();
    let subject = id(&look, "Subject");
    let send = Action::Key(subject, keys("return", false));
    let window = desk.app.window.clone();
    fake::set(&window, "AXDefaultButton", Value::One(mail[4].clone()));
    // A new line in a text is Return, too.
    let typed = Action::Type(subject, "a\n".into());
    for action in [&send, &typed, &replace(subject, "a", "b\n")] {
        let target = desk.mac.find(action, &look).unwrap();
        assert_eq!(target.pressed_by_key.unwrap().name, "Send", "{action:?}");
    }
    for action in [
        Action::Type(subject, "a".into()),
        replace(subject, "\n", "b"),
    ] {
        let target = desk.mac.find(&action, &look).unwrap();
        assert_eq!(target.pressed_by_key, None, "{action:?}");
    }
    fake::answer(&window, "AXDefaultButton", Err(Failed::NoAnswer));
    assert_eq!(desk.mac.find(&send, &look), Err(Trouble::NoAnswer));
}

#[test]
fn a_shortcut_is_not_pressed_before_the_menus_have_told_what_it_does() {
    let (mut desk, _) = Desk::new(MAIL);
    let look = desk.look();
    let shortcut = Action::Key(id(&look, "Subject"), keys("d", true));
    assert!(desk.mac.find(&shortcut, &look).is_ok());
    fake::answer(&desk.app.app, "AXMenuBar", Err(Failed::NoAnswer));
    assert_eq!(desk.mac.find(&shortcut, &look), Err(Trouble::NoAnswer));
}

/// The system takes them before any app does, so nothing would happen and nobody would hear why.
#[test]
fn keys_that_belong_to_the_system_are_not_pressed() {
    let with_control = |key: &str| Keys {
        other: true,
        ..keys(key, false)
    };
    let (mut desk, drawn) =
        Desk::new("AXTextArea Body=Dear Sam\nAXCell B2\nAXButton Send\nAXSlider Volume");
    let look = desk.look();
    let mut press =
        |name: &str, keys: Keys| desk.mac.find(&Action::Key(id(&look, name), keys), &look);
    for (name, keys) in [
        ("Body", keys("tab", true)),
        ("Send", keys("tab", true)),
        ("Body", keys("space", true)),
        ("Send", with_control("left")),
        ("Send", with_control("up")),
    ] {
        let Err(Trouble::Failed(why)) = press(name, keys.clone()) else {
            panic!("{name} {keys:?}")
        };
        assert!(why.contains("The Mac itself takes these keys"), "{why}");
    }
    for key in ["3", "4", "5"] {
        let keys = Keys {
            shift: true,
            ..keys(key, true)
        };
        let Err(Trouble::Failed(why)) = press("Send", keys) else {
            panic!("{key}")
        };
        assert!(
            why.contains("steps of its own that save a screenshot"),
            "{why}"
        );
    }
    // In a text they go to the beginning or the end of a line if the person has turned the others off.
    for (name, keys) in [
        ("Body", with_control("left")),
        ("B2", with_control("left")),
        ("Send", keys("tab", false)),
        ("Send", keys("space", false)),
        ("Send", with_control("tab")),
        ("Send", keys("left", true)),
        (
            "Send",
            Keys {
                other: true,
                ..keys("left", true)
            },
        ),
    ] {
        assert!(press(name, keys.clone()).is_ok(), "{name} {keys:?}");
    }
    drop(drawn);
}

#[test]
fn the_draft_and_the_recipients_are_told_by_their_fields() {
    let secret = "\nAXTextField Password=open sesame";
    let (mut desk, _) = Desk::new(&format!("{MAIL}{secret}"));
    let look = desk.look();
    let target = desk
        .mac
        .find(&Action::Press(id(&look, "Send")), &look)
        .unwrap();
    let field = |name: &str, content: &str| Field {
        name: name.into(),
        content: content.into(),
    };
    assert_eq!(
        target.fields,
        [
            field("To", "Sam"),
            field("Cc", "Kim"),
            field("Subject", "Lunch"),
            field("Message", "See you at 5"),
            field("Password", "")
        ]
    );
}

#[test]
fn a_payment_page_inside_a_shop_is_named() {
    let shop = "
AXWebArea
  AXButton Back
  AXGroup
    AXWebArea
      AXTextField Card number=
      AXWebArea
        AXTextField Code=";
    let (mut desk, all) = Desk::new(shop);
    let url = |it: usize, url: &str| fake::set(&all[it], "AXURL", fake::text(url));
    url(0, "https://shop.example.com/pay");
    url(3, "https://pay.example.net/card");
    let look = desk.look();
    let mut find = |name: &str| {
        desk.mac
            .find(&Action::Press(id(&look, name)), &look)
            .unwrap()
    };

    let card = find("Card number");
    let address = card.window.unwrap().address;
    assert_eq!(address, Some(Ok("https://shop.example.com/pay".into())));
    assert_eq!(
        card.inner_pages,
        [Ok("https://pay.example.net/card".into())]
    );
    // The innermost one does not say where it comes from.
    let mut code = find("Code").inner_pages;
    code.retain(Result::is_err);
    assert_eq!(code, [Err(Unreadable)]);
    assert_eq!(find("Back").inner_pages, []);
}

// What a menu command would reach

#[test]
fn a_command_names_the_files_that_are_selected_and_counts_only_for_them() {
    let (mut desk, files) = Desk::new(FILES);
    desk.app.focus(&files[0]);
    let choose = |rows: &[usize]| {
        let rows = rows.iter().map(|&it| files[it].clone()).collect();
        fake::set(&files[0], "AXSelectedRows", Value::Many(rows));
    };
    choose(&[1]);
    let look = desk.look();
    let one = desk.mac.find(&to_the_trash(), &look).unwrap();
    assert_eq!(one.selected, ["letter.txt"]);
    // The person thinks about the question, and in the meantime more files get selected.
    choose(&[1, 7]);
    let result = desk
        .mac
        .act(approve(&to_the_trash(), &one), &Signal::default());
    assert_eq!(result, Err(Trouble::Gone));
    assert_eq!(desk.sent(), Vec::<String>::new());

    let two = desk.mac.find(&to_the_trash(), &look).unwrap();
    assert_eq!(two.selected, ["letter.txt", "photo.png"]);
    let result = desk
        .mac
        .act(approve(&to_the_trash(), &two), &Signal::default());
    assert_eq!(
        (result, desk.sent()),
        (Ok(None), vec!["AXPress".to_string()])
    );
}

// Cells

const SHEET: &str = "
AXTable Sheet 1
  AXRow
    AXCell B2=100
    AXCell C2";

#[test]
fn text_goes_into_the_cell_of_a_sheet_that_has_the_focus() {
    let (mut desk, drawn) = Desk::new(SHEET);
    desk.app.focus(&drawn[3]);
    let look = desk.look();
    let (b2, c2) = (id(&look, "B2"), id(&look, "C2"));
    let shown = |id| look.controls.iter().find(|it| it.id == id).unwrap();
    assert_eq!(shown(b2).value.as_deref(), Some("100"));
    assert!(shown(c2).focused);
    assert_eq!(desk.run(&look, Action::Type(c2, "80".into())), Ok(None));
    assert_eq!(drawn[3].text("AXValue").as_deref(), Some("80"));
    // Another one that does not take the focus gets nothing.
    fake::never_has_the_focus(&drawn[2]);
    let done = desk.run(&look, Action::Type(b2, "120".into()));
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    assert_eq!(drawn[2].text("AXValue").as_deref(), Some("100"));
}

/// There a letter is a command, such as one that deletes the message. A website can also give its rows any names it likes.
#[test]
fn the_cell_of_any_other_list_takes_no_text() {
    let inbox = "AXTable Inbox\n  AXRow\n    AXCell Q3\n    AXCell Today";
    let page = "AXWebArea\n  AXTable Inbox\n    AXRow\n      AXCell Q3\n      AXCell R3";
    for (drawing, cell) in [(inbox, 2), (page, 3)] {
        let (mut desk, drawn) = Desk::new(drawing);
        fake::set(&drawn[0], "AXURL", fake::text("https://example.com/"));
        desk.app.focus(&drawn[cell]);
        let look = desk.look();
        let shown = look.controls.iter().find(|it| it.name.starts_with("Q3"));
        let hash = Action::Type(shown.unwrap().id, "#".into());
        let none = Err(Trouble::Failed("This control takes no text.".into()));
        assert_eq!(desk.run(&look, hash), none, "{drawing}");
        assert_eq!(desk.sent(), [""; 0]);
    }
}

/// Whether each of these runs something: a double click on a file, Return with files selected, and a menu command for them.
#[test]
fn an_app_in_the_file_manager_is_known_although_its_ending_is_hidden() {
    let files = "
AXOutline Files
  AXRow
    AXCell
      AXTextField =Letter
  AXRow
    AXCell
      AXTextField =Setup
  AXRow
    AXCell
      AXTextField =Other";
    let (mut desk, all) = Desk::new(files);
    let [letter, setup, other] = [1, 4, 7];
    let say = |row: usize, name: &str, what: &str| {
        fake::set(&all[row + 2], name, fake::text(what));
    };
    say(letter, "AXURL", "file:///Volumes/Disk/Letter.txt");
    say(setup, "AXURL", "file:///Volumes/Disk/Setup.app/");
    // Without an address nobody knows, unless the name shows that it is a program.
    say(other, "AXFilename", "Other.txt");
    desk.app.focus(&all[0]);
    desk.app.is_app("com.apple.finder");
    let look = desk.look();
    let runs = |desk: &mut Desk, action: &Action| desk.mac.find(action, &look).unwrap().runs;

    for (name, wanted) in [
        ("Letter", Some(false)),
        ("Setup", Some(true)),
        ("Other", None),
    ] {
        let open = Action::DoubleClick(id(&look, name));
        assert_eq!(runs(&mut desk, &open), wanted, "{name}");
    }
    for (rows, wanted) in [
        (vec![], None),
        (vec![letter], Some(false)),
        (vec![letter, setup], Some(true)),
        (vec![letter, other], None),
    ] {
        let chosen = rows.iter().map(|&it| all[it].clone()).collect();
        fake::set(&all[0], "AXSelectedRows", Value::Many(chosen));
        // What is selected counts, and not the row that the key is meant for.
        let open = Action::Key(id(&look, "Letter"), keys("return", false));
        assert_eq!(runs(&mut desk, &open), wanted, "{rows:?}");
        assert_eq!(runs(&mut desk, &to_the_trash()), wanted, "{rows:?}");
    }
    say(other, "AXFilename", "Other.command");
    let open = Action::DoubleClick(id(&look, "Other"));
    assert_eq!(runs(&mut desk, &open), Some(true));

    // In every other app a double click opens a message or a row.
    desk.app.is_app("com.example.mail");
    let open = Action::DoubleClick(id(&look, "Setup"));
    assert_eq!(runs(&mut desk, &open), None);
}

#[test]
fn something_selected_without_a_readable_name_is_not_left_out() {
    let (mut desk, files) = Desk::new(FILES);
    desk.app.focus(&files[3]);
    let rows = vec![files[1].clone(), files[7].clone()];
    fake::set(&files[0], "AXSelectedRows", Value::Many(rows));
    fake::answer(&files[7], "AXRole", Err(Failed::NoAnswer));
    let look = desk.look();
    let target = desk.mac.find(&to_the_trash(), &look).unwrap();
    assert_eq!(target.selected, ["letter.txt", ""]);
}

#[test]
fn of_very_many_selected_files_the_target_says_that_there_are_more() {
    let (mut desk, all) = Desk::new("AXOutline Files");
    let drawing: String = (0..130)
        .map(|it| format!("AXRow\n  AXTextField =file {it}\n"))
        .collect();
    let drawn = fake::draw(&all[0], &drawing);
    let mut rows: Vec<_> = drawn.into_iter().step_by(2).collect();
    desk.app.focus(&all[0]);
    let mut selected = |rows: &[Element]| {
        fake::set(&all[0], "AXSelectedRows", Value::Many(rows.to_vec()));
        let look = desk.look();
        desk.mac.find(&to_the_trash(), &look).unwrap().selected
    };
    let names = selected(&rows);
    assert_eq!(
        (names.len(), names[0].as_str(), names[99].as_str()),
        (100, "file 0", "")
    );
    rows.truncate(100);
    assert_eq!(selected(&rows).last().unwrap(), "file 99");
}

#[test]
fn a_list_that_does_not_say_what_is_selected_is_an_error() {
    let (mut desk, files) = Desk::new(FILES);
    desk.app.focus(&files[0]);
    let look = desk.look();
    assert_eq!(
        desk.mac.find(&to_the_trash(), &look).unwrap().selected,
        [""; 0]
    );
    fake::answer(&files[0], "AXSelectedRows", Err(Failed::NoAnswer));
    assert_eq!(
        desk.mac.find(&to_the_trash(), &look),
        Err(Trouble::NoAnswer)
    );
}

#[test]
fn a_key_does_not_go_to_what_a_list_selects_when_it_gets_the_focus() {
    let (mut desk, files) = Desk::new(&format!("{FILES}\nAXButton Back"));
    desk.app.focus(files.last().unwrap());
    let look = desk.look();
    let bin = Action::Key(id(&look, "letter.txt"), keys("backspace", true));
    let target = desk.mac.find(&bin, &look).unwrap();
    assert_eq!(target.selected, [""; 0]);
    let (list, photo) = (files[0].clone(), files[7].clone());
    // After it was found again, when the focus is there.
    fake::when_asked(&files[3], "AXSelectedTextRange", move || {
        fake::set(&list, "AXSelectedRows", Value::Many(vec![photo]));
    });
    let result = desk.mac.act(approve(&bin, &target), &Signal::default());
    assert_eq!(result, Err(Trouble::Gone));
    assert!(
        !desk.sent().iter().any(|it| it.starts_with("key")),
        "{:?}",
        desk.sent()
    );
}

#[test]
fn a_yes_ends_when_the_window_shows_another_folder() {
    let (mut desk, _) = Desk::new("AXStaticText =Nothing here");
    let look = desk.look();
    let target = desk.mac.find(&to_the_trash(), &look).unwrap();
    fake::set(&desk.app.window, "AXTitle", fake::text("Other things"));
    let result = desk
        .mac
        .act(approve(&to_the_trash(), &target), &Signal::default());
    assert_eq!((result, desk.sent().len()), (Err(Trouble::Gone), 0));
}

// Directly before an input

#[test]
fn a_menu_command_goes_nowhere_if_another_window_came_to_the_front() {
    let (mut desk, _) = Desk::new("AXStaticText =Draft");
    let look = desk.look();
    let target = desk.mac.find(&to_the_trash(), &look).unwrap();
    // While openctrl reads the window, after it has checked which one is in front.
    fake::when_asked(&desk.app.window, "AXChildren", || {
        fake::window("Something new");
    });
    let result = desk
        .mac
        .act(approve(&to_the_trash(), &target), &Signal::default());
    assert!(matches!(result, Err(Trouble::LostFocus(_))), "{result:?}");
    assert_eq!(desk.sent(), Vec::<String>::new());
}

#[test]
fn a_menu_command_goes_nowhere_if_the_focus_moved() {
    let (mut desk, mail) = Desk::new(MAIL);
    desk.app.focus(&mail[2]);
    let look = desk.look();
    let target = desk.mac.find(&to_the_trash(), &look).unwrap();
    // While the person thinks.
    desk.app.focus(&mail[3]);
    let result = desk
        .mac
        .act(approve(&to_the_trash(), &target), &Signal::default());
    assert_eq!(result, Err(Trouble::Gone));

    // At the last moment.
    let target = desk.mac.find(&to_the_trash(), &look).unwrap();
    let (app, subject) = (desk.app.app.clone(), mail[2].clone());
    fake::when_asked(&mail[4], "AXEnabled", move || {
        fake::set(&app, "AXFocusedUIElement", Value::One(subject));
    });
    let result = desk
        .mac
        .act(approve(&to_the_trash(), &target), &Signal::default());
    assert!(matches!(result, Err(Trouble::LostFocus(_))), "{result:?}");
    assert_eq!(desk.sent(), Vec::<String>::new());
}

/// What an app does with a number that is too large is up to it. A volume could end at its loudest.
#[test]
fn a_slider_takes_only_a_number_between_its_ends() {
    let (mut desk, drawn) = Desk::new("AXSlider Volume=0.5\nAXSlider Zoom=1");
    let (volume, zoom) = (drawn[0].clone(), drawn[1].clone());
    fake::set(&volume, "AXValue", Value::Number(0.5));
    fake::set(&volume, "AXMinValue", Value::Number(0.0));
    fake::set(&volume, "AXMaxValue", Value::Number(1.0));
    let look = desk.look();
    let (first, second) = (id(&look, "Volume"), id(&look, "Zoom"));
    let mut set = |it, to: &str| desk.run(&look, Action::SetValue(it, to.into()));
    let refused = |why: &str| Err(Trouble::Failed(why.into()));
    for wrong in ["40", "-1"] {
        let range = refused("This control takes a number from 0 to 1.");
        assert_eq!(set(first, wrong), range, "{wrong}");
    }
    for wrong in ["loud", "inf", "NaN", ""] {
        let number = refused("This control takes a number.");
        assert_eq!(set(first, wrong), number, "{wrong}");
    }
    assert!(matches!(volume.get("AXValue"), Ok(Value::Number(0.5))));
    assert_eq!(set(first, " 1 "), Ok(None));
    assert!(matches!(volume.get("AXValue"), Ok(Value::Number(1.0))));
    // This one does not say how far it goes.
    assert_eq!(set(second, "40"), Ok(None));
    assert!(matches!(zoom.get("AXValue"), Ok(Value::Number(40.0))));
}

#[test]
fn a_button_and_a_field_get_nothing_if_another_window_came_to_the_front() {
    let set = |it| Action::SetValue(it, "Alex".into());
    for (name, action) in [("Send", Action::Press as fn(_) -> _), ("To", set)] {
        let (mut desk, mail) = Desk::new(MAIL);
        let look = desk.look();
        let action = action(id(&look, name));
        let target = desk.mac.find(&action, &look).unwrap();
        fake::when_asked(&mail[4], "AXEnabled", || {
            fake::window("Something new");
        });
        let result = desk.mac.act(approve(&action, &target), &Signal::default());
        assert!(matches!(result, Err(Trouble::LostFocus(_))), "{result:?}");
        assert_eq!(desk.sent(), Vec::<String>::new());
    }
}

// Typing

fn content(field: &Element) -> String {
    field.text("AXValue").unwrap_or_default()
}

#[test]
fn typing_adds_to_what_is_in_a_field_with_one_line() {
    let (mut desk, mail) = Desk::new("AXTextField Subject=Offer for Riverside");
    let look = desk.look();
    let field = id(&look, "Subject");
    let typed = desk.run(&look, Action::Type(field, " (new)".into()));
    assert_eq!(typed, Ok(None));
    assert_eq!(content(&mail[0]), "Offer for Riverside (new)");
}

fn replace(control: ControlId, old: &str, new: &str) -> Action {
    let (old, new) = (old.into(), new.into());
    Action::Replace { control, old, new }
}

#[test]
fn some_words_of_a_text_are_changed_and_nothing_else() {
    for role in ["AXTextArea", "AXTextField"] {
        let (mut desk, mail) = Desk::new(&format!("{role} Body=\u{1f600} See you at five, Kim"));
        let look = desk.look();
        let body = id(&look, "Body");
        for (old, new, wanted) in [
            ("five", "six", "\u{1f600} See you at six, Kim"),
            (" at six", "", "\u{1f600} See you, Kim"),
            // It is like that already.
            ("Kim", "Kim", "\u{1f600} See you, Kim"),
        ] {
            let changed = desk.run(&look, replace(body, old, new));
            assert_eq!(changed.map(drop), Ok(()), "{old}");
            assert_eq!(content(&mail[0]), wanted);
        }
        let select = Action::Select(body, "See you".into());
        assert_eq!(desk.run(&look, select), Ok(None));
        assert_eq!(fake::selected(&mail[0]), "See you");
        // A shortcut after it is for these words.
        let bold = Action::Key(body, keys("b", true));
        assert_eq!(desk.run(&look, bold), Ok(None));
        assert_eq!(fake::selected(&mail[0]), "See you");
    }
}

/// Otherwise the next words that somebody says come into the middle of the sentence.
#[test]
fn after_a_change_the_caret_is_where_it_was() {
    let there = || Ok(Some(String::new()));
    for ((start, count), old, new, then) in [
        // Behind the words, before them, and with something selected.
        ((18, 0), "five", "six", 17),
        ((18, 0), " at five", "", 10),
        ((3, 0), "five", "six", 3),
        ((7, 3), "five", "six", 10),
        // In the middle of them, and at the very end.
        ((16, 0), "five", "fourteen", 22),
        ((23, 0), "five", "six", 22),
        // It is like that already.
        ((18, 0), "you", "you", 18),
    ] {
        let (mut desk, mail) = Desk::new("AXTextArea Body=Hi");
        fake::set(
            &mail[0],
            "AXValue",
            fake::text("\u{1f600} See you at five\n\nKim"),
        );
        desk.app.focus(&mail[0]);
        fake::set(&mail[0], "AXSelectedTextRange", Value::Range(start, count));
        let look = desk.look();
        let change = replace(id(&look, "Body"), old, new);
        assert_eq!(desk.run(&look, change), there(), "{start} {old}");
        let caret = mail[0].get("AXSelectedTextRange");
        assert_eq!(caret, Ok(Value::Range(then, 0)), "{start} {old}");
    }
    // Nobody was in this field, so what comes next is added to its text.
    let (mut desk, mail) = Desk::new("AXTextArea Body=See you at five, Kim\nAXTextField Subject");
    desk.app.focus(&mail[1]);
    fake::set(&mail[0], "AXSelectedTextRange", Value::Range(0, 0));
    let look = desk.look();
    let change = replace(id(&look, "Body"), "five", "six");
    assert_eq!(desk.run(&look, change), there());
    let caret = mail[0].get("AXSelectedTextRange");
    assert_eq!(caret, Ok(Value::Range(19, 0)));
}

#[test]
fn a_look_tells_what_stands_before_the_caret() {
    let long = format!("{}. ", "See you at five ".repeat(200));
    let far = long.len();
    let (hi, long) = ("Hi \u{1f600}\nSam", long.as_str());
    for (text, (start, count), before) in [
        (hi, (0, 0), Some("")),
        (hi, (2, 0), Some("i")),
        (hi, (5, 0), Some("\u{1f600}")),
        (hi, (6, 0), Some("\n")),
        // What is selected gets replaced.
        (hi, (2, 7), Some("i")),
        (long, (far - 1, 0), Some(".")),
    ] {
        for says_parts in [true, false] {
            let (mut desk, mail) = Desk::new("AXTextArea Body=Hi\nAXButton Send");
            fake::set(&mail[0], "AXValue", fake::text(text));
            desk.app.focus(&mail[0]);
            fake::set(&mail[0], "AXSelectedTextRange", Value::Range(start, count));
            if !says_parts {
                fake::answer(&mail[0], "AXStringForRange", Err(Failed::Unknown));
            }
            let look = desk.look();
            assert_eq!(look.before_caret.as_deref(), before, "{start} {says_parts}");
            // Nobody can tell what is before the caret if the app does not say where it is.
            fake::answer(&mail[0], "AXSelectedTextRange", Err(Failed::Unknown));
            assert_eq!(desk.look().before_caret, None, "{start}");
        }
    }
}

#[test]
fn nobody_asks_what_is_selected_or_before_the_caret_in_a_secret_field() {
    for (field, subrole) in [
        ("Words", "AXSecureTextField"),
        ("Your password", ""),
        ("PIN", ""),
        ("One-time code", ""),
    ] {
        let (mut desk, drawn) = Desk::new(&format!("AXTextField {field}=123"));
        fake::set(&drawn[0], "AXSubrole", fake::text(subrole));
        desk.app.focus(&drawn[0]);
        fake::set(&drawn[0], "AXSelectedTextRange", Value::Range(1, 2));
        let look = desk.look();
        assert_eq!((look.selection, look.before_caret), (None, None), "{field}");
    }
}

#[test]
fn nobody_says_that_the_caret_is_back_if_it_is_not() {
    let (mut desk, mail) = Desk::new("AXTextArea Body=See you at five, Kim");
    desk.app.focus(&mail[0]);
    fake::set(&mail[0], "AXSelectedTextRange", Value::Range(20, 0));
    let look = desk.look();
    // The app takes no more places after the letters.
    let body = mail[0].clone();
    fake::when_taken(1, move || fake::takes_quietly(&body));
    let change = replace(id(&look, "Body"), "five", "six");
    assert_eq!(desk.run(&look, change), Ok(None));
    assert_eq!(content(&mail[0]), "See you at six, Kim");
}

#[test]
fn words_that_moved_while_they_were_selected_do_not_count_as_taken_out() {
    let (mut desk, mail) = Desk::new("AXTextArea Body=Hi Kim");
    let look = desk.look();
    let body = mail[0].clone();
    fake::set(&body, "AXSelectedText", fake::text("Kim"));
    let writes = move || fake::set(&body, "AXValue", fake::text("Oh, hi Kim"));
    fake::when_asked(&mail[0], "AXSelectedText", writes);
    let result = desk.run(&look, replace(id(&look, "Body"), "Kim", ""));
    assert_eq!(result, Err(Trouble::Unclear));
}

#[test]
fn words_that_are_not_there_only_once_are_left_alone() {
    let (mut desk, mail) = Desk::new("AXTextArea Body=yes, Kim, yes\nAXButton Send");
    let look = desk.look();
    let (body, send) = (id(&look, "Body"), id(&look, "Send"));
    for (on, old, why) in [
        (body, "no", "These words are not in this field."),
        (
            body,
            "yes",
            "The field has these words more than once. Take some of the words around them too.",
        ),
        (send, "Send", "Only words in a field can be selected."),
    ] {
        let failed = Err(Trouble::Failed(why.into()));
        assert_eq!(desk.run(&look, replace(on, old, "a")), failed);
        assert_eq!(desk.run(&look, Action::Select(on, old.into())), failed);
    }
    assert!(desk.sent().is_empty(), "{:?}", desk.sent());
    // An app that counts in its own way selects something else.
    fake::set(&mail[0], "AXSelectedText", fake::text("es, K"));
    let failed = Err(Trouble::Failed("These words could not be selected.".into()));
    assert_eq!(desk.run(&look, replace(body, "Kim", "")), failed);
    assert_eq!(desk.sent(), ["set AXSelectedTextRange"; 2]);
    assert_eq!(mail[0].get("AXSelectedTextRange"), Ok(Value::Range(13, 0)));
    assert_eq!(content(&mail[0]), "yes, Kim, yes");
}

#[test]
fn typing_adds_also_if_the_field_was_pressed_before() {
    let (mut desk, mail) = Desk::new("AXTextField Subject=Offer for Riverside");
    let look = desk.look();
    let field = id(&look, "Subject");
    assert_eq!(desk.run(&look, Action::Press(field)), Ok(None));
    let typed = desk.run(&look, Action::Type(field, " (new)".into()));
    assert_eq!(typed, Ok(None));
    assert_eq!(content(&mail[0]), "Offer for Riverside (new)");
}

#[test]
fn a_key_that_deletes_does_not_delete_the_whole_field() {
    let (mut desk, mail) = Desk::new("AXTextField Subject=Offers\nAXButton Send");
    desk.app.focus(&mail[1]);
    let look = desk.look();
    let field = id(&look, "Subject");
    let result = desk.run(&look, Action::Key(field, keys("backspace", false)));
    assert_eq!(result, Ok(None));
    assert_eq!(mail[0].get("AXSelectedTextRange"), Ok(Value::Range(6, 0)));
    assert_eq!(desk.sent(), ["set AXSelectedTextRange", "key 51"]);
}

#[test]
fn a_field_that_does_not_answer_is_neither_empty_nor_filled_in() {
    let (mut desk, mail) = Desk::new("AXTextField Subject=Offer");
    let look = desk.look();
    let field = id(&look, "Subject");
    for action in [
        Action::ReadText(field),
        Action::SetValue(field, "Bill".into()),
        Action::Type(field, "s".into()),
    ] {
        let target = desk.mac.find(&action, &look).unwrap();
        let approved = approve(&action, &target);
        let subject = mail[0].clone();
        // The reading of the window comes first, and one question later the app is busy.
        fake::when_asked(&mail[0], "AXValue", move || {
            let busy = subject.clone();
            fake::when_asked(&subject, "AXValue", move || {
                fake::answer(&busy, "AXValue", Err(Failed::NoAnswer));
            });
        });
        let result = desk.mac.act(approved, &Signal::default());
        assert_eq!(result, Err(Trouble::NoAnswer), "{action:?}");
        fake::set(&mail[0], "AXValue", fake::text("Offer"));
    }
    assert!(
        !desk
            .sent()
            .iter()
            .any(|it| it.starts_with("typed") || it == "set AXValue")
    );
}

#[test]
fn words_that_only_say_what_a_field_is_for_may_go_away() {
    let drawing = "AXTextField Subject=What is it about?\nAXTextArea Message=Write something";
    let (mut desk, all) = Desk::new(drawing);
    for (field, words) in [(&all[0], "What is it about?"), (&all[1], "Write something")] {
        fake::set(field, "AXPlaceholderValue", fake::text(words));
    }
    let look = desk.look();
    for (name, field) in [("Subject", &all[0]), ("Message", &all[1])] {
        desk.app.focus(field);
        fake::set(field, "AXSelectedTextRange", Value::Range(0, 0));
        let typed = desk.run(&look, Action::Type(id(&look, name), "Lunch".into()));
        assert_eq!(typed, Ok(None), "{name}");
        assert_eq!(content(field), "Lunch");
    }
}

#[test]
fn a_text_that_was_lost_while_typing_is_not_called_a_success() {
    let (mut desk, mail) = Desk::new("AXTextField Subject=Offer for Riverside");
    let look = desk.look();
    let field = id(&look, "Subject");
    let target = desk
        .mac
        .find(&Action::Type(field, "new".into()), &look)
        .unwrap();
    let approved = approve(&Action::Type(field, "new".into()), &target);
    desk.app.focus(&mail[0]);
    // The page selects everything by itself, at the last moment.
    let subject = mail[0].clone();
    let app = desk.app.app.clone();
    fake::set(&subject, "AXSelectedTextRange", Value::Range(19, 0));
    // Asked when it is found again, when the focus is taken, and before the first letter.
    fake::when_asked(&app, "AXFocusedUIElement", || ());
    fake::when_asked(&app, "AXFocusedUIElement", || ());
    fake::when_asked(&app, "AXFocusedUIElement", move || {
        fake::set(&subject, "AXSelectedTextRange", Value::Range(0, 19));
    });
    let result = desk.mac.act(approved, &Signal::default());
    assert_eq!(
        (result, content(&mail[0])),
        (Err(Trouble::Unclear), "new".into())
    );
}

/// How often it was typed.
fn typed(desk: &Desk) -> usize {
    let sent = desk.sent();
    sent.iter().filter(|it| it.starts_with("typed")).count()
}

#[test]
fn a_field_that_shows_its_new_text_late_does_not_get_it_twice() {
    let (mut desk, all) = Desk::new("AXTextField Greeting=");
    let look = desk.look();
    fake::takes_quietly(&all[0]);
    let greet = Action::SetValue(id(&look, "Greeting"), "hall".into());
    let target = desk.mac.find(&greet, &look).unwrap();
    let approved = approve(&greet, &target);
    // openctrl has given up waiting for a sign and asks for the caret.
    let field = all[0].clone();
    fake::when_asked(&all[0], "AXSelectedTextRange", move || {
        fake::set(&field, "AXValue", fake::text("hall"));
    });
    let done = desk.mac.act(approved, &Signal::default());
    assert_eq!((done, content(&all[0])), (Ok(None), "hall".into()));
    assert_eq!(typed(&desk), 0);
}

#[test]
fn a_field_that_never_says_what_is_in_it_gets_a_text_only_once() {
    let (mut desk, all) = Desk::new("AXTextField Greeting");
    let look = desk.look();
    fake::takes_quietly(&all[0]);
    let greet = Action::SetValue(id(&look, "Greeting"), "hall".into());
    assert_eq!(desk.run(&look, greet), Err(Trouble::Unclear));
    assert_eq!(desk.sent(), ["set AXValue"]);
}

#[test]
fn all_that_is_in_a_field_by_now_makes_room_for_the_new_text() {
    let (mut desk, all) = Desk::new("AXTextField City=Rome");
    let look = desk.look();
    fake::takes_quietly(&all[0]);
    let write = Action::SetValue(id(&look, "City"), "Oslo".into());
    let target = desk.mac.find(&write, &look).unwrap();
    let approved = approve(&write, &target);
    // The page fills in something of its own while openctrl waits.
    let (app, field) = (desk.app.app.clone(), all[0].clone());
    fake::when_asked(&app, "AXFocusedUIElement", || ());
    fake::when_asked(&app, "AXFocusedUIElement", move || {
        fake::set(&field, "AXValue", fake::text("Rome, Italy"));
    });
    let done = desk.mac.act(approved, &Signal::default());
    assert_eq!((done, content(&all[0])), (Ok(None), "Oslo".into()));
}

// Waiting for a text

/// Looks for this action, lets something happen, and does it.
fn wait_while(desk: &mut Desk, words: &str, limit: Duration, then: impl FnOnce(&Desk)) -> bool {
    let look = desk.look();
    let wait = Action::WaitFor(words.into(), limit);
    let aim = desk.mac.aim(&wait, &look).unwrap();
    let found = desk.mac.search(&wait, aim).unwrap();
    then(desk);
    let start = Instant::now();
    let done = desk
        .mac
        .carry_out(&found, Whose::Person, &Signal::default());
    assert!(start.elapsed() < limit + Duration::from_secs(1));
    match done {
        Ok(None) => true,
        Err(Trouble::Failed(why)) if why.contains("in time") => false,
        other => panic!("{other:?}"),
    }
}

const SHORT: Duration = Duration::from_millis(600);

#[test]
fn an_app_that_is_busy_with_what_openctrl_waits_for_is_asked_again() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    let is_there = wait_while(&mut desk, "Done", SHORT, |desk| {
        let window = desk.app.window.clone();
        fake::answer(&window, "AXRole", Err(Failed::NoAnswer));
        fake::when_asked(&desk.app.window, "AXRole", move || {
            let again = window.clone();
            fake::when_asked(&window, "AXRole", move || {
                fake::set(&again, "AXRole", fake::text("AXWindow"));
                fake::draw(&again, "AXStaticText =Done");
            });
        });
    });
    assert!(is_there);
}

#[test]
fn a_text_in_another_window_of_the_same_app_is_what_openctrl_waits_for() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    let is_there = wait_while(&mut desk, "Done", SHORT, |_| {
        fake::draw(&fake::window("Export"), "AXStaticText =Done");
    });
    assert!(is_there);
}

#[test]
fn a_text_in_the_window_behind_another_one_is_still_seen() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    let is_there = wait_while(&mut desk, "Done", SHORT, |desk| {
        fake::draw(&desk.app.window, "AXStaticText =Done");
        fake::draw(&fake::window("Something else"), "AXStaticText =Hello");
    });
    assert!(is_there);
}

#[test]
fn waiting_ends_also_if_the_app_never_answers_again() {
    let (mut desk, _) = Desk::new("AXStaticText =Working");
    let is_there = wait_while(&mut desk, "Done", SHORT, |desk| {
        fake::answer(&desk.app.window, "AXRole", Err(Failed::NoAnswer));
        fake::answer(&desk.app.app, "AXFocusedWindow", Err(Failed::NoAnswer));
    });
    assert!(!is_there);
}

// Keys that wait, because the app is slower than openctrl

const STORY: &str =
    "The offer for Riverside is ready, and we can meet on Friday at noon to talk about all of it.";
/// So many letters go out as one key.
const MOST_ON_THE_WAY: usize = 20;
/// The old way, a key went out after about a third as many questions.
const SLOW: usize = 20;

fn type_story(desk: &mut Desk, name: &str, signal: &Signal) -> Result<Option<String>, Trouble> {
    let look = desk.look();
    let action = Action::Type(id(&look, name), STORY.into());
    let target = desk.mac.find(&action, &look).unwrap();
    desk.app.is_behind(SLOW);
    let result = desk.mac.act(approve(&action, &target), signal);
    desk.app.is_behind(usize::MAX);
    result
}

/// What goes into the queue of an app cannot be called back.
#[test]
fn after_stop_only_the_letters_of_one_key_arrive() {
    let (mut desk, mail) = Desk::new("AXTextArea Message=");
    let signal = Signal::default();
    let person = signal.clone();
    let there = Rc::new(Cell::new(0));
    let (seen, message) = (there.clone(), mail[0].clone());
    fake::when_sent(3, move || {
        person.stop();
        seen.set(content(&message).chars().count());
    });
    let result = type_story(&mut desk, "Message", &signal);
    assert_eq!(result, Err(Trouble::Stopped));
    desk.app.catch_up();
    let after = content(&mail[0]).chars().count() - there.get();
    assert!(after <= MOST_ON_THE_WAY, "{after} letters after Stop");
}

#[test]
fn no_letter_arrives_in_a_field_that_got_the_focus_meanwhile() {
    let (mut desk, mail) = Desk::new("AXTextArea Message=\nAXTextField Amount=");
    let (app, amount) = (desk.app.app.clone(), mail[1].clone());
    fake::when_taken(2, move || {
        fake::set(&app, "AXFocusedUIElement", Value::One(amount));
    });
    let result = type_story(&mut desk, "Message", &Signal::default());
    assert_eq!(result, Err(Trouble::Unclear));
    desk.app.catch_up();
    assert_eq!(content(&mail[1]), "");
    assert!(STORY.starts_with(&content(&mail[0])) && !content(&mail[0]).is_empty());
}

#[test]
fn done_means_that_every_letter_is_there() {
    let (mut desk, mail) = Desk::new("AXTextArea Message=");
    let result = type_story(&mut desk, "Message", &Signal::default());
    assert_eq!(result, Ok(None));
    assert_eq!((desk.app.waiting(), content(&mail[0])), (0, STORY.into()));
}

#[test]
fn a_field_that_writes_it_in_its_own_way_gets_all_of_it() {
    let (mut desk, mail) = Desk::new("AXTextArea Message=");
    desk.app.makes(|it| it.to_uppercase().replace(',', ";"));
    let result = type_story(&mut desk, "Message", &Signal::default());
    assert_eq!(result, Ok(None));
    let wanted = STORY.to_uppercase().replace(',', ";");
    assert_eq!(content(&mail[0]), wanted);
}

#[test]
fn a_field_that_takes_nothing_does_not_get_the_rest() {
    let (mut desk, _) = Desk::new("AXTextArea Message=");
    desk.app.makes(|_| String::new());
    let result = type_story(&mut desk, "Message", &Signal::default());
    assert_eq!(result, Err(Trouble::Unclear));
    let typed = desk
        .sent()
        .iter()
        .filter(|it| it.starts_with("typed"))
        .count();
    assert_eq!(typed, 1);
}

/// It says nothing, so all that openctrl can do is to give the app time for each key.
#[test]
fn a_password_field_gets_one_key_after_the_other_and_is_never_read() {
    let (mut desk, all) = Desk::new("AXTextField Password=sesame");
    fake::set(&all[0], "AXSubrole", fake::text("AXSecureTextField"));
    fake::when_asked(&all[0], "AXValue", || panic!("a password was read"));
    let look = desk.look();
    let action = Action::Type(id(&look, "Password"), STORY.into());
    let start = Instant::now();
    assert_eq!(desk.run(&look, action), Ok(None));
    let keys = desk
        .sent()
        .iter()
        .filter(|it| it.starts_with("typed"))
        .count();
    let least = Duration::from_millis(100) * keys as u32;
    assert!(keys > 4 && start.elapsed() > least, "{:?}", start.elapsed());
}

#[test]
fn a_field_that_stops_to_say_what_is_in_it_has_not_changed() {
    let (mut desk, mail) = Desk::new("AXTextField Subject=");
    let look = desk.look();
    let subject = mail[0].clone();
    // It takes no value and says nothing any more once it has got the first letters.
    fake::when_taken(1, move || {
        fake::answer(&subject, "AXValue", Err(Failed::Unknown));
    });
    let typed = desk.run(&look, Action::Type(id(&look, "Subject"), " 2".into()));
    assert_eq!(typed, Err(Trouble::Unclear));
}

// The language of an app

#[test]
fn an_app_that_was_too_busy_to_show_its_menus_is_asked_again() {
    let (mut desk, _) = Desk::new(MAIL);
    let look = desk.look();
    let send = Action::Press(id(&look, "Send"));
    let bar = desk.app.app.get("AXMenuBar");
    fake::answer(&desk.app.app, "AXMenuBar", Err(Failed::NoAnswer));
    assert_eq!(desk.mac.find(&send, &look).unwrap().language, None);
    fake::answer(&desk.app.app, "AXMenuBar", bar);
    let language = desk.mac.find(&send, &look).unwrap().language;
    assert_eq!(language.as_deref(), Some("en"));
}

// Controls that are used one after the other

#[test]
fn several_steps_from_one_look_still_find_their_controls() {
    let sheet = "
AXTable Items
  AXRow
    AXTextField =
    AXTextField =
    AXButton Remove
  AXRow
    AXTextField =
    AXTextField =
    AXButton Remove";
    let (mut desk, all) = Desk::new(sheet);
    let look = desk.look();
    let fields = look.controls.iter().filter(|it| it.role == Role::TextField);
    let fields: Vec<_> = fields.map(|it| it.id).collect();
    for (index, field) in fields.iter().enumerate() {
        let typed = desk.run(&look, Action::Type(*field, format!("text {index}")));
        assert_eq!(typed, Ok(None), "{index}");
        desk.look();
    }
    let done = desk.run(&look, Action::Key(fields[3], keys("return", false)));
    assert_eq!(done, Ok(None));
    assert_eq!(content(&all[7]), "text 3");
}
