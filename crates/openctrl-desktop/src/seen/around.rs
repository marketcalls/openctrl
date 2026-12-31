//! What a control belongs to: the dialog, the form, the message. The safety rules read all of it.

use super::clock::{clock_in_pieces, is_the_same_but_for_clocks};
use super::reading::Reading;
use super::tree::{Node, above, is_in_sheet, is_secret, is_usable, takes_text, told_by};
use super::words::{self, Part};
use openctrl_core::screen::{Field, GOES_ON, ONLY_THE_BEGINNING, Role, before};
use std::time::Duration;

/// The dialog, form or message around a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Around {
    pub root: usize,
    /// The app itself says that this is a dialog or a form. Otherwise it only looks like one.
    pub certain: bool,
}

/// Nothing if the control stands for itself, such as a button in the toolbar of a player.
pub fn around(nodes: &[Node], index: usize) -> Option<Around> {
    let nearest = |part| {
        let mut from_here = std::iter::once(index).chain(above(nodes, index));
        from_here.find(|&it| nodes[it].part == part)
    };
    // The question of a dialog often stands outside of the form with its buttons.
    if let Some(root) = nearest(Part::Dialog).or_else(|| nearest(Part::Form)) {
        return Some(Around {
            root,
            certain: true,
        });
    }
    let scope = page(nodes, index).unwrap_or(0);
    let mut fields = (scope..nodes[scope].end).filter(|&it| is_filled_in(nodes, it, scope));
    let first = fields.next()?;
    let mut fields = std::iter::once(first).chain(fields);
    let root = fields.find_map(|field| {
        if nodes[field].role == Role::TextArea {
            return Some(scope);
        }
        let has_button = |it: &usize| {
            nodes[*it..nodes[*it].end]
                .iter()
                .any(|it| it.role == Role::Button)
        };
        let form = above(nodes, field).find(has_button)?;
        (form >= scope && (form..nodes[form].end).contains(&index)).then_some(form)
    })?;
    Some(Around {
        root,
        certain: false,
    })
}

/// The page it is on, if it is on one.
fn page(nodes: &[Node], index: usize) -> Option<usize> {
    above(nodes, index).find(|&it| nodes[it].part == Part::Page)
}

/// Whether a person fills this in for the window or page `scope`. Not the address field of a browser, and not a search.
fn is_filled_in(nodes: &[Node], index: usize, scope: usize) -> bool {
    let node = &nodes[index];
    let mut between = above(nodes, index).take_while(|&it| it != scope);
    takes_text(node.role)
        && node.part != Part::Search
        && !between.any(|it| matches!(nodes[it].part, Part::Toolbar | Part::Page))
}

/// One text in the surroundings, and what it belongs to. The numbers are positions in the list of nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    /// The list and the row in it, the outermost ones.
    pub row: Option<(usize, usize)>,
    pub field: Option<usize>,
    /// Only something to read, and nothing to use.
    pub plain: bool,
}

/// All texts, names and contents in it, but nothing of a field for something secret except its name.
pub fn said(nodes: &[Node], root: usize) -> Vec<Said> {
    let all = said_at(nodes, root, false).into_iter();
    all.map(|(_, it)| it).collect()
}

/// The same with the position of each one. For whoever reads it, also what a button says that is a whole row, such as the last message
/// of a chat. It belongs to another chat than the one that something is judged in.
fn said_at(nodes: &[Node], root: usize, is_read: bool) -> Vec<(usize, Said)> {
    // The text inside a button is its name, which stands there already.
    let is_told = |index| told_by(nodes, index).any(|it| it >= root);
    let mut all = Vec::new();
    let mut secret_until = 0;
    for index in root..nodes[root].end {
        let node = &nodes[index];
        if index < secret_until {
            continue;
        }
        if is_secret(node) {
            secret_until = node.end;
        }
        let is_field = takes_text(node.role);
        // The text on such a button is its value, and a text of a kind that openctrl does not know may be anything.
        let shows_value = is_field || matches!(node.role, Role::PopUpButton | Role::Other);
        let is_row = is_read && matches!(node.role, Role::Button | Role::Text);
        let says_more = is_row && node.value.as_deref().is_some_and(|it| it != "selected");
        let value = node
            .value
            .as_deref()
            .filter(|it| (shows_value || says_more) && *it != node.name);
        let value = value.filter(|_| !is_secret(node));
        let name = (!is_told(index)).then_some(node.name.as_str());
        let texts = name.into_iter().chain(value).map(str::trim);
        let said = texts.filter(|it| !it.is_empty()).map(|text| Said {
            text: text.into(),
            row: row(nodes, index, root),
            field: is_field.then_some(index),
            plain: matches!(
                node.role,
                Role::Text | Role::Heading | Role::Image | Role::Row | Role::Cell
            ),
        });
        all.extend(said.map(|it| (index, it)));
    }
    all
}

/// A text of an app, or its first letters.
pub fn beginning(text: &str, most: usize) -> String {
    match text.chars().nth(most) {
        Some(_) => format!("{}\n{ONLY_THE_BEGINNING}", before(text, most)),
        None => text.into(),
    }
}

