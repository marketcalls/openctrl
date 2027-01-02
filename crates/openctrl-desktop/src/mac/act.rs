//! Carries out what was approved. Whatever it sends goes to the control that was judged, or nowhere.

use super::ax::{Element, Failed, Value, sure};
use super::dates;
use super::files::FILE_MANAGER;
use super::find::{Aim, Found, is_inside, switched_off, unknown_keyboard};
use super::input::{self, Button, Event, Input, half_done, held, key, typing};
use super::keys::{Piece, code, pieces, plain, position};
use super::kind::Part;
use super::page::overlap;
use super::pixels::same_around;
use super::pointer::{drag, drag_between, draw, hover, middle, send_mouse, spot_on};
use super::read::{LONGEST_READ, Limits, MOST_READ, READ, place, read};
use super::selected::{in_list, selected_in};
use super::system::{self, is_front, running};
use super::tree::{self, takes_text};
use super::typed::{NOT_SELECTED, ONLY_IN_FIELDS, has_arrived, holds, in_one_piece, is_code};
use super::watch::{Watch, listen};
use super::window::is_window;
use super::{
    LOOK, MOST_NODES, Mac, around, arrange as places, dials, focus, front_window, kind, layout,
    more, picture,
};
use crate::apps;
use crate::closing::{ASKS, ASKS_BEHIND, ENDS, still_open};
use crate::hands::until_they_pause;
use crate::keep::{before_keys, lend_words};
use crate::screenshot::Whose;
use crate::seen::focus::no_focus;
use crate::seen::number::{is_between, number_in};
use crate::seen::places::{in_full_screen, no_other_display, stays};
use crate::seen::shown::{Wanted, settle, until_shown};
use crate::seen::terminal;
use crate::stop::TypingSecret;
use openctrl_core::action::{Action, Click, Direction, Keys, Position};
use openctrl_core::drawing::Spot;
use openctrl_core::passage::{caret_after, only_place};
use openctrl_core::screen::{Control, Place, Role, Signal, Trouble};
use std::ops::Range;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// An app that is slow, such as an editor on a page, pastes a long text in this time.
pub(super) const PASTES: Duration = Duration::from_secs(2);
/// How long to wait for a sign that something has worked.
pub(super) const SIGN: Duration = Duration::from_millis(800);
/// How long an app may be busy with what it was sent.
const BUSY: Duration = Duration::from_secs(4);
/// A large app stores its work before it closes.
const CLOSES: Duration = Duration::from_secs(if cfg!(test) { 6 } else { 15 });
/// An app that starts for the first time is slow.
const START: Duration = Duration::from_secs(20);
/// So that content that loads while scrolling can follow.
const WHEEL_STEP: f32 = 400.0;
/// Around a point that is clicked, in points.
const REACH: f32 = 24.0;

pub(super) type Done = Result<Option<String>, Trouble>;

impl Mac {
    pub(super) fn carry_out(&mut self, found: &Found, whose: Whose, signal: &Signal) -> Done {
        match &found.action {
            Action::OpenApp(_) => self.open_app(found, signal),
            Action::OpenUrl(address) => {
                signal.check()?;
                let (send, answer) = channel();
                apps::visit(address, move |outcome| drop(send.send(outcome)));
                opened(&answer, signal)?;
                // The next step looks at what is in front.
                let browser = system::chosen_browser();
                browser.map_or(Ok(()), |it| self.until_in_front(&it, signal))?;
                Ok(None)
            }
            Action::OpenFolder(folder) => self.open_folder(found, *folder, signal),
            Action::CloseApp(_) => self.close_app(found, signal),
            Action::EndApp(_) => end_app(found, signal),
            Action::FocusWindow(_) => self.focus_window(found, signal),
            Action::Arrange(_, position) => {
                let beside = match position {
                    Position::RightOf(other) => {
                        let other = self.windows.element(*other).ok_or(Trouble::Gone)?;
                        Some(place_of(other))
                    }
                    _ => None,
                };
                arrange(found, beside, *position, signal)
            }
            Action::Adjust(dial) => {
                dials::turn(*dial, whose, || self.screenshot(whose, signal), signal)
            }
            Action::Photograph(..) => {
                let place = found.window.as_ref().map(place_of);
                if place == Some(Place::default()) {
                    return Err(Trouble::Gone);
                }
                dials::photograph(found.target.app.pid, place, whose, signal).map(Some)
            }
            Action::Menu(_) => {
                found.has_same_focus()?;
                found.ready(signal)?;
                after_sending(found.element()?.perform("AXPress"), &found.owner())
            }
            Action::ShowMenu(names) => show_menu(found, !names.is_empty(), signal),
            Action::WaitFor(words, limit) => self.wait_for(found, words, *limit, signal),
            Action::ClickAt { x, y, how } => self.click_at(found, (*x, *y), *how, signal),
            Action::DragAt { from, to } => {
                let ends = [*from, *to];
                let is_the_same = || self.looks_the_same(found, &ends).map(|()| (*from, *to));
                drag_between(found, is_the_same, signal)
            }
            Action::Press(_) => press(found, signal),
            Action::Also(_) => more::add(found, signal),
            Action::DoubleClick(_) => click(found, Button::Left, 2, signal),
            Action::RightClick(_) => right_click(found, signal),
            Action::SetValue(_, value) => set_value(found, value, self.watch.as_ref(), signal),
            Action::Type(_, text) => type_text(found, text, self.watch.as_ref(), signal),
            Action::Replace { old, new, .. } => {
                replace_words(found, old, new, self.watch.as_ref(), signal)
            }
            Action::Select(_, words) => Chosen::new(found, words, signal).map(|_| None),
            Action::Key(_, keys) => press_keys(found, keys, self.watch.as_ref(), signal),
            Action::ReadText(_) => read_text(found).map(Some),
            Action::Scroll {
                direction, pages, ..
            } => scroll(found, *direction, *pages, signal),
            Action::Draw(_, drawing) => draw(found, drawing, signal),
            Action::Hover(_) => hover(found, signal),
            Action::Drag { .. } => drag(found, signal),
        }
    }

    fn open_app(&mut self, found: &Found, signal: &Signal) -> Done {
        let path = found.path.as_deref().ok_or(Trouble::Gone)?;
        signal.check()?;
        let (send, answer) = channel();
        apps::open(path, move |outcome| drop(send.send(outcome)));
        opened(&answer, signal)?;
        self.until_in_front(path, signal).map(|()| None)
    }

    /// The system says that an app is open a little before it is in front.
    pub(super) fn until_in_front(&self, app: &Path, signal: &Signal) -> Result<(), Trouble> {
        let app = system::real_place(app);
        let is_here = || {
            let front = self.front_pid().ok().and_then(system::program);
            front.is_some_and(|it| it.starts_with(&app))
        };
        let end = Instant::now() + SIGN * 3;
        while !is_here() && Instant::now() < end {
            signal.check()?;
            listen(Duration::from_millis(50));
        }
        Ok(())
    }

    fn focus_window(&mut self, found: &Found, signal: &Signal) -> Done {
        let window = found.window.as_ref().ok_or(Trouble::Gone)?;
        self.bring(window, found, signal).map(|()| None)
    }

