//! Finding a control again, and saying whether something is still what the safety rules have judged.

use super::around::{self, Said};
use super::clock::is_the_same_but_for_clocks;
use super::page::overlap;
use super::terminal;
use super::tree::{Node, above, control, everything, takes_text};
use super::words::Part;
use openctrl_core::safety::{is_at_the_same, is_terminal};
use openctrl_core::screen::{Control, Place, Role, Target, Trouble};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

/// What tells a control apart from all others of the same moment that have the same role and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Apart {
    /// There was no other one.
    Single,
    /// What stands in the thing so many steps around it, as a number. With none of the others it was the same.
    By { up: usize, text: u64 },
    /// Nothing but its place, where another one can be by now.
    Nothing,
}

/// What was noted about a control at the moment of a look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// No other control had the same role, name and row.
    pub alone: bool,
    /// It is a field, and what is in it says which one it is, such as the name of a file in a list.
    pub by_value: bool,
    pub apart: Apart,
    /// How many looked just like it, itself included.
    pub alike: usize,
}

/// A control as it was, and what is known about it besides.
pub struct Wanted<'a> {
    pub control: &'a Control,
    /// The window it was in, because a window can be moved.
    pub window: Place,
    pub note: &'a Note,
    /// Where the very same element of the app is now, if it is still there. It may show something else by now.
    pub element: Option<usize>,
    /// Whether an element stays with what it stands for. Some lists only count their rows, or use the same few elements for
    /// whatever is in view, so that the next row gets the element of the one that went away.
    pub is_sure: bool,
}

/// Its position among what the window holds now.
pub fn find(nodes: &[Node], window: Place, wanted: &Wanted) -> Result<usize, Trouble> {
    let note = wanted.note;
    let has_its_content = |index: usize, now: &Control| {
        // The very same field may hold something else by now. Another one without a name has nothing else to be known by.
        let counts = note.by_value || now.name.is_empty() && Some(index) != wanted.element;
        !counts || !takes_text(now.role) || now.value == wanted.control.value
    };
    let is_it = |index: usize, now: &Control| {
        is_called_the_same(now, wanted.control)
            && has_its_content(index, now)
            && match note.apart {
                Apart::By { up, text } => level(nodes, index, up) == Some(text),
                _ => true,
            }
    };
    let fits: Vec<_> = (0..nodes.len())
        .filter(|&index| nodes[index].role == wanted.control.role)
        .map(|index| (index, control(nodes, index, wanted.control.id)))
        .filter(|(index, now)| is_it(*index, now))
        .collect();
    let element = wanted
        .element
        .filter(|it| fits.iter().any(|fit| fit.0 == *it));
    let before = inside(wanted.control.place, wanted.window);
    let placed = fits
        .iter()
        .filter(|(_, now)| is_same_place(before, inside(now.place, window)));
    let placed: Vec<_> = placed.map(|(index, _)| *index).collect();
    let has_words = !wanted.control.name.is_empty() || wanted.control.row.is_some();
    // Then it was the only one that fits, so one of these is new.
    let has_new = fits.len() > 1 && (note.alone || matches!(note.apart, Apart::By { .. }));
    // One of those that nothing tells apart has gone or come, and nobody knows which one.
    let alike = match note.apart {
        Apart::By { .. } => 1,
        _ => note.alike,
    };
    let may_be_another = !wanted.is_sure && fits.len() != alike;
    match (element, placed.as_slice()) {
        (Some(it), placed) if placed.contains(&it) => match may_be_another {
            false => Ok(it),
            true => Err(Trouble::Several),
        },
        // Another one stands at its place. It is not meant, however much it looks like it.
        (Some(_), [_, ..]) => Err(Trouble::Gone),
        // Everything else on the page may have pushed it away.
        (Some(it), []) if note.alone && has_words && fits.len() == 1 => Ok(it),
        // Its element is gone, as when a page is drawn again. So everything else has to show that this is the one.
        (None, [it]) if note.apart != Apart::Nothing && !has_new => Ok(*it),
        (_, []) if fits.len() <= 1 => Err(Trouble::Gone),
        _ => Err(Trouble::Several),
    }
}