/// For whoever reads all of it, or as much of it as fits. The last line says if something is missing. A table that does not fit
/// begins with its first line, which can name the columns, and goes on with the first row in view.
pub fn passage<E>(read: &Reading<E>, most: usize) -> String {
    const ABOVE: &str = "(Rows are left out here. They are above the ones in view.)";
    let nodes = &read.nodes;
    let lines = reading_at(nodes, 0);
    let joined = |lines: &[(usize, String)]| {
        let lines: Vec<_> = lines.iter().map(|it| it.1.as_str()).collect();
        lines.join("\n")
    };
    let all = joined(&lines);
    let fits = all.chars().nth(most).is_none();
    if fits && read.complete {
        return all;
    }
    let is_row = |it: usize| nodes[it].part == Part::Row || nodes[it].role == Role::Row;
    let mut hidden = (0..nodes.len()).filter(|&it| nodes[it].out_of_view && is_row(it));
    let Some(table) = hidden.find_map(|it| nodes[it].parent) else {
        return match fits && !read.cut {
            true => format!("{all}\n{GOES_ON}"),
            false => format!("{}\n{ONLY_THE_BEGINNING}", before(&all, most)),
        };
    };
    let row = |at: usize| {
        let mut around = std::iter::once(at).chain(above(nodes, at));
        around.find(|&it| nodes[it].parent == Some(table) && is_row(it))
    };
    let (rows, others): (Vec<_>, Vec<_>) = lines.into_iter().partition(|it| row(it.0).is_some());
    let node = |line: usize| row(rows[line].0).map(|it| &nodes[it]);
    let in_view = |line: &usize| node(*line).is_some_and(|it| !it.out_of_view);
    let start = (0..rows.len()).find(in_view).unwrap_or(0);
    let mut parts = Vec::new();
    if !others.is_empty() {
        parts.push(before(&joined(&others), most / 10).to_owned());
    }
    let order = |line: usize| node(line).map_or(0, |it| it.order);
    if start > 1 || start == 1 && order(1) > order(0) + 1 {
        parts.push(ABOVE.into());
    }
    let first = (start > 0).then_some(0);
    let mut length: usize = parts.iter().map(|it| it.chars().count() + 1).sum();
    let mut is_all = read.complete;
    for line in first.into_iter().chain(start..rows.len()) {
        let text = &rows[line].1;
        length += text.chars().count() + 1;
        if length > most {
            is_all = false;
            break;
        }
        parts.push(text.clone());
    }
    parts.extend((!is_all).then(|| GOES_ON.into()));
    parts.join("\n")
}

/// For whoever reads all of it. A line of a table comes with its columns, also the empty ones, and a line of a sheet with the cells
/// that hold something.
#[cfg(test)]
pub fn reading(nodes: &[Node], root: usize) -> Vec<String> {
    let lines = reading_at(nodes, root).into_iter();
    lines.map(|it| it.1).collect()
}

/// The same with the position of what each line is about.
fn reading_at(nodes: &[Node], root: usize) -> Vec<(usize, String)> {
    let mut all = Vec::new();
    let mut told_until = 0;
    for (index, said) in said_at(nodes, root, true) {
        if index < told_until {
            continue;
        }
        let row = std::iter::once(index).chain(above(nodes, index));
        let mut row = row.take_while(|&it| it >= root);
        match row.find_map(|it| Some((it, line(nodes, it)?))) {
            Some((row, line)) => {
                told_until = nodes[row].end;
                all.extend(Some((row, line)).filter(|it| !it.1.is_empty()));
            }
            None => all.push((index, said.text)),
        }
    }
    all
}

/// Nothing if this is no line of a table.
fn line(nodes: &[Node], row: usize) -> Option<String> {
    const BETWEEN: &str = " | ";
    if nodes[row].role != Role::Row {
        return None;
    }
    // Otherwise a page could make up a column.
    let plain = |text: &str| text.replace('|', "/").trim().to_owned();
    let inside = row + 1..nodes[row].end;
    let in_sheet: Vec<_> = inside
        .clone()
        .filter(|&it| is_in_sheet(nodes, it))
        .collect();
    if !in_sheet.is_empty() {
        let filled = in_sheet.into_iter().filter_map(|it| {
            let value = plain(nodes[it].value.as_deref()?);
            (!value.is_empty()).then(|| format!("{}: {value}", nodes[it].name.trim()))
        });
        return Some(filled.collect::<Vec<_>>().join(BETWEEN));
    }
    let is_cell = |it: &usize| {
        nodes[*it].parent == Some(row) && matches!(nodes[*it].role, Role::Cell | Role::Row)
    };
    let cells: Vec<_> = inside.filter(is_cell).collect();
    let holds_rows = cells.iter().any(|it| nodes[*it].role == Role::Row);
    if holds_rows && !stand_beside_each_other(nodes, row, &cells) {
        return None;
    }
    let text = |cell: &usize| plain(&words(nodes, *cell).join(" "));
    (cells.len() > 1).then(|| cells.iter().map(text).collect::<Vec<_>>().join(BETWEEN))
}

/// On Windows, an open folder of a tree is a row as well, and the folders in it are rows below each other. Without their places, a
/// name of its own tells it.
fn stand_beside_each_other(nodes: &[Node], row: usize, cells: &[usize]) -> bool {
    let place = |it: &usize| Some(nodes[*it].place).filter(|it| it.width > 0.0 && it.height > 0.0);
    let places: Option<Vec<_>> = cells.iter().map(place).collect();
    match places {
        Some(places) => places.windows(2).all(|two| {
            let (first, second) = (two[0], two[1]);
            second.y < first.y + first.height / 2.0
        }),
        None => nodes[row].named_by_content || nodes[row].name.trim().is_empty(),
    }
}

pub fn words(nodes: &[Node], root: usize) -> Vec<String> {
    said(nodes, root).into_iter().map(|it| it.text).collect()
}

fn row(nodes: &[Node], index: usize, root: usize) -> Option<(usize, usize)> {
    let from_here = std::iter::once(index).chain(above(nodes, index));
    let rows = from_here.take_while(|&it| it > root);
    let row = rows.filter(|&it| nodes[it].part == Part::Row).last()?;
    Some((nodes[row].parent?, row))
}

