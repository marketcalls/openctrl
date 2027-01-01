//! Text and keys for the control that was judged, and the way of the focus to it.

use super::super::desk::Desk;
use super::super::find::Found;
use super::super::habits::{has_same_lines, is_all, is_typed_over, last_letters, misses_a_change};
use super::super::input::letters::{Field, NO_KEY, NO_TYPING, Sign, type_into};
use super::super::input::{self, Button, Event, Input, chord, half_done, key};
use super::super::keys::{OnlyByHand, Piece, code_of, only_by_hand, pieces, plain};
use super::super::post::{
    NextKey, hand_over, has_kept_up, has_taken, on_keyboard, post, takes_letters,
};
use super::super::read::Roots;
use super::super::system;
use super::super::tree::takes_text;
use super::super::uia::{Element, Failed, flag};
use super::super::watch::{Watch, listen};
use super::field::{
    Chosen, Selected, content, has_room_for, is_at_end, is_whole, select, select_words,
    stays_and_goes,
};
use super::{
    BUSY, Done, SIGN, after_sending, is_same_text, nobody_holds, sent, uncover, wait_until, ways,
};
use crate::keep::{before_keys, lend_words};
use crate::seen::focus::no_focus;
use crate::seen::terminal;
use crate::seen::typed::{
    NOT_SELECTED, ONLY_IN_FIELDS, ends_with, has_arrived, holds, in_one_piece, is_code,
};
use openctrl_core::action::Keys;
use openctrl_core::safety::is_terminal;
use openctrl_core::screen::{Role, Signal, Trouble};
use std::cell::Cell;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Accessibility::*;
use windows::core::BSTR;

pub const BACKSPACE: u16 = 0x08;
const NOT_FINISHED: &str = "Something else in this window has the keyboard, perhaps a cell that is not finished yet. Press return or \
    escape there first, and then go on with this cell.";
/// An app that is slow, such as an editor on a page, pastes a long text in this time.
const PASTES: Duration = Duration::from_secs(2);

/// The control while keys go to it.
pub struct Keyboard<'a> {
    desk: &'a Desk,
    found: &'a Found,
    /// Also accepts a window in which nothing has the focus.
    anywhere: bool,
    signal: &'a Signal,
    window: HWND,
    /// The field itself, if it takes letters without the keyboard.
    itself: Option<HWND>,
    /// Where the next key would go when the app was asked last.
    next: Cell<NextKey>,
}

impl Keyboard<'_> {
    /// `also` has to be true besides, and may take a moment.
    ///
    /// Where only the control itself has said that it has the focus, no key goes out. Nobody would say if the page has moved the
    /// focus since, and then Return could send a draft in another field.
    pub fn send_key(
        &self,
        input: &Input,
        also: impl Fn() -> Result<(), Trouble>,
    ) -> Result<(), Trouble> {
        if self.desk.confirmed.is_some() {
            return Err(Trouble::Failed(NO_KEY.into()));
        }
        let check = || {
            self.has_keys()?;
            also()?;
            self.still_has_keys()
        };
        let inputs = std::slice::from_ref(input);
        input::send(inputs, self.signal, check, |it| self.send(it))
    }

    /// The window that takes the keys. In some apps it belongs to another thread than the one around it.
    fn taker(&self) -> HWND {
        let focus = self.next.get().focus;
        if focus.is_invalid() {
            self.window
        } else {
            focus
        }
    }
}

