//! Finding a control again, and saying whether something is still what the safety rules have judged.

use super::tree::{Node, control};
use openctrl_core::screen::{Control, Place, Target, Trouble};

/// A control as it was, and what is known about it besides.
pub struct Wanted<'a> {
    pub control: &'a Control,
    /// The window it was in, because a window can be moved.
    pub window: Place,
    /// No other control of that moment had the same role, name and row.
    pub alone: bool,
    /// Where the very same element of the app is now, if it is still there. It may show something else by now.
    pub element: Option<usize>,
}

/// Its position among what the window holds now.
pub fn find(nodes: &[Node], window: Place, wanted: &Wanted) -> Result<usize, Trouble> {
    let fits: Vec<_> = (0..nodes.len())
        .filter(|&index| nodes[index].role == wanted.control.role)
        .map(|index| (index, control(nodes, index, wanted.control.id)))
        .filter(|(_, now)| is_called_the_same(now, wanted.control))
        .collect();
    let is_the_element = |(index, _): &&(usize, Control)| Some(*index) == wanted.element;
    let element = fits.iter().find(is_the_element).map(|(index, _)| *index);
    let before = inside(wanted.control.place, wanted.window);
    let mut placed = fits
        .iter()
        .filter(|(_, now)| is_same_place(before, inside(now.place, window)));
    match (placed.next(), placed.next()) {
        (Some((index, _)), None) => return Ok(*index),
        (Some(_), Some(_)) => return element.ok_or(Trouble::Several),
        (None, _) => {}
    }
    let has_words = !wanted.control.name.is_empty() || wanted.control.row.is_some();
    match (element, fits.len()) {
        // Everything else on the page may have pushed it away.
        (Some(index), 1) if wanted.alone && has_words => Ok(index),
        (_, 0 | 1) => Err(Trouble::Gone),
        _ => Err(Trouble::Several),
    }
}

/// Seen from the corner of the window.
fn inside(place: Place, window: Place) -> Place {
    Place {
        x: place.x - window.x,
        y: place.y - window.y,
        ..place
    }
}

/// Less than half of its height or width away, so that the next line of a list never counts.
fn is_same_place(a: Place, b: Place) -> bool {
    let smallest = a.width.min(a.height).min(b.width).min(b.height);
    let reach = (smallest / 2.0).clamp(2.0, 30.0);
    let middle = |it: Place| (it.x + it.width / 2.0, it.y + it.height / 2.0);
    let ((ax, ay), (bx, by)) = (middle(a), middle(b));
    (ax - bx).abs() < reach && (ay - by).abs() < reach
}

/// For each of the chosen controls, whether nothing else in the window is called the same.
pub fn alone(nodes: &[Node], chosen: &[(usize, Control)]) -> Vec<bool> {
    let is_alone = |(index, chosen): &(usize, Control)| {
        let named = &nodes[*index];
        !nodes.iter().enumerate().any(|(other, node)| {
            other != *index
                && node.role == named.role
                && node.name == named.name
                && is_called_the_same(&control(nodes, other, chosen.id), chosen)
        })
    };
    chosen.iter().map(is_alone).collect()
}

/// Whether both are the same kind of control with the same name in the same row. Says nothing about the place.
pub fn is_called_the_same(a: &Control, b: &Control) -> bool {
    a.role == b.role && a.name == b.name && a.row == b.row
}

/// Whether an approval for `judged` still counts, now that the screen shows `now`. The focus may have changed.
pub fn still_counts(judged: &Target, now: &Target) -> bool {
    let windows = match (&judged.window, &now.window) {
        (Some(a), Some(b)) => {
            a.id == b.id && a.address == b.address && a.dialog == b.dialog && a.app == b.app
        }
        (a, b) => a.is_none() && b.is_none(),
    };
    windows
        && judged.app == now.app
        && is_unchanged(&judged.control, &now.control)
        && is_unchanged(&judged.drop, &now.drop)
        && is_unchanged(&judged.pressed_by_key, &now.pressed_by_key)
        && judged.around == now.around
        && judged.menu_item == now.menu_item
        && judged.language == now.language
}

