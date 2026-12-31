//! What a window holds, and which of it openctrl shows. Everything here only computes, so it is tested without a screen.

use super::ads::advertisements;
use super::drawing::{self, free};
use super::words::{self, Part, cut, tidy};
use openctrl_core::privacy::is_private_heading;
use openctrl_core::screen::{Below, Beyond, Control, ControlId, Place, Role};
use std::collections::HashMap;

/// One thing in a window. A list of them is in reading order: what is inside something comes directly after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub parent: Option<usize>,
    /// Among all that are directly in the same thing, if they were not read in this order.
    pub order: usize,
    /// The first one after it that is not inside it.
    pub end: usize,
    pub role: Role,
    pub part: Part,
    pub name: String,
    /// The app gave it no name, so this is the text inside it.
    pub named_by_content: bool,
    pub value: Option<String>,
    /// What else the app says about it, such as the text that appears under the pointer.
    pub hint: String,
    /// Of a web page.
    pub address: Option<String>,
    pub disabled: bool,
    pub focused: bool,
    /// Of a cell in a sheet. Everything else has it as its value.
    pub selected: bool,
    pub place: Place,
    /// Of a web page.
    pub beyond: Beyond,
    /// In a row that can only be seen after scrolling.
    pub out_of_view: bool,
}

const LONGEST_NAME: usize = 200;
const LONGEST_VALUE: usize = 2000;
const LONGEST_HINT: usize = 100;
/// So many other headings are enough to tell what one of them means.
const MOST_BESIDE: usize = 40;
/// A longer one is only shown in part. If the app does not call it a row, it is none, but half of the page.
const LONGEST_ROW: usize = 500;

/// From any order in which the parent comes before its children to reading order. Also gives the old positions.
pub fn in_reading_order(nodes: Vec<Node>) -> (Vec<Node>, Vec<usize>) {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut next: Vec<usize> = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        match node.parent {
            Some(parent) => children[parent].push(index),
            None => next.push(index),
        }
    }
    for children in &mut children {
        children.sort_by_key(|&it| nodes[it].order);
    }
    next.reverse();
    let mut from = Vec::with_capacity(nodes.len());
    let mut to = vec![0; nodes.len()];
    while let Some(index) = next.pop() {
        to[index] = from.len();
        from.push(index);
        next.extend(children[index].iter().rev());
    }
    let mut nodes: Vec<_> = nodes.into_iter().map(Some).collect();
    let mut sorted: Vec<Node> = from.iter().filter_map(|&old| nodes[old].take()).collect();
    for index in (0..sorted.len()).rev() {
        sorted[index].end = sorted[index].end.max(index + 1);
        sorted[index].parent = sorted[index].parent.map(|old| to[old]);
        if let Some(parent) = sorted[index].parent {
            sorted[parent].end = sorted[parent].end.max(sorted[index].end);
        }
    }
    (sorted, from)
}

/// Buttons and links without a name of their own are called like the text inside them.
pub fn name_by_content(nodes: &mut [Node]) {
    // From the end, so that what is inside already has its name.
    for index in (0..nodes.len()).rev() {
        let node = &nodes[index];
        let named_so = is_usable(node.role) && !takes_text(node.role)
            || matches!(node.role, Role::Row | Role::Cell | Role::Heading);
        if named_so && (node.name.is_empty() || node.named_by_content) {
            nodes[index].name = texts(nodes, index, None);
            nodes[index].named_by_content = true;
        }
        let node = &mut nodes[index];
        node.name = called(node.role, &node.name, &node.hint).into();
    }
}

/// What a person calls it. Many buttons show only an icon: the letter of a font of icons, an emoji or a sign. Nobody can say
/// that, and nobody can see from it that it deletes something. The text that appears under the pointer tells.
pub fn called<'a>(role: Role, name: &'a str, hint: &'a str) -> &'a str {
    /// A longer one explains something.
    const LONGEST: usize = 60;
    let is_pressed = is_usable(role) && !takes_text(role);
    let is_icon = !name.chars().any(char::is_alphanumeric);
    let is_name = hint.chars().any(char::is_alphabetic) && hint.chars().count() <= LONGEST;
    if is_pressed && is_icon && is_name {
        return hint;
    }
    name
}

pub fn is_usable(role: Role) -> bool {
    use Role::*;
    matches!(
        role,
        Button
            | Link
            | MenuItem
            | CheckBox
            | RadioButton
            | Switch
            | Tab
            | PopUpButton
            | Slider
            | TextField
            | TextArea
            | PasswordField
    )
}

pub fn takes_text(role: Role) -> bool {
    matches!(role, Role::TextField | Role::TextArea | Role::PasswordField)
}

/// Whether nobody else may see what is in this field, such as a password or a code that counts once.
pub fn is_secret(node: &Node) -> bool {
    let named = |text: &str| words::is_secret(text);
    let by_name = takes_text(node.role) && (named(&node.name) || named(&node.hint));
    node.role == Role::PasswordField || by_name
}

/// Which fields count when a text is made from what is in something.
#[derive(Clone, Copy, PartialEq)]
enum Fields {
    /// With one line and without a name. In a list of files that is the name of the file, because it can be changed there.
    Nameless,
    /// Also those with a name, but only the ones with one line.
    Short,
    All,
}

/// Everything there is to read in it, without the control `without`. What a person fills in is left out if there is something
/// else, because typing must not make a row a different one.
fn texts(nodes: &[Node], inside: usize, without: Option<usize>) -> String {
    let found = texts_with(nodes, inside, without, Fields::Nameless);
    if found.is_empty() {
        return texts_with(nodes, inside, without, Fields::Short);
    }
    found
}

/// What the first one is called or, if it has no name, all there is to read in it.
pub fn content_of_row(nodes: &[Node]) -> String {
    match nodes.first() {
        Some(row) if row.name.is_empty() => texts(nodes, 0, None),
        row => row.map_or(String::new(), |it| it.name.clone()),
    }
}

/// The same with the content of all fields, to tell two things apart that look the same otherwise.
pub fn everything(nodes: &[Node], inside: usize, without: usize) -> String {
    texts_with(nodes, inside, Some(without), Fields::All)
}

