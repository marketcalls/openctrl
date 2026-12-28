//! What a command would apply to: the files, messages or rows that are selected in the list with the focus.

use super::ax::{Element, Failed, Value};
use super::kind::tidy;
use super::read::{Limits, read};
use super::tree::{Node, content_of_row};
use openctrl_core::screen::{Role, Trouble};
use std::time::Instant;

const MOST: usize = 100;
const LONGEST_NAME: usize = 200;
/// Of one row, such as a message with a preview.
const MOST_NODES: usize = 200;
const WAY_UP: usize = 30;

/// Their names. An empty one stands for something that is selected but does not say what it is, or for all that are too many.
pub fn selected(focus: &Element, until: Instant) -> Result<Vec<String>, Trouble> {
    let mut next = Some(focus.clone());
    for _ in 0..WAY_UP {
        let Some(element) = next else { break };
        let role = element.ask("AXRole")?.and_then(Value::text);
        if is_list(role.as_deref().unwrap_or_default()) {
            let (rows, all_known) = rows(&element)?;
            if !rows.is_empty() || !all_known {
                return Ok(names(&rows, all_known, until));
            }
        }
        next = element.ask("AXParent")?.and_then(Value::one);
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

fn names(rows: &[Element], all_known: bool, until: Instant) -> Vec<String> {
    let fits = if rows.len() > MOST {
        MOST - 1
    } else {
        rows.len()
    };
    let mut names: Vec<_> = rows[..fits].iter().map(|it| name(it, until)).collect();
    if fits < rows.len() || !all_known {
        names.push(String::new());
    }
    names
}

fn name(row: &Element, until: Instant) -> String {
    let limits = Limits {
        until,
        most: MOST_NODES,
        all: true,
    };
    let read = read(row, None, &limits).ok().filter(|it| it.complete);
    read.map_or(String::new(), |it| name_in(&it.nodes))
}

/// The name of a file stands in a field, because it can be changed there. Everything else is called like all of its text.
fn name_in(nodes: &[Node]) -> String {
    let fields = nodes.iter().filter(|it| it.role == Role::TextField);
    let filled = fields.filter_map(|it| Some((it.name.as_str(), it.value.as_deref()?)));
    let mut filled = filled.filter(|(_, content)| !content.trim().is_empty());
    let name = match filled.clone().find(|(name, _)| name.is_empty()) {
        Some((_, content)) => content.into(),
        None => {
            let row = content_of_row(nodes);
            let mut parts: Vec<&str> = filled.by_ref().map(|it| it.1).collect();
            parts.retain(|it| !row.contains(it));
            parts.push(&row);
            parts.join(" ")
        }
    };
    tidy(&name, LONGEST_NAME)
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    #[test]
    fn a_file_is_called_like_the_text_in_its_field_and_a_message_like_all_of_its_text() {
        let name = |drawing: &str| name_in(&tree(drawing));
        let file = "row\n  cell\n    field =letter.txt\n  cell\n    text Today";
        assert_eq!(name(file), "letter.txt");
        assert_eq!(
            name("row\n  text Today\n  field Name=photo.png"),
            "photo.png Today"
        );
        assert_eq!(name("row\n  field Name=photo.png"), "photo.png");
        assert_eq!(name("row\n  text Sam\n  text Lunch?"), "Sam Lunch?");
        assert_eq!(name("group\n  text Sam"), "Sam");
        assert_eq!(name("text Sam"), "Sam");
        assert_eq!(name("row\n  field =\n  group"), "");
    }
}
