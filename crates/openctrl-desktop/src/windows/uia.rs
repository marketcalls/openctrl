//! UI Automation: how Windows tells what is in the windows of other apps.
//!
//! Every question goes to the app itself, so each has an upper limit. All of it belongs to one thread.

use super::points::Area;
use openctrl_core::screen::Trouble;
use std::collections::HashMap;
use std::time::Duration;
use windows::Win32::Foundation::{
    E_ACCESSDENIED, E_NOTIMPL, HWND, POINT, RECT, RPC_E_DISCONNECTED,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::{
    VARIANT, VT_BOOL, VT_BSTR, VT_I4, VT_R8, VariantToInt32Array,
};
use windows::Win32::UI::Accessibility::*;
use windows::core::{Interface, Result as Answer};

/// How long one question to an app may take. A person would call an app that needs longer frozen.
pub const ANSWER: Duration = Duration::from_millis(250);

/// Said wherever Windows keeps openctrl out.
pub const ABOVE_US: &str =
    "This app runs as administrator, and Windows lets openctrl neither read it nor work in it.";

/// Why an app gave no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    Gone,
    NoAnswer,
    NotPermitted,
    SwitchedOff,
    /// It does not offer this.
    Unknown,
    /// With the number that Windows gives.
    Other(i32),
}

impl Failed {
    /// Whether it did answer: it has no such thing.
    pub fn is_nothing(self) -> bool {
        self == Failed::Unknown
    }
}

impl From<windows::core::Error> for Failed {
    fn from(error: windows::core::Error) -> Failed {
        const CALL_CANCELLED: i32 = 0x8001_0002_u32.cast_signed();
        const TOO_LATE: i32 = 0x8007_05b4_u32.cast_signed();
        const NO_SERVER: i32 = 0x8007_06ba_u32.cast_signed();
        let code = error.code();
        let is = |number: u32| code.0 == number.cast_signed();
        match code.0 {
            // Nothing came back and nothing went wrong: there is no such thing.
            0 => Failed::Unknown,
            CALL_CANCELLED | TOO_LATE => Failed::NoAnswer,
            NO_SERVER => Failed::Gone,
            _ if code == RPC_E_DISCONNECTED || is(UIA_E_ELEMENTNOTAVAILABLE) => Failed::Gone,
            _ if is(UIA_E_TIMEOUT) => Failed::NoAnswer,
            _ if is(UIA_E_ELEMENTNOTENABLED) => Failed::SwitchedOff,
            _ if is(UIA_E_NOTSUPPORTED) || is(UIA_E_INVALIDOPERATION) => Failed::Unknown,
            _ if code == E_NOTIMPL => Failed::Unknown,
            _ if code == E_ACCESSDENIED => Failed::NotPermitted,
            number => Failed::Other(number),
        }
    }
}

impl From<Failed> for Trouble {
    /// For questions. After something was sent, see `act::after_sending`.
    #[track_caller]
    fn from(failed: Failed) -> Trouble {
        println!(
            "ASK failed {failed:?} at {}",
            std::panic::Location::caller()
        );
        match failed {
            Failed::Gone => Trouble::Gone,
            Failed::NoAnswer => Trouble::NoAnswer,
            Failed::NotPermitted => Trouble::OutOfReach(ABOVE_US.into()),
            Failed::SwitchedOff => Trouble::Failed("This control is switched off.".into()),
            Failed::Unknown => Trouble::Failed("The control does not offer this.".into()),
            Failed::Other(number) => Trouble::Failed(format!("Windows answered {number:#x}.")),
        }
    }
}