fn texts_with(nodes: &[Node], inside: usize, without: Option<usize>, fields: Fields) -> String {
    let mut found: Vec<&str> = Vec::new();
    let mut index = inside + 1;
    while index < nodes[inside].end {
        let node = &nodes[index];
        let skipped = Some(index) == without || takes_text(node.role);
        let told = matches!(
            node.role,
            Role::Text | Role::Heading | Role::Link | Role::Image | Role::Cell
        ) && !node.name.is_empty();
        // A name that was made from the content leaves fields out, and must not bring back what is left out here.
        let holds_it = without.is_some_and(|it| (index..node.end).contains(&it));
        let told = told && !(node.named_by_content && (holds_it || fields != Fields::Nameless));
        if told && !skipped {
            found.push(&node.name);
        }
        let counts = match fields {
            Fields::Nameless => node.role == Role::TextField && node.name.is_empty(),
            Fields::Short => node.role == Role::TextField,
            Fields::All => true,
        };
        if skipped && counts && Some(index) != without && !is_secret(node) {
            found.extend(node.value.as_deref().filter(|it| !it.trim().is_empty()));
        }
        // The name says it all.
        index = if told || skipped { node.end } else { index + 1 };
    }
    found.join(" ")
}

/// The most useful ones first, with their position in the list, and whether some did not fit.
pub fn choose(nodes: &[Node], most: usize) -> (Vec<(usize, Control)>, bool) {
    let areas = drawing::areas(nodes);
    let mut found: Vec<_> = (0..nodes.len())
        .filter_map(|index| {
            let area = areas.contains(&index).then_some(2);
            let focus = nodes[index].focused.then_some(2);
            let page = nodes[index].beyond.is_any().then_some(2);
            let rank = area.or(page).or_else(|| rank(nodes, index)).or(focus)?;
            Some((rank, !nodes[index].focused, index))
        })
        .collect();
    found.sort_unstable();
    let cut = found.len() > most;
    let chosen = found.into_iter().take(most).zip(1..);
    let chosen = chosen.map(|((_, _, index), id)| (index, control(nodes, index, ControlId(id))));
    let mut chosen: Vec<_> = chosen.collect();
    tell_apart(nodes, &mut chosen);
    let ads = advertisements(nodes);
    for (index, control) in &mut chosen {
        control.is_ad = ads.contains(index);
    }
    (chosen, cut)
}

/// Two with the same name in the same row, such as the free slots at half past ten: each gets the day that stands above it.
fn tell_apart(nodes: &[Node], shown: &mut [(usize, Control)]) {
    let mut alike: HashMap<_, Vec<usize>> = HashMap::new();
    for (at, (_, it)) in shown.iter().enumerate() {
        if is_usable(it.role) && !it.name.is_empty() {
            let key = (it.role, it.name.clone(), it.row.clone());
            alike.entry(key).or_default().push(at);
        }
    }
    for alike in alike.into_values().filter(|it| it.len() > 1) {
        for heading in [column, heading] {
            let found = alike.iter().map(|at| heading(nodes, shown[*at].0));
            let found: Vec<_> = found.collect();
            if found.iter().any(|it| *it != found[0]) {
                for (at, found) in alike.iter().zip(found) {
                    shown[*at].1.under = found;
                }
                break;
            }
        }
    }
}

/// What stands above it in the first row of its table.
fn column(nodes: &[Node], index: usize) -> Option<String> {
    let row = above(nodes, index)
        .filter(|&it| nodes[it].part == Part::Row)
        .last()?;
    let table = above(nodes, row).find(|&it| nodes[it].role == Role::Table);
    let table = table.or(nodes[row].parent)?;
    let first = (table + 1..row).find(|&it| nodes[it].part == Part::Row)?;
    let place = nodes[index].place;
    let middle = place.x + place.width / 2.0;
    let is_above = |&it: &usize| {
        let place = nodes[it].place;
        nodes[it].parent == Some(first) && (place.x..place.x + place.width).contains(&middle)
    };
    let cell = (first + 1..nodes[first].end).find(is_above)?;
    let text = tidy(&nodes[cell].name, LONGEST_HINT);
    (!text.is_empty()).then_some(text)
}

/// What stands in this row below a heading that names something private. In the text of the row nothing says so any more.
fn below(nodes: &[Node], row: usize) -> Vec<Below> {
    if nodes[row].role != Role::Row {
        return Vec::new();
    }
    let text = |it: usize| match nodes[it].name.trim() {
        "" => texts(nodes, it, None),
        name => name.to_owned(),
    };
    let table = above(nodes, row).find(|&it| nodes[it].role == Role::Table);
    let Some(table) = table.or(nodes[row].parent) else {
        return Vec::new();
    };
    // Some tables have their headings in front of the first row.
    let first = (table + 1..row).find(|&it| nodes[it].part == Part::Row);
    let all_headings = table + 1..first.map_or(row, |it| nodes[it].end);
    let headings = all_headings.clone();
    let headings: Vec<_> = headings
        .filter(|&it| is_private_heading(&text(it)))
        .collect();
    let cells = (row + 1..nodes[row].end).filter(|&it| nodes[it].parent == Some(row));
    let cells: Vec<_> = cells.collect();
    // "Password" and "hunter2" beside each other
    let left = match cells[..] {
        [heading, _] => Some(text(heading)).filter(|it| is_private_heading(it)),
        _ => None,
    };
    let joined = |all: &mut dyn Iterator<Item = usize>| {
        // A row holds all of them.
        let all = all.filter(|&it| nodes[it].part != Part::Row);
        let all = all.map(|it| tidy(&text(it), LONGEST_HINT));
        let all = all.filter(|it| !it.is_empty()).take(MOST_BESIDE);
        all.collect::<Vec<_>>().join(" | ")
    };
    let above_all = match headings.is_empty() {
        true => String::new(),
        false => joined(&mut all_headings.clone()),
    };
    // "Name", "PIN" and "City" below each other
    let on_the_left = left.as_ref().map(|_| {
        let rows = (table + 1..nodes[table].end).filter(|&it| nodes[it].part == Part::Row);
        let first = |row: usize| (row + 1..nodes[row].end).next();
        joined(&mut rows.filter_map(first))
    });
    let private = cells.iter().filter_map(|&cell| {
        let place = nodes[cell].place;
        let middle = place.x + place.width / 2.0;
        let mut above = headings.iter().filter(|&&it| {
            let place = nodes[it].place;
            (place.x..place.x + place.width).contains(&middle)
        });
        let from_left = left.clone().filter(|_| cell != cells[0]);
        let from_left = from_left.zip(on_the_left.clone());
        let from_above = || Some((text(*above.next()?), above_all.clone()));
        let (heading, beside) = from_left.or_else(from_above)?;
        Some(Below {
            heading,
            beside,
            text: tidy(&text(cell), LONGEST_VALUE),
        })
    });
    private.collect()
}

