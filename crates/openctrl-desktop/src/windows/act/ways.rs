//! How a control lets itself be pressed.

use super::super::uia::{Element, Failed};
use openctrl_core::screen::Role;
use windows::Win32::UI::Accessibility::*;
use windows::core::{Interface, Result as Answer};

/// The type has to be the one that belongs to the number.
pub fn pattern<T: Interface>(element: &Element, id: UIA_PATTERN_ID) -> Result<T, Failed> {
    element.pattern(id).map_err(|failed| match failed {
        // Whatever goes wrong with this question, nothing was done yet.
        Failed::Other(_) => Failed::Unknown,
        failed => failed,
    })
}

/// Does it, once everything has been asked that takes a moment.
type Press = Box<dyn Fn() -> Answer<()>>;
type Way = fn(&Element) -> Result<Press, Failed>;

/// How a control lets itself be pressed, the best way first. A way that it does not know does nothing.
pub fn ways(role: Role) -> &'static [Way] {
    match role {
        Role::Row => &[select, invoke],
        Role::RadioButton | Role::Tab => &[select, invoke],
        Role::CheckBox | Role::Switch => &[toggle, invoke],
        Role::PopUpButton => &[expand, invoke, toggle],
        _ => &[invoke, toggle, expand, select],
    }
}

pub fn invoke(element: &Element) -> Result<Press, Failed> {
    let pattern: IUIAutomationInvokePattern = pattern(element, UIA_InvokePatternId)?;
    // SAFETY: the element belongs to this thread.
    Ok(Box::new(move || unsafe { pattern.Invoke() }))
}

fn toggle(element: &Element) -> Result<Press, Failed> {
    let pattern: IUIAutomationTogglePattern = pattern(element, UIA_TogglePatternId)?;
    // SAFETY: as in `invoke`.
    Ok(Box::new(move || unsafe { pattern.Toggle() }))
}

pub fn select(element: &Element) -> Result<Press, Failed> {
    let pattern: IUIAutomationSelectionItemPattern = pattern(element, UIA_SelectionItemPatternId)?;
    // SAFETY: as in `invoke`.
    Ok(Box::new(move || unsafe { pattern.Select() }))
}

/// Opens it, or closes it if it is open.
pub fn expand(element: &Element) -> Result<Press, Failed> {
    let pattern: IUIAutomationExpandCollapsePattern =
        pattern(element, UIA_ExpandCollapsePatternId)?;
    // SAFETY: as in `invoke`.
    let state = unsafe { pattern.CurrentExpandCollapseState() };
    if state == Ok(ExpandCollapseState_LeafNode) {
        return Err(Failed::Unknown);
    }
    match state == Ok(ExpandCollapseState_Expanded) {
        // SAFETY: as in `invoke`.
        true => Ok(Box::new(move || unsafe { pattern.Collapse() })),
        // SAFETY: as in `invoke`.
        false => Ok(Box::new(move || unsafe { pattern.Expand() })),
    }
}

/// An app that says after the call that it does not know it may still have done something.
pub fn sent(result: Answer<()>) -> Result<(), Failed> {
    result.map_err(|error| match Failed::from(error) {
        Failed::Unknown => Failed::Other(0),
        failed => failed,
    })
}
