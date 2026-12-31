//! What is done instead of pressing the keys that usually stand for it.

use super::*;
use crate::action::Direction;

fn to_the_end(direction: Direction) -> Action {
    Action::Scroll {
        control: None,
        direction,
        pages: 50.0,
    }
}

pub fn keys(text: &str, id: u32) -> Action {
    let mut keys = Keys::default();
    for part in text.split(' ') {
        match part {
            "main" => keys.main = true,
            "shift" => keys.shift = true,
            "alt" => keys.alt = true,
            key => keys.key = key.into(),
        }
    }
    Action::Key(ControlId(id), keys)
}

pub fn on(system: System, text: &str, desk: &mut Desk) -> Touched {
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    carry_out(&read(text).unwrap(), desk, Some(system), &go)
}

/// In a list of files the keys for it open what is selected, and in a field they only move the caret.
#[test]
fn whoever_goes_to_the_end_turns_the_wheel() {
    for role in [Role::Row, Role::TextField, Role::TextArea, Role::Button] {
        for (text, direction, end) in [
            ("scroll to the bottom", Direction::Down, "This is the end"),
            ("go to the end", Direction::Down, "This is the end"),
            ("go to top", Direction::Up, "This is the top"),
        ] {
            let mut desk = Desk::new(controls(&[(role, "report"), (Role::Text, "Hello")]));
            desk.controls[0].focused = true;
            // The first one gets there, and the second one moves nothing.
            desk.moves = 1;
            assert_eq!(says(text, &mut desk), done(end), "{role:?} {text}");
            assert_eq!(desk.did, vec![to_the_end(direction); 2], "{role:?} {text}");
        }
    }
    for (text, direction) in [
        ("Go to the top of the page.", Direction::Up),
        ("scroll to the very top", Direction::Up),
        ("Scroll all the way up", Direction::Up),
        ("go to the top of this document", Direction::Up),
        ("Scroll all the way down.", Direction::Down),
        ("scroll to the very bottom", Direction::Down),
        ("scroll all the way to the bottom", Direction::Down),
        ("go to the end of the list", Direction::Down),
    ] {
        let mut desk = Desk::new(controls(&[(Role::Text, "Hello")]));
        assert!(
            matches!(says(text, &mut desk), Touched::Over(Outcome::Done(_))),
            "{text}"
        );
        assert_eq!(desk.did, [to_the_end(direction)], "{text}");
    }
    for text in [
        "scroll down to the comments",
        "go to the end of the line",
        "go to the top of the class",
        "scroll to the bottom of the second page",
        "go all the way",
        // One page, or the next command. Only "scroll" says it, and that is no key.
        "go down",
        "go up",
        // Whoever wants it once more says how often.
        "undo again",
        "close the tab once more",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
    // Some pages load more and more.
    let mut desk = Desk::browser(controls(&[(Role::Link, "Next")]));
    desk.moves = 1000;
    assert_eq!(
        says("scroll to the bottom", &mut desk),
        done("Scrolled down")
    );
    assert!(desk.did.len() < 10, "{}", desk.did.len());
    desk.moves = 1000;
    assert_eq!(says("scroll to the top", &mut desk), done("Scrolled up"));
}

/// The page was still being built up, or the app was busy.
#[test]
fn one_step_that_did_not_work_does_not_end_the_way_to_the_end() {
    for (trouble, goes_on) in [
        (Trouble::Gone, true),
        (Trouble::Slow, true),
        (Trouble::NoAnswer, false),
    ] {
        let mut desk = Desk::browser(controls(&[(Role::Link, "Next")]));
        (desk.moves, desk.fails_once) = (1, Some(trouble.clone()));
        let end = says("scroll to the bottom", &mut desk);
        let expected = match goes_on {
            true => done("This is the end"),
            false => Touched::Over(Outcome::Stuck(trouble)),
        };
        assert_eq!(end, expected);
    }
}

/// There the caret has to go along.
#[test]
fn in_a_document_the_keys_go_to_its_end() {
    for (system, top, bottom) in [
        (System::Mac, "main up", "main down"),
        (System::Windows, "main home", "main end"),
    ] {
        for (text, pressed) in [("go to top", top), ("go to the end", bottom)] {
            let mut desk = writing("Dear Sam");
            desk.controls[0].place = desk.window().place;
            assert!(matches!(
                on(system, text, &mut desk),
                Touched::Over(Outcome::Done(_))
            ));
            assert_eq!(desk.did, [keys(pressed, 1)], "{text}");
        }
    }
}

#[test]
fn a_new_line_begins_without_sending_anything() {
    for (text, times) in [
        ("new line", 1),
        ("New line.", 1),
        ("start a new line", 1),
        ("insert a new line", 1),
        ("type new line", 1),
        ("new paragraph", 2),
        ("type a new paragraph", 2),
        ("begin new paragraph", 2),
    ] {
        let mut desk = writing("");
        says("type Dear Sam", &mut desk);
        desk.did.clear();
        let begun = says(text, &mut desk);
        assert!(
            matches!(begun, Touched::Over(Outcome::Done(_))),
            "{text}: {begun:?}"
        );
        assert_eq!(desk.did, vec![keys("shift return", 1); times], "{text}");
        // It is still the same letter.
        assert!(desk.last.as_ref().is_some_and(|it| !it.is_left), "{text}");
        says("type Thank you", &mut desk);
        let next = Action::Type(ControlId(1), "Thank you".into());
        assert_eq!(desk.did.last(), Some(&next), "{text}");
    }
    // It would send this one, or there is nothing to write into.
    for role in [Role::TextField, Role::Button] {
        let mut desk = Desk::new(controls(&[(role, "Search")]));
        desk.controls[0].focused = true;
        let said = says("new line", &mut desk);
        assert!(matches!(said, Touched::Over(Outcome::Said(_))), "{said:?}");
        assert!(desk.did.is_empty());
    }
    for text in ["type a new line of code", "new lines for the play"] {
        assert!(!matches!(read(text), Some(Touch::Keys(..))), "{text}");
    }
}

/// There, Shift and Return would only break the line inside of a paragraph or of a point of a list.
#[test]
fn a_new_line_in_a_document_is_a_real_one() {
    let real = |action: &Action, target: &Target, told: &Told| {
        Rules::default().judge(action, target, told)
    };
    let pressed = |app: &'static str, field: &str, said: &str| {
        let mut desk = writing("Milk");
        desk.app = app;
        desk.controls[0].name = field.into();
        let end = carry_out(&read(said).unwrap(), &mut desk, Some(System::Mac), &real);
        let is_done = matches!(end, Touched::Over(Outcome::Done(_)));
        assert!(is_done, "{said} in {app}, {field}: {end:?}");
        desk.did
    };
    let documents = [
        "com.apple.iwork.pages",
        "com.apple.iwork.keynote",
        "com.apple.Notes",
        "WINWORD.EXE",
        "powerpnt.exe",
    ];
    for app in documents {
        for (said, times) in [("new line", 1), ("new paragraph", 2)] {
            assert_eq!(
                pressed(app, "Page 1", said),
                vec![keys("return", 1); times],
                "{app}"
            );
        }
        // Such an app can have a chat or comments beside the document, and there Return can send.
        for field in ["Comment", "Reply", "Message to all", "Chat", "Search"] {
            let shift = [keys("shift return", 1)];
            assert_eq!(pressed(app, field, "new line"), shift, "{app}, {field}");
        }
    }
    // In all others nobody knows what Return does, or it makes no difference.
    for app in ["com.example.notes", "com.apple.dt.Xcode"] {
        let shift = [keys("shift return", 1)];
        assert_eq!(pressed(app, "Page 1", "new line"), shift, "{app}");
    }
    let mut dialog = writing("Milk");
    dialog.app = documents[0];
    let asks = Window {
        dialog: true,
        ..dialog.window()
    };
    dialog.then = Some((0, asks));
    says("new line", &mut dialog);
    assert_eq!(
        dialog.did,
        [keys("shift return", 1)],
        "Return presses its button"
    );
}

