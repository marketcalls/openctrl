//! What is in a field, what is selected there, and where the caret is. Never ask any of this of a password field.

use super::super::habits::is_all;
use super::super::system;
use super::super::uia::{ANSWER, Element, Failed};
use super::{LONGEST_TEXT, SIGN, wait_until};
use openctrl_core::passage::{caret_after, only_place};
use openctrl_core::screen::Trouble;
use std::ops::Range;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW};
use windows::core::{BSTR, Result as Answer};

/// Whoever writes reads no further than this.
const MOST: usize = in_windows(LONGEST_TEXT);
/// Windows tells no more than this as the value of a classic field, without saying that there is more. Measured.
const CUT: usize = 4096;

/// What is in a field. Nothing if it does not say, and an error if it was too busy to.
pub fn content(field: &Element) -> Result<Option<String>, Failed> {
    content_up_to(field, LONGEST_TEXT)
}

/// So many letters, or a few more if there are more.
pub fn content_up_to(field: &Element, letters: usize) -> Result<Option<String>, Failed> {
    let most = in_windows(letters);
    match field.content(most) {
        Ok(text) if text.encode_utf16().count() < CUT => Ok(Some(text)),
        Ok(text) => Ok(Some(whole(field, most).unwrap_or(text))),
        Err(failed @ (Failed::NoAnswer | Failed::Gone)) => Err(failed),
        Err(_) => Ok(None),
    }
}

/// Windows counts an emoji as two, and one more character shows that there is more.
const fn in_windows(letters: usize) -> usize {
    (letters + 1) * 2
}

fn whole(field: &Element, most: usize) -> Option<String> {
    let text: IUIAutomationTextPattern = field.pattern(UIA_TextPatternId).ok()?;
    // SAFETY: only asks.
    let text = unsafe { text.DocumentRange().ok()?.GetText(most as i32) };
    Some(text.ok()?.to_string())
}

/// Whether this can be all of the text. If not, nobody sees what is typed at its end.
pub fn is_whole(text: &str) -> bool {
    text.encode_utf16().count() < MOST
}

/// Whether all of it can still be read when this text has come to it.
pub fn has_room_for(content: &str, text: &str) -> bool {
    let count = |text: &str| text.encode_utf16().count();
    // An app may write a line break with two signs.
    let breaks = text.matches('\n').count();
    count(content) + count(text) + breaks < MOST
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

    /// How many letters stand before the caret, and how many there are.
    fn caret(&self) -> (usize, usize) {
        let caret = letters(&self.before) + letters(&self.selected);
        (caret, caret + letters(&self.after))
    }
}

