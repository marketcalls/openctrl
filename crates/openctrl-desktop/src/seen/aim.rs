//! Where in a thing a click goes, if something in it is pressed by itself, such as "Delete" on a card.
//!
//! Only the thing itself was judged and named. So the click goes beside the other one, or nowhere.

use super::tree::{is_usable, takes_text};
use openctrl_core::drawing::Spot;
use openctrl_core::screen::{Place, Role, Trouble};

/// The middle first. Then to the left, where a line usually has its text.
pub fn spots(place: Place) -> [Spot; 9] {
    const MIDDLE: f32 = 0.5;
    const START: f32 = 1.0 / 6.0;
    const END: f32 = 5.0 / 6.0;
    [
        (MIDDLE, MIDDLE),
        (START, MIDDLE),
        (END, MIDDLE),
        (MIDDLE, START),
        (MIDDLE, END),
        (START, START),
        (END, START),
        (START, END),
        (END, END),
    ]
    .map(|(x, y)| (place.x + place.width * x, place.y + place.height * y))
}

/// Whether a click on this one, inside of what is called `wanted`, does something else. A click into a text does nothing.
pub fn is_another(role: Role, name: &str, wanted: &str) -> bool {
    let plain = |name: &str| name.trim().to_lowercase();
    let is_the_same = !name.trim().is_empty() && plain(name) == plain(wanted);
    is_usable(role) && !takes_text(role) && !is_the_same
}

pub fn lies_on_it(name: &str) -> Trouble {
    let what = match name.trim() {
        "" => "Another button".into(),
        name => format!("\u{201c}{name}\u{201d}"),
    };
    Trouble::Failed(format!(
        "{what} lies on it, and a click would press that. Choose something else in it."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spot_is_in_the_thing_and_the_middle_comes_first() {
        let place = Place {
            x: 10.0,
            y: 20.0,
            width: 60.0,
            height: 12.0,
        };
        let spots = spots(place);
        assert_eq!(spots[0], (40.0, 26.0));
        for (x, y) in spots {
            assert!((15.0..=65.0).contains(&x) && (21.0..=31.0).contains(&y));
        }
    }

    #[test]
    fn only_what_does_something_else_is_another_one() {
        for (role, name, expected) in [
            (Role::Button, "Delete", true),
            (Role::Link, "Profile", true),
            (Role::Button, "", true),
            (Role::Link, " kim", false),
            (Role::TextField, "Name", false),
            (Role::Text, "Hello", false),
            (Role::Group, "Details", false),
        ] {
            assert_eq!(is_another(role, name, "Kim"), expected, "{role:?} {name}");
        }
        assert!(is_another(Role::Button, "", ""));
    }
}
