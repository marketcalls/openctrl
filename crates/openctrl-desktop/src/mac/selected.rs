//! What a command would apply to: the files, messages or rows that are selected in the list with the focus.

use super::ax::{Element, Failed, Value};
use super::read::{Limits, read};
use crate::seen::selected::{name_in, names};
use openctrl_core::screen::Trouble;
use std::time::Instant;

/// Of one row, such as a message with a preview.
const MOST_NODES: usize = 200;
const WAY_UP: usize = 30;

/// Their names. An empty one stands for something that is selected but does not say what it is, or for all that are too many.
pub fn selected(focus: &Element, until: Instant) -> Result<Vec<String>, Trouble> {
    let (rows, all_known) = selected_rows(focus)?;
    Ok(names(&rows, all_known, |it| name(it, until)))
}

/// The rows themselves, and whether the list told all of them.
pub fn selected_rows(focus: &Element) -> Result<(Vec<Element>, bool), Trouble> {
    let mut next = Some(focus.clone());
    for _ in 0..WAY_UP {
        let Some(element) = next else { break };
        let role = element.ask("AXRole")?.and_then(Value::text);
        if is_list(role.as_deref().unwrap_or_default()) {
            let (rows, all_known) = rows(&element)?;
            if !rows.is_empty() || !all_known {
                return Ok((rows, all_known));
            }
        }
        next = element.ask("AXParent")?.and_then(Value::one);
    }
    Ok((Vec::new(), true))
}

/// The list that this is a part of, and the part of it that a click there selects, such as the row around a name. Nothing if it is
/// in no list.
pub fn in_list(element: &Element) -> Result<Option<(Element, Element)>, Failed> {
    let mut item = element.clone();
    for _ in 0..WAY_UP {
        let Some(above) = item.ask("AXParent")?.and_then(Value::one) else {
            break;
        };
        let role = above.ask("AXRole")?.and_then(Value::text);
        if is_list(role.as_deref().unwrap_or_default()) {
            return Ok(Some((above, item)));
        }
        item = above;
    }
    Ok(None)
}

/// What is selected in this list. A list of icons can be inside another one, and either of them can know it.
pub fn selected_in(list: &Element) -> Result<Vec<Element>, Trouble> {
    let mut next = Some(list.clone());
    for _ in 0..WAY_UP {
        let Some(list) = next else { break };
        let role = list.ask("AXRole")?.and_then(Value::text);
        if !is_list(role.as_deref().unwrap_or_default()) {
            break;
        }
        match rows(&list)? {
            (_, false) => return Err(Trouble::NoAnswer),
            (rows, true) if !rows.is_empty() => return Ok(rows),
            _ => next = list.ask("AXParent")?.and_then(Value::one),
        }
    }
    Ok(Vec::new())
}

fn is_list(role: &str) -> bool {
    matches!(
        role,
        "AXList" | "AXTable" | "AXOutline" | "AXGrid" | "AXBrowser"
    )
}

/// What the list says is selected, and whether it answered everything.
fn rows(list: &Element) -> Result<(Vec<Element>, bool), Failed> {
    let mut all_known = true;
    for name in ["AXSelectedRows", "AXSelectedChildren", "AXSelectedCells"] {
        match list.sure_many(name) {
            Ok(rows) if rows.is_empty() => {}
            Ok(rows) => return Ok((rows, true)),
            Err(failed @ (Failed::NoAnswer | Failed::Gone | Failed::NotPermitted)) => {
                return Err(failed);
            }
            Err(_) => all_known = false,
        }
    }
    Ok((Vec::new(), all_known))
}

fn name(row: &Element, until: Instant) -> String {
    let limits = Limits {
        until,
        most: MOST_NODES,
        all: true,
        by_row: false,
    };
    let read = read(row, None, &limits).ok().filter(|it| it.complete);
    read.map_or(String::new(), |it| name_in(&it.nodes))
}