    /// Puts this window of the app in front.
    fn bring(&self, window: &Element, found: &Found, signal: &Signal) -> Result<(), Trouble> {
        signal.check()?;
        // Each of them alone is not enough for some apps, so only the result counts.
        let _ = window.set("AXMinimized", &Value::Flag(false));
        let _ = found.app.set("AXFrontmost", &Value::Flag(true));
        let _ = window.perform("AXRaise");
        let _ = window.set("AXMain", &Value::Flag(true));
        let end = Instant::now() + SIGN * 2;
        loop {
            let front = self.front_pid();
            // With a question on it, the question has the focus.
            let has_focus = || {
                let focused = found.app.one("AXFocusedWindow");
                focused.is_some_and(|it| is_inside(&it, window))
            };
            if front == Ok(found.target.app.pid) && has_focus() {
                return Ok(());
            }
            if Instant::now() > end {
                let name = front.map_or(String::new(), |pid| running(pid).name);
                return Err(Trouble::LostFocus(name));
            }
            signal.check()?;
            listen(Duration::from_millis(30));
        }
    }

    /// Until these words are somewhere in the window, or in another one of the same app that has come to the front. An app that
    /// has just started may have no window yet.
    fn wait_for(&mut self, found: &Found, words: &str, limit: Duration, signal: &Signal) -> Done {
        let words = kind::tidy(words, usize::MAX).to_lowercase();
        let end = Instant::now() + limit;
        loop {
            signal.check()?;
            self.session.is_open()?;
            // The rules have judged only the old place, so nothing of the new one is read.
            if let Ok(front) = self.front_pid()
                && front != found.target.app.pid
            {
                return Err(Trouble::LostFocus(running(front).name));
            }
            let is_there = front_window(&found.app).and_then(|front| {
                let judged = found.window.as_ref();
                let focus = found.app.one("AXFocusedUIElement");
                let other = front.as_ref().filter(|it| Some(*it) != judged);
                for window in other.into_iter().chain(judged) {
                    if shows(&found.target.app.id, window, focus.as_ref(), &words)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            });
            match is_there {
                Ok(true) => return Ok(None),
                // Busy with exactly what the person waits for.
                Ok(false) | Err(Failed::NoAnswer | Failed::Gone) => {}
                Err(failed) => return Err(failed.into()),
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Trouble::Failed("It did not appear in time.".into()));
            }
            // The next change of the app is the signal. Not every app reports all of them, so look again now and then.
            let wait = left.min(Duration::from_millis(250));
            match &self.watch {
                Some(watch) => drop(watch.listen(wait)),
                None => listen(wait),
            }
        }
    }

    fn click_at(&self, found: &Found, (x, y): Spot, how: Click, signal: &Signal) -> Done {
        self.looks_the_same(found, &[(x, y)])?;
        let (button, times) = match how {
            Click::Once => (Button::Left, 1),
            Click::Twice => (Button::Left, 2),
            Click::Right => (Button::Right, 1),
        };
        send_clicks(found, button, x, y, times, signal)
    }

    /// Whether the window still looks like in the last picture around these points.
    fn looks_the_same(&self, found: &Found, spots: &[Spot]) -> Result<(), Trouble> {
        let no_picture = || Trouble::Failed("There is no picture of this place.".into());
        let newest = self.kept.back().ok_or_else(no_picture)?;
        let (before, place) = newest.pixels.as_ref().ok_or_else(no_picture)?;
        let pid = found.target.app.pid;
        let owner = found.window.as_ref().and_then(Element::pid).unwrap_or(pid);
        let now = picture::capture(&[pid, owner], *place).ok_or_else(no_picture)?;
        let scale = before.width as f32 / place.width.max(1.0);
        let at = |it: f32, from: f32| ((it - from) * scale).max(0.0) as usize;
        let reach = (REACH * scale) as usize;
        let is_same = spots.iter().all(|(x, y)| {
            let (column, row) = (at(*x, place.x), at(*y, place.y));
            same_around(before, &now.pixels, column, row, reach)
        });
        is_same.then_some(()).ok_or(Trouble::Gone)
    }
}

/// A window of openctrl itself can be the active one, such as its settings. Then the app comes to the front first, but only for
/// what goes to a window.
pub(super) fn give_way(found: &Found, signal: &Signal) -> Result<(), Trouble> {
    let is_sent = matches!(
        found.aim,
        Aim::Control(..) | Aim::Point(..) | Aim::Menu(..) | Aim::Bar(..) | Aim::Front(_)
    );
    let pid = found.target.app.pid;
    if !is_sent || matches!(found.action, Action::ReadText(_)) || !system::is_kept_behind(pid) {
        return Ok(());
    }
    until_they_pause(signal)?;
    signal.check()?;
    let _ = found.app.set("AXFrontmost", &Value::Flag(true));
    if wait_until(SIGN * 2, || is_front(pid) || signal.check().is_err()) {
        return signal.check();
    }
    Err(Trouble::LostFocus(running(std::process::id()).name))
}

impl Found {
    pub(super) fn element(&self) -> Result<&Element, Trouble> {
        self.element.as_ref().ok_or(Trouble::Gone)
    }

    pub(super) fn control(&self) -> Result<&Control, Trouble> {
        self.target.control.as_ref().ok_or(Trouble::Gone)
    }

    /// Whether the app and the window that were judged are still the ones in front.
    pub(super) fn is_in_front(&self) -> Result<(), Trouble> {
        let pid = self.target.app.pid;
        let keyboard = Element::whole_system().one("AXFocusedApplication");
        let holder = keyboard.and_then(|it| it.pid());
        let holder = holder.filter(|it| system::is_worked_in(*it));
        let in_front = holder.map_or_else(|| is_front(pid), |it| it == pid);
        if !in_front {
            let name = holder.map_or("another app".into(), |it| running(it).name);
            return Err(Trouble::LostFocus(name));
        }
        let window = front_window(&self.app)?;
        if window != self.window {
            let title = window.and_then(|it| it.text("AXTitle"));
            return Err(Trouble::LostFocus(title.unwrap_or_default()));
        }
        Ok(())
    }

    /// Directly before anything that is not sent as a key or a click. Those are checked one by one.
    pub(super) fn ready(&self, signal: &Signal) -> Result<(), Trouble> {
        self.is_in_front()?;
        signal.check()
    }

    /// Whether a command in the menu bar would still go to where the focus was when it was judged.
    fn has_same_focus(&self) -> Result<(), Trouble> {
        let now = focus(&self.app)?;
        if now == self.focus.as_ref().map(|it| it.element.clone()) {
            return Ok(());
        }
        let name = now.and_then(|it| it.text("AXTitle"));
        Err(Trouble::LostFocus(name.unwrap_or_default()))
    }