/// Everybody saves in the middle of a long letter, and of that the list shows only the beginning.
#[test]
fn keys_that_change_nothing_in_a_text_do_not_end_it() {
    let after = |said: &str, value: Option<&str>| {
        let mut desk = writing("");
        says("type I have read the contract", &mut desk);
        desk.controls[0].value = value.map(Into::into);
        says(said, &mut desk);
        let look = desk.look(false).unwrap();
        desk.last.unwrap().field(&look).is_some()
    };
    let cut = Some("Dear Sam, thank you for\u{2026}");
    for said in [
        "save",
        "copy",
        "print",
        "zoom in",
        "zoom out",
        "normal size",
    ] {
        assert!(after(said, cut), "{said}");
        assert!(after(said, None), "{said}");
    }
    // Here the caret may be elsewhere. The name of the field still tells where a long text is, but nothing tells it without one.
    for said in ["press left", "undo", "paste", "find on page"] {
        assert!(after(said, cut), "{said}");
        assert!(!after(said, None), "{said}");
    }
    let mut desk = writing("");
    says("type I have read the contract", &mut desk);
    says("press left", &mut desk);
    desk.controls[0].value = cut.map(Into::into);
    desk.controls[0].name = "Search".into();
    let look = desk.look(false).unwrap();
    assert!(desk.last.unwrap().field(&look).is_none(), "another field");
}