impl Field for Keyboard<'_> {
    fn has_keys(&self) -> Result<(), Trouble> {
        if !has_kept_up(self.window, SIGN) {
            return Err(Trouble::NoAnswer);
        }
        // What changed until now says nothing about the letters that come next.
        self.wait(Duration::ZERO);
        self.next.set(NextKey::now());
        self.desk.has_keys(self.found, self.anywhere)?;
        // That has taken a moment.
        self.still_has_keys()
    }

    fn still_has_keys(&self) -> Result<(), Trouble> {
        let is_the_same = || {
            if NextKey::now() == self.next.get() {
                return Ok(());
            }
            let front = system::front_window().map(system::title);
            Err(Trouble::LostFocus(front.unwrap_or_default()))
        };
        // Whoever holds a key in another window has gone there, and that comes first.
        is_the_same()?;
        nobody_holds(self.signal)?;
        is_the_same()
    }

    fn send(&self, input: &Input) -> Result<(), Trouble> {
        let is_letter = |event: &Event| matches!(event, Event::Letter { .. });
        if let Some(field) = self.itself.filter(|_| input.iter().all(is_letter)) {
            for (sent, event) in input.iter().enumerate() {
                if let Event::Letter { unit, down: true } = *event {
                    let done = hand_over(field, unit, BUSY);
                    done.map_err(|it| if sent > 0 { Trouble::Unclear } else { it })?;
                }
            }
            return Ok(());
        }
        let taker = self.taker();
        post(input)?;
        // If it is still not taken, nobody knows where it will arrive.
        let is_taken = has_taken(taker, input.len(), BUSY);
        is_taken.then_some(()).ok_or(Trouble::Unclear)
    }

    fn content(&self) -> Result<Option<String>, Trouble> {
        Ok(content(self.found.element()?)?)
    }

    fn wait(&self, limit: Duration) -> bool {
        match &self.desk.watch {
            Some(watch) => watch.hears(limit),
            None => {
                listen(limit);
                false
            }
        }
    }
}

impl Desk {
    /// Whether a key would arrive in the control that was judged. `anywhere` also accepts a window in which nothing has the
    /// focus.
    fn has_keys(&self, found: &Found, anywhere: bool) -> Result<(), Trouble> {
        found.is_in_front()?;
        let (element, next) = (found.element()?, NextKey::now());
        let confirmed = self.confirmed.as_ref();
        if confirmed.is_some_and(|(it, then)| it == element && *then == next) {
            return Ok(());
        }
        // There something on the page can have it, and the app does not say so.
        let may_be_hidden = anywhere && next.is_for_the_page_in(found.window()?);
        self.says_focus(found, anywhere && !may_be_hidden)
    }

    /// The part of this that the app says.
    fn says_focus(&self, found: &Found, anywhere: bool) -> Result<(), Trouble> {
        let element = found.element()?;
        let focus = match self.uia.focus() {
            Ok(focus) => focus,
            Err(Failed::NoAnswer) => return Err(Trouble::NoAnswer),
            Err(_) if anywhere => return Ok(()),
            Err(_) => return Err(Trouble::LostFocus(String::new())),
        };
        if focus == *element || self.uia.is_inside(&focus, element) {
            return Ok(());
        }
        if found.in_sheet && self.is_filled_in(element) {
            return Ok(());
        }
        let is_nowhere = Some(&focus) == found.root.as_ref();
        if anywhere && is_nowhere {
            return Ok(());
        }
        Err(Trouble::LostFocus(focus.text(UIA_NamePropertyId)))
    }

    /// Whether another entry of the same list has the keyboard.
    fn is_beside_the_focus(&self, found: &Found) -> bool {
        let is_entry = found.control().is_ok_and(|it| it.role == Role::Row);
        let list = found.element().ok().filter(|_| is_entry);
        let list = list.and_then(|it| self.uia.parent(it));
        let focus = self.uia.focus().ok().filter(|_| list.is_some());
        focus.is_some_and(|it| self.uia.parent(&it) == list)
    }

    /// Puts the focus into the control. Gives back whether it was somewhere else before.
    fn take_focus(
        &mut self,
        found: &Found,
        anywhere: bool,
        signal: &Signal,
    ) -> Result<bool, Trouble> {
        if found.in_sheet {
            return self.choose_cell(found, signal);
        }
        let first = self.has_keys(found, anywhere);
        if !matches!(first, Err(Trouble::LostFocus(_))) {
            return first.map(|()| false);
        }
        found.ready(signal)?;
        // SAFETY: the element belongs to this thread.
        let set = unsafe { found.element()?.raw.SetFocus() };
        let window = found.window()?;
        // The invisible window of its page may be in front now, but only until `uncover`.
        let says_it =
            || system::front_window() == Some(window) && self.says_focus(found, false).is_ok();
        let has_it = set.is_ok() && wait_until(SIGN / 2, says_it);
        if uncover(window)? {
            return self.trust(found, has_it).map(|()| true);
        }
        if has_it {
            return Ok(true);
        }
        if takes_text(found.control()?.role) {
            self.click(found, Button::Left, 1, signal)?;
            if wait_until(SIGN / 2, || self.has_keys(found, false).is_ok()) {
                return Ok(true);
            }
        }
        match self.has_keys(found, false) {
            // The list has selected another entry meanwhile, so the next look has to show which one that is.
            Err(Trouble::LostFocus(_)) if self.is_beside_the_focus(found) => Err(Trouble::Gone),
            // Nothing came to the front, and whoever hears that tries the same control again.
            Err(Trouble::LostFocus(other)) if found.is_in_front().is_ok() => {
                Err(no_focus(&found.control()?.name, &other))
            }
            keys => keys.map(|()| true),
        }
    }