/// What is still there after somebody has typed something, and what the first letter replaces. `content` is what the field says is
/// in it.
///
/// Some web pages give the name of an empty field as its text. As soon as something is typed, it is gone.
pub fn stays_and_goes(content: Option<&str>, selected: Option<Selected>) -> (String, String) {
    match (content, selected) {
        (Some(""), _) => (String::new(), String::new()),
        (_, Some(it)) => (it.before + &it.after, it.selected),
        // Then all of it has to stay.
        (content, None) => (content.unwrap_or_default().into(), String::new()),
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

/// Windows counts a line break as one letter.
fn letters(text: &str) -> usize {
    text.replace("\r\n", "\n").chars().count()
}

/// Selects what stands between two letters. With twice the same, only the caret goes there.
fn select_letters(text: &IUIAutomationTextPattern, place: Range<usize>) -> Answer<()> {
    let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
    // SAFETY: only changes what is selected.
    unsafe {
        let (range, whole) = (text.DocumentRange()?, text.DocumentRange()?);
        range.MoveEndpointByRange(end, &whole, start)?;
        // The end first, because the start cannot be behind it.
        range.MoveEndpointByUnit(end, TextUnit_Character, place.end as i32)?;
        range.MoveEndpointByUnit(start, TextUnit_Character, place.start as i32)?;
        range.Select()
    }
}

/// Words that are selected.
pub struct Chosen {
    /// All of the text in the field, and where they stand in it.
    pub text: String,
    pub place: Range<usize>,
    /// Before how many letters the caret was, and how many there were. Nothing if the field does not say so.
    before: Option<(usize, usize)>,
}

impl Chosen {
    /// Puts the caret back after the words were replaced. Otherwise what somebody says next comes into the middle of a sentence.
    /// Gives back a text if it is there.
    pub fn put_back(&self, field: &Element) -> Option<String> {
        let (caret, length) = self.before?;
        let [start, end] = [self.place.start, self.place.end].map(|it| letters(&self.text[..it]));
        let (_, now) = Selected::of(field)?.caret();
        let caret = caret_after(caret, start..end, length, now)?;
        let pattern = field.pattern(UIA_TextPatternId).ok()?;
        select_letters(&pattern, caret..caret).ok()?;
        let is_there = || {
            let now = Selected::of(field);
            now.is_some_and(|it| it.selected.is_empty() && it.caret().0 == caret)
        };
        wait_until(2 * SIGN, is_there).then(String::new)
    }
}

/// Selects words that the field has only once. Nothing if it did not work, and then something else can be selected. `is_new` if
/// nobody was in this field before.
pub fn select_words(field: &Element, words: &str, is_new: bool) -> Result<Option<Chosen>, Trouble> {
    let text = content(field)?.unwrap_or_default();
    let place = only_place(&text, words)?;
    // Where nobody was before, what is typed next is added to the text.
    let caret = Selected::of(field).map(|it| it.caret());
    let caret = caret.map(|(caret, all)| (if is_new { all } else { caret }, all));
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
    let first = letters(before);
    let by_letters = || select_letters(&pattern, first..first + letters(words));
    // On a slow computer a browser takes a while to say what is selected. The last wait sees that of the first way, too.
    let ways: [(&dyn Fn() -> Answer<()>, _); 2] = [(&by_words, SIGN / 2), (&by_letters, 2 * SIGN)];
    let is_selected = || {
        Selected::of(field)
            .is_some_and(|it| is_all(before, &it.before) && is_all(words, &it.selected))
    };
    let is_done = ways
        .iter()
        .any(|(select, limit)| select().is_ok() && wait_until(*limit, is_selected));
    Ok(is_done.then_some(Chosen {
        text,
        place,
        before: caret,
    }))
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

    /// Otherwise openctrl waits for the name among the letters, says that nobody knows whether they arrived, and never sends the
    /// message.
    #[test]
    fn the_name_that_an_empty_field_gives_as_its_text_does_not_have_to_stay() {
        let name = || Some(text("", "", "Type a message"));
        let nothing = (String::new(), String::new());
        assert_eq!(stays_and_goes(Some(""), name()), nothing);
        assert_eq!(
            stays_and_goes(Some(""), Some(text("", "Type a message", ""))),
            nothing
        );
        assert_eq!(stays_and_goes(None, None), nothing);
        let word = |it: &str| it.to_owned();
        let half = text("Dear ", "Sam", ", hello");
        let expected = (word("Dear , hello"), word("Sam"));
        assert_eq!(
            stays_and_goes(Some("Dear Sam, hello"), Some(half)),
            expected
        );
        assert_eq!(stays_and_goes(Some("Dear"), None), (word("Dear"), word("")));
    }

    #[test]
    fn a_text_that_makes_a_document_too_long_to_read_is_looked_for_at_the_caret() {
        let document = "a".repeat(MOST - 10);
        assert!(has_room_for(&document, "a story"));
        assert!(!has_room_for(&document, "a story\n\n\n"));
        assert!(!has_room_for(&document, "a longer story"));
    }

    #[test]
    fn a_letter_replaces_what_is_selected_and_nothing_else() {
        let half = text("Dear ", "Sam", ", hello");
        let (stays, _) = stays_and_goes(Some("Dear Sam, hello"), Some(half));
        assert_eq!(stays, "Dear , hello");
        assert!(text("Dear Sam", "", "\r\n").is_at_end());
        for not in [text("", "Dear Sam", ""), text("Dear", "", " Sam")] {
            assert!(!not.is_at_end());
        }
    }

    #[test]
    fn a_line_break_counts_as_one_letter_and_the_caret_is_behind_what_is_selected() {
        assert_eq!(text("Hi\r\n", "\u{1f600}!", "\r\nSam").caret(), (5, 9));
    }
}
