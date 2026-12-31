//! What was read of a window, and how much of it is missing.

use super::tree::{Node, in_reading_order, name_by_content};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// What was read, in reading order. `E` is how the system names a thing in a window.
pub struct Reading<E> {
    pub nodes: Vec<Node>,
    /// The same positions as in `nodes`.
    pub elements: Vec<E>,
    /// Everything that was asked for has been read. No text is missing.
    pub complete: bool,
    /// Something went away while it was read, so what came in its place may be missing. Another try can help.
    pub changed: bool,
    /// The app took too long, or there was too much of it. So a large part can be missing.
    pub cut: bool,
    /// The app took too long, so what is missing may still be there.
    pub late: bool,
}

impl<E> Reading<E> {
    /// From any order in which the parent comes before its children.
    pub fn new(nodes: Vec<Node>, elements: Vec<E>) -> Reading<E> {
        let (mut nodes, from) = in_reading_order(nodes);
        name_by_content(&mut nodes);
        let mut elements: Vec<_> = elements.into_iter().map(Some).collect();
        Reading {
            elements: from.iter().filter_map(|&it| elements[it].take()).collect(),
            nodes,
            complete: true,
            changed: false,
            cut: false,
            late: false,
        }
    }
}

/// For a text that somebody asked for, such as a table with all its rows.
pub const READ: Duration = Duration::from_secs(6);
pub const MOST_READ: usize = 30_000;
/// In letters. The AI gets it in parts, so that a report of 100 pages needs no scrolling.
pub const LONGEST_READ: usize = 400_000;

pub struct Limits {
    pub until: Instant,
    pub most: usize,
    /// Also what is scrolled out of view.
    pub all: bool,
    /// Of rows out of view, as many as there is time for, for whoever reads the text. Otherwise all or none of them, because
    /// another part each time would look like a window that changes.
    pub by_row: bool,
}

impl Limits {
    pub fn new(time: Duration, most: usize, all: bool) -> Limits {
        Limits {
            until: Instant::now() + time,
            most,
            all,
            by_row: false,
        }
    }
}

/// Rows out of view in the order in which they are read, because there may not be time for all: the first one, which can name the
/// columns, then those below the ones in view, and then those above. `place`: the list and the position in it.
pub fn below_first<T>(
    rows: VecDeque<T>,
    nodes: &[Node],
    place: impl Fn(&T) -> (Option<usize>, usize),
) -> Vec<T> {
    let mut in_view: HashMap<Option<usize>, usize> = HashMap::new();
    for node in nodes {
        let first = in_view.entry(node.parent).or_insert(node.order);
        *first = node.order.min(*first);
    }
    let when = |row: &T| {
        let (list, order) = place(row);
        let is_above = in_view.get(&list).is_some_and(|first| order < *first);
        if order == 0 {
            0
        } else {
            1 + u8::from(is_above)
        }
    };
    let mut rows = Vec::from(rows);
    rows.sort_by_key(when);
    rows
}

/// Once more if something went away in the meantime, because what came in its place may have been missed.
pub fn read_steadily<E, F>(
    mut read: impl FnMut() -> Result<Reading<E>, F>,
) -> Result<Reading<E>, F> {
    let first = read()?;
    if first.complete || !first.changed {
        return Ok(first);
    }
    read()
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    /// Of a table that is too long to read all of it, the rows below come first, because whoever scrolls down has had those above.
    #[test]
    fn rows_below_the_ones_in_view_are_read_first() {
        let mut nodes = tree("list\n  row 3\n  row 4\nlist\n  row 1");
        (nodes[1].order, nodes[2].order, nodes[4].order) = (3, 4, 1);
        let hidden = [(0, 0), (0, 1), (0, 2), (0, 5), (0, 6), (3, 0), (3, 2)];
        let rows = hidden.map(|(parent, order)| (Some(parent), order)).into();
        let sorted = below_first(rows, &nodes, |it| *it);
        let sorted: Vec<_> = sorted.into_iter().map(|it| (it.0.unwrap(), it.1)).collect();
        // The very first one can be the one that names the columns.
        let wanted = [(0, 0), (3, 0), (0, 5), (0, 6), (3, 2), (0, 1), (0, 2)];
        assert_eq!(sorted, wanted);
    }

    #[test]
    fn a_window_that_changed_while_it_was_read_is_read_once_more() {
        for (complete, changed, times) in [(true, false, 1), (false, false, 1), (false, true, 2)] {
            let mut tries = 0;
            let read = read_steadily(|| {
                tries += 1;
                Ok::<_, ()>(Reading {
                    complete,
                    changed,
                    ..Reading::new(tree("group"), vec![0])
                })
            });
            // Not for ever, because some windows never stand still.
            assert!(read.is_ok() && tries == times, "{complete} {changed}");
        }
    }
}
