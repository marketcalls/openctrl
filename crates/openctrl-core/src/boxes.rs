//! A code with one box for each digit, and a card number in boxes of four digits. Each box takes only its own part, and whoever
//! writes the whole number into the first one leaves the others empty.

use crate::action::Action;
use crate::screen::{Control, ControlId, Role};

/// Shorter ones are an amount or a day, and nothing longer has a box for each digit.
const LENGTH: std::ops::RangeInclusive<usize> = 4..=16;
/// As a card number is printed.
const GROUP: usize = 4;

/// One step for each box, if this one writes a number into the first of them. Empty if it is any other field.
pub(crate) fn steps(controls: &[Control], action: &Action) -> Vec<Action> {
    let (first, text) = match action {
        Action::Type(id, text) | Action::SetValue(id, text) => (*id, text),
        _ => return Vec::new(),
    };
    let parts = split(controls, first, text);
    let is_empty = |id| value(controls, id).is_empty();
    let types = matches!(action, Action::Type(..)) && parts.iter().all(|(id, _)| is_empty(*id));
    let step = |(id, part)| match types {
        true => Action::Type(id, part),
        false => Action::SetValue(id, part),
    };
    parts.into_iter().map(step).collect()
}

/// Which part goes into which box, from left to right. Empty if `first` is not the first of such boxes for this text.
fn split(controls: &[Control], first: ControlId, text: &str) -> Vec<(ControlId, String)> {
    let digits: String = text
        .chars()
        .filter(|it| !it.is_whitespace() && *it != '-')
        .collect();
    let is_number = |text: &str| text.bytes().all(|it| it.is_ascii_digit());
    let Some(box_of) = controls.iter().find(|it| it.id == first) else {
        return Vec::new();
    };
    if !LENGTH.contains(&digits.len()) || !is_number(&digits) {
        return Vec::new();
    }
    let is_near = |one: f32, other: f32| (one - other).abs() <= 2.0;
    let is_beside = |it: &&Control| {
        let (one, other) = (it.place, box_of.place);
        it.role == Role::TextField
            && it.enabled
            && is_near(one.y, other.y)
            && is_near(one.width, other.width)
            && is_near(one.height, other.height)
    };
    let mut line: Vec<_> = controls.iter().filter(is_beside).collect();
    line.sort_by(|one, other| one.place.x.total_cmp(&other.place.x));
    // "Digit 1" and "Digit 2", but not "Name" and "Date of birth".
    let letters = |it: &&Control| -> String {
        let letters = it.name.chars().filter(|it| it.is_alphabetic());
        letters.flat_map(char::to_lowercase).collect()
    };
    // Often the label belongs to the first one alone.
    let have_no_name = || line[1..].iter().all(|it| it.name.trim().is_empty());
    let are_alike = || {
        let first = letters(&line[0]);
        line.iter().all(|it| letters(it) == first) || have_no_name()
    };
    // The margins of a page are four fields in a line too, but wider. Two groups of four are a day, or a phone number.
    let (size, widest) = match line.len() {
        count if count == digits.len() => (1, 1.5),
        count if count > 2 && count * GROUP == digits.len() && are_alike() => (GROUP, 6.0),
        _ => return Vec::new(),
    };
    let fits = |it: &&Control| {
        let value = value(controls, it.id);
        value.len() <= size && is_number(value)
    };
    if line[0].id != first
        || box_of.place.width > widest * box_of.place.height
        || !line.iter().all(fits)
    {
        return Vec::new();
    }
    let parts = digits.as_bytes().chunks(size);
    let parts = parts.map(|part| String::from_utf8_lossy(part).into_owned());
    line.iter().map(|it| it.id).zip(parts).collect()
}