    /// Whether a key would arrive in the control that was judged. `anywhere` also accepts a window in which nothing has the focus.
    fn has_keys(&self, anywhere: bool) -> Result<(), Trouble> {
        self.is_in_front()?;
        let element = self.element()?;
        let nowhere = |focus: &Element| Some(focus) == self.window.as_ref();
        match self.app.get("AXFocusedUIElement") {
            Ok(Value::One(focus)) if is_inside(&focus, element) => Ok(()),
            Ok(Value::One(focus)) if self.is_chosen_in(&focus) => Ok(()),
            Ok(Value::One(focus)) if !nowhere(&focus) => {
                let name = focus.text("AXTitle").filter(|it| !it.is_empty());
                let name = name.or_else(|| focus.text("AXDescription"));
                Err(Trouble::LostFocus(name.unwrap_or_default()))
            }
            Err(Failed::NoAnswer) => Err(Trouble::NoAnswer),
            Ok(_) | Err(Failed::Unknown) if anywhere => Ok(()),
            _ => Err(Trouble::LostFocus(String::new())),
        }
    }

    /// The list around the control, if it is an entry of it, such as a file, and not a button beside the name of one.
    fn list_of_entry(&self) -> Option<(Element, Element)> {
        let control = self.control().ok()?;
        let is_entry = control.role == Role::Row || control.in_list;
        in_list(self.element().ok().filter(|_| is_entry)?).ok()?
    }

    /// Whether this is the list with the keyboard, and the control one of the entries that are selected there. No entry can have
    /// the keyboard itself.
    fn is_chosen_in(&self, focus: &Element) -> bool {
        self.list_of_entry().is_some_and(|(list, entry)| {
            let rows = selected_in(&list).unwrap_or_default();
            list == *focus && rows.iter().any(|it| is_inside(it, &entry))
        })
    }

    /// Puts the focus into the control. Gives back whether it was somewhere else before.
    fn take_focus(&self, anywhere: bool, signal: &Signal) -> Result<bool, Trouble> {
        let element = self.element()?;
        let first = self.has_keys(anywhere);
        if !matches!(first, Err(Trouble::LostFocus(_))) {
            return first.map(|()| false);
        }
        self.ready(signal)?;
        let set = element.set("AXFocused", &Value::Flag(true));
        if set.is_ok() && wait_until(SIGN / 2, || self.has_keys(false).is_ok()) {
            return Ok(true);
        }
        if takes_text(self.control()?.role) {
            click(self, Button::Left, 1, signal)?;
            if wait_until(SIGN / 2, || self.has_keys(false).is_ok()) {
                return Ok(true);
            }
        }
        if let Some((list, _)) = self.list_of_entry()
            && list.set("AXFocused", &Value::Flag(true)).is_ok()
            && wait_until(SIGN / 2, || self.has_keys(false).is_ok())
        {
            return Ok(true);
        }
        match self.has_keys(false) {
            // Nothing came to the front, and whoever hears that tries the same control again.
            Err(Trouble::LostFocus(other)) if self.is_in_front().is_ok() => {
                Err(no_focus(&self.control()?.name, &other))
            }
            keys => keys.map(|()| true),
        }
    }

    /// The same, but whatever is typed next adds to what is in the field. A field with one line selects all of its text when it
    /// gets the focus, and the next letter would replace that. Nothing is known about what is in a password field, so there it
    /// stays like that.
    fn take_focus_at_end(&self, anywhere: bool, signal: &Signal) -> Result<(), Trouble> {
        if !self.take_focus(anywhere, signal)? {
            return Ok(());
        }
        let (element, role) = (self.element()?, self.control()?.role);
        // What is typed in a terminal always goes to where its caret is, whatever is selected.
        if !takes_text(role) || role == Role::PasswordField || terminal::is_in(&self.target) {
            return Ok(());
        }
        let end = Value::Range(length(&own_text(element)?), 0);
        if end == Value::Range(0, 0) {
            return Ok(());
        }
        self.has_keys(false)?;
        signal.check()?;
        let set = element.set("AXSelectedTextRange", &end);
        let is_there = || element.get("AXSelectedTextRange") == Ok(end.clone());
        // One with several lines selects nothing by itself.
        if set.is_ok() && wait_until(SIGN / 2, is_there) || role == Role::TextArea {
            return Ok(());
        }
        let why =
            "The text in this field would be replaced. Set the whole text of the field instead.";
        Err(Trouble::Failed(why.into()))
    }

    /// The process that the control belongs to, as far as the system says.
    fn owner_pid(&self) -> u32 {
        let owner = self.element.as_ref().and_then(Element::pid);
        owner.unwrap_or(self.target.app.pid)
    }

    /// The process that has to take in what is sent to the control.
    pub(super) fn owner(&self) -> Element {
        Element::app(self.owner_pid())
    }

    /// The process that gets the keys. For a window to open or save a file it is not the app itself.
    fn key_pid(&self) -> u32 {
        let is_dialog = self.target.window.as_ref().is_some_and(|it| it.dialog);
        let focus = is_dialog.then(|| self.app.one("AXFocusedUIElement"));
        let panel = focus.flatten().and_then(|it| system::panel_with(&it));
        panel.unwrap_or_else(|| self.owner_pid())
    }

    fn send_key(
        &self,
        input: Input,
        anywhere: bool,
        watch: Option<&Watch>,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let wait = |limit| hears(watch, limit);
        forget(wait);
        self.post_key(&[input], anywhere, signal)?;
        settle(wait);
        Ok(())
    }

    fn post_key(&self, input: &[Input], anywhere: bool, signal: &Signal) -> Result<(), Trouble> {
        let pid = self.key_pid();
        let check = || self.has_keys(anywhere);
        input::send(input, signal, check, |event| input::post(event, pid, None))
    }

    /// `replaced` is how much of the old text is selected.
    fn send(
        &self,
        text: &str,
        replaced: usize,
        watch: Option<&Watch>,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let has_lines = self.control()?.role == Role::TextArea;
        // A terminal takes a text with line breaks over the clipboard in its own way.
        let is_fit = has_lines && (is_code(text) || !terminal::is_in(&self.target));
        if let Some((body, keys)) = in_one_piece(text).filter(|_| is_fit)
            && let Some(sent) = self.paste(body, signal)
        {
            sent?;
            let behind = self.send_text(&pieces(keys), false, 0, watch, signal);
            return behind.map_err(|trouble| half_done(true, trouble));
        }
        self.send_text(&pieces(text), false, replaced, watch, signal)
    }