    /// For an app with an invisible window for its page. In that window, keys get lost. In the one of the app they arrive, but there
    /// nothing on the page says any more that it has the focus. So the control says it first, then the app comes to the front, and
    /// from then on it counts as long as the keys go to the same place. `has_it` is what the control said.
    fn trust(&mut self, found: &Found, has_it: bool) -> Result<(), Trouble> {
        let (element, window) = (found.element()?, found.window()?);
        let mut next = NextKey::default();
        let hands_on = || {
            next = NextKey::now();
            next.is_for_the_page_in(window)
        };
        if !has_it || !wait_until(SIGN / 2, hands_on) {
            return Err(Trouble::Failed(NO_TYPING.into()));
        }
        self.confirmed = Some((element.clone(), next));
        Ok(())
    }

    /// The same for a cell of a spreadsheet app, which gets chosen and never the focus: as soon as such an app is asked for that, it
    /// says that this cell has it, and the letters still go to the one that was chosen before.
    fn choose_cell(&self, found: &Found, signal: &Signal) -> Result<bool, Trouble> {
        let element = found.element()?;
        let takes_keys = || {
            self.has_keys(found, false)?;
            let is_chosen = element.now(UIA_SelectionItemIsSelectedPropertyId)?;
            Ok(flag(&is_chosen) == Some(true))
        };
        match takes_keys() {
            Ok(true) => return Ok(false),
            Ok(false) | Err(Trouble::LostFocus(_)) => {}
            Err(trouble) => return Err(trouble),
        }
        // Only from one cell to the next. While another one is filled in, the app would write the name of this one into it.
        let sheet = self.uia.parent(element).ok_or(Trouble::Gone)?;
        let from = self.uia.focus().ok().and_then(|it| self.uia.parent(&it));
        if from != Some(sheet) {
            return Err(Trouble::Failed(NOT_FINISHED.into()));
        }
        let choose = ways::select(element)?;
        found.ready(signal)?;
        after_sending(sent(choose()), found.window()?)?;
        match wait_until(SIGN, || takes_keys() == Ok(true)) {
            true => Ok(true),
            false => Err(no_focus(&found.control()?.name, "")),
        }
    }

    /// While a cell is filled in, a window without a name beside the sheet has the focus, and only a field inside the cell says that
    /// the letters go there.
    fn is_filled_in(&self, cell: &Element) -> bool {
        let has_it = |it: &Element| {
            let answer = it.now(UIA_HasKeyboardFocusPropertyId);
            answer.is_ok_and(|it| flag(&it) == Some(true))
        };
        self.uia.inside(cell).is_ok_and(|it| it.iter().any(has_it))
    }

    /// The same, but whatever is typed next adds to what is in the field. Many fields select all of their text when they get
    /// the focus, and the next letter would replace that. Nothing is known about what is in a password field, so there it stays
    /// like that.
    pub fn take_focus_at_end(
        &mut self,
        found: &Found,
        anywhere: bool,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        if !self.take_focus(found, anywhere, signal)? {
            return Ok(());
        }
        let (element, role) = (found.element()?, found.control()?.role);
        // What is typed in a terminal always goes to where its caret is, whatever is selected.
        if !takes_text(role) || role == Role::PasswordField || terminal::is_in(&found.target) {
            return Ok(());
        }
        if content(element)?.is_none_or(|it| it.is_empty()) || is_at_end(element) {
            return Ok(());
        }
        self.has_keys(found, false)?;
        signal.check()?;
        if select(element, false) && wait_until(SIGN / 2, || is_at_end(element)) {
            return Ok(());
        }
        // One that does not say where its caret is, but has several lines, hardly selects them all by itself.
        if role == Role::TextArea && Selected::of(element).is_none() {
            return Ok(());
        }
        let why =
            "The text in this field would be replaced. Set the whole text of the field instead.";
        Err(Trouble::Failed(why.into()))
    }