fn value(controls: &[Control], id: ControlId) -> &str {
    let control = controls.iter().find(|it| it.id == id);
    let value = control.and_then(|it| it.value.as_deref());
    value.unwrap_or_default().trim()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::screen::{Place, Role};

    /// So many empty boxes in a line, with the numbers from `first` on.
    pub(crate) fn boxes(count: u32, first: u32, (width, height): (f32, f32)) -> Vec<Control> {
        let one = |at: u32| Control {
            id: ControlId(first + at),
            role: Role::TextField,
            name: format!("Digit {}", at + 1),
            enabled: true,
            place: Place {
                x: 100.0 + at as f32 * (width + 8.0),
                y: 300.0,
                width,
                height,
            },
            ..Control::default()
        };
        (0..count).map(one).collect()
    }

    fn parts(controls: &[Control], text: &str) -> Vec<String> {
        let parts = split(controls, ControlId(1), text).into_iter();
        parts.map(|(id, part)| format!("{} {part}", id.0)).collect()
    }

    const SMALL: (f32, f32) = (40.0, 48.0);

    #[test]
    fn each_box_gets_its_digit() {
        let six = ["1 4", "2 8", "3 2", "4 9", "5 1", "6 3"];
        for text in ["482913", "482 913", " 482-913 "] {
            assert_eq!(parts(&boxes(6, 1, SMALL), text), six, "{text}");
        }
        // In whatever order the app names them.
        let mut mixed = boxes(6, 1, SMALL);
        mixed.reverse();
        assert_eq!(parts(&mixed, "482913"), six);
        // A wrong code is written over.
        let mut old = boxes(6, 1, SMALL);
        for it in &mut old {
            it.value = Some("7".into());
        }
        assert_eq!(parts(&old, "482913"), six);
        let card = boxes(4, 1, (120.0, 40.0));
        let groups = ["1 4111", "2 1111", "3 2222", "4 3333"];
        assert_eq!(parts(&card, "4111 1111 2222 3333"), groups);
    }

    /// Typing would add the digit to the one that stands there.
    #[test]
    fn a_wrong_code_is_written_over() {
        let mut boxes = boxes(4, 1, SMALL);
        let writes = |boxes: &[Control], action: Action| {
            let steps = steps(boxes, &action);
            assert_eq!(steps.len(), 4);
            steps.iter().all(|it| matches!(it, Action::SetValue(..)))
        };
        let types = Action::Type(ControlId(1), "4829".into());
        assert!(!writes(&boxes, types.clone()));
        assert!(writes(
            &boxes,
            Action::SetValue(ControlId(1), "4829".into())
        ));
        boxes[2].value = Some("7".into());
        assert!(writes(&boxes, types));
    }

    #[test]
    fn other_fields_get_the_whole_text() {
        let whole = |controls: &[Control], text: &str| {
            assert_eq!(parts(controls, text), [""; 0], "{text}");
        };
        let six = || boxes(6, 1, SMALL);
        whole(&six(), "48291");
        whole(&six(), "4829131");
        whole(&six(), "48291a");
        whole(&six(), "+482913");
        whole(&boxes(3, 1, SMALL), "482");
        whole(&boxes(1, 1, SMALL), "4829");
        // Not the first one.
        whole(&boxes(6, 0, SMALL), "482913");
        // The four margins of a page, and fields of a form.
        whole(&boxes(4, 1, (60.0, 24.0)), "1200");
        whole(&boxes(4, 1, (400.0, 40.0)), "4111 1111 2222 3333");
        // A stay from one day to another, and three things that have nothing to do with each other.
        let named = |names: &[&str]| {
            let mut fields = boxes(names.len() as u32, 1, (180.0, 40.0));
            for (field, name) in fields.iter_mut().zip(names) {
                field.name = (*name).into();
            }
            fields
        };
        for text in ["15-03-2027", "2027-03-15", "15 03 2027", "98765432"] {
            whole(&named(&["Check-in", "Check-out"]), text);
            whole(&named(&["", ""]), text);
        }
        whole(
            &named(&["Aadhaar", "Name", "Date of birth"]),
            "1234 5678 9012",
        );
        for alike in [
            ["", "", ""],
            ["Card", "Card", "Card"],
            ["Part 1", "Part 2", "Part 3"],
        ] {
            let groups = ["1 1234", "2 5678", "3 9012"];
            assert_eq!(parts(&named(&alike), "1234 5678 9012"), groups, "{alike:?}");
        }
        // Often only the first one has a label.
        let first = |name| parts(&named(&[name, "", ""]), "1234 5678 9012");
        assert_eq!(first("Aadhaar number"), ["1 1234", "2 5678", "3 9012"]);
        let card = parts(&named(&["Card number", "", "", ""]), "4111 1111 2222 3333");
        assert_eq!(card, ["1 4111", "2 1111", "3 2222", "4 3333"]);
        whole(&named(&["Aadhaar", "", "Date of birth"]), "1234 5678 9012");
        let changed = |change: fn(&mut Control)| {
            let mut boxes = six();
            change(&mut boxes[3]);
            boxes
        };
        whole(&changed(|it| it.place.y += 60.0), "482913");
        whole(&changed(|it| it.place.width += 40.0), "482913");
        whole(&changed(|it| it.place.height += 10.0), "482913");
        whole(&changed(|it| it.enabled = false), "482913");
        whole(&changed(|it| it.role = Role::PasswordField), "482913");
        whole(&changed(|it| it.value = Some("12".into())), "482913");
        whole(&changed(|it| it.value = Some("a".into())), "482913");
        let mut button = six();
        button[0].role = Role::Button;
        whole(&button, "482913");
    }
}
