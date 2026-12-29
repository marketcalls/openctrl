//! Windows that belong to the system and that the safety rules know by their title. Titles are in the language of Windows, and
//! the one of the settings does not say which page is open, so they get the title that the rules look for.

use super::files::FILE_MANAGER;
use super::habits::{Said, Step, older_way_down, way_down, way_to_page};
use super::names::DIALOG;
use super::read::Reading;
use super::system;
use super::tree::Node;
use super::uia::Element;
use openctrl_core::screen::Window;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId, UIA_NamePropertyId,
    UIA_PositionInSetPropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_SizeOfSetPropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::GetDlgItem;

/// Whether this is the window in which a person types what Windows should start. The numbers of its field and of its button to
/// search for a file come from the system itself and are the same in every language.
pub fn is_run(window: HWND, program: &str) -> bool {
    const FIELD: i32 = 12298;
    const BROWSE: i32 = 12288;
    let has = |number, class: &str| {
        // SAFETY: only looks it up. A number that is not there gives an error.
        let part = unsafe { GetDlgItem(Some(window), number) };
        part.is_ok_and(|it| system::class(it) == class)
    };
    program == "explorer.exe"
        && system::class(window) == DIALOG
        && has(FIELD, "ComboBox")
        && has(BROWSE, "Button")
}

pub fn is_settings(id: &str) -> bool {
    id.starts_with("windows.immersivecontrolpanel_cw5n1h2txyewy!") || id == "systemsettings.exe"
}

/// The title with everything that only a look inside tells.
pub fn title(window: &Window, read: &Reading) -> String {
    if window.app.id == FILE_MANAGER {
        let is_way = |it: &&Element| {
            it.text(UIA_AutomationIdPropertyId) == "1001"
                && it.text(UIA_ClassNamePropertyId) == "ToolbarWindow32"
        };
        let way = read.elements.iter().find(is_way);
        let way = way.and_then(|it| way_to_page(&it.text(UIA_NamePropertyId)));
        return way.unwrap_or_else(|| window.title.clone());
    }
    if !is_settings(&window.app.id) {
        return window.title.clone();
    }
    let steps = (0..read.nodes.len()).filter(|&it| {
        let bar = read.nodes[it].parent.map(|it| &read.elements[it]);
        let says = |element: &Element, what, text: &str| element.text(what).ends_with(text);
        bar.is_some_and(|it| says(it, UIA_AutomationIdPropertyId, "BreadcrumbBar"))
            && says(
                &read.elements[it],
                UIA_ClassNamePropertyId,
                "BreadcrumbBarItem",
            )
    });
    let step = |it: usize| {
        let element = &read.elements[it];
        Step {
            name: element.text(UIA_NamePropertyId),
            position: element.number(UIA_PositionInSetPropertyId).unwrap_or(0),
            of: element.number(UIA_SizeOfSetPropertyId).unwrap_or(0),
        }
    };
    let steps: Vec<_> = steps.map(step).collect();
    if !steps.is_empty() {
        return way_down(&window.title, &steps);
    }
    let said = |(node, element): (&Node, &Element)| Said {
        parent: node.parent,
        class: element.text(UIA_ClassNamePropertyId),
        id: element.text(UIA_AutomationIdPropertyId),
        name: element.text(UIA_NamePropertyId),
        chosen: element.flag(UIA_SelectionItemIsSelectedPropertyId) == Some(true),
    };
    let said: Vec<_> = read.nodes.iter().zip(&read.elements).map(said).collect();
    older_way_down(&window.title, &said)
}