/// A field that does not tell what is in it gets no space at the beginning of a line either.
#[test]
fn a_new_line_is_remembered_where_nobody_can_read_the_text() {
    let mut desk = writing("");
    desk.controls[0].value = None;
    says("type We meet at five", &mut desk);
    says("new line", &mut desk);
    says("type Bring the plans", &mut desk);
    let next = Action::Type(ControlId(1), "Bring the plans".into());
    assert_eq!(desk.did.last(), Some(&next));
}

#[test]
fn a_window_closes_by_its_own_button() {
    let window = || {
        Desk::browser(controls(&[
            (Role::TextArea, "Note"),
            (Role::Button, "Close window"),
        ]))
    };
    for text in [
        "close this window",
        "Close the window.",
        "close window",
        "close the current window",
    ] {
        for system in [System::Mac, System::Windows] {
            let mut desk = window();
            assert_eq!(on(system, text, &mut desk), done("Closed the window"));
            assert_eq!(desk.did, [Action::Press(ControlId(2))], "{text}");
        }
    }
    let mut desk = window();
    let asks = Window {
        id: WindowId(9),
        dialog: true,
        ..desk.window()
    };
    desk.then = Some((1, asks));
    let said = says("close this window", &mut desk);
    assert_eq!(said, wants(ASKS));
    // Some have none, or show it only under the pointer. Then the keys, but not those that close only a tab.
    for (system, is_browser, pressed) in [
        (System::Mac, false, "main w"),
        (System::Mac, true, "main shift w"),
        (System::Windows, false, "alt f4"),
        (System::Windows, true, "alt f4"),
    ] {
        let mut desk = window();
        desk.controls.pop();
        if !is_browser {
            desk.address = None;
        }
        assert_eq!(
            on(system, "close this window", &mut desk),
            done("Closed the window")
        );
        assert_eq!(desk.did, [keys(pressed, 1)], "{system:?} {is_browser}");
    }
}

/// On a Mac, the key with this name takes away what is before the caret.
#[test]
fn delete_is_the_key_that_is_called_so_on_this_keyboard() {
    for (text, system, pressed) in [
        ("press delete", System::Mac, "backspace"),
        ("press command delete", System::Mac, "main backspace"),
        ("press forward delete", System::Mac, "delete"),
        ("press delete", System::Windows, "delete"),
        ("press forward delete", System::Windows, "delete"),
        ("press backspace", System::Mac, "backspace"),
    ] {
        let mut desk = writing("Dear Samm");
        on(system, text, &mut desk);
        assert_eq!(desk.did, [keys(pressed, 1)], "{text} on {system:?}");
    }
    let mut desk = writing("Dear Samm");
    assert_eq!(says("press delete", &mut desk), done("Pressed Delete"));
}

