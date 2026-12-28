//! What a window holds, and which of it openctrl shows.

use super::kind::{Part, cut, is_window_button, tidy};
use openctrl_core::screen::{Control, ControlId, Place, Role};

/// One thing in a window. A list of them is in reading order: what is inside something comes directly after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub parent: Option<usize>,
    /// The first one after it that is not inside it.
    pub end: usize,
    pub role: Role,
    pub part: Part,
    pub name: String,
    pub value: Option<String>,
    /// What else the app says about it, such as the text that appears under the pointer.
    pub hint: String,
    /// Of a web page.
    pub address: Option<String>,
    pub disabled: bool,
    pub focused: bool,
    pub place: Place,
}

const LONGEST_NAME: usize = 200;
const LONGEST_VALUE: usize = 2000;
/// A longer one is no row, but half of the page.
const LONGEST_ROW: usize = 500;

/// Everything around this one, from the inside out.
pub fn above(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(nodes[index].parent, |&it| nodes[it].parent)
}

pub fn takes_text(role: Role) -> bool {
    matches!(role, Role::TextField | Role::TextArea | Role::PasswordField)
}

pub fn is_usable(role: Role) -> bool {
    takes_text(role)
        || matches!(
            role,
            Role::Button
                | Role::Link
                | Role::MenuItem
                | Role::CheckBox
                | Role::RadioButton
                | Role::Switch
                | Role::Tab
                | Role::PopUpButton
                | Role::Slider
        )
}

/// Whether the app has prepared what is in its window for others. Some do that only once somebody has asked, and show an empty
/// page or nothing but the buttons in the corner until then.
pub fn is_ready(nodes: &[Node], browser: bool) -> bool {
    let mut pages = (0..nodes.len()).filter(|&it| nodes[it].part == Part::Page);
    if browser || nodes.iter().any(|it| it.part == Part::Page) {
        return pages.any(|it| nodes[it].end > it + 1);
    }
    let tells = |role| is_usable(role) || matches!(role, Role::Text | Role::Heading | Role::Row);
    nodes
        .iter()
        .any(|it| tells(it.role) && !is_window_button(&it.name))
}

/// From any order in which the parent comes before its children to reading order. Also gives the old positions.
pub fn in_reading_order(nodes: Vec<Node>) -> (Vec<Node>, Vec<usize>) {
    let mut inside: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut waiting = Vec::new();
    for (index, node) in nodes.iter().enumerate().rev() {
        match node.parent {
            Some(parent) => inside[parent].push(index),
            None => waiting.push(index),
        }
    }
    let mut from = Vec::with_capacity(nodes.len());
    let mut to = vec![0; nodes.len()];
    while let Some(index) = waiting.pop() {
        to[index] = from.len();
        from.push(index);
        waiting.append(&mut inside[index]);
    }
    let mut old: Vec<Option<Node>> = nodes.into_iter().map(Some).collect();
    let mut sorted: Vec<Node> = from.iter().filter_map(|&it| old[it].take()).collect();
    for index in (0..sorted.len()).rev() {
        let end = sorted[index].end.max(index + 1);
        sorted[index].end = end;
        sorted[index].parent = sorted[index].parent.map(|it| to[it]);
        if let Some(parent) = sorted[index].parent {
            sorted[parent].end = sorted[parent].end.max(end);
        }
    }
    (sorted, from)
}

/// Buttons and links without a name of their own are called like the text inside them.
pub fn name_by_content(nodes: &mut [Node]) {
    // From the end, so that what is inside already has its name.
    for index in (0..nodes.len()).rev() {
        let role = nodes[index].role;
        let named_so = is_usable(role) && !takes_text(role)
            || matches!(role, Role::Row | Role::Cell | Role::Heading);
        if named_so && nodes[index].name.is_empty() {
            nodes[index].name = texts(nodes, index, None);
        }
    }
}

/// Everything there is to read in it, but not what a person can change, and not the control `without`.
fn texts(nodes: &[Node], inside: usize, without: Option<usize>) -> String {
    let mut found = Vec::new();
    let mut index = inside + 1;
    while index < nodes[inside].end {
        let node = &nodes[index];
        let skipped = Some(index) == without || takes_text(node.role);
        let reads = matches!(
            node.role,
            Role::Text | Role::Heading | Role::Link | Role::Image | Role::Cell
        );
        let told = reads && !node.name.is_empty();
        if told && !skipped {
            found.push(node.name.as_str());
        }
        // The name says it all, so nothing inside it is read again.
        index = if told || skipped { node.end } else { index + 1 };
    }
    found.join(" ")
}

