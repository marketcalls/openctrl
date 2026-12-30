//! What a command would apply to: the files, messages or rows that are selected in the list with the focus.

use super::kind::is;
use super::read::{Limits, Roots, read};
use super::uia::{Element, Failed, Uia};
use crate::seen::selected::{name_in, names};
use openctrl_core::screen::Trouble;
use std::time::Instant;
use windows::Win32::UI::Accessibility::UIA_ControlTypePropertyId;

/// Of one row, such as a message with a preview.
const MOST_NODES: usize = 200;
pub const WAY_UP: usize = 30;

/// Their names. An empty one stands for something that is selected but does not say what it is, or for all that are too many.
/// `like` is how to read a row, whatever is first in it.
pub fn selected(
    uia: &Uia,
    focus: &Element,
    like: &Roots,
    until: Instant,
) -> Result<Vec<String>, Trouble> {
    let mut next = Some(focus.clone());
    for _ in 0..WAY_UP {
        let Some(element) = next else { break };
        if Instant::now() >= until {
            return Err(Trouble::NoAnswer);
        }
        if is_list(&element) {
            let (rows, all_known) = match uia.selected(&element) {
                Ok(rows) => (rows, true),
                // Nothing can be selected in it.
                Err(Failed::Unknown) => (Vec::new(), true),
                Err(Failed::Other(_) | Failed::SwitchedOff) => (Vec::new(), false),
                Err(failed) => return Err(failed.into()),
            };
            if !rows.is_empty() || !all_known {
                return Ok(names(&rows, all_known, |row| name(uia, row, like, until)));
            }
        }
        next = uia.above(&element)?;
    }
    Ok(Vec::new())
}

pub fn is_list(element: &Element) -> bool {
    let kind = element.number(UIA_ControlTypePropertyId).unwrap_or(0);
    matches!(kind, is::LIST | is::TREE | is::TABLE | is::DATA_GRID)
}

/// Of one row. Empty if it does not say.
pub fn name(uia: &Uia, row: &Element, like: &Roots, until: Instant) -> String {
    let limits = Limits {
        until,
        most: MOST_NODES,
        all: true,
        by_row: false,
    };
    let read = uia.known(row).and_then(|row| {
        let roots = Roots {
            first: &row,
            menus: &[],
            focus: None,
            ..*like
        };
        read(uia, &roots, &limits)
    });
    let read = read.ok().filter(|it| it.complete);
    read.map_or(String::new(), |it| name_in(&it.nodes))
}