    /// In one piece, see [`in_one_piece`]. Nothing if it has to be typed all the same.
    fn paste(&self, text: &str, signal: &Signal) -> Option<Result<(), Trouble>> {
        let (code, needs_shift) = code("v", &layout::current()?)?;
        let element = self.element().ok()?;
        let before = content(element).ok()?;
        let selected = element.get("AXSelectedTextRange").ok();
        let stays = without_selected(before.as_deref().unwrap_or_default(), selected);
        let lent = lend_words(&plain(text))?;
        let keys = input::Held {
            main: true,
            shift: needs_shift,
            ..input::Held::default()
        };
        if let Err(trouble) = self.post_key(&[key(code, keys, None)], false, signal) {
            // It may have gone out all the same.
            match trouble {
                Trouble::Unclear => lent.give_back_later(),
                _ => lent.give_back(),
            }
            return Some(Err(trouble));
        }
        let is_there = || {
            let now = content(element).ok().filter(|now| *now != before);
            now.is_some_and(|now| has_arrived(text, &stays, &now.unwrap_or_default()))
        };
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

    /// One key after the other. An app takes a key when it has time for it, and gives it to whatever has the focus by then.
    /// Nobody can call it back, not even with Stop. That the app answers proves nothing, because it also answers while keys
    /// are waiting. So the next one goes out only when the field shows the one before. That makes at most one key on its way,
    /// with at most 20 letters that arrive together and in one field.
    ///
    /// `is_secret` is for a field that is never read, or shows only later what is in it. There the next key waits for any change
    /// in the app, and at most as long as [`settle`] does. An app that needs longer than that for one key gets the next one
    /// before. `replaced` is how much of the old text is selected, because the first key takes its place.
    fn send_text(
        &self,
        pieces: &[Piece],
        is_secret: bool,
        mut replaced: usize,
        watch: Option<&Watch>,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let element = self.element()?;
        let read = || Ok(content(element)?);
        let mut begun = false;
        for piece in pieces {
            let one = || {
                let before = match piece {
                    Piece::Text(_) if !is_secret => read()?,
                    _ => None,
                };
                let wait = |limit| hears(watch, limit);
                forget(wait);
                self.post_key(&typing(std::slice::from_ref(piece)), false, signal)?;
                match (piece, before) {
                    // It writes its lines anew, so only that something has come says anything.
                    (Piece::Text(_), Some(before)) if terminal::is_in(&self.target) => {
                        let has_come = || read().is_ok_and(|now| now.as_ref() != Some(&before));
                        match wait_until(SIGN, has_come) {
                            true => Ok(()),
                            false => Err(Trouble::Unclear),
                        }
                    }
                    (Piece::Text(text), Some(before)) => {
                        let wanted = Wanted::new(&before, text, replaced);
                        until_shown(&wanted, read, wait, signal)
                    }
                    _ => {
                        settle(wait);
                        Ok(())
                    }
                }
            };
            one().map_err(|trouble| half_done(begun, trouble))?;
            (begun, replaced) = (true, 0);
        }
        Ok(())
    }
}

/// What changed until now says nothing about the key that comes next. An app that never stops talking is not listened to without end.
fn forget(wait: impl Fn(Duration) -> bool) {
    (0..20).find(|_| !wait(Duration::ZERO));
}

/// Until the app says that something has changed, and at most this long.
fn hears(watch: Option<&Watch>, limit: Duration) -> bool {
    let Some(watch) = watch else {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            listen(end.saturating_duration_since(Instant::now()));
        }
        return false;
    };
    watch.hears(limit)
}

/// What came of something that was sent.
///
/// An app that opens a question answers only after it is closed, so no answer in time is normal. It takes in what it is sent in
/// order. So once it answers a later question, it has got this.
pub(super) fn after_sending(sent: Result<(), Failed>, app: &Element) -> Done {
    match sent {
        Ok(()) => Ok(None),
        Err(Failed::NotPermitted) => Err(Failed::NotPermitted.into()),
        Err(Failed::NoAnswer) => {
            let end = Instant::now() + BUSY;
            while Instant::now() < end {
                if app.get("AXRole").is_ok() {
                    return Ok(None);
                }
                listen(Duration::from_millis(50));
            }
            Err(Trouble::Unclear)
        }
        // Some apps say that they do not know an action, and do it.
        Err(_) => Err(Trouble::Unclear),
    }
}

pub(super) fn wait_until(limit: Duration, mut is_so: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    loop {
        // Also after a pause of the whole computer, there is a last look.
        let is_over = Instant::now() > end;
        if is_so() {
            return true;
        }
        if is_over {
            return false;
        }
        listen(Duration::from_millis(15));
    }
}

fn opened(answer: &Receiver<apps::Outcome>, signal: &Signal) -> Done {
    let end = Instant::now() + START;
    loop {
        match answer.try_recv() {
            Ok(outcome) => return outcome.map(|()| None).map_err(Trouble::Failed),
            Err(_) if Instant::now() > end => return Err(Trouble::Unclear),
            Err(_) => listen(Duration::from_millis(30)),
        }
        // It cannot be called back, but whoever pressed Stop must not have to wait for it.
        if signal.check() == Err(Trouble::Stopped) {
            return Err(Trouble::Stopped);
        }
    }
}

fn is_behind(trouble: Trouble) -> Trouble {
    match trouble {
        Trouble::LostFocus(_) => Trouble::Failed(ASKS_BEHIND.into()),
        other => other,
    }
}

impl Mac {
    /// Asks the app to quit, and shows what it asks.
    fn close_app(&self, found: &Found, signal: &Signal) -> Done {
        let done = close_app(found, signal)?;
        if done.is_some()
            && self.front_pid() != Ok(found.target.app.pid)
            && let Some(window) = question(&found.app)
        {
            self.bring(&window, found, signal).map_err(is_behind)?;
        }
        Ok(done)
    }
}

/// Asks the app to quit, as its own menu does.
fn close_app(found: &Found, signal: &Signal) -> Done {
    if found.target.app.id == FILE_MANAGER {
        return close_windows(found, signal);
    }
    let pid = found.target.app.pid;
    let started = system::started(pid);
    // One that has been there all along is no answer.
    let before = question(&found.app);
    signal.check()?;
    if !system::quit(pid).ok_or(Trouble::Gone)? {
        return Err(Trouble::Failed("The app did not take the request.".into()));
    }
    let has_ended = || system::started(pid) != started;
    let asks = || question(&found.app).is_some_and(|it| before.as_ref() != Some(&it));
    // The person may speak meanwhile, to answer a question. Nothing more is sent, so only Stop counts.
    let is_stopped = || signal.check() == Err(Trouble::Stopped);
    wait_until(CLOSES, || has_ended() || asks() || is_stopped());
    if has_ended() {
        Ok(None)
    } else if asks() {
        Ok(Some(ASKS.into()))
    } else if is_stopped() {
        Err(Trouble::Stopped)
    } else {
        Err(Trouble::Failed(still_open(&found.target.app, None)))
    }
}

/// The system does it, and the app cannot save anything.
fn end_app(found: &Found, signal: &Signal) -> Done {
    let pid = found.target.app.pid;
    let started = system::started(pid);
    signal.check()?;
    if !system::end(pid).ok_or(Trouble::Gone)? {
        return Err(Trouble::Failed("The system did not end the app.".into()));
    }
    let has_ended = wait_until(ENDS, || system::started(pid) != started);
    has_ended.then_some(None).ok_or(Trouble::Unclear)
}

/// The window of the app that has to be answered before anything else, if there is one.
fn question(app: &Element) -> Option<Element> {
    let window = app.one("AXFocusedWindow")?;
    let text = |name| window.text(name).unwrap_or_default();
    let part = kind::kind(&text("AXRole"), &text("AXSubrole"), "").1;
    let is_one = part == Part::Dialog || window.flag("AXModal") == Some(true);
    is_one.then_some(window)
}