/// What stands in the thing so many steps around this control, without the control itself. 0 is the control. Nothing if that is
/// empty.
fn level(nodes: &[Node], index: usize, up: usize) -> Option<u64> {
    let thing = std::iter::once(index).chain(above(nodes, index)).nth(up)?;
    let text = everything(nodes, thing, index);
    if text.trim().is_empty() {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    Some(hasher.finish())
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

/// For each of the chosen controls, what makes sure later that it is the same one.
pub fn notes(nodes: &[Node], chosen: &[(usize, Control)]) -> Vec<Note> {
    let mut groups: HashMap<(Role, &str), Vec<usize>> = HashMap::new();
    for (index, node) in nodes.iter().enumerate() {
        let group = groups.entry((node.role, node.name.as_str())).or_default();
        group.push(index);
    }
    let mut known: HashMap<usize, Note> = HashMap::new();
    let mut note = |index: usize| {
        if let Some(note) = known.get(&index) {
            return note.clone();
        }
        let group = &groups[&(nodes[index].role, nodes[index].name.as_str())];
        known.extend(group.iter().copied().zip(notes_of(nodes, group)));
        known[&index].clone()
    };
    chosen.iter().map(|(index, _)| note(*index)).collect()
}

/// For controls that all have the same role and name.
fn notes_of(nodes: &[Node], group: &[usize]) -> Vec<Note> {
    let is_nameless = nodes[group[0]].name.is_empty() && group.len() > 1;
    let by_value = |index: usize| {
        takes_text(nodes[index].role) && (is_nameless || row_around(nodes, index).is_some())
    };
    let value = |index: usize| nodes[index].value.as_deref().filter(|_| by_value(index));
    let mut twins: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
    for &index in group {
        twins.entry(value(index)).or_default().push(index);
    }
    let rows: Vec<_> = group
        .iter()
        .map(|&it| control(nodes, it, Default::default()).row)
        .collect();
    let mut how_often: HashMap<_, usize> = HashMap::new();
    for (&index, row) in group.iter().zip(&rows) {
        *how_often.entry((value(index), row)).or_default() += 1;
    }
    let mut apart: HashMap<usize, Apart> = HashMap::new();
    for twins in twins.values() {
        apart.extend(
            twins
                .iter()
                .copied()
                .zip(apart_from_each_other(nodes, twins)),
        );
    }
    let note = |(&index, row): (&usize, &Option<String>)| {
        let alike = how_often[&(value(index), row)];
        Note {
            alone: alike == 1,
            by_value: by_value(index),
            apart: apart[&index].clone(),
            alike,
        }
    };
    group.iter().zip(&rows).map(note).collect()
}

/// For each of them, the nearest thing around it that holds a text which none of the others has.
fn apart_from_each_other(nodes: &[Node], twins: &[usize]) -> Vec<Apart> {
    if let [only] = twins {
        return vec![by_its_row(nodes, *only).unwrap_or(Apart::Single)];
    }
    let levels = |(at, &index): (usize, &usize)| {
        let near = [at.checked_sub(1), Some(at + 1)];
        let near: Vec<_> = near
            .into_iter()
            .flatten()
            .filter_map(|it| twins.get(it))
            .collect();
        // Not further than to where the next one is in it too.
        let is_its_own = |it: &usize| {
            near.iter()
                .all(|other| !(*it..nodes[*it].end).contains(other))
        };
        let own = std::iter::once(index)
            .chain(above(nodes, index))
            .take_while(is_its_own);
        (0..own.count())
            .map(|up| level(nodes, index, up))
            .collect::<Vec<_>>()
    };
    let levels: Vec<_> = twins.iter().enumerate().map(levels).collect();
    let mut found_with: HashMap<u64, usize> = HashMap::new();
    for own in &levels {
        let mut own: Vec<_> = own.iter().flatten().collect();
        own.sort_unstable();
        own.dedup();
        for text in own {
            *found_with.entry(*text).or_default() += 1;
        }
    }
    let first_of_its_own = |own: &Vec<Option<u64>>| {
        let mut own = own
            .iter()
            .enumerate()
            .filter_map(|(up, text)| Some((up, (*text)?)));
        let found = own.find(|(_, text)| found_with[text] == 1);
        found.map_or(Apart::Nothing, |(up, text)| Apart::By { up, text })
    };
    levels.iter().map(first_of_its_own).collect()
}

/// The outermost row that the app itself calls so, and how many steps it is away.
fn row_around(nodes: &[Node], index: usize) -> Option<usize> {
    let steps = std::iter::once(index)
        .chain(above(nodes, index))
        .enumerate();
    let rows = steps.filter(|(_, it)| nodes[*it].part == Part::Row);
    rows.last().map(|(up, _)| up).filter(|up| *up > 0)
}

/// There was no other control like this one, but the row it is in can show another thing by now.
fn by_its_row(nodes: &[Node], index: usize) -> Option<Apart> {
    let up = row_around(nodes, index)?;
    let text = level(nodes, index, up)?;
    Some(Apart::By { up, text })
}

/// Whether both are the same kind of control with the same name in the same row. Says nothing about the place.
pub fn is_called_the_same(a: &Control, b: &Control) -> bool {
    a.role == b.role && a.name == b.name && a.row == b.row
}

/// Where the focus was when a command in a menu was judged, because that is what the command applies to.
#[derive(Clone)]
pub struct Focus<E> {
    pub element: E,
    /// Nothing if it is not among what can be seen of the window.
    pub control: Option<Control>,
}

pub fn is_same_focus<E: PartialEq>(judged: Option<&Focus<E>>, now: Option<&Focus<E>>) -> bool {
    match (judged, now) {
        (Some(a), Some(b)) => {
            is_unchanged(&a.control, &b.control) && (a.control.is_some() || a.element == b.element)
        }
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// What was found for an action, with more about the texts around it than the target tells.
#[derive(Clone, Copy)]
pub struct Seen<'a> {
    pub target: &'a Target,
    pub said: &'a [Said],
    pub at: Instant,
}

/// Why something that was there before is not found, or not the same. If the app took too long only this time, nobody can tell.
pub fn missing(was_late: bool, is_late: bool) -> Trouble {
    match is_late && !was_late {
        true => Trouble::Slow,
        false => Trouble::Gone,
    }
}

/// For the last look before a step. After `NoAnswer`, the step itself would count as one that may have happened.
pub fn before_the_step(trouble: Trouble) -> Trouble {
    match trouble {
        Trouble::NoAnswer => Trouble::Slow,
        trouble => trouble,
    }
}

/// Whether an approval for `judged` still counts, now that the screen shows `now`. The focus may have changed, clocks may have
/// gone on, and in a chat new lines may have come.
pub fn still_counts(judged: Seen, now: Seen) -> bool {
    let passed = now.at.saturating_duration_since(judged.at);
    let is_dialog = |it: &Target| it.certain || it.window.as_ref().is_some_and(|it| it.dialog);
    let is_told = |it: Seen| it.said.len() == it.target.around.len();
    let texts = || {
        is_told(judged)
            && is_told(now)
            && (around::is_the_same(judged.said, now.said, passed)
                || !is_dialog(judged.target)
                    && around::is_the_same_chat(judged.said, now.said, passed))
    };
    is_the_same_but_for_the_texts(judged.target, now.target, passed)
        && (judged.target.around == now.target.around
            || texts()
            || goes_on(judged.target, now.target))
}

fn is_the_same_but_for_the_texts(judged: &Target, now: &Target, passed: Duration) -> bool {
    let windows = match (&judged.window, &now.window) {
        (Some(a), Some(b)) => {
            a.id == b.id
                // The program in a terminal writes its title.
                && (is_terminal(&a.app.id) || is_the_same_but_for_clocks(&a.title, &b.title, passed))
                && a.address == b.address
                && a.dialog == b.dialog
                && a.app == b.app
        }
        (a, b) => a.is_none() && b.is_none(),
    };
    windows
        && judged.app == now.app
        && (is_unchanged(&judged.control, &now.control) || goes_on(judged, now))
        && is_unchanged(&judged.drop, &now.drop)
        && is_unchanged(&judged.pressed_by_key, &now.pressed_by_key)
        && judged.complete == now.complete
        && judged.certain == now.certain
        && (judged.fields == now.fields || goes_on(judged, now) && only_it_goes_on(judged, now))
        && judged.inner_pages == now.inner_pages
        && judged.selected == now.selected
        && judged.menu_item == now.menu_item
        && judged.language == now.language
        && runs_no_more(judged.runs, now.runs)
}

/// Whoever agreed to open a program, or something unknown, did not agree to less than a document. The other way round it is not
/// so.
fn runs_no_more(judged: Option<bool>, now: Option<bool>) -> bool {
    let danger = |runs: Option<bool>| match runs {
        Some(false) => 0,
        None => 1,
        Some(true) => 2,
    };
    danger(now) <= danger(judged)
}

/// A terminal in which a program goes on writing, as long as the next key means the same.
fn goes_on(judged: &Target, now: &Target) -> bool {
    let (Some(a), Some(b)) = (&judged.control, &now.control) else {
        return false;
    };
    let text = |it: &Control| it.value.clone().unwrap_or_default();
    // Every new line moves its text up, far beyond the window. What is seen of it stays where it is.
    let seen = |target: &Target, it: &Control| {
        let window = target.window.as_ref().map(|it| it.place);
        let seen = window.and_then(|window| overlap(it.place, window));
        seen.unwrap_or(it.place)
    };
    let scrolls = is_same_place(seen(judged, a), seen(now, b));
    let like = Control {
        value: a.value.clone(),
        place: if scrolls { a.place } else { b.place },
        ..b.clone()
    };
    terminal::is_in(judged)
        && is_unchanged(&judged.control, &Some(like))
        && is_at_the_same(&judged.app.id, &text(a), &text(b))
}

/// What the program writes also stands among the texts of all fields. Nothing else may have changed there.
fn only_it_goes_on(judged: &Target, now: &Target) -> bool {
    let is_it = |name: &str| judged.control.as_ref().is_some_and(|it| it.name == name);
    let mut both = judged.fields.iter().zip(&now.fields);
    judged.fields.len() == now.fields.len()
        && both.all(|(a, b)| {
            a == b
                || a.name == b.name
                    && is_it(&a.name)
                    && is_at_the_same(&judged.app.id, &a.content, &b.content)
        })
}

fn is_unchanged(judged: &Option<Control>, now: &Option<Control>) -> bool {
    match (judged, now) {
        (Some(a), Some(b)) => {
            // What a slider is set to moves by itself while something plays, and the new value does not depend on it.
            let is_set_the_same = a.value == b.value || a.role == Role::Slider;
            is_called_the_same(a, b)
                && is_set_the_same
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
    use openctrl_core::screen::{ControlId, Field, Running, Window, WindowId};

    const WINDOW: Place = Place {
        x: 0.0,
        y: 0.0,
        width: 500.0,
        height: 500.0,
    };

    const ALONE: Note = Note {
        alone: true,
        by_value: false,
        apart: Apart::Single,
        alike: 1,
    };
    const ONE_OF_SEVERAL: Note = Note {
        alone: false,
        alike: 2,
        ..ALONE
    };

    fn wanted(control: &Control, alone: bool, element: Option<usize>) -> Wanted<'_> {
        noted(
            control,
            if alone { &ALONE } else { &ONE_OF_SEVERAL },
            element,
        )
    }

    fn noted<'a>(control: &'a Control, note: &'a Note, element: Option<usize>) -> Wanted<'a> {
        Wanted {
            control,
            window: WINDOW,
            note,
            element,
            is_sure: true,
        }
    }

    /// The control at this position, as a look would remember it.
    fn remembered(nodes: &[Node], index: usize) -> (Control, Note) {
        let chosen = [(index, control(nodes, index, ControlId(1)))];
        let note = notes(nodes, &chosen).remove(0);
        let [(_, control)] = chosen;
        (control, note)
    }

    /// Where it is found again, if the app shows it with this element now.
    fn again(
        before: &str,
        index: usize,
        after: &str,
        element: Option<usize>,
    ) -> Result<usize, Trouble> {
        let (control, note) = remembered(&tree(before), index);
        find(&tree(after), WINDOW, &noted(&control, &note, element))
    }

    fn still_counts(judged: &Target, now: &Target) -> bool {
        counts_after(0, (judged, &[]), (now, &[]))
    }

    fn counts_after(seconds: u64, judged: (&Target, &[Said]), now: (&Target, &[Said])) -> bool {
        let start = Instant::now();
        let seen = |(target, said), at| Seen { target, said, at };
        let later = start + Duration::from_secs(seconds);
        super::still_counts(seen(judged, start), seen(now, later))
    }

    fn field(name: &str, content: &str) -> Field {
        Field {
            name: name.into(),
            content: content.into(),
        }
    }

    fn named(nodes: &[Node], name: &str, count: usize) -> Control {
        let mut all = (0..nodes.len()).filter(|&it| nodes[it].name == name);
        control(nodes, all.nth(count).unwrap(), ControlId(1))
    }

    #[test]
    fn a_terminal_in_which_a_program_goes_on_writing_is_the_same() {
        let shell = |app: &str, text: &str, title: &str| {
            let nodes = tree("group\n  area shell =text");
            let mut control = control(&nodes, 1, ControlId(1));
            control.value = Some(text.into());
            let app = Running {
                id: app.into(),
                ..Running::default()
            };
            Target {
                app: app.clone(),
                window: Some(Window {
                    app,
                    title: title.into(),
                    place: WINDOW,
                    ..Window::default()
                }),
                control: Some(control),
                around: vec![title.into()],
                fields: vec![field("shell", text), field("Find", "error")],
                ..Target::default()
            }
        };
        let (terminal, notes) = ("com.apple.Terminal", "com.apple.TextEdit");
        let before = shell(terminal, "Working for 1 s", "\u{2802} Checks");
        let after = shell(terminal, "Working for 2 s\nOne more", "\u{2810} Checks");
        assert!(still_counts(&before, &after));
        // Somebody wrote a line in the meantime.
        let written = shell(terminal, "% git push", "\u{2802} Checks");
        assert!(!still_counts(&before, &written));
        let mut moved = after.clone();
        moved.control.as_mut().unwrap().place.y += 300.0;
        assert!(!still_counts(&before, &moved));
        let mut other = after.clone();
        other.fields[1].content = "warning".into();
        assert!(!still_counts(&before, &other));
        let page = |text| shell(notes, text, "Plans");
        assert!(!still_counts(&page("one"), &page("two")));
    }

    /// Many lines at once: first they are only longer than the window, and a moment later it shows their end.
    #[test]
    fn a_terminal_that_scrolls_to_its_end_is_the_same() {
        let id = "com.apple.Terminal";
        let shell = |y: f32, height: f32| {
            let nodes = tree("group\n  area shell =done");
            let mut control = control(&nodes, 1, ControlId(1));
            (control.place.y, control.place.height) = (y, height);
            let app = Running {
                id: id.into(),
                ..Running::default()
            };
            Target {
                app: app.clone(),
                window: Some(Window {
                    app,
                    place: WINDOW,
                    ..Window::default()
                }),
                control: Some(control),
                ..Target::default()
            }
        };
        let before = shell(-360.0, 90_000.0);
        assert!(still_counts(&before, &shell(-89_500.0, 90_000.0)));
        // Another part of a window that is divided.
        assert!(!still_counts(&before, &shell(-89_800.0, 90_000.0)));
        let mut page = (before, shell(-89_500.0, 90_000.0));
        page.0.app.id = "com.apple.TextEdit".into();
        page.1.app.id = "com.apple.TextEdit".into();
        assert!(!still_counts(&page.0, &page.1));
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
        let alone: Vec<_> = notes(&nodes, &chosen).iter().map(|it| it.alone).collect();
        assert_eq!(alone, [false, true]);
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
    fn a_file_whose_name_stands_in_a_field_is_known_by_that_name() {
        let files = |names: &[&str]| {
            let row = |name: &&str| format!("\n  row\n    field ={name}\n    text Today");
            format!("list Files{}", names.iter().map(row).collect::<String>())
        };
        let two = files(&["letter.txt", "photo.png"]);
        assert_eq!(again(&two, 2, &two, Some(2)), Ok(2));
        // An app that draws its list again has new elements for everything.
        assert_eq!(again(&two, 2, &two, None), Ok(2));
        // The other file has moved up. The app may even use the same element for it.
        for element in [None, Some(2)] {
            let found = again(&two, 2, &files(&["photo.png"]), element);
            assert_eq!(found, Err(Trouble::Gone));
        }
        // A folder with one file, and then another one with another file.
        let found = again(&files(&["letter.txt"]), 2, &files(&["photo.png"]), Some(2));
        assert_eq!(found, Err(Trouble::Gone));
        // Also if the app says what the field is for.
        let named = |name: &str| files(&[name]).replace("field =", "field Name=");
        let found = again(&named("letter.txt"), 2, &named("photo.png"), Some(2));
        assert_eq!(found, Err(Trouble::Gone));
    }

    #[test]
    fn a_button_in_a_row_belongs_to_what_stands_in_the_fields_of_that_row() {
        let row = |name: &str| {
            format!("list\n  row\n    field Name={name}\n    text Today\n    button Delete")
        };
        let (letter, photo) = (row("letter.txt"), row("photo.png"));
        assert_eq!(again(&letter, 4, &letter, Some(4)), Ok(4));
        assert_eq!(again(&letter, 4, &photo, Some(4)), Err(Trouble::Gone));
    }

    #[test]
    fn two_equal_buttons_are_told_apart_by_what_stands_near_them() {
        let message = |text: &str| format!("\n  group\n    area {text}={text}\n    button Delete");
        let two = format!("group{}{}", message("Alice"), message("Bob"));
        let bob = format!("group{}", message("Bob"));
        let (_, note) = remembered(&tree(&two), 3);
        assert!(matches!(note.apart, Apart::By { up: 1, .. }), "{note:?}");
        assert_eq!(again(&two, 3, &two, None), Ok(3));
        for element in [None, Some(3)] {
            assert_eq!(again(&two, 3, &bob, element), Err(Trouble::Gone));
        }
    }

    #[test]
    fn of_two_that_nothing_tells_apart_only_the_very_same_one_at_its_place_counts() {
        let two = "group\n  group\n    button Delete\n  group\n    button Delete";
        let (_, note) = remembered(&tree(two), 2);
        assert_eq!((note.alone, note.apart), (false, Apart::Nothing));
        assert_eq!(again(two, 2, two, Some(2)), Ok(2));
        assert_eq!(again(two, 2, two, None), Err(Trouble::Several));
        // The first one went away, and the second one stands there now.
        let one = "group\n  group\n    button Delete";
        assert_eq!(again(two, 2, one, None), Err(Trouble::Several));
        // The first one is still there but further down, and something new stands at its place.
        assert_eq!(again(two, 2, two, Some(4)), Err(Trouble::Gone));
    }

    #[test]
    fn a_second_one_that_came_later_is_not_taken_for_the_only_one() {
        let one = "group\n  button Pay";
        let two = "group\n  button Pay\n  button Pay";
        assert_eq!(again(one, 1, two, Some(1)), Ok(1));
        assert_eq!(again(one, 1, two, Some(2)), Err(Trouble::Gone));
        assert_eq!(again(one, 1, two, None), Err(Trouble::Several));
    }

    #[test]
    fn a_message_field_without_a_name_is_the_same_one_whatever_is_in_it() {
        let (empty, full) = (
            "group\n  area =\n  button Send",
            "group\n  area =Hi\n  button Send",
        );
        assert_eq!(again(empty, 1, full, Some(1)), Ok(1));
        assert_eq!(again(empty, 1, full, None), Err(Trouble::Gone));
    }

    #[test]
    fn a_switch_without_a_name_is_still_the_same_one_after_it_was_turned() {
        let mut switches = tree("group\n  check\n  check");
        for index in [1, 2] {
            switches[index].value = Some("off".into());
        }
        let (control, note) = remembered(&switches, 1);
        switches[1].value = Some("on".into());
        let found = find(&switches, WINDOW, &noted(&control, &note, Some(1)));
        assert_eq!(found, Ok(1));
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
        let changes: [(&str, Change); 16] = [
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
            ("another title", |it| {
                it.window.as_mut().unwrap().title = "Letter".into();
            }),
            ("another file selected", |it| {
                it.selected = vec!["b.txt".into()]
            }),
            ("one more field", |it| it.fields.push(Field::default())),
            ("a page inside", |it| {
                it.inner_pages = vec![Ok("https://example.com/".into())];
            }),
            ("a text that did not answer", |it| {
                it.complete = !it.complete
            }),
            ("a dialog", |it| it.certain = true),
            ("a program", |it| it.runs = Some(true)),
        ];
        for (what, change) in changes {
            let mut now = target();
            change(&mut now);
            assert!(!still_counts(&target(), &now), "{what}");
        }
    }

    /// Something plays, and its position moves on. The new one does not depend on that.
    #[test]
    fn a_slider_that_moves_by_itself_can_still_be_set() {
        let slider = |change: fn(&mut Control)| {
            let mut target = target();
            let control = target.control.as_mut().unwrap();
            control.role = Role::Slider;
            control.name = "Position".into();
            control.value = Some("83.417".into());
            change(control);
            target
        };
        let before = slider(|_| {});
        assert!(still_counts(
            &before,
            &slider(|it| it.value = Some("83.9".into()))
        ));
        let changes: [fn(&mut Control); 4] = [
            |it| it.name = "Volume".into(),
            |it| it.row = Some("Song".into()),
            |it| it.enabled = !it.enabled,
            |it| it.place.x += 200.0,
        ];
        for change in changes {
            assert!(!still_counts(&before, &slider(change)));
        }
    }

    #[test]
    fn a_yes_for_a_document_does_not_count_for_a_program() {
        let counts = |judged, now| {
            let with = |runs| Target { runs, ..target() };
            still_counts(&with(judged), &with(now))
        };
        let (document, unknown, program) = (Some(false), None, Some(true));
        for (judged, now) in [(document, unknown), (document, program), (unknown, program)] {
            assert!(!counts(judged, now), "{judged:?} {now:?}");
            // Such as when the system answered too late the first time.
            assert!(counts(now, judged), "{now:?} {judged:?}");
            assert!(counts(now, now));
        }
    }

    /// A message to one person, after these lines.
    fn chat(lines: &[&str], message: &str) -> (Target, Vec<Said>) {
        let rows: String = lines
            .iter()
            .map(|it| format!("\n    row\n      text {it}"))
            .collect();
        let nodes = tree(&format!(
            "group\n  list{rows}\n  area Message={message}\n  button Send"
        ));
        let said = around::said(&nodes, 0);
        let target = Target {
            around: said.iter().map(|it| it.text.clone()).collect(),
            fields: around::fields(&nodes, 0),
            ..target()
        };
        (target, said)
    }

    #[test]
    fn a_new_line_in_a_chat_does_not_end_a_yes_but_anything_else_does() {
        let counts = |a: &(Target, Vec<Said>), b: &(Target, Vec<Said>)| {
            counts_after(0, (&a.0, &a.1), (&b.0, &b.1))
        };
        let before = chat(&["Hi", "Lunch?"], "At 5");
        let mut later = chat(&["Hi", "Lunch?", "Hello?"], "At 5");
        assert!(counts(&before, &later));
        assert!(!counts(&before, &chat(&["Hi", "Lunch?", "Hello?"], "At 6")));
        // Nothing may change in a dialog or a form, not even that.
        later.0.certain = true;
        let mut dialog = before.clone();
        dialog.0.certain = true;
        assert!(!counts(&dialog, &later));
        assert!(counts(&dialog, &dialog));
        for it in [&mut dialog, &mut later] {
            it.0.certain = false;
            it.0.window.as_mut().unwrap().dialog = true;
        }
        assert!(!counts(&dialog, &later));
    }

    #[test]
    fn where_elements_only_count_the_rows_a_lookalike_that_moved_up_is_not_taken_for_it() {
        let row = "\n  row\n    button Delete";
        let rows = |count: usize| tree(&format!("list{}", row.repeat(count)));
        let (control, note) = remembered(&rows(2), 2);
        assert_eq!((note.apart.clone(), note.alike), (Apart::Nothing, 2));
        let find_in = |nodes: &[Node], is_sure| {
            let wanted = Wanted {
                is_sure,
                ..noted(&control, &note, Some(2))
            };
            find(nodes, WINDOW, &wanted)
        };
        assert_eq!(find_in(&rows(2), false), Ok(2));
        // The first one is gone. The second one has its place and its number now.
        assert_eq!(find_in(&rows(1), false), Err(Trouble::Several));
        assert_eq!(find_in(&rows(3), false), Err(Trouble::Several));
        assert_eq!(find_in(&rows(1), true), Ok(2));
    }

    fn timed(clock: &str, question: &str) -> (Target, Vec<Said>) {
        let nodes = tree(&format!(
            "dialog\n  text {clock}\n  text {question}\n  list\n    row\n      text Sam 10:45\n  button OK"
        ));
        let said = around::said(&nodes, 0);
        let target = Target {
            around: said.iter().map(|it| it.text.clone()).collect(),
            certain: true,
            ..target()
        };
        (target, said)
    }

    #[test]
    fn a_clock_that_ticks_does_not_end_a_yes_and_nothing_else_hides_behind_it() {
        let counts = |seconds, now: &(Target, Vec<Said>)| {
            let before = timed("0:07", "Delete 3 files?");
            counts_after(seconds, (&before.0, &before.1), (&now.0, &now.1))
        };
        assert!(counts(5, &timed("0:12", "Delete 3 files?")));
        assert!(!counts(5, &timed("0:52", "Delete 3 files?")));
        assert!(!counts(5, &timed("0:12", "Delete 4 files?")));
        // In a list the time belongs to what the row is about.
        let (mut target, mut said) = timed("0:12", "Delete 3 files?");
        let row = said.iter().position(|it| it.text == "Sam 10:45").unwrap();
        said[row].text = "Sam 10:46".into();
        target.around[row] = "Sam 10:46".into();
        assert!(!counts(5, &(target, said)));
        // Something to press is no clock, whether it was one before or becomes one.
        let pressed = |clock: &str| {
            let (target, mut said) = timed(clock, "Delete 3 files?");
            said.iter_mut().find(|it| it.text == clock).unwrap().plain = false;
            (target, said)
        };
        assert!(!counts(5, &pressed("0:12")));
        let (before, now) = (pressed("0:07"), timed("0:12", "Delete 3 files?"));
        assert!(!counts_after(5, (&before.0, &before.1), (&now.0, &now.1)));
        // The target alone does not say what is a clock.
        let (target, _) = timed("0:12", "Delete 3 files?");
        assert!(!counts(5, &(target, Vec::new())));
    }

    /// Many pages write a countdown like this. Two numbers beside each other are no clock.
    #[test]
    fn a_clock_in_pieces_does_not_end_a_yes_either() {
        let page = |clock: [&str; 3], price: &str| {
            let [hours, between, minutes] = clock;
            let nodes = tree(&format!(
                "group\n  text Offer ends in\n  text {hours}\n  text {between}\n  text {minutes}\n  text {price}\n  button Buy"
            ));
            let said = around::said(&nodes, 0);
            let target = Target {
                around: said.iter().map(|it| it.text.clone()).collect(),
                ..target()
            };
            (target, said)
        };
        let before = page(["07", ":", "31"], "12");
        let counts =
            |now: (Target, Vec<Said>)| counts_after(5, (&before.0, &before.1), (&now.0, &now.1));
        assert!(counts(page(["07", ":", "26"], "12")));
        assert!(!counts(page(["07", ":", "26"], "17")));
        assert!(!counts(page(["07", ":", "51"], "12")));
        assert!(!counts(page(["07", "of", "26"], "12")));
        // One of the pieces is something to press, before or after.
        let (target, mut said) = page(["07", ":", "26"], "12");
        said.iter_mut().find(|it| it.text == "26").unwrap().plain = false;
        assert!(!counts((target, said)));
        let (_, mut said) = page(["07", ":", "31"], "12");
        said.iter_mut().find(|it| it.text == "31").unwrap().plain = false;
        let now = page(["07", ":", "26"], "12");
        assert!(!counts_after(5, (&before.0, &said), (&now.0, &now.1)));
        // Something more at the end.
        let (mut target, mut said) = page(["07", ":", "26"], "12");
        let more = Said {
            text: "Buy again every week".into(),
            ..said[0].clone()
        };
        target.around.push(more.text.clone());
        said.push(more);
        assert!(!counts((target, said)));
    }

    #[test]
    fn a_window_may_have_the_clock_in_its_title() {
        let titled = |title: &str| {
            let mut target = target();
            target.window.as_mut().unwrap().title = title.into();
            target
        };
        let counts = |now: &str| counts_after(5, (&titled("0:07 Call"), &[]), (&titled(now), &[]));
        assert!(counts("0:12 Call"));
        assert!(!counts("0:12 Letter") && !counts("0:47 Call"));
    }

    #[test]
    fn a_chat_with_a_clock_may_go_on_as_well() {
        let chat = |clock: &str, more: &str| {
            let nodes = tree(&format!(
                "group\n  text {clock}\n  list\n    row\n      text Hi{more}\n  area Message=At 5\n  button Send"
            ));
            let said = around::said(&nodes, 0);
            let target = Target {
                around: said.iter().map(|it| it.text.clone()).collect(),
                ..target()
            };
            (target, said)
        };
        let (before, now) = (
            chat("10:45", ""),
            chat("10:46", "\n    row\n      text Hello?"),
        );
        assert!(counts_after(30, (&before.0, &before.1), (&now.0, &now.1)));
    }

    #[test]
    fn a_menu_command_is_for_what_had_the_focus_when_it_was_judged() {
        let nodes = tree("list\n  row\n    text A\n  row\n    text B");
        let at = |element: usize, index: Option<usize>| Focus {
            element,
            control: index.map(|it| control(&nodes, it, ControlId(0))),
        };
        let is_same = |a: &Focus<usize>, b: &Focus<usize>| is_same_focus(Some(a), Some(b));
        // An app that draws its list again has new elements for the same rows.
        assert!(is_same(&at(1, Some(1)), &at(9, Some(1))));
        assert!(!is_same(&at(1, Some(1)), &at(1, Some(3))));
        // Of something that nobody can see, only the app itself knows whether it is still the same.
        assert!(is_same(&at(1, None), &at(1, None)));
        assert!(!is_same(&at(1, None), &at(2, None)));
        assert!(!is_same(&at(1, None), &at(1, Some(1))));
        assert!(!is_same_focus(Some(&at(1, None)), None));
        assert!(is_same_focus::<usize>(None, None));
    }
}