/// What can be filled in there, and what is in it. The content of a field for something secret stays empty.
pub fn fields(nodes: &[Node], root: usize) -> Vec<Field> {
    let all = (root..nodes[root].end).filter(|&it| takes_text(nodes[it].role));
    let field = |index: usize| {
        let node = &nodes[index];
        Field {
            name: node.name.trim().into(),
            content: if is_secret(node) {
                String::new()
            } else {
                content(nodes, index)
            },
        }
    };
    all.map(field).collect()
}

/// The names of the boxes and switches there that are off.
pub fn unticked(nodes: &[Node], root: usize) -> Vec<String> {
    boxes(nodes, root, "off")
}

/// The names of those that are on.
pub fn ticked(nodes: &[Node], root: usize) -> Vec<String> {
    boxes(nodes, root, "on")
}

fn boxes(nodes: &[Node], root: usize, state: &str) -> Vec<String> {
    let is_it = |it: &&Node| {
        matches!(it.role, Role::CheckBox | Role::Switch) && it.value.as_deref() == Some(state)
    };
    let all = nodes[root..nodes[root].end].iter().filter(is_it);
    let names = all.map(|it| it.name.trim().to_owned());
    names.filter(|it| !it.is_empty()).collect()
}

/// The names of the choices there that are on.
pub fn chosen(nodes: &[Node], root: usize) -> Vec<String> {
    let is_on = |it: &&Node| it.role == Role::RadioButton && it.value.as_deref() == Some("on");
    let on = nodes[root..nodes[root].end].iter().filter(is_on);
    let names = on.map(|it| it.name.trim().to_owned());
    names.filter(|it| !it.is_empty()).collect()
}

/// With the names of what stands in the field beside the text, such as the people who get a message.
fn content(nodes: &[Node], index: usize) -> String {
    let text = nodes[index].value.as_deref().unwrap_or_default();
    let inside = index + 1..nodes[index].end;
    let inside = nodes[inside]
        .iter()
        .filter(|it| matches!(it.role, Role::Button | Role::PopUpButton | Role::Link));
    let mut parts: Vec<&str> = inside.map(|it| it.name.trim()).collect();
    if parts.is_empty() || !words::stands_for_more(text) {
        return text.into();
    }
    let typed = text.split([words::STAND_IN, ',', ';']).map(str::trim);
    parts.extend(typed);
    parts.retain(|it| !it.is_empty());
    parts.join(", ")
}

/// Whether the only change is that a chat has gone on: new lines below the others and above the message, and perhaps the oldest
/// ones have left the list. The message itself, whoever gets it and everything else is as it was. `passed` is for clocks.
pub fn is_the_same_chat(before: &[Said], now: &[Said], passed: Duration) -> bool {
    let (Some(before), Some(now)) = (Chat::new(before), Chat::new(now)) else {
        return false;
    };
    let last = before.middle.iter().rposition(|it| it.row.is_some());
    let last = last.or_else(|| before.middle.iter().rposition(|it| it.plain));
    let Some(last) = last else { return false };
    if before.middle.iter().any(is_about_who_gets_it) {
        return false;
    }
    let (lines, after) = before.middle.split_at(last + 1);
    let mut rows: Vec<_> = lines.iter().filter_map(|it| it.row).collect();
    let list = rows.last().map(|it| it.0);
    rows.retain(|it| Some(it.0) == list);
    rows.dedup();
    let only_lines_are_new = |gone: &[(usize, usize)]| {
        let is_left = |it: &&Said| it.row.is_none_or(|row| !gone.contains(&row));
        let left: Vec<_> = lines.iter().filter(is_left).collect();
        let Some(new) = now.middle.len().checked_sub(left.len() + after.len()) else {
            return false;
        };
        let (old, rest) = now.middle.split_at(left.len());
        let (new, rest) = rest.split_at(new);
        // Another list could be the one with what is attached.
        let list_now = old.iter().rev().find_map(|it| it.row).map(|it| it.0);
        let is_line = |it: &Said| match list_now {
            None => list.is_none() && it.plain,
            list => it.row.map(|it| it.0) == list,
        };
        is_the_same(left.iter().copied(), old, passed)
            && is_the_same(after, rest, passed)
            && new.iter().all(is_line)
    };
    // One old line has to be left, or it is another chat.
    let mut gone = 0..rows.len().max(1);
    is_the_same(before.top, now.top, passed)
        && is_the_same(before.message, now.message, passed)
        && gone.any(|gone| only_lines_are_new(&rows[..gone]))
}

/// Then what follows are people, and one more of them is more than a new line.
fn is_about_who_gets_it(said: &Said) -> bool {
    let label = said.text.trim_end_matches([':', ' ']).to_lowercase();
    said.row.is_none() && matches!(label.as_str(), "to" | "cc" | "bcc" | "recipients")
}

/// Whether nothing has changed in all these texts but clocks, by as much time as has passed. A clock is something to read, and
/// not what a person fills in, chooses or presses. In a list the time belongs to what the row is about.
pub fn is_the_same<'a>(
    before: impl IntoIterator<Item = &'a Said>,
    now: &'a [Said],
    passed: Duration,
) -> bool {
    let before = with_whole_clocks(&before.into_iter().collect::<Vec<_>>());
    let now = with_whole_clocks(&now.iter().collect::<Vec<_>>());
    let is_same = |(before, now): (&(String, bool), &(String, bool))| {
        before.0 == now.0
            || before.1 && now.1 && is_the_same_but_for_clocks(&before.0, &now.0, passed)
    };
    before.len() == now.len() && before.iter().zip(&now).all(is_same)
}