/// The file manager also shows what lies on the desktop, so it has to go on. Whoever closes it means its windows.
fn close_windows(found: &Found, signal: &Signal) -> Done {
    let mut windows = found.app.sure_many("AXWindows")?;
    windows.retain(is_window);
    if windows.is_empty() {
        return Err(Trouble::Failed("It has no window open.".into()));
    }
    for window in &windows {
        let button = window.one("AXCloseButton");
        if let Some(button) = button.filter(|it| it.flag("AXEnabled") != Some(false)) {
            signal.check()?;
            after_sending(button.perform("AXPress"), &found.app)?;
        }
    }
    let are_gone = || {
        let left = found.app.sure_many("AXWindows");
        left.is_ok_and(|left| !windows.iter().any(|it| left.contains(it)))
    };
    let closed = wait_until(SIGN * 2, are_gone);
    closed.then_some(None).ok_or(Trouble::Unclear)
}

/// `beside` is the place of the window whose display counts, if that is another one.
fn arrange(found: &Found, beside: Option<Place>, position: Position, signal: &Signal) -> Done {
    let window = found.window.as_ref().ok_or(Trouble::Gone)?;
    if let Position::FullScreen | Position::NoFullScreen = position {
        return full_screen(found, position == Position::FullScreen, signal);
    }
    if window.flag("AXFullScreen") == Some(true) {
        return Err(in_full_screen());
    }
    signal.check()?;
    if position == Position::Minimized {
        after_sending(window.set("AXMinimized", &Value::Flag(true)), &found.app)?;
        let is_gone = || window.flag("AXMinimized") == Some(true);
        return if wait_until(SIGN * 2, is_gone) {
            Ok(None)
        } else {
            Err(Trouble::Unclear)
        };
    }
    if window.flag("AXMinimized") == Some(true) {
        after_sending(window.set("AXMinimized", &Value::Flag(false)), &found.app)?;
        wait_until(SIGN, || window.flag("AXMinimized") == Some(false));
    }
    let now = || place_of(window);
    let before = now();
    let no_display = || match position {
        Position::NextDisplay => no_other_display(),
        _ => Trouble::Failed("There is no display for this window.".into()),
    };
    let on = beside.unwrap_or(before);
    let goal = places::goal(on, &places::displays(), position).ok_or_else(no_display)?;
    let size = Value::Size(goal.width.into(), goal.height.into());
    let corner = |x: f32| Value::Point(x.into(), goal.y.into());
    // The new size may only fit at the new place, and the new place only with the new size. Only the result counts.
    let _ = window.set("AXSize", &size);
    let _ = window.set("AXPosition", &corner(goal.x));
    let _ = window.set("AXSize", &size);
    // Displays can stand above each other.
    let stays = !matches!(position, Position::NextDisplay | Position::RightOf(_));
    let is_high = |it: Place| stays || (it.y - goal.y).abs() < NEAR;
    let is_there = |it: Place| is_near(it, goal) && is_high(it);
    let after = at_rest(now, before, is_there);
    let wide = after.width - goal.width;
    let x = match position {
        // It cannot get this narrow. Then it reaches over the middle and not over the edge.
        Position::Right | Position::RightOf(_) if wide > 1.0 => goal.x - wide,
        _ => goal.x,
    };
    if after == before && !is_there(before) {
        return Err(Trouble::Failed("This window cannot be moved.".into()));
    }
    if (after.x - x).abs() >= NEAR {
        let _ = window.set("AXPosition", &corner(x));
        at_rest(now, after, |it| is_near(it, Place { x, ..after }));
    }
    Ok(None)
}

/// The system takes about a second to show how the window grows or shrinks.
const GROWS: Duration = Duration::from_secs(4);

fn full_screen(found: &Found, wanted: bool, signal: &Signal) -> Done {
    let window = found.window.as_ref().ok_or(Trouble::Gone)?;
    let now = || window.flag("AXFullScreen");
    match now() {
        None => return Err(Trouble::Failed("This window has no full screen.".into())),
        Some(now) if now == wanted => return Ok(None),
        Some(_) => {}
    }
    signal.check()?;
    after_sending(window.set("AXFullScreen", &Value::Flag(wanted)), &found.app)?;
    if !wait_until(GROWS, || now() == Some(wanted)) {
        return Err(stays(!wanted));
    }
    // Whoever puts it on one half next must not do that while it still shrinks.
    until_still(|| place_of(window), GROWS);
    Ok(None)
}

/// Until a window has not moved for a moment.
fn until_still(now: impl Fn() -> Place, limit: Duration) {
    const STILL: Duration = Duration::from_millis(300);
    let end = Instant::now() + limit;
    let (mut last, mut since) = (now(), Instant::now());
    while since.elapsed() < STILL && Instant::now() < end {
        listen(Duration::from_millis(20));
        let next = now();
        if next != last {
            (last, since) = (next, Instant::now());
        }
    }
}

/// What is a little off, because a window can only grow in steps, is as good as there.
const NEAR: f32 = 2.0;

fn is_near(a: Place, b: Place) -> bool {
    (a.x - b.x).abs() < NEAR && (a.width - b.width).abs() < NEAR
}

/// The place of a window that was moved, once it is at the goal or moves no more. Some apps let it glide there, and until it
/// begins they tell the old place.
fn at_rest(now: impl Fn() -> Place, before: Place, is_there: impl Fn(Place) -> bool) -> Place {
    const RESTS: Duration = Duration::from_millis(150);
    let end = Instant::now() + SIGN;
    let (mut last, mut since) = (now(), Instant::now());
    while !is_there(last) && Instant::now() < end {
        if last != before && since.elapsed() > RESTS {
            break;
        }
        listen(Duration::from_millis(20));
        let next = now();
        if next != last {
            (last, since) = (next, Instant::now());
        }
    }
    last
}

fn show_menu(found: &Found, opens: bool, signal: &Signal) -> Done {
    let menu = found.element()?;
    found.ready(signal)?;
    if opens {
        after_sending(menu.perform("AXPress"), &found.owner())?;
    } else {
        for inside in menu.many("AXChildren") {
            after_sending(inside.perform("AXCancel"), &found.owner())?;
        }
    }
    let is_open = || menu.flag("AXSelected") == Some(true);
    if wait_until(SIGN, || is_open() == opens) {
        return Ok(None);
    }
    let why = match opens {
        true => "The menu did not open.",
        false => "The open menu did not close.",
    };
    Err(Trouble::Failed(why.into()))
}

/// Tells whether the menu of this item is still open. Nothing if the item opens another one, or if no menu can be seen.
fn closes(item: &Element, app: &Element) -> Option<impl Fn() -> bool> {
    let is_menu = |it: &Element| it.text("AXRole").as_deref() == Some("AXMenu");
    if item.many("AXChildren").iter().any(is_menu) {
        return None;
    }
    let menu = item.one("AXParent").filter(is_menu)?;
    // The menu of a button belongs to it, and the one after a right click to the app.
    let around: Vec<_> = menu
        .one("AXParent")
        .into_iter()
        .chain([app.clone()])
        .collect();
    let is_open = move || {
        around
            .iter()
            .any(|it| it.many("AXChildren").contains(&menu))
    };
    is_open().then_some(is_open)
}

