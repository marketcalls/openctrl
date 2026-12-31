//! Sets a switch, a choice or a number.

use super::super::desk::Desk;
use super::super::find::{Found, switched_off};
use super::super::uia::{Element, Failed, decimal};
use super::ways::{pattern, sent};
use super::{Done, SIGN, after_sending, wait_until};
use crate::seen::number::{is_between, number_in};
use openctrl_core::screen::{Role, Signal, Trouble};
use windows::Win32::UI::Accessibility::*;
use windows::core::BSTR;

const NOT_TAKEN: &str = "This control did not take the number.";

impl Desk {
    pub fn set_value(&mut self, found: &Found, wanted: &str, signal: &Signal) -> Done {
        let (element, control) = (found.element()?, found.control()?);
        if !control.enabled {
            return Err(switched_off());
        }
        match control.role {
            Role::TextField | Role::TextArea => match self.parts_of_date(found)? {
                Some(parts) => self.set_date(found, &parts, wanted, signal),
                None => self.set_text(found, wanted, signal),
            },
            Role::Slider => {
                let wanted = number_in(wanted)?;
                let now = || decimal(&element.now(UIA_RangeValueValuePropertyId).ok()?);
                let before = now();
                let set = set_number(element, wanted, || found.ready(signal))?;
                after_sending(set, found.window()?)?;
                match wait_until(SIGN, || is_taken(before, now(), wanted)) {
                    true => Ok(None),
                    false => Err(Trouble::Failed(NOT_TAKEN.into())),
                }
            }
            Role::CheckBox | Role::Switch | Role::RadioButton | Role::Tab => {
                let wanted = is_on(wanted)?;
                let now = match control.value.as_deref() {
                    Some("selected") => "on",
                    Some(value) => value,
                    None if matches!(control.role, Role::RadioButton | Role::Tab) => "off",
                    None => return Err(Trouble::Failed("It does not say how it is set.".into())),
                };
                if now == wanted {
                    return Ok(None);
                }
                if wanted == "off" && matches!(control.role, Role::RadioButton | Role::Tab) {
                    return Err(Trouble::Failed("Choose another one instead.".into()));
                }
                self.press(found, signal)
            }
            _ if found.in_sheet => Err(Trouble::Failed(
                "This cell has no value to set. Type into it instead, which replaces what is in it."
                    .into(),
            )),
            _ => Err(Trouble::Failed("This control has no value to set.".into())),
        }
    }
}

/// Some controls say that they took a number and stay as they are. Others take the nearest one that they have.
fn is_taken(before: Option<f64>, now: Option<f64>, wanted: f64) -> bool {
    match (before, now) {
        (Some(before), Some(now)) => now != before || (now - wanted).abs() < 0.001,
        // It does not say.
        _ => true,
    }
}

fn set_number(
    element: &Element,
    wanted: f64,
    ready: impl Fn() -> Result<(), Trouble>,
) -> Result<Result<(), Failed>, Trouble> {
    let range: Result<IUIAutomationRangeValuePattern, _> =
        pattern(element, UIA_RangeValuePatternId);
    let Ok(range) = range else {
        let value: IUIAutomationValuePattern = pattern(element, UIA_ValuePatternId)?;
        ready()?;
        // SAFETY: Windows copies the text.
        return Ok(sent(unsafe {
            value.SetValue(&BSTR::from(wanted.to_string()))
        }));
    };
    // SAFETY: only asks, and then sets a number that the control accepts.
    unsafe {
        let (least, most) = (range.CurrentMinimum(), range.CurrentMaximum());
        is_between(wanted, least.ok(), most.ok())?;
        ready()?;
        Ok(sent(range.SetValue(wanted)))
    }
}

fn is_on(wanted: &str) -> Result<&'static str, Trouble> {
    match wanted.trim().to_lowercase().as_str() {
        "on" | "true" | "yes" | "1" | "checked" | "selected" => Ok("on"),
        "off" | "false" | "no" | "0" | "unchecked" => Ok("off"),
        _ => Err(Trouble::Failed("This control is either on or off.".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_that_changes_nothing_was_not_taken() {
        assert!(!is_taken(Some(9.0), Some(9.0), 14.0));
        assert!(is_taken(Some(9.0), Some(14.0), 14.0));
        assert!(
            is_taken(Some(9.0), Some(15.0), 14.0),
            "the nearest one that it has"
        );
        assert!(
            is_taken(Some(14.0), Some(14.0), 14.0),
            "it was there already"
        );
        assert!(is_taken(None, None, 14.0));
    }

    #[test]
    fn a_switch_is_set_and_not_turned_over() {
        assert_eq!(is_on("On"), Ok("on"));
        assert_eq!(is_on("false"), Ok("off"));
        assert!(is_on("maybe").is_err());
    }
}