#[test]
fn a_value_goes_into_the_cell_that_is_chosen() {
    let sheet = |name: &str| {
        let mut desk = Desk::new(controls(&[(Role::Cell, name), (Role::Cell, "C7")]));
        desk.controls[0].focused = true;
        desk
    };
    let mut desk = sheet("B7");
    for value in ["120", "Rent"] {
        assert_eq!(says(&format!("type {value}"), &mut desk), done("Typed it"));
        let typed = Action::Type(ControlId(1), value.into());
        assert_eq!(desk.did.last(), Some(&typed));
    }
    // What was written before that is no longer what "scratch that" means.
    let mut desk = Desk::new(controls(&[(Role::TextArea, "Note"), (Role::Cell, "B7")]));
    desk.controls[0].focused = true;
    says("type Rent for May", &mut desk);
    assert!(desk.last.is_some());
    desk.controls[0].focused = false;
    desk.controls[1].focused = true;
    assert_eq!(says("type 120", &mut desk), done("Typed it"));
    assert!(desk.last.is_none());
    let mut mail = sheet("Q3");
    mail.address = Some("https://example.com/mail");
    let mut two = sheet("B7");
    two.controls[1].focused = true;
    let mut off = sheet("B7");
    off.controls[0].enabled = false;
    for mut desk in [sheet("Invoice from Sam"), mail, two, off] {
        assert_eq!(says("type 120", &mut desk), Touched::Nothing);
        assert!(desk.did.is_empty());
    }
}

/// On Windows they look like the rows of a list, and those take no text. An AI could not do more, so nobody waits for one.
#[test]
fn whoever_types_into_a_cell_that_takes_nothing_hears_why() {
    let list = |names: [&str; 2]| {
        let mut desk = Desk::new(controls(&names.map(|name| (Role::Row, name))));
        desk.controls[0].focused = true;
        desk
    };
    let mut desk = list(["B7", "C7"]);
    let why = "This is a cell of a sheet, and I cannot write into it yet.";
    assert_eq!(
        says("type 120", &mut desk),
        Touched::Over(Outcome::Said(why.into()))
    );
    // An AI may find the field that this one names.
    let named = says("type 120 in the search field", &mut desk);
    assert_eq!(named, Touched::Nothing);
    assert!(desk.did.is_empty());
    // These could be files, and there it is a task like any other.
    let mut page = list(["B7", "C7"]);
    page.address = Some("https://example.com/files");
    let mut nowhere = list(["B7", "C7"]);
    nowhere.controls[0].focused = false;
    for mut desk in [
        list(["Q3", "Q4"]),
        list(["B7", "Plan"]),
        list(["Plan", "C7"]),
        page,
        nowhere,
    ] {
        assert_eq!(says("type 120", &mut desk), Touched::Nothing);
    }
}

/// "Fifteen" and "fifty" are heard one for the other, and what has the wrong number may be "Delete".
#[test]
fn no_two_numbers_sound_alike() {
    let numbers: Vec<_> = (0..400).map(number).collect();
    assert_eq!(numbers[..3], [1, 2, 3]);
    assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]));
    let names: Vec<_> = numbers.iter().map(|it| format!("Button {it}")).collect();
    let all: Vec<_> = names.iter().map(|it| (Role::Button, it.as_str())).collect();
    let numbered = Numbered::Controls(controls(&all));
    for (heard, meant) in [
        (30, 13),
        (40, 14),
        (50, 15),
        (60, 16),
        (70, 17),
        (80, 18),
        (90, 19),
    ] {
        for hundred in [0, 100, 300] {
            assert!(!numbers.contains(&(hundred + heard)), "{heard}");
            let Some(Touch::Numbered(it, How::Press)) =
                read_number(&format!("click {}", hundred + heard), &numbered)
            else {
                panic!("{heard}")
            };
            assert_eq!(it.name, format!("Button {}", hundred + meant));
        }
    }
    let Some(Touch::Move(from, to)) = read_number("drag fifty to ninety", &numbered) else {
        panic!("no drag")
    };
    assert_eq!((&*from.name, &*to.name), ("Button 15", "Button 19"));
}

/// There can be up to 400 of them.
#[test]
fn numbers_above_a_hundred_can_be_said_in_words() {
    let names: Vec<_> = (0..400)
        .map(|it| format!("Button {}", number(it)))
        .collect();
    let all: Vec<_> = names.iter().map(|it| (Role::Button, it.as_str())).collect();
    let numbered = Numbered::Controls(controls(&all));
    for (text, number) in [
        ("click three hundred twelve", 312),
        ("one hundred and five", 105),
        ("a hundred and forty two", 142),
        ("two hundred", 200),
        ("three twelve", 312),
        ("two forty five", 245),
        ("one twenty", 120),
        ("three one two", 312),
        ("one zero five", 105),
        ("double click one hundred ten", 110),
        ("312", 312),
        ("forty two", 42),
        ("one four", 14),
    ] {
        let found = read_number(text, &numbered);
        let (Some(Touch::Numbered(it, How::Press | How::DoubleClick)), wanted) =
            (found, format!("Button {number}"))
        else {
            panic!("{text}")
        };
        assert_eq!(it.name, wanted, "{text}");
    }
    let Some(Touch::Move(from, to)) = read_number("drag one hundred to two hundred ten", &numbered)
    else {
        panic!("no drag")
    };
    assert_eq!(
        (from.name.as_str(), to.name.as_str()),
        ("Button 100", "Button 210")
    );
    for text in [
        "2 and 3",
        "one to two",
        "remind me at 3",
        "three hundred people",
        "five hundred",
        "zero one two",
        "three hundred and",
        "three hundred zero",
    ] {
        assert_eq!(read_number(text, &numbered), None, "{text}");
    }
}