fn press(found: &Found, signal: &Signal) -> Done {
    let (element, control) = (found.element()?, found.control()?);
    if !control.enabled {
        return Err(switched_off());
    }
    if takes_text(control.role) {
        return found.take_focus_at_end(false, signal).map(|()| None);
    }
    let can_press = element.actions().iter().any(|it| it == "AXPress");
    let can_select = control.role == Role::Row && element.can_set("AXSelected");
    let is_item = control.role == Role::MenuItem;
    let menu = if is_item {
        closes(element, &found.app)
    } else {
        None
    };
    found.ready(signal)?;
    if can_press {
        let done = after_sending(element.perform("AXPress"), &found.owner())?;
        // The item blinks before the menu closes, and only then the app does what was chosen.
        if let Some(is_open) = menu {
            wait_until(SIGN, || !is_open() || signal.check().is_err());
        }
        Ok(done)
    } else if can_select {
        after_sending(
            element.set("AXSelected", &Value::Flag(true)),
            &found.owner(),
        )
    } else {
        click(found, Button::Left, 1, signal)
    }
}

fn right_click(found: &Found, signal: &Signal) -> Done {
    let element = found.element()?;
    if element.actions().iter().any(|it| it == "AXShowMenu") {
        found.ready(signal)?;
        return after_sending(element.perform("AXShowMenu"), &found.owner());
    }
    click(found, Button::Right, 1, signal)
}

fn click(found: &Found, button: Button, times: u8, signal: &Signal) -> Done {
    let control = found.control()?;
    if !control.enabled {
        return Err(switched_off());
    }
    let (x, y) = spot_on(found, found.element()?, control)?;
    send_clicks(found, button, x, y, times, signal)
}

fn send_clicks(found: &Found, button: Button, x: f32, y: f32, times: u8, signal: &Signal) -> Done {
    let clicks = input::clicks(button, x, y, times);
    send_mouse(found, &clicks, x, y, signal).map(|()| None)
}

fn set_value(found: &Found, wanted: &str, watch: Option<&Watch>, signal: &Signal) -> Done {
    let (element, control) = (found.element()?, found.control()?);
    if !control.enabled {
        return Err(switched_off());
    }
    match control.role {
        Role::TextField | Role::TextArea => match date(element)? {
            Some(now) => set_date(found, wanted, now, signal),
            None => replace_text(found, wanted, watch, signal),
        },
        Role::Slider => {
            let number = number_in(wanted)?;
            let end = |name| {
                sure(element.get(name)).map(|it| match it {
                    Some(Value::Number(end)) => Some(end),
                    _ => None,
                })
            };
            is_between(number, end("AXMinValue")?, end("AXMaxValue")?)?;
            found.ready(signal)?;
            after_sending(
                element.set("AXValue", &Value::Number(number)),
                &found.owner(),
            )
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
            press(found, signal)
        }
        _ if found.in_sheet => Err(Trouble::Failed(
            "This cell has no value to set. Type into it instead, which replaces what is in it."
                .into(),
        )),
        _ => Err(Trouble::Failed("This control has no value to set.".into())),
    }
}

/// Whether these words are somewhere in the window.
fn shows(
    app: &str,
    window: &Element,
    focus: Option<&Element>,
    words: &str,
) -> Result<bool, Failed> {
    let limits = Limits {
        until: Instant::now() + LOOK,
        most: MOST_NODES,
        all: false,
        by_row: false,
    };
    let mut read = read(window, focus, &limits)?;
    terminal::to_watch(app, &mut read.nodes);
    Ok(tree::shows(&read.nodes, words))
}

fn is_on(wanted: &str) -> Result<&'static str, Trouble> {
    match wanted.trim().to_lowercase().as_str() {
        "on" | "true" | "yes" | "1" | "checked" | "selected" => Ok("on"),
        "off" | "false" | "no" | "0" | "unchecked" => Ok("off"),
        _ => Err(Trouble::Failed("This control is either on or off.".into())),
    }
}

/// Line breaks look different in every app.
fn is_same_text(a: &str, b: &str) -> bool {
    let plain = |text: &str| text.replace("\r\n", "\n").replace(['\r', '\u{2028}'], "\n");
    plain(a) == plain(b)
}

/// What is in a field. Nothing if it does not say, and an error if it was too busy to.
fn content(field: &Element) -> Result<Option<String>, Failed> {
    Ok(sure(field.get("AXValue"))?.and_then(Value::text))
}

/// The same, but some apps say that an empty field holds the words that only tell what it is for.
fn own_text(field: &Element) -> Result<String, Failed> {
    let content = content(field)?.unwrap_or_default();
    let is_own = field.text("AXPlaceholderValue").as_ref() != Some(&content);
    Ok(if is_own { content } else { String::new() })
}

/// What a field holds that takes a moment and no text.
fn date(field: &Element) -> Result<Option<f64>, Failed> {
    Ok(match sure(field.get("AXValue"))? {
        Some(Value::Date(now)) => Some(now),
        _ => None,
    })
}

/// Only what the words name is changed. A field with a first and a last day goes no further than that and says nothing.
fn set_date(found: &Found, wanted: &str, now: f64, signal: &Signal) -> Done {
    let element = found.element()?;
    let new = dates::read(wanted, now).ok_or_else(|| {
        Trouble::Failed(
            "This field holds a date or a time. Write it like \u{201c}2027-01-15 14:00\u{201d}, or only the day or only the time."
                .into(),
        )
    })?;
    let words = new.clone().text();
    let is_there = || content(element).ok().flatten() == words;
    if is_there() {
        return Ok(None);
    }
    found.ready(signal)?;
    after_sending(element.set("AXValue", &new), &found.owner())?;
    match wait_until(SIGN, is_there) {
        true => Ok(None),
        false => Err(Trouble::Failed(
            "The field did not take this date. It holds another one now, or still the old one."
                .into(),
        )),
    }
}

fn replace_text(found: &Found, wanted: &str, watch: Option<&Watch>, signal: &Signal) -> Done {
    let element = found.element()?;
    let before = content(element)?;
    let is_there = || {
        let now = content(element).ok().flatten();
        now.is_some_and(|it| is_same_text(&it, wanted))
    };
    if is_there() {
        return Ok(None);
    }
    if element.can_set("AXValue") {
        found.ready(signal)?;
        let set = element.set("AXValue", &Value::Text(wanted.into()));
        let is_taken = set.is_ok();
        if set == Err(Failed::NoAnswer) {
            after_sending(set, &found.owner())?;
        }
        // Some fields take the text and change its form, such as a date. That is for the next look to judge. One that says
        // nothing has not changed.
        let has_changed = || {
            let now = content(element).ok().flatten();
            is_there() || now.is_some() && before.is_some() && now != before
        };
        if wait_until(SIGN, has_changed) {
            return Ok(None);
        }
        // Typing it as well could write it twice, and nobody would see that.
        if is_taken && before.is_none() {
            return Err(Trouble::Unclear);
        }
    }
    // The field did not take it that way, so type over what is there.
    found.take_focus(false, signal)?;
    let Some(before) = select_all(found, wanted, signal)? else {
        return Ok(None);
    };
    if wanted.is_empty() {
        let delete = key(BACKSPACE, input::Held::default(), None);
        found.send_key(delete, false, watch, signal)?;
    } else {
        let replaced = before.chars().count();
        found.send(wanted, replaced, watch, signal)?;
    }
    if wait_until(SIGN, is_there) {
        Ok(None)
    } else {
        Err(Trouble::Unclear)
    }
}

