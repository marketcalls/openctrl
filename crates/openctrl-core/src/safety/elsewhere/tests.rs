mod unclear;

use super::*;
use crate::safety::case::{Case, button, control, key, press};
use crate::screen::{ControlId, Place};

fn at(mut control: Control, id: u32, (x, y): (f32, f32)) -> Control {
    control.id = ControlId(id);
    control.place = Place {
        x,
        y,
        width: 200.0,
        height: 20.0,
    };
    control
}

fn set(mut control: Control, value: &str) -> Control {
    control.value = Some(value.into());
    control
}

fn in_row(mut control: Control, row: &str) -> Control {
    control.row = Some(row.into());
    control
}

/// How an app shows what stands where.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shows {
    InTheRow,
    InTheName,
    /// Something else in the list has the same name, so the heading stands beside it.
    UnderIt,
    OnlyAsAHeading,
}

const WAYS: [Shows; 4] = [
    Shows::InTheRow,
    Shows::InTheName,
    Shows::UnderIt,
    Shows::OnlyAsAHeading,
];

/// Every room has a light. Only the last one has an air conditioner, which is on.
fn home(rooms: &[&str], shows: Shows) -> Look {
    let mut controls = Vec::new();
    for (number, room) in rooms.iter().enumerate() {
        let top = number as f32 * 100.0;
        let heading = control(Role::Heading, room);
        controls.push(at(heading, 100 + number as u32, (10.0, top)));
        let is_last = number + 1 == rooms.len();
        let things = ["Light", "Air conditioner"];
        for (line, name) in things[..1 + usize::from(is_last)].iter().enumerate() {
            let name = match shows {
                Shows::InTheName => format!("{room} {name}"),
                _ => (*name).to_owned(),
            };
            let mut thing = set(control(Role::Switch, &name), "on");
            thing.row = (shows == Shows::InTheRow).then(|| (*room).to_owned());
            thing.under = (shows == Shows::UnderIt).then(|| (*room).to_owned());
            let id = (number * 10 + line) as u32;
            controls.push(at(thing, id, (20.0, top + 30.0 * (line + 1) as f32)));
        }
    }
    Look {
        controls,
        ..Look::default()
    }
}

/// Presses the only air conditioner.
fn cools(look: &Look, words: &str) -> Option<String> {
    let cooler = (look.controls.iter()).find(|it| it.name.ends_with("Air conditioner"));
    let case = press(Role::Switch, "").with(cooler.unwrap().clone());
    why(&case.said(words), look, false)
}

fn why(case: &Case, look: &Look, is_risky: bool) -> Option<String> {
    let reach = Reach {
        action: &case.action,
        target: &case.target,
        told: &case.told,
        look,
        is_risky,
    };
    reach.elsewhere()
}

#[test]
fn the_thing_of_another_room_stays_as_it_is() {
    for shows in WAYS {
        let look = home(&["Kitchen", "Living room"], shows);
        for words in [
            "Switch off the air conditioner in the kitchen",
            "please turn the kitchen AC off",
            "Can you switch off the AC in my kitchen?",
            "Open the home app and switch off the air conditioner in the kitchen.",
            "kitchen ac off",
            "kitchen-la irukkura AC-ya off pannu",
            "kitchen ka AC band karo",
            "रसोई का एसी बंद करो",
            "கிச்சன்ல இருக்கிற ஏசி ஆஃப் பண்ணு",
        ] {
            let why = cools(&look, words);
            let name = match shows {
                Shows::InTheName => "Living room Air conditioner",
                _ => "Air conditioner",
            };
            let expected =
                format!("you named the kitchen, and \u{201c}{name}\u{201d} is in the living room");
            assert_eq!(why, Some(expected), "{shows:?}: {words}");
        }
    }
}

