//! Apps that make one button of a whole row, such as a chat with its last message.

use super::*;

const CHATS: &str = "
AXGroup Chats
  AXButton Kim Lee, 2 unread messages=Lunch at one?, 12:40, Received in Kim Lee
  AXStaticText Garden club=Bring the seeds, 11:05, Sent to Garden club
AXButton Send=1";

/// As large as such a row is.
fn is_a_row(element: &Element) {
    fake::set(element, "AXSize", Value::Size(600.0, 69.0));
}

fn chats() -> (Desk, Vec<Element>) {
    let (desk, all) = Desk::new(CHATS);
    for row in &all[1..3] {
        // Such apps have the name in the description.
        let name = row.get("AXTitle").unwrap();
        fake::set(row, "AXTitle", fake::text(""));
        fake::set(row, "AXDescription", name);
        is_a_row(row);
    }
    (desk, all)
}

fn shown(look: &Look, name: &str) -> Option<String> {
    let control = look.controls.iter().find(|it| it.name.starts_with(name));
    control.unwrap_or_else(|| panic!("no {name}")).value.clone()
}

#[test]
fn a_chat_in_a_list_shows_who_it_is_with_and_its_last_message() {
    let (mut desk, _) = chats();
    let look = desk.look();
    let kim = shown(&look, "Kim Lee, 2 unread messages");
    assert_eq!(
        kim.as_deref(),
        Some("Lunch at one?, 12:40, Received in Kim Lee")
    );
    let club = shown(&look, "Garden club");
    assert_eq!(
        club.as_deref(),
        Some("Bring the seeds, 11:05, Sent to Garden club")
    );
}

#[test]
fn the_chat_that_is_open_keeps_its_name_and_its_message() {
    let (mut desk, all) = chats();
    for row in &all[1..3] {
        fake::set(row, "AXSelected", Value::Flag(true));
    }
    let look = desk.look();
    for (name, message) in [
        ("Kim Lee", "Lunch at one?"),
        ("Garden club", "Bring the seeds"),
    ] {
        let value = shown(&look, name).unwrap();
        assert!(
            value.starts_with("selected") && value.contains(message),
            "{value}"
        );
    }
}

/// It would only cost time, and what small buttons have there says nothing to anyone.
#[test]
fn a_small_button_is_not_asked_for_more_than_its_name() {
    let (mut desk, _) = chats();
    assert_eq!(shown(&desk.look(), "Send"), None);
}

/// Words that say the same twice, and numbers that no person sees.
#[test]
fn a_large_button_without_a_text_of_its_own_stays_as_it_was() {
    for value in [fake::text("Save"), fake::text(" "), Value::Number(1.0)] {
        let (mut desk, all) = Desk::new("AXButton Save");
        is_a_row(&all[0]);
        fake::set(&all[0], "AXValue", value);
        assert_eq!(shown(&desk.look(), "Save"), None);
    }
}

/// A plain text has its words as its value and mostly no other name.
#[test]
fn a_plain_text_is_still_read_as_its_words() {
    let (mut desk, all) = Desk::new("AXStaticText =Dear neighbours, the lift is out of order.");
    is_a_row(&all[0]);
    let look = desk.look();
    assert_eq!(shown(&look, "Dear neighbours, the lift"), None);
}

#[test]
fn a_long_last_message_can_be_read_to_the_end_and_waited_for() {
    let (mut desk, all) = chats();
    let long = "Dear all,\nthe lift is out of order.\nThe caretaker comes at noon.";
    fake::set(&all[1], "AXValue", fake::text(long));
    let look = desk.look();
    let kim = id(&look, "Kim Lee, 2 unread messages");
    let read = desk.run(&look, Action::ReadText(kim)).unwrap().unwrap();
    for line in long.lines().chain(["Kim Lee"]) {
        assert!(read.contains(line), "{read}");
    }
    let wait = Action::WaitFor("caretaker".into(), Duration::from_millis(300));
    assert_eq!(desk.run(&look, wait), Ok(None));
}

#[test]
fn whether_a_row_is_chosen_is_no_part_of_what_it_says() {
    let (mut desk, all) = Desk::new("AXButton Garden club");
    is_a_row(&all[0]);
    fake::set(&all[0], "AXSelected", Value::Flag(true));
    let look = desk.look();
    assert_eq!(shown(&look, "Garden club").as_deref(), Some("selected"));
    let club = id(&look, "Garden club");
    let read = desk.run(&look, Action::ReadText(club)).unwrap();
    assert_eq!(read.as_deref(), Some("Garden club"));
}