/// Selects all that is in the field by now, and gives it back. Nothing if that is the wanted text, because some fields take a
/// text at once and show it late.
fn select_all(found: &Found, wanted: &str, signal: &Signal) -> Result<Option<String>, Trouble> {
    let element = found.element()?;
    let mut now = content(element)?;
    // What comes in while it is being selected is not selected. More than a few times is a field that never rests.
    for _ in 0..3 {
        if now.as_ref().is_some_and(|it| is_same_text(it, wanted)) {
            return Ok(None);
        }
        let all = Value::Range(0, length(now.as_deref().unwrap_or_default()));
        found.has_keys(false)?;
        signal.check()?;
        element
            .set("AXSelectedTextRange", &all)
            .map_err(|_| Trouble::Failed("This field does not let itself be filled in.".into()))?;
        let is_selected = wait_until(SIGN, || {
            element.get("AXSelectedTextRange").as_ref() == Ok(&all)
        });
        let before = std::mem::replace(&mut now, content(element)?);
        if now == before {
            if is_selected {
                return Ok(Some(now.unwrap_or_default()));
            }
            break;
        }
    }
    Err(Trouble::Failed(
        "The old text could not be selected.".into(),
    ))
}

/// Words that are selected.
struct Chosen {
    /// All of the text in the field, and where they stand in it.
    text: String,
    place: Range<usize>,
    /// Where the caret was before, as the system counts it. Nothing if the app does not say so.
    caret: Option<usize>,
}

impl Chosen {
    /// Selects words that the field has only once.
    fn new(found: &Found, words: &str, signal: &Signal) -> Result<Chosen, Trouble> {
        let (element, role) = (found.element()?, found.control()?.role);
        if !takes_text(role) {
            return Err(Trouble::Failed(ONLY_IN_FIELDS.into()));
        }
        let is_new = found.take_focus(false, signal)?;
        // Some fields write their text in another way once they have the focus.
        let text = own_text(element)?;
        let place = only_place(&text, words)?;
        // Where nobody was before, what is typed next is added to the text.
        let caret = match element.get("AXSelectedTextRange") {
            _ if is_new => Some(length(&text)),
            Ok(Value::Range(start, count)) => Some(start + count),
            _ => None,
        };
        let (before, words) = (&text[..place.start], &text[place.clone()]);
        let range = Value::Range(length(before), length(words));
        found.has_keys(false)?;
        signal.check()?;
        let set = element.set("AXSelectedTextRange", &range);
        // Some apps count a picture or a line in another way, and then other words are selected.
        let is_selected = || {
            let selected = element.text("AXSelectedText");
            element.get("AXSelectedTextRange").as_ref() == Ok(&range)
                && selected.is_none_or(|it| is_same_text(&it, words))
        };
        if set.is_ok() && wait_until(SIGN / 2, is_selected) {
            return Ok(Chosen { text, place, caret });
        }
        // Whatever is selected now, nothing may be typed over it later.
        let _ = element.set("AXSelectedTextRange", &Value::Range(length(&text), 0));
        Err(Trouble::Failed(NOT_SELECTED.into()))
    }

    /// Puts the caret back after the words were replaced. Otherwise what somebody says next comes into the middle of a sentence.
    /// Gives back a text if it is there.
    fn put_back(&self, found: &Found, signal: &Signal) -> Option<String> {
        let element = found.element().ok()?;
        let [start, end] = [self.place.start, self.place.end].map(|it| length(&self.text[..it]));
        let now = length(&own_text(element).ok()?);
        let caret = caret_after(self.caret?, start..end, length(&self.text), now)?;
        found.has_keys(false).and_then(|()| signal.check()).ok()?;
        let caret = Value::Range(caret, 0);
        element.set("AXSelectedTextRange", &caret).ok()?;
        let is_there = || element.get("AXSelectedTextRange").as_ref() == Ok(&caret);
        wait_until(SIGN / 2, is_there).then(String::new)
    }
}

fn replace_words(
    found: &Found,
    old: &str,
    new: &str,
    watch: Option<&Watch>,
    signal: &Signal,
) -> Done {
    if let Some(now) = date(found.element()?)? {
        let mut words = content(found.element()?)?.unwrap_or_default();
        words.replace_range(only_place(&words, old)?, new);
        return set_date(found, &words, now, signal);
    }
    let chosen = Chosen::new(found, old, signal)?;
    let (text, place) = (&chosen.text, chosen.place.clone());
    if text[place.clone()] == *new {
        return Ok(chosen.put_back(found, signal));
    }
    if !new.is_empty() {
        type_text(found, new, watch, signal)?;
        return Ok(chosen.put_back(found, signal));
    }
    let left = [&text[..place.start], &text[place.end..]].concat();
    let delete = key(BACKSPACE, input::Held::default(), None);
    found.send_key(delete, false, watch, signal)?;
    // A page may drop a space at the end.
    let is_out = || {
        let now = own_text(found.element()?)?;
        Ok::<_, Trouble>(is_same_text(now.trim_end(), left.trim_end()))
    };
    match wait_until(SIGN, || is_out() == Ok(true)) {
        true => Ok(chosen.put_back(found, signal)),
        false => Err(Trouble::Unclear),
    }
}

const BACKSPACE: u16 = 51;

/// As the system counts it.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The text without what is selected in it, because typing replaces that.
fn without_selected(text: &str, selected: Option<Value>) -> String {
    let Some(Value::Range(start, count)) = selected else {
        return text.into();
    };
    let is_left = |at: usize| at < start || at >= start + count;
    let left = text
        .encode_utf16()
        .enumerate()
        .filter(|(at, _)| is_left(*at));
    String::from_utf16_lossy(&left.map(|it| it.1).collect::<Vec<_>>())
}

fn type_text(found: &Found, text: &str, watch: Option<&Watch>, signal: &Signal) -> Done {
    let element = found.element()?;
    if !takes_text(found.control()?.role) && !found.in_sheet {
        return Err(Trouble::Failed("This control takes no text.".into()));
    }
    // The content of a password field is never read, not even what kind it is.
    if found.control()?.role == Role::TextField
        && let Some(now) = date(element)?
    {
        return set_date(found, text, now, signal);
    }
    let pieces = pieces(text);
    if pieces.is_empty() {
        return Ok(None);
    }
    if found.in_sheet {
        // It may show the text only after Return, and nobody can wait for that. The next look tells what came of it.
        found.take_focus(false, signal)?;
        found.send_text(&pieces, true, 0, watch, signal)?;
        return Ok(None);
    }
    // The content of a password field is never read, not even its length.
    let is_secret = found.control()?.role == Role::PasswordField;
    let _typing = is_secret.then(TypingSecret::begin);
    found.take_focus_at_end(false, signal)?;
    let read = || {
        if is_secret {
            Ok(None)
        } else {
            content(element)
        }
    };
    let before = read()?;
    let selected = before
        .as_ref()
        .and_then(|_| element.get("AXSelectedTextRange").ok());
    let own_text = if is_secret {
        String::new()
    } else {
        own_text(element)?
    };
    let stays = without_selected(&own_text, selected);
    let replaced = own_text.chars().count() - stays.chars().count();
    match is_secret {
        true => found.send_text(&pieces, true, replaced, watch, signal)?,
        false => found.send(text, replaced, watch, signal)?,
    }
    // After Return the field may be empty again, because the message has gone.
    let is_told = terminal::is_in(&found.target);
    let cannot_tell =
        is_told || before.is_none() || !pieces.iter().all(|it| matches!(it, Piece::Text(_)));
    let has_worked = || {
        let now = read().ok().flatten();
        now.is_some_and(|now| Some(&now) != before.as_ref() && holds(&now, &stays))
    };
    if cannot_tell || wait_until(SIGN, has_worked) {
        Ok(None)
    } else {
        Err(Trouble::Unclear)
    }
}

