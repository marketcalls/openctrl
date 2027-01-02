//! Pages that show only by the place of a thing whose it is, and orders with more around them than the order.

use super::*;
use crate::screen::Window;

const ROOMS: [&str; 3] = ["Bedroom", "Kitchen", "Living room"];

fn tall(mut control: Control, height: f32) -> Control {
    control.place.height = height;
    control
}

fn page(title: &str, mut controls: Vec<Control>) -> Look {
    for (id, control) in (1..).zip(&mut controls) {
        control.id = ControlId(id);
    }
    let window = Window {
        title: title.into(),
        ..Window::default()
    };
    Look {
        window: Some(window),
        controls,
        ..Look::default()
    }
}

/// Each name with its place beside the switch or around it, and the name of that switch.
fn lines(role: Role, name_at: f32, things: [&str; 3]) -> Look {
    let lines = ROOMS.iter().zip(things).zip(0..);
    let controls = lines.flat_map(|((room, thing), line)| {
        let top = line as f32 * 60.0;
        let name = tall(at(control(role, room), 0, (10.0, top + name_at)), 18.0);
        let switch = set(control(Role::Switch, thing), "on");
        [name, tall(at(switch, 0, (400.0, top)), 30.0)]
    });
    page("Home", controls.collect())
}

/// Presses the switch in this line, from the top.
fn switches(look: &Look, line: usize, words: &str) -> Option<String> {
    let mut all = look.controls.iter().filter(|it| it.role == Role::Switch);
    let it = all.nth(line).unwrap().clone();
    why(&press(Role::Switch, "").with(it).said(words), look, false)
}

const LIGHTS: [&str; 3] = ["Light"; 3];

#[test]
fn the_name_in_the_same_line_says_the_room() {
    for role in [Role::Text, Role::Heading] {
        let look = lines(role, 6.0, LIGHTS);
        for words in [
            "Switch off the light in the kitchen",
            "kitchen ki light band karo",
            "கிச்சன் லைட் ஆஃப் பண்ணு",
        ] {
            assert_eq!(switches(&look, 1, words), None, "{role:?}: {words}");
            assert!(switches(&look, 0, words).is_some(), "{role:?}: {words}");
            assert!(switches(&look, 2, words).is_some(), "{role:?}: {words}");
        }
    }
}

/// On tiles, the name can stand below its switch.
#[test]
fn a_name_below_its_switch_holds_nothing_back() {
    let words = "Switch off the light in the kitchen";
    for role in [Role::Text, Role::Heading] {
        let look = lines(role, 34.0, LIGHTS);
        for line in 0..3 {
            assert_eq!(switches(&look, line, words), None, "{role:?}: {line}");
        }
    }
}

/// Rooms to choose from at the side, and beside them the things of the one that is open.
#[test]
fn a_list_of_rooms_at_the_side_says_nothing_about_the_things_beside_it() {
    let things = ["Light", "Air conditioner", "Fan"];
    for name_at in [-4.0, 6.0, 20.0] {
        for title in ["Kitchen", "Home"] {
            let mut look = lines(Role::Text, name_at, things);
            look.window.as_mut().unwrap().title = title.into();
            for (line, thing) in things.iter().enumerate() {
                let words = format!("Switch off the {thing} in the kitchen");
                let why = switches(&look, line, &words);
                assert_eq!(why, None, "{title}, {name_at}: {thing}");
            }
        }
    }
    // Nothing stands between these.
    let mut look = lines(Role::Heading, 6.0, things);
    for (control, top) in look.controls.iter_mut().step_by(2).zip([0.0, 20.0, 40.0]) {
        control.place.y = top - 100.0;
    }
    assert_eq!(
        switches(&look, 1, "Switch off the air conditioner in the kitchen"),
        None
    );
}

/// The window says that it is the right room.
#[test]
fn what_stands_in_the_window_of_the_room_is_in_the_room() {
    let mut look = home(&["Kitchen", "Living room"], Shows::OnlyAsAHeading);
    let words = "Switch off the air conditioner in the kitchen";
    assert!(cools(&look, words).is_some());
    look.window = page("My kitchen", vec![]).window;
    assert_eq!(cools(&look, words), None);
}

/// A list of people at the left, and beside it the numbers of the one that is open.
fn contacts(numbers: &[&str]) -> Look {
    let call = |row: &str, place| at(in_row(control(Role::Button, "Call"), row), 0, place);
    let people = ["Sam Lee", "Kim Stone"].iter().zip(0..);
    let people = people.map(|(row, line)| call(row, (200.0, line as f32 * 40.0)));
    let numbers = numbers.iter().zip(0..);
    let numbers = numbers.map(|(row, line)| call(row, (700.0, 90.0 + line as f32 * 40.0)));
    page("Sam Lee", people.chain(numbers).collect())
}

#[test]
fn a_number_on_their_card_is_theirs() {
    let numbers = [
        "mobile +1 555 0100",
        "work +1 555 0101",
        "Home 555 0102",
        "555 0103",
        "Ferry Lane office",
    ];
    let look = contacts(&numbers);
    let calls = |row: &str| {
        let mut all = look.controls.iter();
        let it = all.find(|it| it.row.as_deref() == Some(row)).unwrap();
        why(
            &button("Call").with(it.clone()).said("Call Sam Lee"),
            &look,
            true,
        )
    };
    assert_eq!(calls("Sam Lee"), None);
    for number in numbers {
        assert_eq!(calls(number), None, "{number}");
    }
    assert!(calls("Kim Stone").is_some());
    // Also if the card stands below the list
    let rows = ["Sam Lee", "Kim Stone", "mobile 555 0100"];
    assert_eq!(in_the_last("Call", &rows, "Call Sam Lee"), None);
}

/// It is the same order with and without a "thank you".
#[test]
fn a_kind_word_changes_nothing() {
    let look = home(&["Kitchen", "Living room"], Shows::InTheRow);
    for words in [
        "Turn the kitchen AC off, thanks",
        "Turn the kitchen AC off thanks",
        "Turn the kitchen AC off, thank you very much",
        "Turn the kitchen AC off. Thank you so much!",
        "Good morning, turn off the kitchen AC",
        "good evening turn off the kitchen AC please",
        "Hello, turn off the kitchen AC, please, thanks a lot",
        "kitchen ka AC band karo, shukriya",
        "रसोई का एसी बंद करो, धन्यवाद",
        "கிச்சன் ஏசி ஆஃப் பண்ணு, நன்றி",
    ] {
        assert!(cools(&look, words).is_some(), "{words}");
    }
    for words in [
        "Turn the kitchen AC off, thank you, and the AC in the living room",
        "Thanks for the kitchen, turn off the AC",
        "Turn the living room AC off, thanks",
    ] {
        assert_eq!(cools(&look, words), None, "{words}");
    }
}