/// Read with one question. The value is not among them, because it is not known yet whether this is a password field.
const FIRST: [UIA_PROPERTY_ID; 33] = [
    UIA_RuntimeIdPropertyId,
    UIA_ControlTypePropertyId,
    UIA_NamePropertyId,
    UIA_ClassNamePropertyId,
    UIA_AutomationIdPropertyId,
    UIA_BoundingRectanglePropertyId,
    UIA_IsEnabledPropertyId,
    UIA_IsOffscreenPropertyId,
    UIA_IsKeyboardFocusablePropertyId,
    UIA_IsPasswordPropertyId,
    UIA_HelpTextPropertyId,
    UIA_FullDescriptionPropertyId,
    UIA_AcceleratorKeyPropertyId,
    UIA_NativeWindowHandlePropertyId,
    UIA_AriaRolePropertyId,
    UIA_AriaPropertiesPropertyId,
    UIA_IsDialogPropertyId,
    UIA_LandmarkTypePropertyId,
    UIA_HeadingLevelPropertyId,
    UIA_ValueIsReadOnlyPropertyId,
    UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsTextPatternAvailablePropertyId,
    UIA_IsScrollPatternAvailablePropertyId,
    UIA_ScrollVerticallyScrollablePropertyId,
    UIA_ScrollVerticalScrollPercentPropertyId,
    UIA_ToggleToggleStatePropertyId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_SelectionItemIsSelectedPropertyId,
    UIA_RangeValueValuePropertyId,
    UIA_LegacyIAccessibleStatePropertyId,
    UIA_SizeOfSetPropertyId,
    UIA_PositionInSetPropertyId,
    UIA_IsVirtualizedItemPatternAvailablePropertyId,
];

/// The connection to UI Automation.
pub struct Uia {
    pub raw: IUIAutomation,
    everything: IUIAutomationCondition,
    walker: IUIAutomationTreeWalker,
    /// For one element alone.
    alone: IUIAutomationCacheRequest,
    /// For an element and what is directly in it, which saves half of the questions.
    with_children: IUIAutomationCacheRequest,
    /// For what has a value that is not empty, and for that value alone.
    filled: IUIAutomationCondition,
    value: IUIAutomationCacheRequest,
}

/// One thing in a window. Two are equal if they are the same thing for the app.
#[derive(Clone)]
pub struct Element {
    pub raw: IUIAutomationElement,
    id: Vec<i32>,
    /// It was read together with what is directly in it.
    knows_children: bool,
}

impl PartialEq for Element {
    fn eq(&self, other: &Element) -> bool {
        !self.id.is_empty() && self.id == other.id
    }
}

impl Uia {
    /// COM has to be ready on this thread.
    pub fn new() -> Answer<Uia> {
        // SAFETY: all calls go to an object of the system, which this thread keeps.
        unsafe {
            let raw: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            let limit = ANSWER.as_millis() as u32;
            raw.SetConnectionTimeout(limit)?;
            raw.SetTransactionTimeout(limit)?;
            // Otherwise pressing a button could bring another window to the front.
            raw.SetAutoSetFocus(false)?;
            let raw: IUIAutomation = raw.cast()?;
            let request = |properties: &[UIA_PROPERTY_ID], scope: TreeScope| {
                let request = raw.CreateCacheRequest()?;
                for &property in properties {
                    // Older versions of Windows 10 do not know the newest ones.
                    let _ = request.AddProperty(property);
                }
                request.SetTreeScope(scope)?;
                Ok::<_, windows::core::Error>(request)
            };
            let both = TreeScope(TreeScope_Element.0 | TreeScope_Children.0);
            let is = |property, value: VARIANT| raw.CreatePropertyCondition(property, &value);
            let empty = is(UIA_ValueValuePropertyId, "".into())?;
            let has_value = is(UIA_IsValuePatternAvailablePropertyId, true.into())?;
            Ok(Uia {
                everything: raw.CreateTrueCondition()?,
                walker: raw.ControlViewWalker()?,
                alone: request(&FIRST, TreeScope_Element)?,
                with_children: request(&FIRST, both)?,
                filled: raw.CreateAndCondition(&has_value, &raw.CreateNotCondition(&empty)?)?,
                value: request(
                    &[UIA_RuntimeIdPropertyId, UIA_ValueValuePropertyId],
                    TreeScope_Element,
                )?,
                raw,
            })
        }
    }

    pub fn window(&self, window: HWND) -> Result<Element, Failed> {
        // SAFETY: a window that is gone only gives an error.
        let raw = unsafe { self.raw.ElementFromHandleBuildCache(window, &self.alone) }?;
        Ok(Element::new(raw))
    }

    /// Where a key would arrive.
    pub fn focus(&self) -> Result<Element, Failed> {
        // SAFETY: only asks.
        let raw = unsafe { self.raw.GetFocusedElementBuildCache(&self.alone) }?;
        Ok(Element::new(raw))
    }

