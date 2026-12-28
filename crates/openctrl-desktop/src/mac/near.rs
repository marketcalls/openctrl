//! Reads everything that stands around a control, also what is scrolled out of view.

use super::MOST_NODES;
use super::around::{self, Around, Said};
use super::kind::{Part, tidy};
use super::read::{Limits, Reading, read_steadily};
use openctrl_core::screen::{Field, Trouble};
use std::time::Duration;

/// For everything that belongs to one dialog or form.
const AROUND: Duration = Duration::from_secs(1);
const LONGEST_HINT: usize = 500;

/// The dialog, form or message around a control.
pub struct Near {
    pub said: Vec<Said>,
    pub fields: Vec<Field>,
    /// No text is missing, neither here nor in the rest of the window that can be seen.
    pub complete: bool,
    pub certain: bool,
}

/// `seen` is what can be seen of the window, and `is_dialog` whether all of it is one.
pub fn near(seen: &Reading, index: usize, is_dialog: bool) -> Result<Near, Trouble> {
    let nodes = &seen.nodes;
    let found = around::around(nodes, index);
    // A part of a dialog could leave out the question.
    let found = found.filter(|it| !is_dialog || nodes[it.root].part == Part::Dialog);
    let whole_window = Around {
        root: 0,
        certain: true,
    };
    let Some(Around { root, certain }) = found.or(is_dialog.then_some(whole_window)) else {
        return Ok(Near {
            said: Vec::new(),
            fields: Vec::new(),
            complete: seen.complete,
            certain: false,
        });
    };
    let limits = || Limits::new(AROUND, MOST_NODES, true);
    let whole = read_steadily(|| super::read::read(&seen.elements[root], None, &limits()))?;
    let (nodes_around, root) = match (whole.cut, seen.cut) {
        // Half of a question is not enough to judge the answer.
        (true, true) if certain => return Err(Trouble::NoAnswer),
        // Such as a very long page. What a person sees of it is there.
        (true, false) => (nodes, root),
        _ => (&whole.nodes, 0),
    };
    let mut said = around::said(nodes_around, root);
    let hint = tidy(&nodes[index].hint, LONGEST_HINT);
    if !hint.is_empty() && said.iter().all(|it| it.text != hint) {
        said.push(Said {
            text: hint,
            row: None,
            field: None,
            plain: false,
        });
    }
    Ok(Near {
        said,
        fields: around::fields(nodes_around, root),
        complete: seen.complete && whole.complete,
        certain,
    })
}