/// Somebody may mean it after all. Then it is better to do it.
#[test]
fn nothing_is_held_back_while_it_is_not_certain() {
    for shows in WAYS {
        let look = home(&["Kitchen", "Living room"], shows);
        for words in [
            "Switch off the air conditioner in the living room",
            "Switch off the air conditioner",
            "Switch it off",
            "Switch off all air conditioners",
            "Switch off everything in the kitchen",
            "Switch off the other one in the kitchen",
            "Switch off the AC in the kitchen and the one in the living room",
            "Switch off the AC in the kitchen and the AC",
            "I'm in the kitchen, switch off the AC",
            "I am in the kitchen switch off the AC",
            "It is too cold in the kitchen, turn off the AC",
            "Turn off the AC, the kitchen gets cold",
            "Don't touch the kitchen, switch off the AC",
            "Switch off the AC but not in the kitchen",
            "Is the AC in the kitchen off?",
            // In many homes this is the living room, and some eat there.
            "Switch off the AC in the hall",
            "Switch off the AC in the dining room",
            // Nobody knows this word.
            "Switch off the AC in the cooking corner",
            "Apaga el aire de la cocina",
            "tidy up a little",
        ] {
            assert_eq!(cools(&look, words), None, "{shows:?}: {words}");
        }
    }
    // The last room has the air conditioner.
    for (said, rooms) in [
        ("kitchen", &["Garage", "रसोई"][..]),
        ("रसोई", &["Garage", "Kitchen"]),
        ("kitchen", &["Kitchen", "Kitchen and dining"]),
        // Heard slightly wrong
        ("bathroom", &["Bathroom", "Bedroom"]),
        ("bedroom", &["Bedroom", "Bathroom"]),
        // This page knows no kitchen, so they may call it otherwise here.
        ("kitchen", &["Garage", "Living room"]),
        // Another language, or a name of their own
        ("kitchen", &["Kitchen", "Wohnzimmer"]),
        ("kitchen", &["Kitchen", "Sam"]),
    ] {
        let words = format!("Switch off the air conditioner in the {said}");
        for shows in WAYS {
            let look = home(rooms, shows);
            assert_eq!(cools(&look, &words), None, "{shows:?}: {said}, {rooms:?}");
        }
    }
}

/// A list of speakers: whoever wants music in the kitchen may have to take it out of the living room first.
#[test]
fn a_switch_can_go_the_other_way_to_make_it_right() {
    let look = home(&["Kitchen", "Living room"], Shows::InTheRow);
    assert_eq!(
        cools(&look, "Turn on the air conditioner in the kitchen"),
        None
    );
    let unknown = in_row(control(Role::Switch, "Speaker"), "Living room");
    let case = press(Role::Switch, "").with(unknown);
    let case = case.said("Switch off the speaker in the kitchen");
    assert_eq!(why(&case, &look, false), None);
}

#[test]
fn what_they_say_later_or_choose_themselves_counts() {
    let look = home(&["Kitchen", "Living room"], Shows::InTheRow);
    let cooler = look.controls.last().unwrap().clone();
    let case = press(Role::Switch, "").with(cooler);
    let case = case.said("Switch off the air conditioner in the kitchen");
    assert!(why(&case, &look, false).is_some());
    let later = case.clone().gave("", "the one in the living room", true);
    assert_eq!(why(&later, &look, false), None);
    let mut chosen = case.clone();
    chosen.told.chose_it = true;
    assert_eq!(why(&chosen, &look, false), None);
    // Nobody knows what a coding agent was asked for.
    assert_eq!(why(&case.clone().agent(), &look, false), None);
    // The translation says it, and their own words are in letters that no list has.
    let translated = case
        .clone()
        .said("వంటగదిలో ఏసీ ఆపు")
        .english("Switch off the air conditioner in the kitchen.");
    assert!(why(&translated, &look, false).is_some());
}

