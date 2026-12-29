//! A window with more in it than the list shows.

use super::*;

fn cut(names: &[(Role, &str)]) -> Desk {
    Desk {
        cut: true,
        ..Desk::new(controls(names))
    }
}

/// What fits may be below, so nobody can say that it is not there.
#[test]
fn what_is_not_in_a_list_that_was_cut_may_still_be_there() {
    let names = [(Role::Button, "Save"), (Role::TextField, "Search")];
    for text in [
        "click invoice",
        "right click invoice",
        "type hi in the note field",
        "select invoice",
        "tick newsletter",
    ] {
        assert_eq!(says(text, &mut cut(&names)), Touched::NotInPart, "{text}");
        assert_eq!(
            says(text, &mut Desk::new(controls(&names))),
            Touched::Nothing,
            "{text}"
        );
    }
    // Here the list says nothing about what is missing.
    for text in ["type hi", "replace five with six"] {
        assert_eq!(says(text, &mut cut(&names)), Touched::Nothing, "{text}");
    }
}

#[test]
fn a_part_of_a_name_is_not_enough_if_the_list_was_cut() {
    let names = [(Role::Button, "Delete draft"), (Role::Link, "Report")];
    let mut desk = cut(&names);
    let Touched::Which(which) = says("click delete", &mut desk) else {
        panic!("pressed it")
    };
    assert_eq!((which.places().len(), desk.did.len()), (1, 0));
    // The whole name is enough, also with the word for what it is.
    for (text, name) in [
        ("click delete draft", "Delete draft"),
        ("click the report", "Report"),
        ("click the report link", "Report"),
    ] {
        assert_eq!(says(text, &mut desk), done(&format!("Pressed {name}")));
    }
    let mut whole = Desk::new(controls(&names));
    assert_eq!(
        says("click delete", &mut whole),
        done("Pressed Delete draft")
    );
}

/// A list of mails on a large display.
#[test]
fn as_many_get_a_number_as_the_list_can_hold() {
    let mut mails = controls(&[(Role::Link, "Mail"); 390]);
    for (at, mail) in mails.iter_mut().enumerate() {
        mail.place.y = at as f32;
        mail.place.x = (at % 7) as f32 * 100.0;
    }
    let Touched::Which(which) = says("show numbers", &mut Desk::new(mails)) else {
        panic!("no numbers")
    };
    assert_eq!(which.places().len(), 390);
}