/// The texts, with the pieces of a clock as one, and whether each may be a clock.
fn with_whole_clocks(said: &[&Said]) -> Vec<(String, bool)> {
    let may_be_clock = |it: &&&Said| it.plain && it.row.is_none() && it.field.is_none();
    let mut all = Vec::new();
    let mut rest = said;
    while let Some(first) = rest.first() {
        let texts = rest.iter().take_while(may_be_clock);
        let texts: Vec<_> = texts.map(|it| it.text.as_str()).collect();
        let whole = clock_in_pieces(&texts).map(|(text, count)| ((text, true), count));
        let single = || ((first.text.clone(), !texts.is_empty()), 1);
        let (text, count) = whole.unwrap_or_else(single);
        all.push(text);
        rest = &rest[count..];
    }
    all
}

/// What stands around a message, from the top down.
struct Chat<'a> {
    /// Up to the last field before the message. In a mail this is where it says who gets it.
    top: &'a [Said],
    /// In a chat, what was said so far.
    middle: &'a [Said],
    /// The field for the message, and everything behind it, such as an attachment.
    message: &'a [Said],
}

impl Chat<'_> {
    fn new(said: &[Said]) -> Option<Chat<'_>> {
        let field = said.iter().rev().find_map(|it| it.field);
        let start = said
            .iter()
            .position(|it| it.field == field && field.is_some())?;
        let (before, message) = said.split_at(start);
        let top = before.iter().rposition(|it| it.field.is_some());
        let (top, middle) = before.split_at(top.map_or(0, |it| it + 1));
        Some(Chat {
            top,
            middle,
            message,
        })
    }
}

/// The button that Return presses if this control has the focus. `default` is the one that the window names for that. On
/// Windows a button with the focus wins over it, and on the Mac it does not.
pub fn pressed_by_return(
    nodes: &[Node],
    index: usize,
    default: Option<usize>,
    focus_wins: bool,
) -> Option<usize> {
    let role = nodes[index].role;
    let itself = matches!(role, Role::Button | Role::Link).then_some(index);
    if role == Role::TextArea {
        return None;
    }
    if page(nodes, index).is_none() {
        return if focus_wins {
            itself.or(default)
        } else {
            default.or(itself)
        };
    }
    if itself.is_some() || !takes_text(role) {
        return itself;
    }
    let form = around(nodes, index)?.root;
    let mut buttons = (form..nodes[form].end).filter(|&it| nodes[it].role == Role::Button);
    let only = buttons.next();
    only.filter(|_| buttons.next().is_none())
}

/// The button that Space presses if this control has the focus.
pub fn pressed_by_space(nodes: &[Node], index: usize) -> Option<usize> {
    let role = nodes[index].role;
    (is_usable(role) && !takes_text(role)).then_some(index)
}

/// The language that an app or a page says it is in, if its texts do not say otherwise. Only the part before the first dash. If
/// it says nothing, as every page in one widely used browser, only English is recognized.
pub fn language<'a>(said: &str, texts: impl Iterator<Item = &'a str> + Clone) -> Option<String> {
    let said = said.split(['-', '_']).next().unwrap_or_default();
    let mut said = said.trim().to_lowercase();
    if said.is_empty() && reads_as_english(texts.clone()) {
        said = "en".into();
    }
    // By whole names, because a few titles that somebody wrote are longer than all the buttons of the site.
    let names = texts.filter(|text| text.contains(char::is_alphabetic));
    let is_other = |text: &&str| {
        let letters = text.chars().filter(|c| c.is_alphabetic());
        let (latin, others): (Vec<char>, _) = letters.partition(char::is_ascii);
        others.len() * 5 > latin.len() + others.len()
    };
    let (others, latin): (Vec<_>, Vec<_>) = names.partition(is_other);
    // Only English is judged by its words, so only a wrong "English" could do harm.
    let is_wrong = said == "en" && others.len() > latin.len();
    (!said.is_empty() && !is_wrong).then_some(said)
}

/// By the small words that every longer text needs. On nine English pages they were at least 4 % of all words, and on thirteen in
/// other languages at most 0.2 % (measured on 2026-12-29).
fn reads_as_english<'a>(texts: impl Iterator<Item = &'a str>) -> bool {
    const ENGLISH: [&str; 18] = [
        "the", "and", "with", "your", "you", "this", "that", "from", "our", "how", "what", "which",
        "their", "they", "these", "about", "been", "when",
    ];
    // Such as in German, French, Spanish, Italian, Portuguese, Dutch, Swedish, Danish, Polish, Turkish, Indonesian and Hindi.
    const OTHERS: [&str; 74] = [
        "der", "die", "das", "und", "ist", "nicht", "ein", "eine", "mit", "den", "von", "zu",
        "auf", "le", "la", "les", "des", "du", "et", "est", "une", "pour", "dans", "avec", "el",
        "los", "las", "del", "que", "una", "por", "con", "para", "il", "di", "che", "per", "non",
        "sono", "gli", "della", "os", "da", "em", "uma", "het", "een", "van", "niet", "voor",
        "met", "och", "att", "det", "som", "og", "ikke", "til", "yang", "dan", "untuk", "nie",
        "jest", "na", "bir", "ve", "hai", "ka", "ki", "ke", "mein", "aur", "se", "ko",
    ];
    let (mut all, mut english, mut others) = (0, 0, 0);
    let mut kinds = 0_u32;
    let words = texts.flat_map(|text| text.split(|c: char| !c.is_alphabetic()));
    for word in words.filter(|word| !word.is_empty()) {
        all += 1;
        if let Some(kind) = ENGLISH
            .iter()
            .position(|other| word.eq_ignore_ascii_case(other))
        {
            english += 1;
            kinds |= 1 << kind;
        } else if OTHERS.iter().any(|other| word.eq_ignore_ascii_case(other)) {
            others += 1;
        }
    }
    kinds.count_ones() >= 3 && english >= 4 && english * 40 >= all && others * 3 <= english
}