fn is_unchanged(judged: &Option<Control>, now: &Option<Control>) -> bool {
    match (judged, now) {
        (Some(a), Some(b)) => {
            is_called_the_same(a, b)
                && a.value == b.value
                && a.enabled == b.enabled
                && is_same_place(a.place, b.place)
        }
        (a, b) => a.is_none() && b.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;
    use openctrl_core::screen::{ControlId, Role, Running, Window, WindowId};

    const WINDOW: Place = Place {
        x: 0.0,
        y: 0.0,
        width: 500.0,
        height: 500.0,
    };

    fn wanted(control: &Control, alone: bool, element: Option<usize>) -> Wanted<'_> {
        Wanted {
            control,
            window: WINDOW,
            alone,
            element,
        }
    }

    fn named(nodes: &[Node], name: &str, count: usize) -> Control {
        let mut all = (0..nodes.len()).filter(|&it| nodes[it].name == name);
        control(nodes, all.nth(count).unwrap(), ControlId(1))
    }

    #[test]
    fn finds_what_has_not_changed() {
        let nodes = tree("group\n  button Save\n  button Cancel");
        let save = named(&nodes, "Save", 0);
        assert_eq!(find(&nodes, WINDOW, &wanted(&save, true, None)), Ok(1));
    }

    #[test]
    fn a_row_that_moved_up_is_not_mistaken_for_the_one_that_went_away() {
        let before = tree(
            "list\n  row\n    text Alice\n    button Delete\n  row\n    text Bob\n    button Delete",
        );
        let alice = named(&before, "Delete", 0);
        let after = tree("list\n  row\n    text Bob\n    button Delete");
        // Same button, same place, other row. The app may even use the same element for it.
        for element in [None, Some(3)] {
            let found = find(&after, WINDOW, &wanted(&alice, true, element));
            assert_eq!(found, Err(Trouble::Gone));
        }
    }

    #[test]
    fn a_control_that_moved_is_accepted_only_if_it_is_the_very_same_one() {
        let before = tree("group\n  button Save");
        let save = named(&before, "Save", 0);
        let after = tree("group\n  text Please fill in\n  text all fields\n  button Save");
        assert_eq!(find(&after, WINDOW, &wanted(&save, true, Some(3))), Ok(3));
        // Another one with the same name somewhere else, such as the reply button of another message.
        let found = find(&after, WINDOW, &wanted(&save, true, None));
        assert_eq!(found, Err(Trouble::Gone));
        // There were two of them, so the name says nothing.
        let found = find(&after, WINDOW, &wanted(&save, false, Some(3)));
        assert_eq!(found, Err(Trouble::Gone));
    }

    #[test]
    fn a_control_is_alone_if_its_row_tells_it_apart() {
        let nodes = tree(
            "group\n  button Save\n  button Save\n  list\n    row\n      text A\n      button Open\n    row\n      text B\n      button Open",
        );
        let chosen: Vec<_> = [1, 6]
            .map(|index| (index, control(&nodes, index, ControlId(1))))
            .into();
        assert_eq!(alone(&nodes, &chosen), [false, true]);
    }

    #[test]
    fn two_that_fit_are_too_many() {
        let before = tree("group\n  button OK");
        let ok = named(&before, "OK", 0);
        let mut after = tree("group\n  button OK\n  button OK");
        after[2].place = after[1].place;
        let found = find(&after, WINDOW, &wanted(&ok, true, None));
        assert_eq!(found, Err(Trouble::Several));
        // Unless it is known which one it was.
        assert_eq!(find(&after, WINDOW, &wanted(&ok, true, Some(2))), Ok(2));
        // Neither is where it was.
        after[1].place.y += 200.0;
        after[2].place.y += 300.0;
        let found = find(&after, WINDOW, &wanted(&ok, true, None));
        assert_eq!(found, Err(Trouble::Several));
    }

    #[test]
    fn a_control_that_is_called_something_else_now_is_gone() {
        let play = named(&tree("group\n  button Play"), "Play", 0);
        let after = tree("group\n  button Delete");
        let found = find(&after, WINDOW, &wanted(&play, true, Some(1)));
        assert_eq!(found, Err(Trouble::Gone));
        let after = tree("group\n  link Play");
        assert_eq!(
            find(&after, WINDOW, &wanted(&play, true, Some(1))),
            Err(Trouble::Gone)
        );
    }

    #[test]
    fn moving_the_whole_window_changes_nothing() {
        let mut nodes = tree("group\n  button Save\n  button Save");
        let save = named(&nodes, "Save", 1);
        for node in &mut nodes {
            node.place.x += 300.0;
            node.place.y += 30.0;
        }
        let moved = Place {
            x: 300.0,
            y: 30.0,
            ..WINDOW
        };
        assert_eq!(find(&nodes, moved, &wanted(&save, false, None)), Ok(2));
    }

    #[test]
    fn a_button_without_a_name_counts_only_at_its_place() {
        let before = tree("group\n  button");
        let nameless = named(&before, "", 1);
        let mut after = before.clone();
        assert_eq!(
            find(&after, WINDOW, &wanted(&nameless, true, Some(1))),
            Ok(1)
        );
        after[1].place.y += 60.0;
        assert_eq!(
            find(&after, WINDOW, &wanted(&nameless, true, Some(1))),
            Err(Trouble::Gone)
        );
    }

    fn target() -> Target {
        Target {
            app: Running {
                name: "Notes".into(),
                id: "com.example.notes".into(),
                pid: 7,
            },
            window: Some(Window {
                id: WindowId(3),
                title: "Draft".into(),
                ..Window::default()
            }),
            control: Some(Control {
                role: Role::Button,
                name: "OK".into(),
                enabled: true,
                place: WINDOW,
                ..Control::default()
            }),
            around: vec!["Delete 1 file?".into(), "OK".into()],
            ..Target::default()
        }
    }

    #[test]
    fn an_approval_counts_for_the_same_target_also_if_the_focus_moved() {
        let mut now = target();
        assert!(still_counts(&target(), &now));
        if let Some(control) = &mut now.control {
            control.focused = true;
            control.place.x += 1.0;
        }
        assert!(still_counts(&target(), &now));
    }

    #[test]
    fn an_approval_ends_when_anything_that_was_judged_changes() {
        type Change = fn(&mut Target);
        let changes: [(&str, Change); 9] = [
            ("another app", |it| it.app.pid = 8),
            ("another window", |it| {
                it.window.as_mut().unwrap().id = WindowId(4);
            }),
            ("another page", |it| {
                it.window.as_mut().unwrap().address = Some(Ok("https://example.com/".into()));
            }),
            ("another question", |it| {
                it.around[0] = "Delete 30 files?".into()
            }),
            ("another name", |it| {
                it.control.as_mut().unwrap().name = "Send".into();
            }),
            ("another row", |it| {
                it.control.as_mut().unwrap().row = Some("Bob".into());
            }),
            ("another value", |it| {
                it.control.as_mut().unwrap().value = Some("1".into());
            }),
            ("no control", |it| it.control = None),
            ("another menu item", |it| it.menu_item = vec!["File".into()]),
        ];
        for (what, change) in changes {
            let mut now = target();
            change(&mut now);
            assert!(!still_counts(&target(), &now), "{what}");
        }
    }
}