/// The first line of the largest thing around it that holds no other one of this name, such as the month above its days.
fn heading(nodes: &[Node], index: usize) -> Option<String> {
    let is_text = |it: &&Node| matches!(it.role, Role::Heading | Role::Text);
    let mut texts = nodes[alone_in(nodes, index)?..index].iter().filter(is_text);
    let text = texts.find(|it| !it.name.is_empty())?;
    Some(tidy(&text.name, LONGEST_HINT))
}

/// The smaller, the more useful. Nothing if it is not worth showing.
fn rank(nodes: &[Node], index: usize) -> Option<u8> {
    let node = &nodes[index];
    let named = !node.name.is_empty();
    let in_front = node.part == Part::Dialog
        || above(nodes, index).any(|it| matches!(nodes[it].part, Part::Menu | Part::Dialog));
    // There each cell stands for itself, and the row would only say their names once more.
    let is_line = || (index + 1..node.end).any(|it| is_in_sheet(nodes, it));
    let is_row = node.role == Role::Row && named;
    let usable = is_usable(node.role) || is_row && !is_line();
    if usable {
        return Some(if in_front { 0 } else { 2 });
    }
    if is_row {
        return None;
    }
    if is_in_sheet(nodes, index) {
        let is_empty = node.value.as_deref().is_none_or(str::is_empty);
        return Some(match (node.focused, is_empty) {
            (true, _) => 2,
            (false, false) => 3,
            (false, true) => 4,
        });
    }
    let text = matches!(
        node.role,
        Role::Text | Role::Heading | Role::Image | Role::Cell
    );
    let worth = named && !(text && told_by(nodes, index).next().is_some());
    worth.then_some(match (in_front, text) {
        (true, _) => 1,
        (false, true) => 3,
        (false, false) => 4,
    })
}