/// The most useful ones first, with their position in the list, and whether some did not fit.
pub fn choose(nodes: &[Node], most: usize) -> (Vec<(usize, Control)>, bool) {
    let mut worth: Vec<(u8, bool, usize)> = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        if let Some(rank) = rank(nodes, index) {
            worth.push((rank, !node.focused, index));
        }
    }
    worth.sort_unstable();
    let cut = worth.len() > most;
    worth.truncate(most);
    let numbered = worth.into_iter().zip(1..);
    let chosen = numbered.map(|((.., index), id)| (index, control(nodes, index, ControlId(id))));
    (chosen.collect(), cut)
}

/// The smaller, the more useful. Nothing if it is not worth showing.
fn rank(nodes: &[Node], index: usize) -> Option<u8> {
    let node = &nodes[index];
    let named = !node.name.is_empty();
    let mut around = above(nodes, index).map(|it| nodes[it].part);
    let in_front =
        node.part == Part::Dialog || around.any(|it| matches!(it, Part::Menu | Part::Dialog));
    if is_usable(node.role) || node.role == Role::Row && named {
        return Some(if in_front { 0 } else { 2 });
    }
    if !named {
        return None;
    }
    let reads = matches!(
        node.role,
        Role::Text | Role::Heading | Role::Image | Role::Cell
    );
    if reads && told_by(nodes, index).next().is_some() {
        return None;
    }
    Some(match (in_front, reads) {
        (true, _) => 1,
        (false, true) => 3,
        (false, false) => 4,
    })
}

