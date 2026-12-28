//! Finding a control again, and saying whether something is still what the safety rules have judged.

use super::tree::{Node, control};
use openctrl_core::screen::{Control, Place, Target, Trouble, Window};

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
    let old = wanted.control;
    let same_role = (0..nodes.len()).filter(|&it| nodes[it].role == old.role);
    let fits: Vec<(usize, Place)> = same_role
        .map(|it| (it, control(nodes, it, old.id)))
        .filter(|(_, now)| is_called_the_same(now, old))
        .map(|(it, now)| (it, inside(now.place, window)))
        .collect();
    let element = wanted
        .element
        .filter(|it| fits.iter().any(|(fit, _)| fit == it));
    let place = inside(old.place, wanted.window);
    let mut there = fits.iter().filter(|(_, now)| is_same_place(place, *now));
    if let Some((only, _)) = there.next() {
        return match there.next() {
            None => Ok(*only),
            Some(_) => element.ok_or(Trouble::Several),
        };
    }
    let has_words = !old.name.is_empty() || old.row.is_some();
    match (element, fits.len()) {
        // Everything else on the page may have pushed it away.
        (Some(it), 1) if wanted.alone && has_words => Ok(it),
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
    let sides = [a.width, a.height, b.width, b.height];
    let smallest = sides.into_iter().fold(f32::INFINITY, f32::min);
    let reach = (smallest / 2.0).clamp(2.0, 30.0);
    let across = (a.x + a.width / 2.0) - (b.x + b.width / 2.0);
    let down = (a.y + a.height / 2.0) - (b.y + b.height / 2.0);
    across.abs() < reach && down.abs() < reach
}

/// For each of the chosen controls, whether nothing else in the window is called the same.
pub fn alone(nodes: &[Node], chosen: &[(usize, Control)]) -> Vec<bool> {
    let has_twin = |index: usize, named: &Control| {
        let node = &nodes[index];
        let mut others = (0..nodes.len()).filter(|&it| it != index);
        others.any(|it| {
            nodes[it].role == node.role
                && nodes[it].name == node.name
                && is_called_the_same(&control(nodes, it, named.id), named)
        })
    };
    chosen.iter().map(|(at, it)| !has_twin(*at, it)).collect()
}

/// Whether both are the same kind of control with the same name in the same row. Says nothing about the place.
fn is_called_the_same(a: &Control, b: &Control) -> bool {
    a.role == b.role && a.name == b.name && a.row == b.row
}

/// Whether an approval for `judged` still counts, now that the screen shows `now`. The focus may have changed, and the title of
/// the window, because many apps show there whether something is saved.
pub fn still_counts(judged: &Target, now: &Target) -> bool {
    both(&judged.window, &now.window, is_same_window)
        && judged.app == now.app
        && both(&judged.control, &now.control, is_unchanged)
        && both(&judged.drop, &now.drop, is_unchanged)
        && both(&judged.pressed_by_key, &now.pressed_by_key, is_unchanged)
        && judged.around == now.around
        && judged.menu_item == now.menu_item
        && judged.language == now.language
}

/// Both missing counts as the same.
fn both<T>(a: &Option<T>, b: &Option<T>, same: impl Fn(&T, &T) -> bool) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        (a, b) => a.is_none() && b.is_none(),
    }
}

fn is_same_window(a: &Window, b: &Window) -> bool {
    a.id == b.id && a.app == b.app && a.dialog == b.dialog && a.address == b.address
}