    pub fn keyboard<'a>(
        &'a self,
        found: &'a Found,
        anywhere: bool,
        signal: &'a Signal,
    ) -> Result<Keyboard<'a>, Trouble> {
        Ok(Keyboard {
            desk: self,
            found,
            anywhere,
            signal,
            window: found.window()?,
            itself: None,
            next: Cell::default(),
        })
    }

    /// `before` is what was in the field, if it says so, and `replaced` what is selected of it.
    pub fn send(
        &mut self,
        found: &Found,
        text: &str,
        before: Option<&str>,
        replaced: &str,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let has_lines = found.control()?.role == Role::TextArea;
        // A terminal takes a text with line breaks over the clipboard in its own way.
        let is_fit = has_lines && (is_code(text) || !terminal::is_in(&found.target));
        // Nothing would show where a text goes that comes in one piece.
        let is_fit = is_fit && self.confirmed.is_none();
        if let Some((body, keys)) = in_one_piece(text).filter(|_| is_fit)
            && let Some(sent) = self.paste(found, body, before, replaced, signal)
        {
            sent?;
            let behind = self.send_text(found, &pieces(keys), before, "", signal);
            return behind.map_err(|trouble| half_done(true, trouble));
        }
        self.send_text(found, &pieces(text), before, replaced, signal)
    }

    /// In one piece, see [`in_one_piece`]. Nothing if it has to be typed all the same.
    fn paste(
        &self,
        found: &Found,
        text: &str,
        before: Option<&str>,
        replaced: &str,
        signal: &Signal,
    ) -> Option<Result<(), Trouble>> {
        let keys = Keys {
            key: "v".into(),
            main: true,
            ..Keys::default()
        };
        let (thread, _) = system::thread_and_process(found.window().ok()?);
        let (code, needs_shift) = code_of(&keys, on_keyboard(thread))?;
        let element = found.element().ok()?;
        let keyboard = self.keyboard(found, false, signal).ok()?;
        let is_there = arrival(element, text, before, replaced);
        let lent = lend_words(&plain(text))?;
        if let Err(trouble) = keyboard.send_key(&chord(&keys, code, needs_shift), || Ok(())) {
            // It may have gone out all the same.
            match trouble {
                Trouble::Unclear => lent.give_back_later(),
                _ => lent.give_back(),
            }
            return Some(Err(trouble));
        }
        let mut has_arrived = false;
        wait_until(PASTES, || {
            has_arrived = is_there();
            has_arrived || signal.check() == Err(Trouble::Stopped)
        });
        if has_arrived {
            lent.give_back();
            return Some(Ok(()));
        }
        lent.give_back_later();
        // Some editors never say what is in them.
        Some(before.map_or(Ok(()), |_| Err(Trouble::Unclear)))
    }

    fn send_text(
        &mut self,
        found: &Found,
        pieces: &[Piece],
        before: Option<&str>,
        replaced: &str,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        // Only if this window is all of the field, and not one with many fields that it draws itself.
        let focus = NextKey::now().focus;
        let itself = found.element()?.handle().filter(|it| *it == focus);
        let itself = itself.filter(|it| takes_letters(*it));
        let (is_shown, trusts) = (before.is_some_and(is_whole), self.confirmed.is_some());
        let sign = match itself {
            Some(_) => Sign::Certain,
            None if is_shown && trusts => Sign::OnlyContent,
            None if is_shown => Sign::Content,
            // Neither the focus nor the text would say where the letters go.
            None if trusts => return Err(Trouble::Failed(NO_TYPING.into())),
            _ => Sign::Change,
        };
        // A classic field needs three times as long for each letter while somebody listens to the app.
        let listens = itself.is_some() && self.watch.take().is_some();
        let keyboard = Keyboard {
            itself,
            ..self.keyboard(found, false, signal)?
        };
        let done = type_into(&keyboard, pieces, sign, replaced.chars().count(), signal);
        if listens {
            let watch = Watch::new(&self.uia, found.target.app.pid, found.window()?);
            watch.note();
            self.watch = Some(watch);
        }
        done
    }

    pub fn set_text(&mut self, found: &Found, wanted: &str, signal: &Signal) -> Done {
        let element = found.element()?;
        let before = content(element)?;
        if shows(element, wanted) {
            return Ok(None);
        }
        let (role, on_page) = (found.control()?.role, found.on_page);
        if let Some(old) = &before
            && is_typed_over(role, on_page, wanted)
        {
            match self.select_all(found, old, signal) {
                Ok(()) => return self.type_over(found, old, wanted, signal),
                // Nothing has changed yet, so it can still be set.
                Err(Trouble::Failed(_) | Trouble::LostFocus(_)) => {}
                Err(trouble) => return Err(trouble),
            }
        }
        let can_be_set = element
            .now(UIA_ValueIsReadOnlyPropertyId)
            .is_ok_and(|it| flag(&it) == Some(false));
        let value: Result<IUIAutomationValuePattern, _> = element.pattern(UIA_ValuePatternId);
        // Without what is in it, nobody could tell whether the end has arrived behind the rest.
        let is_unheard = before.is_some() && misses_a_change(role, on_page);
        let parts = last_letters(wanted).filter(|_| is_unheard);
        let first = parts.map_or(wanted, |(first, _)| first);
        if let Some(value) = value.ok().filter(|_| can_be_set) {
            found.ready(signal)?;
            // SAFETY: Windows copies the text.
            let set = unsafe { value.SetValue(&BSTR::from(first)) }.map_err(Failed::from);
            if set == Err(Failed::NoAnswer) {
                after_sending(set, found.window()?)?;
            }
            // Some fields take the text and change its form, such as a date. That is for the next look to judge. One that says
            // nothing has not changed.
            let has_changed = || {
                let now = content(element).ok().flatten();
                shows(element, first) || now.is_some() && before.is_some() && now != before
            };
            if wait_until(SIGN, has_changed) {
                return match parts {
                    Some((first, last)) => {
                        let done = self.type_the_end(found, first, last, wanted, signal);
                        done.map_err(|trouble| half_done(true, trouble))
                    }
                    // An empty text has no end that could be typed.
                    None if is_unheard => Err(Trouble::Unclear),
                    None => Ok(None),
                };
            }
            if set.is_ok() && before.is_none() {
                return Err(Trouble::Unclear);
            }
        }
        // The field did not take it that way, so type over what is there.
        let old = before.as_deref().ok_or_else(cannot_select)?;
        self.select_all(found, old, signal)?;
        self.type_over(found, old, wanted, signal)
    }

    /// The page hears of these letters, and then it reads all of the text. If they do not arrive, the field keeps a text without
    /// its end, so that nobody takes it for the whole one and sends it.
    fn type_the_end(
        &mut self,
        found: &Found,
        first: &str,
        last: &str,
        wanted: &str,
        signal: &Signal,
    ) -> Done {
        let element = found.element()?;
        let shows = |text: &str| {
            let now = content(element).ok().flatten();
            now.is_some_and(|it| has_same_lines(&it, text))
        };
        if !wait_until(SIGN, || shows(first)) {
            return Err(Trouble::Unclear);
        }
        self.take_focus(found, false, signal)?;
        self.has_keys(found, false)?;
        signal.check()?;
        // The caret can be anywhere, also if the field had the focus all the time.
        let is_behind = is_at_end(element)
            || select(element, false) && wait_until(SIGN / 2, || is_at_end(element));
        if !is_behind {
            return Err(Trouble::Unclear);
        }
        let before = content(element)?;
        self.send_text(found, &pieces(last), before.as_deref(), "", signal)?;
        if wait_until(SIGN, || shows(wanted)) {
            Ok(None)
        } else {
            Err(Trouble::Unclear)
        }
    }

    /// Selects all of the text in this field. `old` is what it says about that.
    fn select_all(&mut self, found: &Found, old: &str, signal: &Signal) -> Result<(), Trouble> {
        let element = found.element()?;
        self.take_focus(found, false, signal)?;
        self.has_keys(found, false)?;
        signal.check()?;
        if !select(element, true) {
            let why = "This field does not let itself be filled in.";
            return Err(Trouble::Failed(why.into()));
        }
        let is_selected = || Selected::of(element).is_some_and(|it| is_all(old, &it.selected));
        if !old.trim_end().is_empty() && !wait_until(SIGN, is_selected) {
            return Err(cannot_select());
        }
        Ok(())
    }

    /// All of the old text has to be selected.
    fn type_over(&mut self, found: &Found, old: &str, wanted: &str, signal: &Signal) -> Done {
        let element = found.element()?;
        match wanted {
            "" => {
                let keyboard = self.keyboard(found, false, signal)?;
                let sent = keyboard.send_key(&key(BACKSPACE), || Ok(()));
                if let Err(Trouble::Failed(_)) = sent {
                    // Otherwise the next letter of the person would replace all of it.
                    select(element, false);
                }
                sent?;
            }
            _ => self.send(found, wanted, Some(old), old, signal)?,
        }
        if wait_until(SIGN, || shows(element, wanted)) {
            Ok(None)
        } else {
            Err(Trouble::Unclear)
        }
    }

    pub fn type_text(&mut self, found: &Found, text: &str, signal: &Signal) -> Done {
        let element = found.element()?;
        let role = found.control()?.role;
        if !takes_text(role) && !found.in_sheet {
            return Err(Trouble::Failed("This control takes no text.".into()));
        }
        if let Some(parts) = self.parts_of_date(found)? {
            return self.set_date(found, &parts, text, signal);
        }
        let pieces = pieces(text);
        if pieces.is_empty() {
            return Ok(None);
        }
        if found.in_sheet {
            // It shows the text only after Return, and nobody can wait for that. The next look tells what came of it.
            self.take_focus(found, false, signal)?;
            self.send_text(found, &pieces, None, "", signal)?;
            return Ok(None);
        }
        self.take_focus_at_end(found, false, signal)?;
        if role == Role::PasswordField {
            // What is in it is never read, not even its length.
            return self
                .send_text(found, &pieces, None, "", signal)
                .map(|()| None);
        }
        // A terminal writes its lines anew, so only that something has come says anything.
        if terminal::is_in(&found.target) {
            let before = element.ending()?;
            self.send(found, text, None, "", signal)?;
            let has_come = || element.ending().is_ok_and(|now| now != before);
            return match wait_until(SIGN, has_come) {
                true => Ok(None),
                false => Err(Trouble::Unclear),
            };
        }
        let before = content(element)?;
        let selected = before.as_ref().and_then(|_| Selected::of(element));
        let (stays, replaced) = stays_and_goes(before.as_deref(), selected);
        self.send(found, text, before.as_deref(), &replaced, signal)?;
        // After Return the field may be empty again, because the message has gone.
        let is_text = |it: &Piece| matches!(it, Piece::Text(_));
        let Some(before) = before.filter(|it| is_whole(it) && pieces.iter().all(is_text)) else {
            return Ok(None);
        };
        let has_worked = || {
            let now = content(element).ok().flatten();
            now.is_some_and(|now| now != before && holds(&now, &stays))
        };
        if wait_until(SIGN, has_worked) {
            Ok(None)
        } else {
            Err(Trouble::Unclear)
        }
    }

    /// Selects words that the field has only once.
    pub fn select_words(
        &mut self,
        found: &Found,
        words: &str,
        signal: &Signal,
    ) -> Result<Chosen, Trouble> {
        let (element, role) = (found.element()?, found.control()?.role);
        if !takes_text(role) {
            return Err(Trouble::Failed(ONLY_IN_FIELDS.into()));
        }
        let is_new = self.take_focus(found, false, signal)?;
        self.has_keys(found, false)?;
        signal.check()?;
        if let Some(chosen) = select_words(element, words, is_new)? {
            return Ok(chosen);
        }
        // Whatever is selected now, nothing may be typed over it later.
        select(element, false);
        Err(Trouble::Failed(NOT_SELECTED.into()))
    }

    pub fn replace_words(&mut self, found: &Found, old: &str, new: &str, signal: &Signal) -> Done {
        let chosen = self.select_words(found, old, signal)?;
        let (text, place) = (&chosen.text, chosen.place.clone());
        if text[place.clone()] == *new {
            return Ok(self.put_back(found, &chosen, signal));
        }
        if !new.is_empty() {
            self.type_text(found, new, signal)?;
            return Ok(self.put_back(found, &chosen, signal));
        }
        let left = [&text[..place.start], &text[place.end..]].concat();
        let keyboard = self.keyboard(found, false, signal)?;
        let sent = keyboard.send_key(&key(BACKSPACE), || Ok(()));
        if let Err(Trouble::Failed(_)) = sent {
            self.put_back(found, &chosen, signal);
        }
        sent?;
        let element = found.element()?;
        // A page may drop a space at the end.
        let is_out = || {
            let now = content(element).ok().flatten();
            now.is_some_and(|it| is_same_text(it.trim_end(), left.trim_end()))
        };
        match wait_until(SIGN, is_out) {
            true => Ok(self.put_back(found, &chosen, signal)),
            false => Err(Trouble::Unclear),
        }
    }

    fn put_back(&self, found: &Found, chosen: &Chosen, signal: &Signal) -> Option<String> {
        let may = self.has_keys(found, false).and_then(|()| signal.check());
        may.ok()
            .and_then(|()| chosen.put_back(found.element().ok()?))
    }

    pub fn press_keys(&mut self, found: &Found, keys: &Keys, signal: &Signal) -> Done {
        match only_by_hand(keys) {
            Some(OnlyByHand::Lock) => return lock(signal),
            Some(OnlyByHand::Nothing) => return Err(Trouble::Failed(ONLY_BY_HAND.into())),
            None => {}
        }
        let window = found.window()?;
        let (thread, _) = system::thread_and_process(window);
        let (code, needs_shift) = code_of(keys, on_keyboard(thread))
            .ok_or_else(|| Trouble::Failed("This keyboard does not have this key.".into()))?;
        match keys.key.to_lowercase().as_str() {
            "return" | "tab" | "escape" => drop(self.take_focus(found, true, signal)?),
            _ => self.take_focus_at_end(found, true, signal)?,
        }
        before_keys(keys);
        // A list may select something when it gets the focus, and some do that only after everything else.
        if !has_taken(window, 1, SIGN) {
            return Err(Trouble::NoAnswer);
        }
        let element = found.element()?;
        let like = Roots {
            first: element,
            menus: &[],
            focus: None,
            scale: system::scale(window),
            browser: self.windows.is_browser(found.target.app.pid),
            terminal: is_terminal(&found.target.app.id),
        };
        let selects_the_same = || {
            let focus = self.uia.focus().ok();
            let selected = self.selected_for(element, focus.as_ref(), &like)?;
            // Nobody has judged anything else.
            let is_same = selected == found.target.selected;
            is_same.then_some(()).ok_or(Trouble::Gone)
        };
        let keyboard = self.keyboard(found, true, signal)?;
        keyboard.send_key(&chord(keys, code, needs_shift), selects_the_same)?;
        Ok(None)
    }
}

