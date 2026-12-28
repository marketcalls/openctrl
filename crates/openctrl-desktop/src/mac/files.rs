//! What the items in the file manager really are. It can hide the endings of files, so on the screen an app can look like a
//! document. Only what the item says about itself counts, and no file is touched.

use super::ax::{Element, Value};
use crate::seen::files::{Item, MAC, any_runs, runs, runs_at};
use std::collections::VecDeque;
use std::time::Instant;

pub const FILE_MANAGER: &str = "com.apple.finder";
/// Of one row, with all its columns.
const MOST_NODES: usize = 40;

/// Whether opening these items runs something. Nothing if one of them does not say what it is.
pub fn runs_something(items: &[Element], until: Instant) -> Option<bool> {
    let all: Vec<_> = items.iter().map(|it| item(it, until)).collect();
    any_runs(&all)
}

/// The first thing in it that says which file it is.
fn item(row: &Element, until: Instant) -> Option<bool> {
    let mut next = VecDeque::from([row.clone()]);
    for _ in 0..MOST_NODES {
        let element = next.pop_front().filter(|_| Instant::now() < until)?;
        let text = |name| element.get(name).ok().and_then(Value::text);
        if let Some(address) = text("AXURL") {
            return runs_at(&address);
        }
        // This one can be without its ending as well, so it only proves that something is a program.
        if let Some(name) = text("AXFilename") {
            return runs(Item::File, &name, MAC).filter(|it| *it);
        }
        next.extend(element.many("AXChildren"));
    }
    None
}