/// There is no such key on a Mac, and the words can be the name of something in the window.
#[test]
fn the_start_menu_opens_with_its_key() {
    let said = |system, text: &str| {
        let names = [(Role::Button, "Windows Update"), (Role::TextField, "Name")];
        let mut desk = Desk::new(controls(&names));
        desk.controls[1].focused = true;
        (on(system, text, &mut desk), desk.did)
    };
    for text in [
        "press windows",
        "press the windows key",
        "press the windows button",
        "open start",
        "open the start menu",
        "show the start menu",
    ] {
        let (touched, did) = said(System::Windows, text);
        assert_eq!(touched, done("Opened Start"), "{text}");
        assert_eq!(did, [keys("main escape", 2)], "{text}");
        let (touched, did) = said(System::Mac, text);
        match text {
            "press windows" => assert_eq!(did, [Action::Press(ControlId(1))]),
            _ => assert_eq!((touched, did.len()), (Touched::Nothing, 0), "{text}"),
        }
    }
    let mut desk = Desk::new(controls(&[(Role::Button, "Windows")]));
    on(System::Windows, "press windows", &mut desk);
    assert_eq!(desk.did, [Action::Press(ControlId(1))]);
}

#[test]
fn a_key_is_called_as_it_is_on_this_keyboard() {
    for (system, said, expected) in [
        (System::Windows, "press windows E", "Pressed Windows E"),
        (System::Windows, "press command E", "Pressed Windows E"),
        (System::Mac, "press command E", "Pressed Command E"),
        (System::Windows, "press control E", "Pressed Control E"),
    ] {
        let mut desk = Desk::new(controls(&[(Role::TextField, "Name")]));
        assert_eq!(on(system, said, &mut desk), done(expected), "{said}");
    }
}

/// Nothing is ever typed into the address of a folder, so nobody is invited to.
#[test]
fn the_address_of_a_folder_is_no_field_to_type_into() {
    let folder = |app: &'static str, system| {
        let mut desk = Desk {
            app,
            ..Desk::new(controls(&[(Role::TextField, "Address Bar")]))
        };
        let touched = on(system, "address bar", &mut desk);
        assert!(desk.did.is_empty(), "{:?}", desk.did);
        touched
    };
    let Touched::Over(Outcome::Said(why)) = folder("explorer.exe", System::Windows) else {
        panic!("nothing was said")
    };
    assert!(why.contains("\u{201c}click Downloads\u{201d}"), "{why}");
    // The AI knows the way there.
    assert_eq!(folder("com.apple.finder", System::Mac), Touched::Nothing);
}

/// What is said next is a new command, so a bare word would never get into the field.
#[test]
fn whoever_opens_a_field_hears_how_to_write_into_it() {
    for (text, says_how) in [
        ("find on this page", "type shoes"),
        ("address bar", "type example.com"),
        ("go to the address bar", "type weather in Chennai"),
    ] {
        let mut desk = Desk::browser(controls(&[(Role::TextField, "Field")]));
        desk.controls[0].focused = true;
        let Touched::Over(Outcome::Done(said)) = says(text, &mut desk) else {
            panic!("{text}")
        };
        assert!(said.contains("Say \u{201c}type\u{201d}"), "{said}");
        assert!(!said.contains('?'), "{said}");
        desk.did.clear();
        assert_eq!(says(says_how, &mut desk), done("Typed it"));
        assert!(matches!(desk.did[..], [Action::Type(..)]), "{:?}", desk.did);
    }
}
