//! How a control lets itself be pressed.

use super::super::files::FILE_MANAGER;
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

/// Whether pressing an entry of a list is what a double click does. So it is with files, in folders and in every window for choosing
/// one, and in classic lists. There a single click only selects. `lists` are the classes of what is around the entry. If nobody
/// knows them, it is only selected, because that opens nothing.
pub fn opens_by_press(app: &str, class: &str, lists: &[String]) -> bool {
    // Some toolkits write their own name around it.
    let is_classic = |it: &String| {
        let class = it.to_lowercase();
        class.contains("syslistview32") || class.contains("systreeview32")
    };
    app == FILE_MANAGER || class == "UIItem" || lists.is_empty() || lists.iter().any(is_classic)
}

/// How a control lets itself be pressed, the best way first. A way that it does not know does nothing.
///
/// Many apps only mark an entry of a list that gets selected, and open it when it is pressed.
pub fn ways(role: Role, opens_by_press: bool) -> &'static [Way] {
    match role {
        Role::Row if opens_by_press => &[select, invoke],
        Role::Row => &[invoke, select],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_pressed_unless_that_would_open_a_file() {
        let around = |classes: &[&str]| {
            classes
                .iter()
                .map(|it| (*it).to_owned())
                .collect::<Vec<_>>()
        };
        let files = |app, class, classes: &[&str]| opens_by_press(app, class, &around(classes));
        assert!(files("explorer.exe", "UIItem", &["UIItemsView"]));
        assert!(files("explorer.exe", "", &["SysListView32"]), "the desktop");
        assert!(
            files("letters.exe", "UIItem", &["UIItemsView"]),
            "a window for choosing a file"
        );
        assert!(files("archive.exe", "", &["", "SysListView32"]));
        let named_by_a_toolkit = "WindowsForms10.SysListView32.app.0.207d98c_r8_ad1";
        assert!(files("archive.exe", "", &[named_by_a_toolkit]));
        assert!(files("archive.exe", "", &[]), "nobody knows what it is in");
        assert!(!files("chat.exe", "", &["", "Chat list"]));
        assert!(!files("music.exe", "ListViewItem", &["ListView"]));
    }
}