fn is_unchanged(a: &Control, b: &Control) -> bool {
    is_called_the_same(a, b)
        && a.value == b.value
        && a.enabled == b.enabled
        && is_same_place(a.place, b.place)
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;
    use openctrl_core::screen::{ControlId, Role, Running, WindowId};

    const WINDOW: Place = Place {
        x: 0.0,
        y: 0.0,
        width: 500.0,
        height: 500.0,
    };

    /// Looks for the control `name` of `before` in `after`.
    fn again(
        before: &[Node],
        name: &str,
        alone: bool,
        after: &[Node],
        element: Option<usize>,
    ) -> Result<usize, Trouble> {
        let index = before.iter().rposition(|it| it.name == name).unwrap();
        let old = control(before, index, ControlId(1));
        let wanted = Wanted {
            control: &old,
            window: WINDOW,
            alone,
            element,
        };
        find(after, WINDOW, &wanted)
    }

    #[test]
    fn finds_what_has_not_changed() {
        let nodes = tree("group\n  button Save\n  button Cancel");
        assert_eq!(again(&nodes, "Save", true, &nodes, None), Ok(1));
    }

    #[test]
    fn a_row_that_moved_up_is_not_mistaken_for_the_one_that_went_away() {
        let alice = "list\n  row\n    text Alice\n    button Delete";
        let bob = "list\n  row\n    text Bob\n    button Delete";
        let (before, after) = (tree(alice), tree(bob));
        // Same button, same place, other row. The app may even use the same element for it.
        for element in [None, Some(3)] {
            let found = again(&before, "Delete", true, &after, element);
            assert_eq!(found, Err(Trouble::Gone));
        }
    }

    #[test]
    fn a_control_that_moved_is_accepted_only_if_it_is_the_very_same_one() {
        let before = tree("group\n  button Save");
        let after = tree("group\n  text Please fill in\n  text all fields\n  button Save");
        assert_eq!(again(&before, "Save", true, &after, Some(3)), Ok(3));
        // Another one with the same name somewhere else, such as the reply button of another message.
        let found = again(&before, "Save", true, &after, None);
        assert_eq!(found, Err(Trouble::Gone));
        // There were two of them, so the name says nothing.
        let found = again(&before, "Save", false, &after, Some(3));
        assert_eq!(found, Err(Trouble::Gone));
    }

    #[test]
    fn a_control_is_alone_if_its_row_tells_it_apart() {
        let nodes = tree(
            "
group
  button Save
  button Save
  list
    row
      text A
      button Open
    row
      text B
      button Open",
        );
        let chosen = [1, 6].map(|it| (it, control(&nodes, it, ControlId(1))));
        assert_eq!(alone(&nodes, &chosen), [false, true]);
    }

    #[test]
    fn two_that_fit_are_too_many() {
        let before = tree("group\n  button OK");
        let mut after = tree("group\n  button OK\n  button OK");
        after[2].place = after[1].place;
        let several = Err(Trouble::Several);
        assert_eq!(again(&before, "OK", true, &after, None), several);
        // Unless it is known which one it was.
        assert_eq!(again(&before, "OK", true, &after, Some(2)), Ok(2));
        // Neither is where it was.
        after[1].place.y += 200.0;
        after[2].place.y += 300.0;
        assert_eq!(again(&before, "OK", true, &after, Some(2)), several);
    }

    #[test]
    fn a_control_that_is_called_something_else_now_is_gone() {
        let before = tree("group\n  button Play");
        for now in ["group\n  button Delete", "group\n  link Play"] {
            let found = again(&before, "Play", true, &tree(now), Some(1));
            assert_eq!(found, Err(Trouble::Gone), "{now}");
        }
    }

    #[test]
    fn moving_the_whole_window_changes_nothing() {
        let before = tree("group\n  button Save\n  button Save");
        let old = control(&before, 2, ControlId(1));
        let mut after = before.clone();
        for node in &mut after {
            node.place.x -= 700.0;
            node.place.y += 30.0;
        }
        let moved = Place {
            x: -700.0,
            y: 30.0,
            ..WINDOW
        };
        let wanted = Wanted {
            control: &old,
            window: WINDOW,
            alone: false,
            element: None,
        };
        assert_eq!(find(&after, moved, &wanted), Ok(2));
        assert_eq!(find(&after, WINDOW, &wanted), Err(Trouble::Several));
    }

    #[test]
    fn a_button_without_a_name_counts_only_at_its_place() {
        let before = tree("group\n  button");
        let mut after = before.clone();
        assert_eq!(again(&before, "", true, &after, Some(1)), Ok(1));
        after[1].place.y += 60.0;
        let found = again(&before, "", true, &after, Some(1));
        assert_eq!(found, Err(Trouble::Gone));
    }

    fn target() -> Target {
        Target {
            app: Running {
                name: "Notes".into(),
                id: "notes.exe".into(),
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
        let control = now.control.as_mut().unwrap();
        control.focused = true;
        control.place.x += 1.0;
        assert!(still_counts(&target(), &now));
    }

    #[test]
    fn an_approval_ends_when_anything_that_was_judged_changes() {
        fn button(target: &mut Target) -> &mut Control {
            target.control.as_mut().unwrap()
        }
        fn window(target: &mut Target) -> &mut Window {
            target.window.as_mut().unwrap()
        }
        type Change = fn(&mut Target);
        let changes: [(&str, Change); 12] = [
            ("another app", |it| it.app.pid = 8),
            ("another window", |it| window(it).id = WindowId(4)),
            ("a dialog", |it| window(it).dialog = true),
            ("another page", |it| {
                window(it).address = Some(Ok("https://example.com/".into()));
            }),
            ("another question", |it| {
                it.around[0] = "Delete 30 files?".into()
            }),
            ("another name", |it| button(it).name = "Send".into()),
            ("another row", |it| button(it).row = Some("Bob".into())),
            ("another value", |it| button(it).value = Some("1".into())),
            ("no control", |it| it.control = None),
            ("another menu item", |it| it.menu_item = vec!["File".into()]),
            ("another language", |it| it.language = Some("de".into())),
            ("a button for Return", |it| {
                it.pressed_by_key = Some(Control::default())
            }),
        ];
        for (what, change) in changes {
            let mut now = target();
            change(&mut now);
            assert!(!still_counts(&target(), &now), "{what}");
        }
    }
}