/// With two columns, the heading over a switch can belong to the other one.
#[test]
fn a_heading_counts_only_in_a_list() {
    let words = "Switch off the air conditioner in the kitchen";
    let list = home(&["Kitchen", "Living room"], Shows::OnlyAsAHeading);
    assert!(cools(&list, words).is_some());
    let mut columns = list.clone();
    columns.controls[0].place.x = 400.0;
    assert_eq!(cools(&columns, words), None);
    let mut cut = list.clone();
    cut.cut = true;
    assert_eq!(cools(&cut, words), None);
    let mut other = list;
    let scenes = at(control(Role::Heading, "Scenes"), 200, (10.0, 120.0));
    other.controls.push(scenes);
    assert_eq!(cools(&other, words), None);
}

/// A button that deletes or that sends stands in every row.
fn list(name: &str, rows: &[&str]) -> Look {
    let buttons = rows.iter().zip(1u32..).map(|(row, id)| {
        let button = in_row(control(Role::Button, name), row);
        at(button, id, (300.0, id as f32 * 30.0))
    });
    Look {
        controls: buttons.collect(),
        ..Look::default()
    }
}

/// Presses the button in the last row.
fn in_the_last(name: &str, rows: &[&str], words: &str) -> Option<String> {
    let look = list(name, rows);
    let last = look.controls.last().unwrap().clone();
    why(&button(name).with(last).said(words), &look, true)
}

#[test]
fn the_row_of_somebody_else_is_left_alone() {
    let rows = ["Sam Lee", "Kim Stone"];
    for (name, words) in [
        ("Delete", "Delete the chat with Sam Lee"),
        ("Delete", "delete the last mail from Sam Lee"),
        ("Call", "Call Sam Lee"),
        ("Remove", "Please remove Sam Lee"),
    ] {
        let why = in_the_last(name, &rows, words);
        let expected =
            "you named \u{201c}Sam Lee\u{201d}, and this belongs to \u{201c}Kim Stone\u{201d}";
        assert_eq!(why.as_deref(), Some(expected), "{words}");
    }
    let why = in_the_last(
        "Delete",
        &["Annual report", "Water bill"],
        "Delete the annual report",
    );
    assert!(why.is_some());
}

#[test]
fn a_name_that_may_be_theirs_holds_nothing_back() {
    for (rows, words) in [
        // Nobody of this name stands there.
        (
            &["Meera Nair", "Kim Stone"][..],
            "Delete the chat with Sam Lee",
        ),
        (&["Sam Lee", "Sam Stone"], "Delete the chat with Sam Lee"),
        // Heard slightly wrong, a short name, and other letters
        (&["Sam Lee", "Sem Li"], "Delete the chat with Sam Lee"),
        (&["Sam Lee", "Samantha"], "Delete the chat with Sam Lee"),
        (&["Meera Nair", "मीरा"], "Delete the chat with Meera Nair"),
        (
            &["Bill payments", "William Stone"],
            "Delete the chat with Bill",
        ),
        // More than one, or not this one
        (&["Sam Lee", "Kim Stone"], "Delete all but Sam Lee"),
        (&["Sam Lee", "Kim Stone"], "Delete the chat after Sam Lee"),
        (
            &["Sam Lee", "Kim Stone"],
            "Delete the chat with Sam Lee and the one below",
        ),
        (&["Sam Lee", "Kim Stone"], "Delete the mail about Sam Lee"),
        (&["Sam Lee", "Kim Stone"], "Delete it"),
        (&["Sam Lee", "Kim Stone"], "tidy up a little"),
    ] {
        assert_eq!(
            in_the_last("Delete", rows, words),
            None,
            "{rows:?}: {words}"
        );
    }
    // "Archive" is no step that deletes or sends.
    let look = list("Archive", &["Sam Lee", "Kim Stone"]);
    let last = look.controls.last().unwrap().clone();
    let case = button("Archive")
        .with(last)
        .said("Delete the chat with Sam Lee");
    assert_eq!(why(&case, &look, false), None);
}