/// Tells whether a text that is about to come in one piece is there.
fn arrival<'a>(
    field: &'a Element,
    text: &'a str,
    before: Option<&'a str>,
    replaced: &str,
) -> impl Fn() -> bool + 'a {
    // The same words may stand before the caret already, so it has to be more than the text.
    let letters = text.chars().count() + 100;
    // Nobody sees what comes at the end of a very long document, but the caret is there.
    let is_read = before.is_none_or(|it| has_room_for(it, text));
    let in_front = (!is_read).then(|| field.text_before_caret(letters));
    let stays = before.unwrap_or_default().replacen(replaced, "", 1);
    move || {
        if let Some(Some(then)) = &in_front {
            let now = field.text_before_caret(letters);
            return now.is_some_and(|now| ends_with(text, then, &now));
        }
        let now = content(field).ok();
        now.filter(|now| now.as_deref() != before)
            .is_some_and(|now| has_arrived(text, &stays, &now.unwrap_or_default()))
    }
}

const ONLY_BY_HAND: &str = "Windows takes these keys only from a real keyboard.";

/// Whoever says it leaves the computer alone and has to be able to rely on it.
fn lock(signal: &Signal) -> Done {
    const LIMIT: Duration = Duration::from_secs(3);
    signal.check()?;
    // SAFETY: it has no conditions. It only asks for it and does not wait.
    let asked = unsafe { LockWorkStation() };
    match asked.is_ok() && wait_until(LIMIT, crate::session::is_locked) {
        true => Ok(None),
        false => Err(Trouble::Failed("Windows did not lock.".into())),
    }
}

fn shows(field: &Element, text: &str) -> bool {
    let now = content(field).ok().flatten();
    now.is_some_and(|it| is_same_text(&it, text))
}

fn cannot_select() -> Trouble {
    Trouble::Failed("The old text could not be selected.".into())
}