#[cfg(test)]
mod tests {
    use super::super::tree::name_by_content;
    use super::super::tree::tests::tree;
    use super::*;
    use openctrl_core::screen::Place;

    fn at(nodes: &[Node], name: &str) -> usize {
        nodes.iter().position(|node| node.name == name).unwrap()
    }

    fn words_around(drawing: &str, name: &str) -> Vec<String> {
        let nodes = tree(drawing);
        around(&nodes, at(&nodes, name)).map_or(Vec::new(), |it| words(&nodes, it.root))
    }

    #[test]
    fn a_dialog_tells_everything_that_is_in_it() {
        let window = "
group
  text Budget.pdf
  dialog alert
    text Delete 3 files?
    text This cannot be undone.
    group
      button Cancel
      button OK
        text OK";
        assert_eq!(
            words_around(window, "OK"),
            [
                "alert",
                "Delete 3 files?",
                "This cannot be undone.",
                "Cancel",
                "OK"
            ]
        );
        assert_eq!(words_around(window, "Budget.pdf"), Vec::<String>::new());
    }

    /// Whoever hears nothing tells the sum of the first rows as the total.
    #[test]
    fn a_text_that_is_not_read_to_its_end_says_so() {
        let read = |drawing: &str, complete, cut, hidden: &[usize]| {
            let mut nodes = named(drawing);
            for (at, node) in nodes.iter_mut().enumerate() {
                node.out_of_view = hidden.contains(&at);
            }
            let elements = vec![0; nodes.len()];
            Reading {
                nodes,
                elements,
                complete,
                changed: false,
                cut,
                late: false,
            }
        };
        let page = "page Story\n  text First part\n  text Second part\n  text 4711 0815";
        let all = "Story\nFirst part\nSecond part\n4711 0815";
        assert_eq!(passage(&read(page, true, false, &[]), 100), all);
        // Scrolling brings nothing new, because this was read from its beginning. No half number is left.
        let short = passage(&read(page, true, false, &[]), 32);
        assert_eq!(short, "Story\nFirst part\nSecond part\n\u{2026}\u{2026}");
        let late = passage(&read(page, false, true, &[]), 100);
        assert_eq!(late, format!("{all}\n\u{2026}\u{2026}"));
        // Something did not answer, so another try can help.
        let missing = passage(&read(page, false, false, &[]), 100);
        assert_eq!(missing, format!("{all}\n\u{2026}"));

        let table = "group Costs\n  row Name\n  row One\n  row Two\n  row Six\n  text 6";
        let whole = "Costs\nName\nOne\nTwo\nSix\n6";
        let gap = "(Rows are left out here. They are above the ones in view.)";
        for (hidden, complete, most, wanted) in [
            (&[1, 2, 4][..], true, 1000, whole.to_owned()),
            (
                &[2, 3, 4],
                false,
                1000,
                "Costs\n6\nName\nOne\nTwo\nSix\n\u{2026}".to_owned(),
            ),
            (
                &[1, 2, 4],
                false,
                1000,
                format!("Costs\n6\n{gap}\nName\nTwo\nSix\n\u{2026}"),
            ),
            (
                &[1, 2, 4],
                false,
                78,
                format!("Costs\n6\n{gap}\nName\nTwo\n\u{2026}"),
            ),
        ] {
            let text = passage(&read(table, complete, !complete, hidden), most);
            assert_eq!(text, wanted, "{hidden:?} {most}");
        }
    }