    pub fn at(&self, (x, y): (i32, i32)) -> Result<Element, Failed> {
        // SAFETY: only asks.
        let raw = unsafe {
            self.raw
                .ElementFromPointBuildCache(POINT { x, y }, &self.alone)
        }?;
        Ok(Element::new(raw))
    }

    pub fn parent(&self, element: &Element) -> Option<Element> {
        // SAFETY: only asks. The first one of all has no parent, which is an error here.
        let raw = unsafe {
            self.walker
                .GetParentElementBuildCache(&element.raw, &self.alone)
        };
        raw.ok().map(Element::new)
    }

    /// The same for when it matters that the answer is missing. Nothing for the first one of all.
    pub fn above(&self, element: &Element) -> Result<Option<Element>, Failed> {
        // SAFETY: only asks.
        let raw = unsafe {
            self.walker
                .GetParentElementBuildCache(&element.raw, &self.alone)
        };
        match raw {
            Ok(raw) => Ok(Some(Element::new(raw))),
            Err(error) if error.code().is_ok() => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// What is directly in it, each with what is directly in that.
    pub fn inside(&self, element: &Element) -> Result<Vec<Element>, Failed> {
        // SAFETY: only asks.
        let found = unsafe {
            element
                .raw
                .FindAllBuildCache(TreeScope_Children, &self.everything, &self.with_children)
        };
        match found {
            Ok(found) => Ok(list_of(&found, true)),
            // Empty for some apps.
            Err(error) if error.code().is_ok() => Ok(Vec::new()),
            Err(error) => Err(error.into()),
        }
    }

    /// What stands in the cells of this sheet, by their numbers, without the empty ones. All with one question, because a sheet has a
    /// thousand cells in view, and a question for each would take longer than a whole look may.
    pub fn in_cells(&self, sheet: &Element) -> Result<HashMap<Vec<i32>, String>, Failed> {
        // SAFETY: only asks.
        let found = unsafe {
            sheet
                .raw
                .FindAllBuildCache(TreeScope_Children, &self.filled, &self.value)
        };
        let found = match found {
            Ok(found) => list_of(&found, false),
            // Nothing is in any of them.
            Err(error) if error.code().is_ok() => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        let value = |it: Element| {
            let value = it.text(UIA_ValueValuePropertyId);
            (it.id, value)
        };
        Ok(found.into_iter().map(value).collect())
    }

    /// The first one in it, or the next one after it. For lists that are too long to be asked for as a whole.
    pub fn step(&self, element: &Element, into: bool) -> Result<Element, Failed> {
        // SAFETY: only asks.
        let raw = unsafe {
            match into {
                true => self
                    .walker
                    .GetFirstChildElementBuildCache(&element.raw, &self.alone),
                false => self
                    .walker
                    .GetNextSiblingElementBuildCache(&element.raw, &self.alone),
            }
        }?;
        Ok(Element::new(raw))
    }

    /// What a list says is selected in it. Nothing of them is read yet, so none of them equals anything until it is `known`.
    pub fn selected(&self, list: &Element) -> Result<Vec<Element>, Failed> {
        let pattern: IUIAutomationSelectionPattern = list.pattern(UIA_SelectionPatternId)?;
        // SAFETY: only asks.
        let found = match unsafe { pattern.GetCurrentSelection() } {
            Ok(found) => found,
            Err(error) if error.code().is_ok() => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        Ok(list_of(&found, false))
    }

    /// The same with everything that is read of an element at once.
    pub fn known(&self, element: &Element) -> Result<Element, Failed> {
        // SAFETY: only asks.
        let raw = unsafe { element.raw.BuildUpdatedCache(&self.alone) }?;
        Ok(Element::new(raw))
    }

    /// Whether `inner` is this one or somewhere inside it.
    pub fn is_inside(&self, inner: &Element, outer: &Element) -> bool {
        self.is_within(inner, outer, 12)
    }

    /// The same with the number of steps to try.
    pub fn is_within(&self, inner: &Element, outer: &Element, steps: usize) -> bool {
        let mut next = Some(inner.clone());
        for _ in 0..steps {
            let Some(element) = next else { return false };
            if element == *outer {
                return true;
            }
            next = self.parent(&element);
        }
        false
    }
}

fn list_of(found: &IUIAutomationElementArray, knows_children: bool) -> Vec<Element> {
    // SAFETY: only reads what has already arrived.
    let count = unsafe { found.Length() }.unwrap_or(0);
    // SAFETY: only reads what has already arrived.
    let all = (0..count).filter_map(|it| unsafe { found.GetElement(it) }.ok());
    let element = |raw| Element {
        knows_children,
        ..Element::new(raw)
    };
    all.map(element).collect()
}

impl Element {
    fn new(raw: IUIAutomationElement) -> Element {
        let mut element = Element {
            raw,
            id: Vec::new(),
            knows_children: false,
        };
        if let Some(id) = element.cached(UIA_RuntimeIdPropertyId) {
            let (mut numbers, mut count) = ([0; 32], 0);
            // SAFETY: `numbers` and `count` are valid places for the answer.
            if unsafe { VariantToInt32Array(&id, &mut numbers, &mut count) }.is_ok() {
                element.id = numbers[..(count as usize).min(32)].to_vec();
            }
        }
        element
    }

    /// Empty if the app gives none.
    pub fn id(&self) -> &[i32] {
        &self.id
    }

    /// Nothing if that was not read before. Windows does not tell that apart from an element that is empty, so whoever read it
    /// has to remember.
    pub fn children(&self) -> Option<Vec<Element>> {
        if !self.knows_children {
            return None;
        }
        // SAFETY: only reads what has already arrived.
        match unsafe { self.raw.GetCachedChildren() } {
            Ok(found) => Some(list_of(&found, false)),
            // It was read, and there is nothing inside.
            Err(error) if error.code().is_ok() => Some(Vec::new()),
            Err(_) => None,
        }
    }

    fn cached(&self, property: UIA_PROPERTY_ID) -> Option<VARIANT> {
        // SAFETY: only reads what has already arrived.
        unsafe { self.raw.GetCachedPropertyValueEx(property, true) }.ok()
    }

    pub fn number(&self, property: UIA_PROPERTY_ID) -> Option<i32> {
        number(&self.cached(property)?)
    }

    pub fn flag(&self, property: UIA_PROPERTY_ID) -> Option<bool> {
        flag(&self.cached(property)?)
    }

    pub fn decimal(&self, property: UIA_PROPERTY_ID) -> Option<f64> {
        decimal(&self.cached(property)?)
    }

    pub fn text(&self, property: UIA_PROPERTY_ID) -> String {
        self.cached(property)
            .as_ref()
            .and_then(text)
            .unwrap_or_default()
    }

    pub fn area(&self) -> Area {
        // SAFETY: only reads what has already arrived.
        let area = unsafe { self.raw.CachedBoundingRectangle() };
        area.map_or(Area::default(), from_rect)
    }

    pub fn handle(&self) -> Option<HWND> {
        // SAFETY: only reads what has already arrived.
        let handle = unsafe { self.raw.CachedNativeWindowHandle() }.ok()?;
        (!handle.is_invalid()).then_some(handle)
    }

    /// Asks the app anew. An error also if it does not have this.
    pub fn now(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT, Failed> {
        // SAFETY: only asks.
        let value = unsafe { self.raw.GetCurrentPropertyValueEx(property, true) }?;
        let known = [VT_BOOL, VT_BSTR, VT_I4, VT_R8].contains(&value.vt());
        known.then_some(value).ok_or(Failed::Unknown)
    }

    pub fn pattern<T: Interface>(&self, pattern: UIA_PATTERN_ID) -> Result<T, Failed> {
        // SAFETY: the type is the one that belongs to the number, or the cast in it fails.
        Ok(unsafe { self.raw.GetCurrentPatternAs(pattern) }?)
    }

    /// What is written in it, up to so many characters. Never ask this of a password field.
    pub fn content(&self, most: usize) -> Result<String, Failed> {
        match self.now(UIA_ValueValuePropertyId) {
            Ok(value) => return text(&value).ok_or(Failed::Unknown),
            Err(Failed::Unknown | Failed::Other(_)) => {}
            Err(failed) => return Err(failed),
        }
        let pattern: IUIAutomationTextPattern = self.pattern(UIA_TextPatternId)?;
        // SAFETY: only asks.
        let text = unsafe {
            pattern
                .DocumentRange()?
                .GetText(i32::try_from(most).unwrap_or(-1))?
        };
        Ok(text.to_string())
    }

    /// What can be seen of the text of a terminal and some hundred lines above it. All of it can be very long, and some consoles
    /// add thousands of empty lines at the end.
    pub fn ending(&self) -> Result<String, Failed> {
        const LINES: i32 = 300;
        let pattern: IUIAutomationTextPattern = self.pattern(UIA_TextPatternId)?;
        let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
        // SAFETY: only asks. What it moves is a range of its own.
        let text = unsafe {
            let visible = pattern.GetVisibleRanges()?;
            let last = visible.Length()? - 1;
            if last < 0 {
                return Ok(String::new());
            }
            let range = visible.GetElement(0)?.Clone()?;
            range.MoveEndpointByRange(end, &visible.GetElement(last)?, end)?;
            range.MoveEndpointByUnit(start, TextUnit_Line, -LINES)?;
            range.GetText(-1)?
        };
        Ok(text.to_string())
    }

    /// Whether it says that nobody can change its text. Nothing if it does not say, or if only a part of it is like that.
    pub fn is_locked(&self) -> Result<Option<bool>, Failed> {
        let pattern: IUIAutomationTextPattern = self.pattern(UIA_TextPatternId)?;
        // SAFETY: only asks.
        let said = unsafe {
            pattern
                .DocumentRange()?
                .GetAttributeValue(UIA_IsReadOnlyAttributeId)?
        };
        Ok(flag(&said))
    }

    /// Only of something that is no password field.
    pub fn selected_text(&self, most: usize) -> Option<String> {
        let pattern: IUIAutomationTextPattern = self.pattern(UIA_TextPatternId).ok()?;
        // SAFETY: only asks.
        unsafe {
            let ranges = pattern.GetSelection().ok()?;
            let first = ranges.GetElement(0).ok()?;
            Some(first.GetText(i32::try_from(most).ok()?).ok()?.to_string())
        }
    }

    /// The letter before the caret, or nothing if it does not say. Only of something that is no password field.
    pub fn before_caret(&self) -> Option<String> {
        // Some letters count as two.
        let text = self.text_before_caret(2)?;
        Some(text.chars().next_back().map_or(String::new(), String::from))
    }

    /// So many letters before the caret, or a few more.
    pub fn text_before_caret(&self, letters: usize) -> Option<String> {
        let letters = i32::try_from(letters).ok()?;
        let pattern: IUIAutomationTextPattern = self.pattern(UIA_TextPatternId).ok()?;
        let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
        // SAFETY: only asks. What it moves is a range of its own.
        unsafe {
            let first = pattern.GetSelection().ok()?.GetElement(0).ok()?;
            let before = first.Clone().ok()?;
            before.MoveEndpointByRange(end, &first, start).ok()?;
            before
                .MoveEndpointByUnit(start, TextUnit_Character, -letters)
                .ok()?;
            Some(before.GetText(letters.checked_mul(2)?).ok()?.to_string())
        }
    }
}

pub fn number(value: &VARIANT) -> Option<i32> {
    // SAFETY: the kind says which field is filled.
    (value.vt() == VT_I4).then(|| unsafe { value.Anonymous.Anonymous.Anonymous.lVal })
}

pub fn flag(value: &VARIANT) -> Option<bool> {
    // SAFETY: the kind says which field is filled.
    (value.vt() == VT_BOOL)
        .then(|| unsafe { value.Anonymous.Anonymous.Anonymous.boolVal.as_bool() })
}

pub fn decimal(value: &VARIANT) -> Option<f64> {
    // SAFETY: the kind says which field is filled.
    (value.vt() == VT_R8).then(|| unsafe { value.Anonymous.Anonymous.Anonymous.dblVal })
}

pub fn text(value: &VARIANT) -> Option<String> {
    // SAFETY: the kind says which field is filled.
    (value.vt() == VT_BSTR)
        .then(|| unsafe { value.Anonymous.Anonymous.Anonymous.bstrVal.to_string() })
}

pub fn from_rect(rect: RECT) -> Area {
    Area {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}