/// The buttons, rows, headings and texts around it that already carry its text.
pub fn told_by(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> {
    above(nodes, index).filter(move |&it| {
        let other = &nodes[it];
        let text = &nodes[index].name;
        let named = matches!(other.role, Role::Row | Role::Heading | Role::Cell);
        let content = other.value.as_ref().filter(|_| takes_text(other.role));
        (named || is_usable(other.role)) && other.name.contains(text)
            || content.is_some_and(|it| it.contains(text))
    })
}

/// Whether this is a cell of a sheet to calculate in: "B2" beside "C2". In any other list a letter is a command, so this has to
/// be certain, and "Q3" alone can be the name of a file. A website can name its rows as it likes, so there it never is.
pub fn is_in_sheet(nodes: &[Node], index: usize) -> bool {
    let place = |it: usize| {
        let is_cell = nodes[it].role == Role::Cell;
        place_in_sheet(&nodes[it].name).filter(|_| is_cell)
    };
    let Some((column, line)) = place(index) else {
        return false;
    };
    let row = above(nodes, index).find(|it| nodes[*it].part == Part::Row || is_flat(&nodes[*it]));
    let is_on_page = || above(nodes, index).any(|it| nodes[it].part == Part::Page);
    let Some(row) = row.filter(|_| !is_on_page()) else {
        return false;
    };
    // Mostly the next one is in the same line.
    let mut others = (index + 1..nodes[row].end).chain(row + 1..index);
    others.any(|it| place(it).is_some_and(|other| other.1 == line && other.0 != column))
}

/// On Windows, the cells of a sheet lie in it directly, without a row around each line.
fn is_flat(sheet: &Node) -> bool {
    cfg!(target_os = "windows") && sheet.role == Role::Table
}

/// The column and the line of "B2".
pub fn place_in_sheet(name: &str) -> Option<(&str, &str)> {
    let name = name.trim();
    let (column, line) = name.split_at(name.find(|it: char| it.is_ascii_digit())?);
    let is_column =
        (1..=3).contains(&column.len()) && column.chars().all(|it| it.is_ascii_uppercase());
    let is_line = !line.starts_with('0') && line.chars().all(|it| it.is_ascii_digit());
    (is_column && is_line).then_some((column, line))
}

/// One of them as the rest of openctrl sees it.
pub fn control(nodes: &[Node], index: usize, id: ControlId) -> Control {
    let node = &nodes[index];
    let value = node.value.as_ref().map(|it| cut(it, LONGEST_VALUE));
    Control {
        id,
        role: node.role,
        name: tidy(&node.name, LONGEST_NAME),
        value: value.filter(|_| node.role != Role::PasswordField),
        hint: hint(node),
        under: None,
        below: below(nodes, index),
        enabled: !node.disabled,
        focused: node.focused,
        selected: node.selected,
        place: node.place,
        // The names of the cells beside it say nothing.
        row: row(nodes, index).filter(|_| !is_in_sheet(nodes, index)),
        free: free(nodes, index),
        beyond: node.beyond,
        frame: is_frame(node),
        is_ad: false,
        ends_with_empty_line: ends_with_empty_line(node),
        in_list: node.part == Part::Row,
        in_menu: is_in_menu(nodes, index),
    }
}

/// Some fields of Windows always end with a line break that is no line, so there nobody can tell.
fn ends_with_empty_line(node: &Node) -> bool {
    let text = node.value.as_deref().unwrap_or_default();
    let is_certain = cfg!(target_os = "macos") && node.role == Role::TextArea;
    is_certain && text.ends_with('\n') && !text.trim().is_empty()
}

/// "MM/DD/YYYY", or "10 digits, without +91". What a button does is no help to fill it in.
fn hint(node: &Node) -> Option<String> {
    let is_filled_in = matches!(
        node.role,
        Role::TextField | Role::TextArea | Role::PopUpButton
    );
    let hint = tidy(&node.hint, LONGEST_HINT);
    let is_new = !hint.is_empty() && hint.to_lowercase() != node.name.trim().to_lowercase();
    (is_filled_in && is_new).then_some(hint)
}

/// Not for a menu that a web page draws. That one stays inside of the page, and what is scrolled out of view in it has a place
/// where something else is.
fn is_in_menu(nodes: &[Node], index: usize) -> bool {
    let is_around = |part| above(nodes, index).any(|it| nodes[it].part == part);
    is_around(Part::Menu) && !is_around(Part::Page)
}

/// Whether it only holds other things.
pub fn is_frame(node: &Node) -> bool {
    let holds = matches!(
        node.part,
        Part::Page | Part::Dialog | Part::Form | Part::Toolbar | Part::Menu
    );
    (holds || node.parent.is_none()) && matches!(node.role, Role::Group | Role::Dialog)
}

/// The text of the row it is in. If the app names no rows but shows controls of the same name several times, then what stands
/// with this one and with none of the others.
fn row(nodes: &[Node], index: usize) -> Option<String> {
    let text = |row: usize| tidy(&texts(nodes, row, Some(index)), usize::MAX);
    let is_short = |text: &String| text.chars().count() <= LONGEST_ROW;
    // In a list of buttons, each is alone in its entry, and nothing beside it says which one it is.
    let says_something = |text: &String| !text.is_empty();
    if nodes[index].role == Role::Row {
        return None;
    }
    let rows = above(nodes, index).filter(|&it| nodes[it].part == Part::Row);
    let mut rows: Vec<_> = rows.map(text).filter(says_something).collect();
    let longest = rows.last().map(|it| cut(it, LONGEST_ROW));
    rows.retain(is_short);
    // The outermost, because the one inside may look the same in two of them.
    let named = rows.pop().or(longest);
    let found = named.or_else(|| Some(text(alone_in(nodes, index)?)).filter(is_short));
    found.filter(says_something)
}

/// The largest thing around this control that holds no other one of the same kind and name. Nothing if there is no other one.
fn alone_in(nodes: &[Node], index: usize) -> Option<usize> {
    let node = &nodes[index];
    let same = |it: &usize| {
        let other = &nodes[*it];
        *it != index && other.role == node.role && other.name == node.name
    };
    let before = (0..index).rev().find(same);
    let after = (index + 1..nodes.len()).find(same);
    if !is_usable(node.role) || before.or(after).is_none() {
        return None;
    }
    let alone = |it: &usize| {
        before.is_none_or(|before| before < *it)
            && after.is_none_or(|after| after >= nodes[*it].end)
    };
    above(nodes, index).take_while(alone).last()
}

/// Whether these words, tidy and in small letters, are somewhere in it.
pub fn shows(nodes: &[Node], words: &str) -> bool {
    let has_them = |text: &str| tidy(text, usize::MAX).to_lowercase().contains(words);
    said_by(nodes).any(has_them)
}

/// All names and values. What was just typed into a search is no result, and a password is nobody's business.
pub fn said_by(nodes: &[Node]) -> impl Iterator<Item = &str> {
    nodes.iter().flat_map(|it| {
        let is_typed = it.focused && takes_text(it.role);
        let is_theirs = is_typed || it.role == Role::PasswordField;
        let value = it.value.as_deref().filter(|_| !is_theirs);
        std::iter::once(&*it.name).chain(value)
    })
}

/// Everything around this one, from the inside out.
pub fn above(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(nodes[index].parent, |&index| nodes[index].parent)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn an_area_to_draw_in_is_shown_without_a_name() {
        let mut nodes = tree("group\n  image\n  image");
        let place = Place {
            width: 500.0,
            height: 400.0,
            ..Place::default()
        };
        nodes[0].place = place;
        nodes[1].place = place;
        let (shown, _) = choose(&nodes, 10);
        let [(1, area)] = shown.as_slice() else {
            panic!("{shown:?}")
        };
        assert_eq!(area.free, Some(place));
    }

    /// Two spaces more on the left mean inside the line above. `button Save` is a button with this name, and `*` the focus.
    pub fn tree(drawing: &str) -> Vec<Node> {
        let mut nodes: Vec<Node> = Vec::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for (line, text) in drawing
            .lines()
            .filter(|it| !it.trim().is_empty())
            .enumerate()
        {
            let depth = text.len() - text.trim_start().len();
            open.retain(|(other, _)| *other < depth);
            let (kind, name) = text.trim().split_once(' ').unwrap_or((text.trim(), ""));
            let (role, part) = match kind {
                "button" => (Role::Button, Part::Plain),
                "link" => (Role::Link, Part::Plain),
                "check" => (Role::CheckBox, Part::Plain),
                "radio" => (Role::RadioButton, Part::Plain),
                "popup" => (Role::PopUpButton, Part::Plain),
                "field" => (Role::TextField, Part::Plain),
                "search" => (Role::TextField, Part::Search),
                "area" => (Role::TextArea, Part::Plain),
                "secret" => (Role::PasswordField, Part::Plain),
                "text" => (Role::Text, Part::Plain),
                "head" => (Role::Heading, Part::Plain),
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
                "table" => (Role::Table, Part::Plain),
                "group" => (Role::Group, Part::Plain),
                "image" => (Role::Image, Part::Plain),
                other => panic!("no kind {other}"),
            };
            let (name, focused) = name
                .strip_suffix('*')
                .map_or((name, false), |it| (it, true));
            let (name, value) = name.split_once('=').map_or((name, None), |(name, value)| {
                (name, Some(value.to_string()))
            });
            nodes.push(Node {
                parent: open.last().map(|(_, index)| *index),
                role,
                part,
                name: name.into(),
                value,
                focused,
                place: Place {
                    x: 10.0,
                    y: 30.0 * line as f32,
                    width: 100.0,
                    height: 20.0,
                },
                ..Node::default()
            });
            open.push((depth, line));
        }
        let (mut nodes, _) = in_reading_order(nodes);
        name_by_content(&mut nodes);
        nodes
    }

    #[test]
    fn an_empty_last_line_is_known() {
        let ends_so = |role, value: &str| {
            let mut nodes = tree("group\n  area List");
            nodes[1].role = role;
            nodes[1].value = Some(value.into());
            control(&nodes, 1, ControlId(1)).ends_with_empty_line
        };
        // On Windows, some fields always end with a line break.
        let is_certain = cfg!(target_os = "macos");
        assert_eq!(ends_so(Role::TextArea, "Milk\nBread\n"), is_certain);
        assert_eq!(ends_so(Role::TextArea, "Milk\r\n"), is_certain);
        for (role, value) in [
            (Role::TextArea, "Milk\nBread"),
            (Role::TextArea, ""),
            (Role::TextArea, "\n"),
            (Role::TextField, "Milk\n"),
            (Role::Text, "Milk\n"),
        ] {
            assert!(!ends_so(role, value), "{role:?} {value:?}");
        }
    }

    #[test]
    fn an_icon_is_called_like_the_text_under_the_pointer() {
        let called = |role, name: &str, hint: &str| {
            let mut nodes = tree("group\n  group");
            nodes[1].role = role;
            nodes[1].name = name.into();
            nodes[1].hint = hint.into();
            // Twice, as for what is read again.
            name_by_content(&mut nodes);
            name_by_content(&mut nodes);
            nodes.pop().unwrap().name
        };
        // A letter of a font of icons, an emoji, and a sign.
        for icon in ["\u{e872}", "\u{1f5d1}\u{fe0f}", "×", " "] {
            assert_eq!(called(Role::Button, icon, "Delete"), "Delete", "{icon}");
        }
        let long = "Deletes this address from your address book and from all of your devices";
        for (role, name, hint) in [
            (Role::Button, "Edit", "Change this address"),
            (Role::Button, "3", "Unread"),
            (Role::Button, "ठीक", "OK"),
            (Role::Button, "×", ""),
            (Role::Button, "×", "…"),
            (Role::Button, "×", long),
            (Role::TextField, "*", "Name"),
            (Role::Text, "•", "Point"),
        ] {
            assert_eq!(called(role, name, hint), name, "{name} {hint}");
        }
        // Also if the icon is a text of its own in the button.
        let mut nodes = tree("group\n  button\n    text \u{e872}");
        nodes[1].hint = "Delete".into();
        name_by_content(&mut nodes);
        assert_eq!(nodes[1].name, "Delete");
    }

    /// A menu that a web page draws stays inside of the page.
    #[test]
    fn what_stands_in_an_open_menu_says_so() {
        let nodes = tree(
            "
group
  button Save
  menu
    item Copy
  dialog
    button Close
  page News
    menu
      item Paste",
        );
        let all = choose(&nodes, 150).0;
        let in_menu = all.iter().filter(|(_, it)| it.in_menu);
        let in_menu: Vec<_> = in_menu.map(|(_, it)| it.name.as_str()).collect();
        assert_eq!(in_menu, ["Copy"]);
    }

    fn at(nodes: &[Node], name: &str) -> usize {
        let found = nodes.iter().position(|node| node.name == name);
        found.unwrap_or_else(|| panic!("no {name}"))
    }

    /// Keys go there, also if it has no name.
    #[test]
    fn what_has_the_focus_is_always_shown() {
        let drawing = "group\n  group *\n    button A\n    button B\n  text C";
        assert_eq!(chosen(drawing, 9), ["", "A", "B", "C"]);
        assert_eq!(chosen(drawing, 1), [""]);
        assert_eq!(chosen("group\n  group\n    button A", 9), ["A"]);
    }

    fn row_of(nodes: &[Node], index: usize) -> Option<String> {
        control(nodes, index, ControlId(1)).row
    }

    fn chosen(drawing: &str, most: usize) -> Vec<String> {
        let (chosen, _) = choose(&tree(drawing), most);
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
        assert_eq!(
            names,
            [
                "window",
                "left",
                "left button",
                "right",
                "right button",
                "menu"
            ]
        );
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
            chosen(window, 150),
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
        let ids: std::collections::HashSet<_> = chosen.iter().map(|(_, it)| it.id).collect();
        assert_eq!(ids.len(), 150);
        assert!(!ids.contains(&ControlId(0)));
        let (all, cut) = choose(&nodes, 500);
        assert!(!cut);
        assert_eq!(all.len(), 202);
    }

    /// Whoever reads the list has to know that it is only a part, and by which number to get the rest.
    #[test]
    fn a_page_that_goes_on_is_listed_before_all_that_is_on_it() {
        let mut window = String::from("group\n  page\n");
        for number in 0..200 {
            window += &format!("    button Button {number}\n");
        }
        let mut nodes = tree(&window);
        let first = |nodes: &[Node]| choose(nodes, 150).0[0].1.clone();
        assert_eq!(first(&nodes).name, "Button 0");
        nodes[1].beyond.below = true;
        assert!(first(&nodes).beyond.below);
        assert_eq!(first(&nodes).role, Role::Group);
    }

    /// A click in the middle of them would hit something else.
    #[test]
    fn whatever_only_holds_other_things_says_so() {
        let nodes = tree(
            "
group Shop
  bar Formatting
    button Bold
  page Contact
    link Contact us
    form Letter
      field Name
    group Kim
      button Call
    list Files
      row report.pdf
  menu More
    item Print
  dialog Delete
    button Cancel",
        );
        let all = choose(&nodes, 150).0;
        let frames = all.iter().filter(|(_, it)| it.frame);
        let frames: Vec<_> = frames
            .map(|(index, _)| nodes[*index].name.as_str())
            .collect();
        let mut sorted = frames.clone();
        sorted.sort_unstable();
        let expected = ["Contact", "Delete", "Formatting", "Letter", "More", "Shop"];
        assert_eq!(sorted, expected);
    }

    #[test]
    fn an_entry_that_stands_directly_in_a_list_says_so() {
        let nodes = tree(
            "
group Shop
  text Country
  list Countries
    entry India
    row Indonesia
      cell
        text Asia
      button Remove",
        );
        let all = choose(&nodes, 150).0;
        let entries = all.iter().filter(|(_, it)| it.in_list);
        let entries: Vec<_> = entries.map(|(_, it)| it.name.as_str()).collect();
        assert_eq!(entries, ["Indonesia", "India"]);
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
            chosen(window, 150),
            ["Save", "Read more", "Letter", "report.pdf 2 MB", "Files"]
        );
    }

    const SHEET: &str = "
group
  list Sheet 1
    row
      cell A1=Name
      cell B1=Price
    row
      cell A2
      cell B2
  button Bold";

    /// The AI has to name the one in which something is to be written.
    #[test]
    fn the_cells_of_a_sheet_are_listed_one_by_one() {
        // First what can be pressed, then what holds something.
        let all = ["Bold", "A1", "B1", "Sheet 1", "A2", "B2"];
        assert_eq!(chosen(SHEET, 150), all);
        assert_eq!(chosen(SHEET, 3), all[..3]);
        let chosen = choose(&tree(&SHEET.replace("B2", "B2*")), 2).0;
        assert_eq!(chosen[0].1.name, "B2");
        assert!(chosen.iter().all(|it| it.1.row.is_none()));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn the_cells_of_a_sheet_without_rows_are_listed_one_by_one() {
        let sheet = "
group
  table Grid
    cell A1=Name
    cell B1=Price
    cell A2
    cell B2*
  button Bold";
        assert_eq!(chosen(sheet, 150), ["B2", "Bold", "A1", "B1", "Grid", "A2"]);
        let alone = tree("group\n  table Files\n    cell Q3\n    cell Q4");
        assert!(!is_in_sheet(&alone, at(&alone, "Q3")));
    }

    /// Letters are commands in such a list.
    #[test]
    fn a_list_with_names_that_look_like_a_cell_stays_a_list() {
        for cells in ["cell Q3\n    cell Today", "cell Q3\n    cell Q4", "cell Q3"] {
            let nodes = tree(&format!("list Files\n  row\n    {cells}"));
            let first = at(&nodes, "Q3");
            let first = if nodes[first].role == Role::Row {
                first + 1
            } else {
                first
            };
            assert!(!is_in_sheet(&nodes, first), "{cells}");
            assert_eq!(choose(&nodes, 9).0.len(), 2, "{cells}");
        }
    }

    #[test]
    fn a_button_without_any_name_is_still_shown() {
        let (chosen, _) = choose(&tree("group\n  button"), 150);
        assert_eq!(chosen.len(), 1);
        assert_eq!(chosen[0].1.name, "");
        assert!(chosen[0].1.enabled);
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
        let deletes: Vec<_> = nodes
            .iter()
            .enumerate()
            .filter(|(_, it)| it.name == "Delete")
            .map(|(index, _)| row_of(&nodes, index))
            .collect();
        // What someone types must not make the row a different one.
        assert_eq!(deletes, [Some("Alice 10:31".into()), Some("Bob".into())]);
    }

    #[test]
    fn a_file_is_known_by_its_name_also_if_that_stands_in_a_field() {
        let nodes = tree(
            "
list Files
  row
    cell
      field =letter.txt
    cell
      text Today
    button Delete
  row
    field Name=photo.png
    button Delete",
        );
        let deletes = (0..nodes.len()).filter(|&it| nodes[it].name == "Delete");
        let rows: Vec<_> = deletes.map(|it| row_of(&nodes, it)).collect();
        assert_eq!(
            rows,
            [Some("letter.txt Today".into()), Some("photo.png".into())]
        );
        // The field itself is told by its content and by the rest of the row.
        assert_eq!(row_of(&nodes, 3), Some("Today".into()));
        assert_eq!(nodes[1].name, "letter.txt Today");
    }

    #[test]
    fn a_long_message_in_a_list_is_shown_by_its_beginning() {
        let long = "word ".repeat(200);
        let nodes = tree(&format!(
            "list\n  row\n    text Alice {long}\n    button Delete"
        ));
        let row = row_of(&nodes, at(&nodes, "Delete")).unwrap();
        assert!(row.starts_with("Alice word") && row.ends_with('…'));
        assert_eq!(row.chars().count(), LONGEST_ROW + 1);
    }

    #[test]
    fn a_menu_entry_that_is_alone_in_its_row_has_no_row_text() {
        let nodes = tree("list\n  entry\n    link Home\n  entry\n    link News");
        assert_eq!(row_of(&nodes, at(&nodes, "News")), None);
    }

    /// Many pages show each day as a list of buttons.
    #[test]
    fn a_button_that_is_alone_in_its_row_says_what_stands_above_the_list() {
        let nodes = tree(
            "
page
  group
    text Thu 14
    list
      entry
        button 10:30
      entry
        button 11:00
  group
    text Fri 15
    list
      entry
        button 10:30",
        );
        let rows: Vec<_> = (0..nodes.len())
            .filter(|&index| nodes[index].name == "10:30")
            .map(|index| row_of(&nodes, index))
            .collect();
        assert_eq!(rows, [Some("Thu 14".into()), Some("Fri 15".into())]);
    }

    /// What stands in a row stands side by side.
    fn in_columns(drawing: &str) -> Vec<Node> {
        let mut nodes = tree(drawing);
        for index in 0..nodes.len() {
            let row = nodes[index].parent;
            if row.is_some_and(|it| nodes[it].part == Part::Row) {
                let before = (0..index).filter(|it| nodes[*it].parent == row).count();
                nodes[index].place.x = 100.0 * before as f32;
            }
        }
        nodes
    }

    /// The row of everything with this name, and what it stands under.
    fn under(nodes: &[Node], name: &str) -> Vec<(Option<String>, Option<String>)> {
        let mut all = choose(nodes, 150).0;
        all.sort_by_key(|(index, _)| *index);
        let all = all.into_iter().map(|(_, it)| it);
        let all = all.filter(|it| it.name == name);
        all.map(|it| (it.row, it.under)).collect()
    }

    #[test]
    fn two_free_slots_at_the_same_time_say_their_day() {
        let week = in_columns(
            "
group
  row
    cell Time
    cell Tue 12
    cell
      text Thu 14
  row
    cell 10:30
    button Available
    button Available
  row
    cell 11:00
    button Available
    cell Taken",
        );
        let some = |text: &str| Some(text.to_string());
        assert_eq!(
            under(&week, "Available"),
            [
                (some("10:30"), some("Tue 12")),
                (some("10:30"), some("Thu 14")),
                (some("11:00 Taken"), None),
            ]
        );
    }

    /// The names of the links that are marked as advertisements.
    fn ads(drawing: &str) -> Vec<String> {
        ads_beside(drawing, &[])
    }

    /// The same page, with the lines that stand further right: how far, and how wide they are.
    fn ads_beside(drawing: &str, right: &[(usize, f32, f32)]) -> Vec<String> {
        let mut nodes = tree(drawing);
        for (line, x, width) in right {
            nodes[*line].place.x = *x;
            nodes[*line].place.width = *width;
        }
        name_by_content(&mut nodes);
        let mut all = choose(&nodes, 150).0;
        all.sort_by_key(|(index, _)| *index);
        let ads = all.into_iter().filter(|(_, it)| it.is_ad);
        ads.map(|(_, it)| it.name).collect()
    }

    /// "Open the first result" means none of them, and the word can stand far away from its link in the list.
    #[test]
    fn a_link_says_that_it_is_an_advertisement() {
        // A card of its own among the results
        let cards = "
page Search
  group
    text Sponsored
    group
      link Cheap flights
        head Cheap flights
      text From 40
      link Deals
  group
    link Railway
      head Railway
  group
    link Airport
      head Airport";
        assert_eq!(ads(cards), ["Cheap flights", "Deals"]);
        // One word above several
        let group = "
page Search
  group
    group
      head Sponsored results
      group
        link One
          head One
      group
        link Two
          head Two
    group
      link Three
        head Three";
        assert_eq!(ads(group), ["One", "Two"]);
        // Everything stands in the same block.
        let flat = "
page Search
  link Home
  text Anzeige
  link One
  text From 40
  link Two
  link Three";
        assert_eq!(ads(flat), ["One"]);
        let named = "
page Search
  group Ads
    link One
    link Two
  group Results
    link Three";
        assert_eq!(ads(named), ["One", "Two"]);
        let inside = "
page Search
  link Kitchen lamps
    text \u{5e83}\u{544a}
  link Lamps";
        assert_eq!(ads(inside), ["Kitchen lamps"]);
        let below = "
page Shop
  group
    group
      link Red shoes
        head Red shoes
      text Sponsored
    group
      link Blue shoes
        head Blue shoes";
        assert_eq!(ads(below), ["Red shoes"]);
    }

    /// A blocked advertisement leaves only its word behind, and that must not make advertisements of the stories.
    #[test]
    fn an_empty_place_for_an_advertisement_marks_nothing() {
        let page = |first: &str, beside: &str| {
            format!(
                "page News\n  group\n    {first}\n    group\n      link Rain\n        head Rain\n    \
                 group\n      link Snow\n        head Snow\n  {beside}"
            )
        };
        let own = "group\n      text Advertisement";
        let most_read = "group\n    head Most read\n    link Wind\n    link Hail";
        let foot = "group\n    head About us\n    link Contact\n    link Terms";
        let linked = "group\n    link Wind\n      head Wind\n    link Hail\n      head Hail";
        for beside in [most_read, foot, linked, "group\n    text Nothing"] {
            assert_eq!(ads(&page(own, beside)), [""; 0], "{beside}");
        }
        // Without a place of its own, nobody can tell whether the first story is one. But never all of them are.
        for beside in [most_read, foot] {
            let drawing = page("text Advertisement", beside);
            assert_eq!(ads(&drawing), ["Rain"], "{beside}");
        }
        // Lines 9 and on stand beside the stories.
        let drawing = page("text Advertisement", linked);
        assert_eq!(ads_beside(&drawing, &[(9, 400.0, 60.0)]), ["Rain"]);
        // Cards of one size stand side by side, too.
        assert_eq!(ads_beside(&drawing, &[(9, 400.0, 100.0)]), ["Rain", "Snow"]);
        // The word above its link, in a thing of its own
        let card = "
page Search
  group
    group
      text Sponsored
    group
      link Red shoes
        head Red shoes
  group
    link Blue shoes
      head Blue shoes";
        assert_eq!(ads(card), ["Red shoes"]);
        let plain = card.replace("\n        head Red shoes", "");
        assert_eq!(ads(&plain), ["Red shoes"]);
    }

    #[test]
    fn other_links_are_no_advertisements() {
        for drawing in [
            "page Search\n  group\n    text Sponsored by the city\n    link Museum",
            "page Search\n  group\n    link Ads\n    link Billing",
            "page Search\n  group\n    button Sponsored\n    link Billing",
            // Of an app
            "group\n  group\n    text Ads\n    link Billing",
            "page Search\n  text Sponsored",
            "page Search\n  link Ads\n    text Ads\n  link Billing",
        ] {
            assert_eq!(ads(drawing), [""; 0], "{drawing}");
        }
    }

    /// "PIN" beside "City" is a postal code, and only the other headings tell that.
    #[test]
    fn a_private_heading_comes_with_the_ones_beside_it() {
        let beside = |drawing: &str| -> Vec<(String, String)> {
            let mut nodes = in_columns(drawing);
            name_by_content(&mut nodes);
            let all = choose(&nodes, 150).0.into_iter();
            let all = all.flat_map(|(_, it)| it.below);
            all.map(|it| (it.beside, it.text)).collect()
        };
        let pair = |beside: &str, text: &str| (beside.to_owned(), text.to_owned());
        let table = "
group
  row
    cell Name
    button PIN
    cell City
  row
    cell Ravi
    cell 560001
    cell Bengaluru";
        assert_eq!(beside(table), [pair("Name | PIN | City", "560001")]);
        let form = "
group
  row
    cell Name
    cell Ravi
  row
    cell PIN
    cell 560001
  row
    cell City
    cell Bengaluru";
        assert_eq!(beside(form), [pair("Name | PIN | City", "560001")]);
    }

    /// What stands below a heading such as "Password", as a row of the table tells it.
    #[test]
    fn a_row_says_what_stands_below_a_private_heading() {
        let below = |nodes: &[Node]| -> Vec<(String, String)> {
            let all = choose(nodes, 150).0.into_iter();
            let all = all.flat_map(|(_, it)| it.below);
            all.map(|it| (it.heading, it.text)).collect()
        };
        let pair = |heading: &str, text: &str| (heading.to_owned(), text.to_owned());
        let mut table = in_columns(
            "
group
  row
    cell Site
    button Password
    cell City
  row
    cell Mail
    cell
      text blue
      text kite
    cell Pune
  row
    cell Bank
    cell sunshine
    cell Agra",
        );
        name_by_content(&mut table);
        let both = [pair("Password", "blue kite"), pair("Password", "sunshine")];
        assert_eq!(below(&table), both);
        // The names on the left
        let mut form = in_columns(
            "group\n  row\n    cell User\n    cell sam\n  row\n    cell PIN\n    cell 4821",
        );
        name_by_content(&mut form);
        assert_eq!(below(&form), [pair("PIN", "4821")]);
        // Three beside each other are no name with its value.
        let mut first = in_columns(
            "
group
  row
    cell Password
    cell City
    cell Zone
  row
    cell sunshine
    cell Pune
    cell West",
        );
        name_by_content(&mut first);
        assert_eq!(below(&first), [pair("Password", "sunshine")]);
        let mut others = in_columns(
            "group\n  row\n    cell Site\n    cell City\n  row\n    cell Mail\n    cell Pune",
        );
        name_by_content(&mut others);
        assert_eq!(below(&others), []);
    }

    #[test]
    fn the_same_day_of_two_months_says_its_month() {
        let months = in_columns(
            "
group
  group
    text March 2024
    group
      row
        cell We
        cell Th
      row
        link 13
        link 14
  group
    text April 2024
    group
      row
        cell We
        cell Th
      row
        link 13
        link 14",
        );
        let under = |nodes: &[Node], name| -> Vec<Option<String>> {
            under(nodes, name).into_iter().map(|it| it.1).collect()
        };
        for day in ["13", "14"] {
            let both = ["March 2024", "April 2024"].map(|it| Some(it.to_string()));
            assert_eq!(under(&months, day), both, "{day}");
        }
        // Nothing tells these apart, and a wrong hint would be worse than none.
        let same = tree("group\n  button Remove\n  button Remove");
        assert_eq!(under(&same, "Remove"), [None, None]);
        // Nobody can ask for one that has no name.
        let nameless =
            in_columns("group\n  row\n    cell A\n    cell B\n  row\n    button\n    button");
        assert_eq!(under(&nameless, ""), [None, None]);
    }

    #[test]
    fn a_field_says_what_it_wants() {
        let hint = |role, name: &str, hint: &str| {
            let mut nodes = tree("group\n  group");
            nodes[1].role = role;
            nodes[1].name = name.into();
            nodes[1].hint = hint.into();
            choose(&nodes, 10).0.pop().and_then(|(_, it)| it.hint)
        };
        let wants = Some("MM/DD/YYYY".to_string());
        assert_eq!(hint(Role::TextField, "Born", " MM/DD/YYYY\n"), wants);
        assert_eq!(hint(Role::PopUpButton, "Born", "MM/DD/YYYY"), wants);
        assert_eq!(hint(Role::TextArea, "Born", "MM/DD/YYYY"), wants);
        // Its name says it already, and what a button does is no help to write.
        assert_eq!(hint(Role::TextField, "Search", "search "), None);
        assert_eq!(hint(Role::TextField, "Born", ""), None);
        assert_eq!(hint(Role::Button, "Save", "Saves the file"), None);
        assert_eq!(hint(Role::PasswordField, "Password", "8 letters"), None);
        let long = hint(Role::TextField, "Born", &"as on your passport ".repeat(20));
        let long = long.unwrap();
        assert!(long.ends_with('…') && long.chars().count() <= LONGEST_HINT + 1);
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
        let opens: Vec<_> = (0..nodes.len())
            .filter(|&index| nodes[index].name == "Open")
            .map(|index| row_of(&nodes, index))
            .collect();
        assert_eq!(
            opens,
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
        let replies: Vec<_> = (0..nodes.len())
            .filter(|&index| nodes[index].name == "Reply")
            .map(|index| row_of(&nodes, index))
            .collect();
        assert_eq!(
            replies,
            [Some("Alice: see you".into()), Some("Bob: thanks".into())]
        );
        assert_eq!(row_of(&nodes, at(&nodes, "Compose")), None);
    }

    #[test]
    fn two_equal_buttons_far_apart_are_no_rows() {
        let long = "word ".repeat(200);
        let nodes = tree(&format!(
            "group\n  group\n    text {long}\n    button OK\n  group\n    text {long}\n    button OK"
        ));
        assert_eq!(row_of(&nodes, 3), None);
    }

    #[test]
    fn the_value_of_a_password_field_never_gets_out() {
        let mut nodes = tree("group\n  secret Password");
        nodes[1].value = Some("open sesame".into());
        assert_eq!(control(&nodes, 1, ControlId(1)).value, None);
    }

    #[test]
    fn a_long_value_is_cut_and_says_so() {
        let nodes = tree(&format!("group\n  area Text={}", "a".repeat(5000)));
        let value = control(&nodes, 1, ControlId(1)).value.unwrap();
        assert!(value.ends_with('…') && value.chars().count() < 5000);
    }

    #[test]
    fn a_code_for_one_time_never_becomes_the_name_of_a_row() {
        let nodes = tree(
            "
list
  row
    text Card
    field CVV=123
    button Pay
  row
    field PIN=4711
    button Check",
        );
        for node in 0..nodes.len() {
            let shown = control(&nodes, node, ControlId(1));
            let all = format!("{} {}", shown.name, shown.row.unwrap_or_default());
            assert!(!all.contains("123") && !all.contains("4711"), "{all}");
            let all = everything(&nodes, 0, node);
            assert!(!all.contains("123") && !all.contains("4711"), "{all}");
        }
    }
}