    /// Without that, the AI would have to scroll through all of it, or it puts a number into the wrong column.
    #[test]
    #[expect(clippy::too_many_lines, reason = "a list of cases")]
    fn a_table_is_read_with_its_columns() {
        let read = |drawing: &str| reading(&named(drawing), 0);
        let sheet = "
group Sheet 1
  row
    cell B2=1200
    cell C2
    cell D2=80
  row
    cell B3
    cell C3=May | June
  row
    cell B4
    cell C4";
        assert_eq!(
            read(sheet),
            ["Sheet 1", "B2: 1200 | D2: 80", "C3: May / June"]
        );
        let page = "
page People
  head Guests
  row
    cell
      text Name
    cell
      text Phone
    cell
      text City
  row
    cell
      text Maria Lopez
    cell
    cell
      text New | York
  row
    cell
      text Only one
  text Two of them";
        assert_eq!(
            read(page),
            [
                "People",
                "Guests",
                "Name | Phone | City",
                "Maria Lopez |  | New / York",
                "Only one",
                "Two of them"
            ]
        );
        // On Windows, the cells of a page can be rows in a row.
        let rows = page.replace("    cell", "    row");
        let without_places = |drawing: &str| {
            let mut nodes = named(drawing);
            nodes.iter_mut().for_each(|it| it.place = Place::default());
            nodes
        };
        assert_eq!(
            reading(&without_places(&rows), 0)[2..4],
            ["Name | Phone | City", "Maria Lopez |  | New / York"]
        );
        // An open folder of a tree is a row as well, and it holds the rows of its folders.
        let folders = "
group
  row Projects
    row 2025
      row Offers
      row Letters
    row 2026
  row Archive
    row Old
  row Photos";
        let each = [
            "Projects", "2025", "Offers", "Letters", "2026", "Archive", "Old", "Photos",
        ];
        assert_eq!(read(folders), each);
        assert_eq!(reading(&without_places(folders), 0), each);
        // Where the places are known, they say it better than the names.
        let table = "
group
  row Maria Lopez
    row Maria Lopez
    row Lima
  row Projects
    row 2025
    row 2026";
        let mut nodes = without_places(table);
        let mut put = |name: &str, x: f32, y: f32| {
            let is_one = |it: &&mut Node| it.name == name && it.place.width == 0.0;
            let node = nodes.iter_mut().rev().find(is_one).unwrap();
            node.place = Place {
                x,
                y,
                width: 90.0,
                height: 20.0,
            };
        };
        put("Maria Lopez", 0.0, 0.0);
        put("Lima", 100.0, 0.0);
        put("2025", 10.0, 40.0);
        // Many lists let their rows overlap a little.
        put("2026", 10.0, 59.0);
        assert_eq!(
            reading(&nodes, 0),
            ["Maria Lopez | Lima", "Projects", "2025", "2026"]
        );
        // What the rules compare stays as it is.
        let nodes = named(page);
        assert!(words(&nodes, 0).contains(&"Maria Lopez New | York".to_owned()));
        // A button in a row of a table is still told.
        let row = "
group
  row
    cell
      text Budget.pdf
    cell
      button Delete";
        assert_eq!(read(row), ["Budget.pdf | Delete"]);
        // Whoever reads one cell does not get its neighbors.
        let nodes = named(page);
        let is_maria = |it: &Node| it.role == Role::Cell && it.name.contains("Maria");
        let maria = nodes.iter().position(is_maria).unwrap();
        assert_eq!(reading(&nodes, maria), ["Maria Lopez"]);
        // An entry of a list has no columns.
        let mail = "
group
  row
    cell
      text Sam Miller
      text Lunch | Friday?";
        assert_eq!(read(mail), ["Sam Miller Lunch | Friday?"]);
        let mut sheet = named(sheet);
        for it in sheet.iter_mut().filter(|it| it.name == "C2") {
            it.value = Some(" ".into());
        }
        assert_eq!(reading(&sheet, 0)[1], "B2: 1200 | D2: 80");
    }

    fn named(drawing: &str) -> Vec<Node> {
        let mut nodes = tree(drawing);
        name_by_content(&mut nodes);
        nodes
    }

    #[test]
    fn a_dialog_in_a_row_keeps_its_words() {
        let nodes = tree("list\n  row\n    dialog\n      text Delete Alice?\n      button OK");
        assert_eq!(words(&nodes, 2), ["Delete Alice?", "OK"]);
    }

    #[test]
    fn a_message_window_tells_who_gets_it_and_what_is_in_it() {
        let window = "
group
  bar
    button Send
  field To=Sam, Alex
  field Subject=Friday
  area Message=See you\\nthere
  text budget.pdf";
        assert_eq!(
            words_around(window, "Send"),
            [
                "Send",
                "To",
                "Sam, Alex",
                "Subject",
                "Friday",
                "Message",
                "See you\\nthere",
                "budget.pdf"
            ]
        );
    }

    #[test]
    fn a_password_is_never_among_the_words() {
        let mut nodes = tree("dialog\n  secret Password\n  button Sign in");
        nodes[1].value = Some("open sesame".into());
        assert_eq!(words(&nodes, 0), ["Password", "Sign in"]);
    }

    #[test]
    fn a_plain_form_is_the_smallest_group_with_a_field_and_a_button() {
        let window = "
page
  group
    link Home
  group
    field Your name=Sam
    button Join";
        assert_eq!(words_around(window, "Join"), ["Your name", "Sam", "Join"]);
        assert_eq!(words_around(window, "Home"), Vec::<String>::new());
    }

    #[test]
    fn the_search_field_and_the_address_field_make_no_form() {
        let window = "
group
  bar
    field Address=example.com
    button Reload
  search Search
  button Play";
        assert_eq!(words_around(window, "Play"), Vec::<String>::new());
        assert_eq!(words_around(window, "Reload"), Vec::<String>::new());
    }

    #[test]
    fn a_form_on_a_page_does_not_reach_the_buttons_of_the_browser() {
        let window = "
group
  bar
    button Reload
  page
    area Comment=Nice
    button Post";
        assert_eq!(words_around(window, "Reload"), Vec::<String>::new());
        assert_eq!(words_around(window, "Post"), ["Comment", "Nice", "Post"]);
    }

    #[test]
    fn a_form_that_the_page_names_is_certain() {
        let nodes = tree("page\n  form\n    button Pay\n  button Other");
        let pay = around(&nodes, at(&nodes, "Pay"));
        assert_eq!(
            pay,
            Some(Around {
                root: 1,
                certain: true
            })
        );
        assert_eq!(around(&nodes, at(&nodes, "Other")), None);
    }

    #[test]
    fn a_form_in_a_dialog_does_not_hide_the_question_above_it() {
        let window = "
page
  dialog
    head Delete your account?
    form
      button OK";
        let nodes = tree(window);
        let ok = around(&nodes, at(&nodes, "OK")).unwrap();
        assert!(ok.certain);
        assert_eq!(words(&nodes, ok.root), ["Delete your account?", "OK"]);
    }

    #[test]
    fn a_choice_on_a_button_is_a_text_too() {
        let nodes = tree("dialog\n  popup Share with=Everyone\n  popup =Red\n  button Share");
        assert_eq!(words(&nodes, 0), ["Share with", "Everyone", "Red", "Share"]);
    }

