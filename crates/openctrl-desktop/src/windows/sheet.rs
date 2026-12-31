//! The cells of a spreadsheet app. On Windows they lie in the sheet directly, without a row around each line, and look like the
//! rows of a list themselves.

use super::kind::Part;
use super::reading::Reading;
use super::tree::{Node, above, is_in_sheet, place_in_sheet};
use openctrl_core::screen::Role;
use std::collections::{BTreeMap, HashMap, HashSet};

/// By their positions in the list of nodes.
#[derive(Debug, PartialEq, Eq)]
pub struct Sheet {
    pub table: usize,
    pub cells: Vec<usize>,
    /// The letters above the columns and the numbers beside the lines.
    pub headings: Vec<usize>,
}

/// In any other list a letter is a command, and "Q3" alone can be the name of a file. So this has to be certain: only a table that
/// has "B2" beside "C2" is a sheet. A website can name its rows as it likes, so there it never is one.
pub fn sheets(nodes: &[Node]) -> Vec<Sheet> {
    let mut tables: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        let table = node.parent.filter(|it| nodes[*it].role == Role::Table);
        if let Some(table) = table.filter(|_| node.part == Part::Row) {
            tables.entry(table).or_default().push(index);
        }
    }
    let sheet = |(table, rows): (usize, Vec<usize>)| {
        let place = |it: &usize| place_in_sheet(&nodes[*it].name);
        let is_on_page = above(nodes, table).any(|it| nodes[it].part == Part::Page);
        let mut columns = HashMap::new();
        let mut places = rows.iter().filter_map(place);
        let is_sheet =
            places.any(|(column, line)| *columns.entry(line).or_insert(column) != column);
        let named = |is: fn(&str) -> bool| {
            let all = rows.iter().copied().filter(|it| is(&nodes[*it].name));
            all.collect()
        };
        (is_sheet && !is_on_page).then(|| Sheet {
            table,
            cells: named(|it| place_in_sheet(it).is_some()),
            headings: named(is_heading),
        })
    };
    tables.into_iter().filter_map(sheet).collect()
}

/// "C" or "12".
fn is_heading(name: &str) -> bool {
    let all = |is: fn(&char) -> bool| name.trim().chars().all(|it| is(&it));
    !name.trim().is_empty() && (all(char::is_ascii_uppercase) || all(char::is_ascii_digit))
}

/// For whoever reads all of it: with a row around each line, as other tables have them. The headings are left out, because the names
/// of the cells say the same.
pub fn in_lines<E>(read: Reading<E>) -> Reading<()> {
    let mut nodes = read.nodes;
    let line = |index: usize| {
        let node = &nodes[index];
        let table = node.parent.filter(|it| nodes[*it].role == Role::Table)?;
        let line = place_in_sheet(&node.name).filter(|_| is_in_sheet(&nodes, index))?;
        Some((index, table, line.1.parse::<usize>().ok()?))
    };
    let cells: Vec<_> = (0..nodes.len()).filter_map(line).collect();
    let mut rows: HashMap<(usize, usize), usize> = HashMap::new();
    for &(cell, table, line) in &cells {
        let row = *rows.entry((table, line)).or_insert_with(|| {
            nodes.push(Node {
                parent: Some(table),
                order: line,
                role: Role::Row,
                part: Part::Row,
                out_of_view: true,
                ..Node::default()
            });
            nodes.len() - 1
        });
        nodes[cell].parent = Some(row);
        nodes[row].out_of_view &= nodes[cell].out_of_view;
    }
    let tables: HashSet<usize> = cells.iter().map(|it| it.1).collect();
    for node in &mut nodes {
        // Counted anew, because everything has another place now.
        node.end = 0;
        // The cells are in their rows by now.
        if node.role == Role::Cell && node.parent.is_some_and(|it| tables.contains(&it)) {
            node.name.clear();
        }
    }
    let elements = vec![(); nodes.len()];
    Reading {
        complete: read.complete,
        changed: read.changed,
        cut: read.cut,
        late: read.late,
        ..Reading::new(nodes, elements)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two spaces more on the left mean inside the line above.
    fn nodes(drawing: &str) -> Vec<Node> {
        let mut nodes: Vec<Node> = Vec::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for (index, line) in drawing.lines().enumerate() {
            let depth = line.len() - line.trim_start().len();
            open.retain(|it| it.0 < depth);
            let (kind, name) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
            let (role, part) = match kind {
                "table" => (Role::Table, Part::Plain),
                "list" => (Role::List, Part::Plain),
                "page" => (Role::Group, Part::Page),
                "field" => (Role::TextField, Part::Plain),
                "head" => (Role::Cell, Part::Plain),
                _ => (Role::Row, Part::Row),
            };
            nodes.push(Node {
                parent: open.last().map(|it| it.1),
                role,
                part,
                name: name.into(),
                ..Node::default()
            });
            open.push((depth, index));
        }
        nodes
    }

    const SHEET: &str = "\
table Grid
  row A
  row B
  row 1
  row A1
  row B1
  row 2
  row A2
    field Edit Cell
  row B2";

    #[test]
    fn the_cells_of_a_sheet_are_told_from_its_headings() {
        let wanted = Sheet {
            table: 0,
            cells: vec![4, 5, 7, 9],
            headings: vec![1, 2, 3, 6],
        };
        assert_eq!(sheets(&nodes(SHEET)), [wanted]);
    }

    /// The headings come first, so that a line begins at another place than its cells had before. Only Windows has such sheets, and
    /// this file is tested on every system.
    #[cfg(target_os = "windows")]
    #[test]
    fn a_sheet_is_read_line_by_line_with_what_is_in_its_cells() {
        use super::super::around::passage;
        let mut all = nodes(
            "\
table Grid
  head Select All
  row A
  row B
  row C
  row D
  row 1
  row A1
  row B1
  row 2
  row A2
  row B2
  row 10
  row A10
  row B10",
        );
        let [sheet] = &sheets(&all)[..] else {
            panic!("one sheet")
        };
        for &it in sheet.cells.iter().chain(&sheet.headings) {
            (all[it].role, all[it].part) = (Role::Cell, Part::Plain);
        }
        let values = [
            ("A1", "Name"),
            ("B1", "Price"),
            ("B2", "12.5"),
            ("B10", "Total"),
        ];
        for (index, node) in all.iter_mut().enumerate() {
            node.order = index;
            let value = values.iter().find(|it| it.0 == node.name);
            node.value = value.map(|it| it.1.into());
        }
        let count = all.len();
        let read = in_lines(Reading::new(all, vec![(); count]));
        assert_eq!(
            passage(&read, 1000),
            "Grid\nA1: Name | B1: Price\nB2: 12.5\nB10: Total"
        );
    }

    /// Letters are commands in such a list, and a name must not make it a sheet.
    #[test]
    fn a_list_with_names_that_look_like_a_cell_stays_a_list() {
        for list in [
            "table Files\n  row Q3\n  row Q4",
            "table Files\n  row Q3\n  row Today",
            "table Files\n  row Q3",
            "list Files\n  row A1\n  row B1",
            "page\n  table Budget\n    row A1\n    row B1",
            "table Files\n  row Folder\n    row A1\n    row B1",
        ] {
            assert_eq!(sheets(&nodes(list)), [], "{list}");
        }
    }
}