fn press_keys(found: &Found, keys: &Keys, watch: Option<&Watch>, signal: &Signal) -> Done {
    let layout = layout::current().ok_or_else(unknown_keyboard)?;
    let (code, needs_shift) = position(keys, &layout)
        .ok_or_else(|| Trouble::Failed("This keyboard does not have this key.".into()))?;
    if matches!(
        keys.key.to_lowercase().as_str(),
        "return" | "tab" | "escape"
    ) {
        found.take_focus(true, signal)?;
    } else {
        found.take_focus_at_end(true, signal)?;
    }
    before_keys(keys);
    // A list may select something when it gets the focus. Nobody has judged that.
    if found.selected_now(focus(&found.app)?.as_ref())? != found.target.selected {
        return Err(Trouble::Gone);
    }
    let input = key(code, held(keys, needs_shift), None);
    found.send_key(input, true, watch, signal).map(|()| None)
}

fn read_text(found: &Found) -> Result<String, Trouble> {
    let (element, control) = (found.element()?, found.control()?);
    if control.role == Role::PasswordField {
        return Err(Trouble::Failed("openctrl does not read passwords.".into()));
    }
    let text = if takes_text(control.role) {
        let text = content(element)?.unwrap_or_default();
        match terminal::is_in(&found.target) {
            true => terminal::read(&text),
            false => around::beginning(&text, LONGEST_READ),
        }
    } else {
        let limits = Limits {
            by_row: true,
            ..Limits::new(READ, MOST_READ, true)
        };
        let read = read(element, None, &limits)?;
        around::passage(&read, LONGEST_READ)
    };
    Ok(text)
}

fn scroll(found: &Found, direction: Direction, pages: f32, signal: &Signal) -> Done {
    let window = found.target.window.as_ref().ok_or(Trouble::Gone)?;
    let control = found
        .target
        .control
        .as_ref()
        .map_or(window.place, |it| it.place);
    let point = overlap(control, window.place);
    let (x, y) = middle(point.ok_or_else(|| Trouble::Failed("It is out of view.".into()))?);
    let view = found.element.as_ref().and_then(scrolled_by);
    let view = view
        .and_then(|it| overlap(it, window.place))
        .unwrap_or(window.place);
    let inputs = wheel(direction, pages, view, x, y)
        .ok_or_else(|| Trouble::Failed("This is no distance to scroll.".into()))?;
    let under = || found.owner().at(x, y).ok().map(|it| (place_of(&it), it));
    let before = under();
    send_mouse(found, &inputs, x, y, signal)?;
    // Many pages begin to move a moment later. At the end of a page nothing moves, so this is not for long.
    wait_until(SIGN / 2, || under() != before);
    Ok(None)
}

pub(super) fn place_of(element: &Element) -> Place {
    place(element.get("AXPosition").ok(), element.get("AXSize").ok())
}

/// The place of the nearest thing around it that scrolls.
fn scrolled_by(element: &Element) -> Option<Place> {
    let mut next = Some(element.clone());
    for _ in 0..20 {
        let element = next?;
        let role = element.text("AXRole").unwrap_or_default();
        if matches!(role.as_str(), "AXScrollArea" | "AXWebArea") {
            return Some(place_of(&element));
        }
        next = element.one("AXParent");
    }
    None
}

/// Steps of a wheel for a distance in pages of this view.
fn wheel(direction: Direction, pages: f32, view: Place, x: f32, y: f32) -> Option<Vec<Input>> {
    if !(pages > 0.0 && pages <= 50.0) {
        return None;
    }
    let (page, down, right) = match direction {
        Direction::Up => (view.height, -1.0, 0.0),
        Direction::Down => (view.height, 1.0, 0.0),
        Direction::Left => (view.width, 0.0, -1.0),
        Direction::Right => (view.width, 0.0, 1.0),
    };
    let mut left = page * pages;
    let mut inputs = Vec::new();
    while left >= 1.0 {
        let step = left.min(WHEEL_STEP);
        left -= step;
        inputs.push(vec![Event::Wheel {
            x,
            y,
            down: (step * down).round() as i32,
            right: (step * right).round() as i32,
        }]);
    }
    Some(inputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Place = Place {
        x: 0.0,
        y: 0.0,
        width: 300.0,
        height: 1000.0,
    };

    #[test]
    fn half_a_page_is_half_of_what_can_be_seen() {
        let inputs = wheel(Direction::Down, 0.5, VIEW, 1.0, 2.0)
            .unwrap()
            .concat();
        let distances: Vec<_> = inputs
            .iter()
            .map(|event| match event {
                Event::Wheel { down, right, .. } => (*down, *right),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(distances, [(400, 0), (100, 0)]);
        let left = wheel(Direction::Left, 0.1, VIEW, 1.0, 2.0).unwrap();
        assert!(matches!(
            left[0][0],
            Event::Wheel {
                down: 0,
                right: -30,
                ..
            }
        ));
    }

    #[test]
    fn a_distance_that_makes_no_sense_scrolls_nothing() {
        for pages in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e9] {
            assert_eq!(wheel(Direction::Down, pages, VIEW, 0.0, 0.0), None);
        }
    }

    #[test]
    fn a_switch_is_set_and_not_turned_over() {
        assert_eq!(is_on("On"), Ok("on"));
        assert_eq!(is_on("false"), Ok("off"));
        assert!(is_on("maybe").is_err());
    }

    #[test]
    fn only_what_is_selected_may_be_gone_after_typing() {
        let left =
            |start, count| without_selected("Zoë 🎉 party", Some(Value::Range(start, count)));
        assert_eq!(left(0, 0), "Zoë 🎉 party");
        assert_eq!(left(0, 4), "🎉 party");
        assert_eq!(left(4, 3), "Zoë party");
        assert_eq!(left(0, 99), "");
        // If nobody knows what was selected, a text that is gone is not called a success.
        assert_eq!(without_selected("Zoë", None), "Zoë");
    }

    #[test]
    fn a_text_is_the_same_with_other_line_breaks() {
        assert!(is_same_text("a\r\nb\rc", "a\nb\nc"));
        assert!(!is_same_text("a b", "a\nb"));
    }

    #[test]
    fn an_app_that_is_gone_leaves_the_result_unclear() {
        let nobody = Element::app(i32::MAX.cast_unsigned());
        assert_eq!(after_sending(Ok(()), &nobody), Ok(None));
        let unknown = after_sending(Err(Failed::Unknown), &nobody);
        assert_eq!(unknown, Err(Trouble::Unclear));
        let gone = after_sending(Err(Failed::Gone), &nobody);
        assert_eq!(gone, Err(Trouble::Unclear));
    }
}
