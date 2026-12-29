//! Adds one thing to what is selected in a list, such as a second file.

use super::super::desk::Desk;
use super::super::find::{Found, switched_off};
use super::super::selected::{WAY_UP, is_list};
use super::super::uia::{Element, Failed};
use super::{Done, SIGN, after_sending, pattern, sent, wait_until};
use crate::seen::more::{not_in_a_list, not_kept};
use openctrl_core::screen::{Signal, Trouble};
use windows::Win32::UI::Accessibility::{
    IUIAutomationSelectionItemPattern, IUIAutomationSelectionPattern, UIA_SelectionItemPatternId,
    UIA_SelectionPatternId,
};

type Item = IUIAutomationSelectionItemPattern;

impl Desk {
    pub fn add(&self, found: &Found, signal: &Signal) -> Done {
        let (element, control) = (found.element()?, found.control()?);
        if !control.enabled {
            return Err(switched_off());
        }
        let place = match control.role.can_be_selected() {
            true => self.in_list(element)?,
            false => None,
        };
        let (list, item) = place.ok_or_else(not_in_a_list)?;
        // SAFETY: the element belongs to this thread, here and below.
        let is_selected = || unsafe { item.CurrentIsSelected() }.is_ok_and(|it| it.as_bool());
        if is_selected() {
            return Ok(None);
        }
        let before = self.uia.selected(&list)?;
        let tell = |when: &str| {
            let now = self.uia.selected(&list).unwrap_or_default();
            let names: Vec<_> = now
                .iter()
                .map(|it| unsafe { it.raw.CurrentName() }.map(|it| it.to_string()))
                .collect();
            let same: Vec<_> = before.iter().map(|it| now.contains(it)).collect();
            let ids: Vec<_> = now.iter().map(|it| it.id().to_vec()).collect();
            println!(
                "  {when}: {names:?}, the ones before are still there {same:?}, this one {}, ids {ids:?}",
                is_selected()
            );
        };
        tell("before");
        let of_list: IUIAutomationSelectionPattern = pattern(&list, UIA_SelectionPatternId)?;
        let takes_several = unsafe { of_list.CurrentCanSelectMultiple() };
        if !before.is_empty() && takes_several.is_ok_and(|it| !it.as_bool()) {
            return Err(not_kept());
        }
        found.ready(signal)?;
        let added = unsafe { item.AddToSelection() };
        println!("  added {added:?}, several {:?}", unsafe {
            of_list.CurrentCanSelectMultiple()
        });
        after_sending(sent(added), found.window()?)?;
        for wait in [0u64, 50, 100, 200, 400, 800] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            tell(&format!("after {wait} more ms"));
        }
        let has_all = || {
            let now = self.uia.selected(&list).unwrap_or_default();
            is_selected() && before.iter().all(|it| now.contains(it))
        };
        match wait_until(SIGN, has_all) {
            true => Ok(None),
            false => Err(not_kept()),
        }
    }

    /// The list that this is a part of, and the part of it that can be selected, such as the row around a name.
    fn in_list(&self, element: &Element) -> Result<Option<(Element, Item)>, Trouble> {
        let mut next = Some(element.clone());
        let mut item: Option<Item> = None;
        for _ in 0..WAY_UP {
            let Some(element) = next else { break };
            match item.take() {
                Some(found) if is_list(&element) => return Ok(Some((element, found))),
                Some(found) => item = Some(found),
                None => {
                    item = match pattern(&element, UIA_SelectionItemPatternId) {
                        Err(Failed::Unknown) => None,
                        found => Some(found?),
                    }
                }
            }
            next = self.uia.above(&element)?;
        }
        Ok(None)
    }
}