/// The buttons, rows, headings and texts around it that already carry its text.
pub fn told_by(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> {
    let text = &nodes[index].name;
    above(nodes, index).filter(move |&it| {
        let other = &nodes[it];
        let is_named_so =
            is_usable(other.role) || matches!(other.role, Role::Row | Role::Heading | Role::Cell);
        let content = other.value.as_ref().filter(|_| takes_text(other.role));
        is_named_so && other.name.contains(text) || content.is_some_and(|it| it.contains(text))
    })
}

/// One of them as the rest of openctrl sees it.
pub fn control(nodes: &[Node], index: usize, id: ControlId) -> Control {
    let node = &nodes[index];
    let value = node.value.as_ref();
    Control {
        id,
        role: node.role,
        name: tidy(&node.name, LONGEST_NAME),
        value: value
            .filter(|_| node.role != Role::PasswordField)
            .map(|it| cut(it, LONGEST_VALUE)),
        enabled: !node.disabled,
        focused: node.focused,
        place: node.place,
        row: row(nodes, index),
    }
}

/// The text of the row it is in. If the app names no rows but shows controls of the same name several times, then what stands
/// with this one and with none of the others.
fn row(nodes: &[Node], index: usize) -> Option<String> {
    if nodes[index].role == Role::Row {
        return None;
    }
    let text = |row: usize| {
        let text = tidy(&texts(nodes, row, Some(index)), usize::MAX);
        (text.chars().count() <= LONGEST_ROW).then_some(text)
    };
    // The outermost, because the one inside may look the same in two of them.
    let rows = above(nodes, index).filter(|&it| nodes[it].part == Part::Row);
    let named = rows.filter_map(text).last();
    let found = named.or_else(|| text(alone_in(nodes, index)?));
    found.filter(|it| !it.is_empty())
}

/// The largest thing around this control that holds no other one of the same kind and name. Nothing if there is no other one.
fn alone_in(nodes: &[Node], index: usize) -> Option<usize> {
    let node = &nodes[index];
    if !is_usable(node.role) {
        return None;
    }
    let is_same = |it: &usize| nodes[*it].role == node.role && nodes[*it].name == node.name;
    let before = (0..index).rev().find(is_same);
    let after = (index + 1..nodes.len()).find(is_same);
    before.or(after)?;
    let holds_no_other = |it: &usize| {
        before.is_none_or(|other| other < *it) && after.is_none_or(|other| other >= nodes[*it].end)
    };
    above(nodes, index).take_while(holds_no_other).last()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Two spaces more on the left mean inside the line above. `button Save` is a button with this name, `=` starts its value,
    /// and `*` at the end is the focus.
    pub fn tree(drawing: &str) -> Vec<Node> {
        let mut nodes: Vec<Node> = Vec::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for line in drawing.lines().filter(|it| !it.trim().is_empty()) {
            let depth = line.len() - line.trim_start().len();
            open.retain(|(other, _)| *other < depth);
            let (kind, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
            let (rest, focused) = match rest.strip_suffix('*') {
                Some(rest) => (rest, true),
                None => (rest, false),
            };
            let (name, value) = match rest.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (rest, None),
            };
            let (role, part) = drawn(kind);
            let index = nodes.len();
            nodes.push(Node {
                parent: open.last().map(|(_, it)| *it),
                role,
                part,
                name: name.into(),
                value,
                focused,
                place: Place {
                    x: 10.0,
                    y: 30.0 * index as f32,
                    width: 100.0,
                    height: 20.0,
                },
                ..Node::default()
            });
            open.push((depth, index));
        }
        let (mut nodes, _) = in_reading_order(nodes);
        name_by_content(&mut nodes);
        nodes
    }

    #[test]
    fn a_page_without_anything_in_it_is_not_ready() {
        let ready = |drawing| is_ready(&tree(drawing), false);
        assert!(!ready("group Window\n  page Mail\n  button Close window"));
        assert!(ready("group Window\n  page Mail\n    text Hello"));
        assert!(!ready(
            "group Window\n  button Close window\n  button Minimize window"
        ));
        assert!(ready("group Window\n  button Close window\n  button Send"));
        let browser = tree("group Window\n  button Reload");
        assert!(!is_ready(&browser, true));
    }

    fn drawn(kind: &str) -> (Role, Part) {
        match kind {
            "button" => (Role::Button, Part::Plain),
            "link" => (Role::Link, Part::Plain),
            "field" => (Role::TextField, Part::Plain),
            "search" => (Role::TextField, Part::Search),
            "area" => (Role::TextArea, Part::Plain),
            "secret" => (Role::PasswordField, Part::Plain),
            "text" => (Role::Text, Part::Plain),
            "menu" => (Role::Group, Part::Menu),
            "item" => (Role::MenuItem, Part::Plain),
            "dialog" => (Role::Dialog, Part::Dialog),
            "form" => (Role::Group, Part::Form),
            "bar" => (Role::Group, Part::Toolbar),
            "page" => (Role::Group, Part::Page),
            "row" => (Role::Row, Part::Row),
            "entry" => (Role::Group, Part::Row),
            "cell" => (Role::Cell, Part::Plain),
            "list" => (Role::List, Part::Plain),
            "group" => (Role::Group, Part::Plain),
            other => panic!("no kind {other}"),
        }
    }

    pub fn at(nodes: &[Node], name: &str) -> usize {
        let found = nodes.iter().position(|it| it.name == name);
        found.unwrap_or_else(|| panic!("no {name}"))
    }

    fn rows_of(nodes: &[Node], name: &str) -> Vec<Option<String>> {
        let named = (0..nodes.len()).filter(|&it| nodes[it].name == name);
        named
            .map(|it| control(nodes, it, ControlId(1)).row)
            .collect()
    }

    fn chosen(drawing: &str) -> Vec<String> {
        let (chosen, _) = choose(&tree(drawing), 150);
        chosen.into_iter().map(|(_, it)| it.name).collect()
    }

    #[test]
    fn what_is_inside_comes_directly_after() {
        let node = |parent, name: &str| Node {
            parent,
            name: name.into(),
            ..Node::default()
        };
        // Read level by level, as an app gives it.
        let (nodes, from) = in_reading_order(vec![
            node(None, "window"),
            node(Some(0), "left"),
            node(Some(0), "right"),
            node(Some(1), "left button"),
            node(Some(2), "right button"),
            node(None, "menu"),
        ]);
        let names: Vec<_> = nodes.iter().map(|it| it.name.as_str()).collect();
        let wanted = [
            "window",
            "left",
            "left button",
            "right",
            "right button",
            "menu",
        ];
        assert_eq!(names, wanted);
        assert_eq!(from, [0, 1, 3, 2, 4, 5]);
        assert_eq!(nodes[4].parent, Some(3));
        let ends: Vec<_> = nodes.iter().map(|it| it.end).collect();
        assert_eq!(ends, [5, 3, 3, 5, 5, 6]);
    }

    #[test]
    fn menus_and_dialogs_come_first_then_what_can_be_used_then_text() {
        let window = "
group
  text Welcome
  button Reload
  menu
    item Copy
  dialog Delete 3 files?
    text This cannot be undone.
    button Cancel
    button OK";
        assert_eq!(
            chosen(window),
            [
                "Copy",
                "Cancel",
                "OK",
                "Delete 3 files?",
                "This cannot be undone.",
                "Reload",
                "Welcome"
            ]
        );
    }

    #[test]
    fn too_many_are_cut_from_the_end_and_the_focus_stays() {
        let mut window = String::from("group\n  text Welcome\n");
        for number in 0..200 {
            window += &format!("  button Button {number}\n");
        }
        window += "  field Message*\n";
        let nodes = tree(&window);
        let (chosen, cut) = choose(&nodes, 150);
        assert!(cut);
        assert_eq!(chosen.len(), 150);
        assert_eq!(chosen[0].1.name, "Message");
        assert_eq!(chosen[1].1.name, "Button 0");
        assert!(chosen.iter().all(|(_, it)| it.name != "Welcome"));
        // Each has its own number, and none is 0.
        let ids: std::collections::HashSet<_> = chosen.iter().map(|(_, it)| it.id.0).collect();
        assert!(ids.len() == 150 && !ids.contains(&0));
        let (all, cut) = choose(&nodes, 500);
        assert!(!cut);
        assert_eq!(all.len(), 202);
    }

    #[test]
    fn nothing_is_shown_twice_and_nothing_empty() {
        let window = "
group
  group
    button Save
      text Save
  link
    text Read more
  text
  area Letter=Dear Sam,
    text Dear Sam,
  list Files
    row
      cell
        text report.pdf
      cell
        text 2 MB";
        assert_eq!(
            chosen(window),
            ["Save", "Read more", "Letter", "report.pdf 2 MB", "Files"]
        );
        // But a button that the app forgot to name is there.
        assert_eq!(chosen("group\n  button"), [""]);
    }

    #[test]
    fn a_control_in_a_list_carries_the_text_of_its_row_without_its_own_name() {
        let nodes = tree(
            "
list People
  row
    text Alice
    text 10:31
    button Delete
  row
    text Bob
    field Note=typed by a person
    button Delete",
        );
        // What someone types must not make the row a different one.
        assert_eq!(
            rows_of(&nodes, "Delete"),
            [Some("Alice 10:31".into()), Some("Bob".into())]
        );
        let nodes = tree("list\n  entry\n    link Home\n  entry\n    link News");
        assert_eq!(rows_of(&nodes, "News"), [None]);
    }

    #[test]
    fn a_list_inside_a_list_still_tells_the_outer_rows_apart() {
        let nodes = tree(
            "
list Messages
  entry
    text From Alice
    list
      entry
        text plan.pdf
        button Open
  entry
    text From Bob
    list
      entry
        text plan.pdf
        button Open",
        );
        assert_eq!(
            rows_of(&nodes, "Open"),
            [
                Some("From Alice plan.pdf".into()),
                Some("From Bob plan.pdf".into())
            ]
        );
    }

    #[test]
    fn repeated_groups_count_as_rows_although_the_app_does_not_call_them_a_list() {
        let nodes = tree(
            "
page
  button Compose
  group
    text Alice: see you
    group
      button Reply
  group
    text Bob: thanks
    group
      button Reply",
        );
        assert_eq!(
            rows_of(&nodes, "Reply"),
            [Some("Alice: see you".into()), Some("Bob: thanks".into())]
        );
        assert_eq!(rows_of(&nodes, "Compose"), [None]);
    }

    #[test]
    fn two_equal_buttons_far_apart_are_no_rows() {
        let long = "word ".repeat(200);
        let half = format!("  group\n    text {long}\n    button OK\n");
        let nodes = tree(&format!("group\n{half}{half}"));
        assert_eq!(rows_of(&nodes, "OK"), [None, None]);
    }

    #[test]
    fn the_value_of_a_password_field_never_gets_out() {
        let nodes = tree("group\n  secret Password=open sesame");
        assert_eq!(control(&nodes, 1, ControlId(1)).value, None);
    }

    #[test]
    fn a_long_value_is_cut_and_says_so() {
        let nodes = tree(&format!("group\n  area Text={}", "a".repeat(5000)));
        let value = control(&nodes, 1, ControlId(1)).value.unwrap();
        assert!(value.ends_with('…') && value.chars().count() < 5000);
    }
}