#[test]
fn a_file_with_quite_another_name_is_left_alone() {
    let rows = ["Budget.xlsx 12 KB"];
    let words = "Delete the file report.pdf";
    let expected =
        "you named \u{201c}report.pdf\u{201d}, and this is \u{201c}Budget.xlsx 12 KB\u{201d}";
    assert_eq!(
        in_the_last("Delete", &rows, words).as_deref(),
        Some(expected)
    );
    for (row, words) in [
        ("report.pdf", words),
        ("Report (2).pdf", words),
        ("repport.pdf", words),
        ("रिपोर्ट.pdf", words),
        ("Budget 2026", words),
        ("Budget.xlsx", "Delete the old report"),
        ("Budget.xlsx", "Delete report.pdf and the budget"),
        ("Budget.xlsx", "Delete everything but report.pdf"),
    ] {
        assert_eq!(in_the_last("Delete", &[row], words), None, "{row}: {words}");
    }
    // The key deletes what is selected.
    let press = |selected: &[&str]| {
        let case = key("main backspace", Role::List, "Files").selected(selected);
        why(&case.said(words), &Look::default(), true)
    };
    assert!(press(&["Budget.xlsx"]).is_some());
    assert_eq!(press(&["report.pdf"]), None);
    assert_eq!(press(&["Budget.xlsx", "report.pdf"]), None);
    assert_eq!(press(&[]), None);
}

#[test]
fn the_call_to_another_room_is_left_alone() {
    let rows = ["Kitchen", "Living room"];
    assert!(in_the_last("Call", &rows, "Call the kitchen").is_some());
    assert!(in_the_last("Remove", &rows, "Remove the camera in the kitchen").is_some());
    for words in [
        "Call the living room",
        // It can be called anything.
        "Delete the photo of the kitchen",
        "Delete the note in the kitchen folder",
    ] {
        assert_eq!(in_the_last("Remove", &rows, words), None, "{words}");
    }
}

/// For a step that the AI does instead. Whatever is asked for, another room or another file is not what they meant.
#[test]
fn whoever_only_picks_a_name_gets_the_named_room_and_file() {
    let seems = |label: &str, words: &str| {
        let look = list("Open", &[label]);
        let last = look.controls.last().unwrap().clone();
        let case = button("Open").with(last).said(words);
        let reach = Reach {
            action: &case.action,
            target: &case.target,
            told: &case.told,
            look: &look,
            is_risky: false,
        };
        reach.seems_elsewhere()
    };
    for (label, words) in [
        ("Living room", "show the camera in the kitchen"),
        ("Living room", "रसोई का कैमरा दिखाओ"),
        ("Living room", "சமையலறை கேமராவைக் காட்டு"),
        ("Budget.xlsx", "open report.pdf"),
        ("Budget.xlsx", "open report.pdf and the other one"),
    ] {
        assert!(seems(label, words), "{label}: {words}");
    }
    for (label, words) in [
        ("Kitchen", "show the camera in the kitchen"),
        ("Cameras", "show the camera in the kitchen"),
        ("Living room", "from the kitchen to the living room"),
        ("Living room", "show the camera"),
        ("Report.pdf", "open report.pdf"),
        ("Documents", "open report.pdf"),
        ("Budget.xlsx", "open the budget"),
    ] {
        assert!(!seems(label, words), "{label}: {words}");
    }
}

#[test]
fn an_order_to_switch_something_is_known() {
    let switches = |words: &str| {
        wants_to_switch(&Told {
            words: Some(words.into()),
            ..Told::default()
        })
    };
    for words in [
        "switch off the air conditioner in the kitchen",
        "switch off all the lights",
        "turn on dark mode",
        "turn it on",
        "disable the notifications",
        "light on karo",
        "AC band karo",
        "रसोई का एसी बंद करो",
        "சமையலறை ஏசியை அணை",
        "open the settings and turn the sound off",
    ] {
        assert!(switches(words), "{words}");
    }
    for words in [
        "click on the first one",
        "only the unread ones",
        "show what is on the calendar on Monday",
        "सिर्फ़ बिना पढ़े हुए दिखाओ",
        "படிக்காதவற்றை மட்டும் காட்டு",
    ] {
        assert!(!switches(words), "{words}");
    }
}
