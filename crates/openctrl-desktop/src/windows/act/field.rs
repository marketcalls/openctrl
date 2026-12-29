//! What is in a field, what is selected there, and where the caret is. Never ask any of this of a password field.

use super::super::habits::is_all;
use super::super::system;
use super::super::uia::{ANSWER, Element, Failed};
use super::{LONGEST_TEXT, SIGN, wait_until};
use openctrl_core::passage::only_place;
use openctrl_core::screen::Trouble;
use std::ops::Range;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW};
use windows::core::{BSTR, Result as Answer};

/// No text is read further than this. Windows counts an emoji as two, and one more character shows that there is more.
const MOST: usize = (LONGEST_TEXT + 1) * 2;
/// Windows tells no more than this as the value of a classic field, without saying that there is more. Measured.
const CUT: usize = 4096;

/// What is in a field. Nothing if it does not say, and an error if it was too busy to.
pub fn content(field: &Element) -> Result<Option<String>, Failed> {
    match field.content(MOST) {
        Ok(text) if text.encode_utf16().count() < CUT => Ok(Some(text)),
        Ok(text) => Ok(Some(whole(field).unwrap_or(text))),
        Err(failed @ (Failed::NoAnswer | Failed::Gone)) => Err(failed),
        Err(_) => Ok(None),
    }
}

fn whole(field: &Element) -> Option<String> {
    let text: IUIAutomationTextPattern = field.pattern(UIA_TextPatternId).ok()?;
    // SAFETY: only asks.
    let text = unsafe { text.DocumentRange().ok()?.GetText(MOST as i32) };
    Some(text.ok()?.to_string())
}

/// Whether this can be all of the text. If not, nobody sees what is typed at its end.
pub fn is_whole(text: &str) -> bool {
    text.encode_utf16().count() < MOST
}

/// A text in three parts.
pub struct Selected {
    before: String,
    pub selected: String,
    after: String,
}

impl Selected {
    pub fn of(field: &Element) -> Option<Selected> {
        let text: IUIAutomationTextPattern = field.pattern(UIA_TextPatternId).ok()?;
        // SAFETY: only asks.
        let read = || unsafe {
            let first = text.GetSelection()?.GetElement(0)?;
            let (before, after) = (text.DocumentRange()?, text.DocumentRange()?);
            let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
            before.MoveEndpointByRange(end, &first, start)?;
            after.MoveEndpointByRange(start, &first, end)?;
            let most = MOST as i32;
            let [before, selected, after] =
                [before, first, after].map(|it| it.GetText(most).map(|it| it.to_string()));
            Answer::Ok(Selected {
                before: before?,
                selected: selected?,
                after: after?,
            })
        };
        read().ok()
    }

    /// Whether the next letter goes behind everything and replaces nothing. Some fields always end with a line break.
    fn is_at_end(&self) -> bool {
        self.selected.is_empty() && self.after.trim_end_matches(['\r', '\n']).is_empty()
    }

    /// What is still there after somebody has typed something.
    pub fn stays(&self) -> String {
        format!("{}{}", self.before, self.after)
    }
}

/// Selects all of the text, or nothing behind its end. Whether it did so has to be looked at afterwards.
pub fn select(field: &Element, all: bool) -> bool {
    let text: Result<IUIAutomationTextPattern, _> = field.pattern(UIA_TextPatternId);
    // SAFETY: only changes what is selected.
    let select = |text: IUIAutomationTextPattern| unsafe {
        let (range, whole) = (text.DocumentRange()?, text.DocumentRange()?);
        if !all {
            let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
            range.MoveEndpointByRange(start, &whole, end)?;
        }
        range.Select()
    };
    if text.is_ok_and(|it| select(it).is_ok()) {
        return true;
    }
    let is_classic = |it: &_| system::class(*it).to_lowercase().contains("edit");
    let Some(classic) = field.handle().filter(is_classic) else {
        return false;
    };
    const BEHIND: usize = i32::MAX as usize;
    let (from, to) = if all {
        (0, -1)
    } else {
        (BEHIND, BEHIND as isize)
    };
    let (how, limit) = (SMTO_ABORTIFHUNG, ANSWER.as_millis() as u32);
    let (from, to) = (WPARAM(from), LPARAM(to));
    // SAFETY: the message carries two numbers.
    unsafe { SendMessageTimeoutW(classic, EM_SETSEL, from, to, how, limit, None) };
    true
}

/// Selects words that the field has only once. Gives back all of its text, and where they stand in it. Nothing if it did not work,
/// and then something else can be selected.
pub fn select_words(
    field: &Element,
    words: &str,
) -> Result<Option<(String, Range<usize>)>, Trouble> {
    let text = content(field)?.unwrap_or_default();
    let place = only_place(&text, words)?;
    let (before, words) = (&text[..place.start], &text[place.clone()]);
    let Ok(pattern) = field.pattern::<IUIAutomationTextPattern>(UIA_TextPatternId) else {
        return Ok(None);
    };
    let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
    // The same words can be a part of others before them.
    let others = before.matches(words).count();
    // SAFETY: only changes what is selected.
    let by_words = || unsafe {
        let range = pattern.DocumentRange()?;
        let mut found = range.FindText(&BSTR::from(words), false, false)?;
        for _ in 0..others {
            range.MoveEndpointByRange(start, &found, end)?;
            found = range.FindText(&BSTR::from(words), false, false)?;
        }
        found.Select()
    };
    // It does not find words on two lines everywhere.
    let letters = |text: &str| text.replace("\r\n", "\n").chars().count() as i32;
    let by_letters = || unsafe {
        let (range, whole) = (pattern.DocumentRange()?, pattern.DocumentRange()?);
        range.MoveEndpointByRange(end, &whole, start)?;
        // The end first, because the start cannot be behind it.
        range.MoveEndpointByUnit(end, TextUnit_Character, letters(before) + letters(words))?;
        range.MoveEndpointByUnit(start, TextUnit_Character, letters(before))?;
        range.Select()
    };
    let ways: [&dyn Fn() -> Answer<()>; 2] = [&by_words, &by_letters];
    let is_selected = || {
        Selected::of(field)
            .is_some_and(|it| is_all(before, &it.before) && is_all(words, &it.selected))
    };
    let is_done = ways
        .iter()
        .any(|select| select().is_ok() && wait_until(SIGN / 2, is_selected));
    Ok(is_done.then_some((text, place)))
}

/// Whether the caret is behind the text, with nothing selected.
pub fn is_at_end(field: &Element) -> bool {
    Selected::of(field).is_some_and(|it| it.is_at_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(before: &str, selected: &str, after: &str) -> Selected {
        Selected {
            before: before.into(),
            selected: selected.into(),
            after: after.into(),
        }
    }

    #[test]
    fn a_letter_replaces_what_is_selected_and_nothing_else() {
        assert_eq!(text("Dear ", "Sam", ", hello").stays(), "Dear , hello");
        assert!(text("Dear Sam", "", "\r\n").is_at_end());
        for not in [text("", "Dear Sam", ""), text("Dear", "", " Sam")] {
            assert!(!not.is_at_end());
        }
    }
}