    #[test]
    fn the_fields_say_who_gets_a_message_and_what_is_in_it() {
        let nodes = tree(
            "
group
  field To=\u{fffc}, \u{fffc} al
    button Sam
    button Kim
  field Subject
  area Message=  See you\\nat 5
  secret Password=open sesame
  field CVV=123
  button Send",
        );
        let fields: Vec<_> = fields(&nodes, 0)
            .into_iter()
            .map(|it| (it.name, it.content))
            .collect();
        let field = |name: &str, content: &str| (name.to_string(), content.to_string());
        assert_eq!(
            fields,
            [
                field("To", "Sam, Kim, al"),
                field("Subject", ""),
                field("Message", "  See you\\nat 5"),
                field("Password", ""),
                field("CVV", "")
            ]
        );
        assert!(!words(&nodes, 0).contains(&"123".into()));
    }

    fn goes_on(before: &str, now: &str) -> bool {
        is_the_same_chat(
            &said(&tree(before), 0),
            &said(&tree(now), 0),
            Duration::ZERO,
        )
    }

    /// Who it is with, the lines, and the message with a button before and after it.
    fn chat(with: &str, lines: &[&str], message: &str, attached: &str) -> String {
        let rows: String = lines
            .iter()
            .map(|it| format!("\n    row\n      text {it}"))
            .collect();
        format!(
            "group\n  head {with}\n  list{rows}\n  button Emoji\n  area Message={message}{attached}\n  button Send"
        )
    }

    #[test]
    fn a_chat_may_go_on_while_a_person_thinks_about_a_message() {
        let before = chat("Sam", &["Hi", "Lunch?", "Where?"], "At 5", "");
        let longer = chat("Sam", &["Hi", "Lunch?", "Where?", "Hello?"], "At 5", "");
        assert!(goes_on(&before, &before) && goes_on(&before, &longer));
        // The list shows only so many lines.
        let moved = chat("Sam", &["Where?", "Hello?", "Anyone?"], "At 5", "");
        assert!(goes_on(&before, &moved));
    }

    #[test]
    fn a_chat_that_is_not_the_same_any_more_does_not_count_as_going_on() {
        let lines = ["Hi", "Lunch?", "Where?"];
        let before = chat("Sam", &lines, "At 5", "");
        for (what, now) in [
            ("somebody else", chat("Kim", &lines, "At 5", "")),
            (
                "one more person",
                chat("Sam\n  text Kim", &lines, "At 5", ""),
            ),
            ("another message", chat("Sam", &lines, "At 6", "")),
            (
                "something attached",
                chat("Sam", &lines, "At 5", "\n  text budget.pdf"),
            ),
            ("something attached above", {
                let line = "\n  button Emoji";
                before.replace(line, &format!("\n  text budget.pdf{line}"))
            }),
            ("something attached in a list of its own", {
                let line = "\n  button Emoji";
                before.replace(
                    line,
                    &format!("\n  list\n    row\n      text budget.pdf{line}"),
                )
            }),
            (
                "a line from the middle gone",
                chat("Sam", &["Hi", "Where?"], "At 5", ""),
            ),
            (
                "another line",
                chat("Sam", &["Hi", "Dinner?", "Where?"], "At 5", ""),
            ),
            (
                "no old line left",
                chat("Sam", &["Hello", "again"], "At 5", ""),
            ),
        ] {
            assert!(!goes_on(&before, &now), "{what}");
        }
    }

    #[test]
    fn a_mail_to_one_more_person_is_not_a_chat_that_goes_on() {
        let mail = |people: &str| {
            format!(
                "group\n  list{people}\n  field To\n  field Subject=Hi\n  area Text=At 5\n  button Send"
            )
        };
        let sam = "\n    row\n      text Sam";
        let kim = "\n    row\n      text Kim";
        assert!(!goes_on(&mail(sam), &mail(&format!("{sam}{kim}"))));
        // The same without a field to add them in.
        let mail = |people: &str| format!("group\n  list To{people}\n  area Text=At 5");
        assert!(!goes_on(&mail(sam), &mail(&format!("{sam}{kim}"))));
        let mail = |people: &str| format!("group\n  text To:\n  text {people}\n  area Text=At 5");
        assert!(!goes_on(&mail("Sam"), &mail("Sam\n  text Kim")));
        // The same with nothing but texts.
        let mail = |people: &str| format!("group\n  text {people}\n  field To\n  area Text=At 5");
        assert!(!goes_on(&mail("Sam"), &mail("Sam\n  text Kim")));
    }

    #[test]
    fn a_chat_without_a_list_may_go_on_too() {
        let chat =
            |lines: &str| format!("group\n  head Sam{lines}\n  area Message=At 5\n  button Send");
        let before = chat("\n  text Hi\n  text Lunch?");
        assert!(goes_on(
            &before,
            &chat("\n  text Hi\n  text Lunch?\n  text Where?")
        ));
        assert!(!goes_on(&before, &chat("\n  text Lunch?\n  text Where?")));
        assert!(!goes_on(
            &before,
            &chat("\n  text Kim\n  text Hi\n  text Lunch?")
        ));
    }

    #[test]
    fn return_presses_the_default_button_but_not_from_a_text_with_several_lines() {
        let nodes = tree("dialog\n  field Name\n  area Notes\n  button Cancel\n  button Save");
        let (save, cancel) = (Some(at(&nodes, "Save")), Some(at(&nodes, "Cancel")));
        let pressed =
            |name, focus_wins| pressed_by_return(&nodes, at(&nodes, name), save, focus_wins);
        for focus_wins in [false, true] {
            assert_eq!(pressed("Name", focus_wins), save);
            // There it starts a new line.
            assert_eq!(pressed("Notes", focus_wins), None);
        }
        // On the Mac the default button wins, also over the one with the focus. On Windows it does not.
        assert_eq!(pressed("Cancel", false), save);
        assert_eq!(pressed("Cancel", true), cancel);
    }

    #[test]
    fn return_on_a_page_presses_what_has_the_focus_or_sends_the_form() {
        for focus_wins in [false, true] {
            let pressed =
                |nodes: &[Node], name| pressed_by_return(nodes, at(nodes, name), None, focus_wins);
            let nodes =
                tree("page\n  link Terms\n  form\n    field Card number\n    button Pay now");
            let (terms, pay) = (at(&nodes, "Terms"), at(&nodes, "Pay now"));
            assert_eq!(pressed(&nodes, "Terms"), Some(terms));
            assert_eq!(pressed(&nodes, "Card number"), Some(pay));
            // With two buttons nobody can say which one it is.
            let nodes = tree("page\n  form\n    field Card\n    button Pay\n    button Back");
            assert_eq!(pressed(&nodes, "Card"), None);
        }
    }

    #[test]
    fn space_presses_a_button_and_writes_in_a_field() {
        let nodes = tree("group\n  button Pay\n  field Name");
        assert_eq!(pressed_by_space(&nodes, 1), Some(1));
        assert_eq!(pressed_by_space(&nodes, 2), None);
        assert_eq!(pressed_by_space(&nodes, 0), None);
    }

    /// A widely used browser on the Mac says nothing about the language of any page.
    #[test]
    fn a_page_that_does_not_say_its_language_is_known_by_its_small_words() {
        let page = |texts: &[&str]| language("", texts.iter().copied());
        let menu = ["Home", "Garden", "Recipes", "About", "Contact", "Sign in"];
        let english = [
            "How to grow tomatoes on your balcony",
            "What you need from the shop, and when",
            "This recipe is from our kitchen, with the first beans of the year",
        ];
        assert_eq!(page(&[&menu[..], &english].concat()), Some("en".into()));
        // The names alone could stand on a page in any language.
        assert_eq!(page(&menu), None);
        assert_eq!(page(&["The end"]), None);
        for other in [
            "Wie man Tomaten auf dem Balkon zieht und was man dafür braucht, mit den ersten Bohnen des Jahres",
            "Hoe je tomaten op het balkon kweekt en wat je van de winkel nodig hebt, met de eerste bonen van het jaar",
            "Comment faire pousser des tomates sur le balcon et ce que vous devez acheter dans le magasin avec les haricots",
            "Cómo cultivar tomates en el balcón y lo que necesitas de la tienda con las primeras judías del año",
            "Balcony mein tamatar kaise ugaye aur dukaan se kya lana hai, ghar ka khana ke saath",
            "பால்கனியில் தக்காளி வளர்ப்பது எப்படி",
        ] {
            // One English notice is on many pages, such as the one about cookies.
            let mixed = [&menu[..], &[other; 8], &english[..1]].concat();
            assert_eq!(page(&mixed), None, "{other}");
        }
    }

    /// Its own word counts more, unless the letters are none of that language.
    #[test]
    fn a_page_that_says_another_language_is_believed() {
        let texts = ["What you see is the menu that you know from our shop, and with your name"];
        assert_eq!(language("de-DE", texts.into_iter()), Some("de".into()));
    }

    #[test]
    fn a_language_counts_only_if_the_texts_agree() {
        let english = ["Delete 3 files?", "Cancel"];
        assert_eq!(language("en-GB", english.into_iter()), Some("en".into()));
        assert_eq!(language("de", ["Löschen"].into_iter()), Some("de".into()));
        assert_eq!(language("en", ["Удалить", "Отмена"].into_iter()), None);
        assert_eq!(language("", english.into_iter()), None);
        assert_eq!(language("en", std::iter::empty()), Some("en".into()));
    }

    /// Titles come from whoever wrote them, and the buttons from the site.
    #[test]
    fn a_page_in_english_stays_one_with_titles_in_other_letters() {
        let title = "\u{b95}\u{ba3}\u{bcd}\u{ba3}\u{bbe}\u{ba9} \u{b95}\u{ba3}\u{bcd}\u{ba3}\u{bc7} \u{bae}\u{bc1}\u{bb4}\u{bc1}";
        let site = ["Home", "Subscriptions", "Library", "Share"];
        let with = |titles: usize| {
            let titles = std::iter::repeat_n(title, titles);
            language("en", site.into_iter().chain(titles).chain(["12:04", ""]))
        };
        assert_eq!(with(1), Some("en".into()));
        assert_eq!(with(4), Some("en".into()));
        // Most of it is not English, whatever the page says.
        assert_eq!(with(5), None);
        assert_eq!(with(40), None);
    }

    #[test]
    fn a_code_for_one_time_is_not_among_the_words_in_any_way() {
        let nodes = tree(
            "
dialog
  list
    row
      field PIN=4711
  area One-time code=123456
    text 123456
    group
      text 123456 or so
  button Send",
        );
        let all = words(&nodes, 0);
        assert!(
            all.iter()
                .all(|it| !it.contains("4711") && !it.contains("123456")),
            "{all:?}"
        );
        assert!(all.contains(&"PIN".into()) && all.contains(&"One-time code".into()));
        let all: String = fields(&nodes, 0).into_iter().map(|it| it.content).collect();
        assert_eq!(all, "");
    }
}
