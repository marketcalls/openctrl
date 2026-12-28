//! Carries out what was approved. Whatever it sends goes to the control that was judged, or nowhere.

use super::around;
use super::desk::{Desk, LOOK, MOST_NODES};
use super::find::{Found, covered, switched_off, visible};
use super::input::{self, Button, Event, Input, chord, clicks, drag, key, typing, undo_drag};
use super::keys::{Piece, code, pieces};
use super::kind::{self, Part};
use super::menu::{self, How};
use super::names::is_app_window;
use super::picture;
use super::pixels::same_around;
use super::points::{self, arranged, is_a_distance, is_arranged, scrolled};
use super::post::{has_kept_up, is_person_holding, on_keyboard, post, take_part};
use super::read::{Limits, Roots, read};
use super::system::{self, app_of, front_window};
use super::tree::{above, takes_text};
use super::uia::{ABOVE_US, ANSWER, Element, Failed, number};
use super::watch::listen;
use super::{apps, dials};
use openctrl_core::action::{Action, Direction, Keys, Position};
use openctrl_core::screen::{Control, Role, Signal, Trouble};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    GetLastActivePopup, IsZoomed, PostMessageW, SMTO_ABORTIFHUNG, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    SWP_NOZORDER, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos, ShowWindowAsync,
    WM_CLOSE, WS_MAXIMIZEBOX, WS_THICKFRAME,
};
use windows::core::{BSTR, Interface};

/// How long to wait for a sign that something has worked.
const SIGN: Duration = Duration::from_millis(800);
/// How long an app may be busy with what it was sent.
const BUSY: Duration = Duration::from_secs(4);
/// An app that starts for the first time is slow.
const START: Duration = Duration::from_secs(20);
/// Some apps start without a window.
const FIRST_WINDOW: Duration = Duration::from_secs(8);
/// How long an app may take to move the focus after Return or Tab.
const REACTION: Duration = Duration::from_millis(150);
const LONGEST_TEXT: usize = 20_000;
/// Around a point that is clicked, in points.
const REACH: f32 = 24.0;
const BACKSPACE: u16 = 0x08;

type Done = Result<Option<String>, Trouble>;

impl Desk {
    pub fn carry_out(&mut self, found: &Found, signal: &Signal) -> Done {
        self.give_way(found, signal)?;
        match &found.action {
            Action::OpenApp(_) => self.open_app(found, signal),
            Action::OpenUrl(address) => {
                signal.check()?;
                take_part();
                let (send, answer) = channel();
                apps::visit(address, move |outcome| drop(send.send(outcome)));
                opened(&answer, signal)
            }
            Action::CloseApp(_) => close_app(found, signal),
            Action::FocusWindow(_) => bring(found.window()?, signal).map(|()| None),
            Action::Arrange(_, position) => arrange(found.window()?, *position, signal),
            Action::Adjust(dial) => dials::turn(*dial, signal).map(|()| None),
            Action::Menu(names) => self.choose(found, names, signal),
            Action::WaitFor(words, limit) => self.wait_for(found, words, *limit, signal),
            Action::ClickAt { x, y } => self.click_at(found, *x, *y, signal),
            Action::Press(_) => self.press(found, signal),
            Action::DoubleClick(_) => self.click(found, Button::Left, 2, signal),
            Action::RightClick(_) => self.click(found, Button::Right, 1, signal),
            Action::Hover(_) => {
                let (x, y) = self.middle_of(found, found.element()?)?;
                found
                    .send(&[vec![Event::Move { x, y }]], signal)
                    .map(|()| None)
            }
            Action::Drag { .. } => self.drag(found, signal),
            Action::SetValue(_, value) => self.set_value(found, value, signal),
            Action::Type(_, text) => self.type_text(found, text, signal),
            Action::Key(_, keys) => self.press_keys(found, keys, signal),
            Action::ReadText(_) => self.read_text(found).map(Some),
            Action::Scroll {
                direction, pages, ..
            } => self.scroll(found, *direction, *pages, signal),
        }
    }

    /// A window of openctrl itself can be in front, such as after the person has said yes there.
    fn give_way(&self, found: &Found, signal: &Signal) -> Result<(), Trouble> {
        let is_ours = front_window().is_some_and(|it| system::is_own(app_of(it)));
        match found.window {
            Some(window) if is_ours => bring(window, signal),
            _ => Ok(()),
        }
    }

    fn open_app(&mut self, found: &Found, signal: &Signal) -> Done {
        let path = found.path.as_deref().ok_or(Trouble::Gone)?;
        let id = Some(&found.target.app.id).filter(|it| !it.is_empty());
        let id = id.ok_or(Trouble::Gone)?;
        let before = front_window();
        let windows = system::app_windows();
        let open = windows
            .into_iter()
            .find(|it| self.windows.programs.running(app_of(*it)).id == *id);
        if let Some(window) = open {
            return bring(window, signal).map(|()| None);
        }
        signal.check()?;
        take_part();
        let (send, answer) = channel();
        apps::open(path, move |outcome| drop(send.send(outcome)));
        opened(&answer, signal)?;
        // Windows says that it is open as soon as the program runs. Its window comes later.
        let end = Instant::now() + FIRST_WINDOW;
        while Instant::now() < end {
            signal.check()?;
            let front =
                front_window().filter(|it| Some(*it) != before && !system::is_own(app_of(*it)));
            if front.is_some_and(|it| is_app_window(&system::traits(it))) {
                return Ok(None);
            }
            let new = system::app_windows();
            let new = new
                .into_iter()
                .find(|it| self.windows.programs.running(app_of(*it)).id == *id);
            if let Some(window) = new {
                return bring(window, signal).map(|()| None);
            }
            listen(Duration::from_millis(50));
        }
        Ok(None)
    }

    /// Until these words are somewhere in the window, or in a dialog of the same app.
    fn wait_for(&mut self, found: &Found, words: &str, limit: Duration, signal: &Signal) -> Done {
        let words = kind::tidy(words, usize::MAX).to_lowercase();
        let has_them = |text: &str| kind::tidy(text, usize::MAX).to_lowercase().contains(&words);
        let end = Instant::now() + limit;
        loop {
            signal.check()?;
            let front = self.front();
            let read = front.and_then(|front| match front.app.pid == found.target.app.pid {
                true => self.read(&front),
                false => Err(Trouble::LostFocus(front.app.name)),
            });
            match read {
                Ok(read) => {
                    let texts = read
                        .nodes
                        .iter()
                        .flat_map(|it| [Some(&it.name), it.value.as_ref()]);
                    if texts.flatten().any(|it| has_them(it)) {
                        return Ok(None);
                    }
                }
                // Busy with exactly what the person waits for.
                Err(Trouble::NoAnswer | Trouble::Gone) => {}
                Err(trouble) => return Err(trouble),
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

    fn click_at(&mut self, found: &Found, x: f32, y: f32, signal: &Signal) -> Done {
        let no_picture = || Trouble::Failed("There is no picture of this place.".into());
        let window = found.window()?;
        let scale = system::scale(window);
        let newest = self.kept.back().ok_or_else(no_picture)?;
        let (before, area) = newest.pixels.as_ref().ok_or_else(no_picture)?;
        let menus = super::window::popups(window);
        let now = picture::take(window, &menus, scale, Some(*area));
        let now = now.wait().ok_or_else(no_picture)?;
        let (column, row) = scale.pixel(x, y);
        if !area.holds((column, row)) {
            return Err(no_picture());
        }
        let smaller = before.width as f32 / area.width().max(1) as f32;
        let at = |it: i32, from: i32| ((it - from) as f32 * smaller) as usize;
        let reach = (REACH * scale.factor * smaller) as usize;
        if !same_around(
            before,
            &now.pixels,
            at(column, area.left),
            at(row, area.top),
            reach,
        ) {
            return Err(Trouble::Gone);
        }
        self.send_clicks(found, Button::Left, (column, row), 1, signal)
    }

    /// From the menu bar down.
    fn choose(&mut self, found: &Found, names: &[String], signal: &Signal) -> Done {
        let window = found.window()?;
        match found.menu.as_ref().ok_or(Trouble::Gone)? {
            How::Message(to, message, one, other) => {
                signal.check()?;
                found.is_in_front()?;
                // SAFETY: carries only the number of the item, as Windows itself sends it.
                let sent = unsafe { PostMessageW(Some(*to), *message, *one, *other) };
                after_sending(sent.map_err(Failed::from), window)
            }
            How::Bar(first) => {
                signal.check()?;
                found.is_in_front()?;
                let done = self.go_down(found, first, names, signal);
                if done.is_err() && done != Err(Trouble::Unclear) {
                    // Nobody should find a menu open that openctrl gave up on.
                    let _ = pattern::<IUIAutomationExpandCollapsePattern>(
                        first,
                        UIA_ExpandCollapsePatternId,
                    )
                    .map(|it| unsafe { it.Collapse() });
                }
                done
            }
        }
    }

    /// Opens one menu after the other, and chooses the last item only if there is exactly one with its name.
    fn go_down(
        &mut self,
        found: &Found,
        first: &Element,
        names: &[String],
        signal: &Signal,
    ) -> Done {
        let window = found.window()?;
        let mut item = first.clone();
        for name in names.iter().skip(1) {
            open_menu(&item, window)?;
            let end = Instant::now() + SIGN * 2;
            item = loop {
                signal.check()?;
                match self.in_open_menu(found, name) {
                    Err(Trouble::Gone | Trouble::NoAnswer) if Instant::now() < end => {
                        listen(Duration::from_millis(30));
                    }
                    found => break found?,
                }
            };
        }
        if item.flag(UIA_IsEnabledPropertyId) == Some(false) {
            return Err(switched_off());
        }
        signal.check()?;
        after_sending(invoke(&item), window)
    }

    fn in_open_menu(&mut self, found: &Found, name: &str) -> Result<Element, Trouble> {
        let front = self.front()?;
        if front.app.pid != found.target.app.pid {
            return Err(Trouble::LostFocus(front.app.name));
        }
        let read = self.read(&front)?;
        let nodes = &read.nodes;
        let is_open = |it: usize| above(nodes, it).any(|it| nodes[it].part == Part::Menu);
        let items = (0..nodes.len()).filter(|&it| nodes[it].role == Role::MenuItem && is_open(it));
        let item = menu::only(items.collect(), name, |&it| Some(nodes[it].name.clone()))?;
        Ok(read.elements[item].clone())
    }

    fn press(&mut self, found: &Found, signal: &Signal) -> Done {
        let (element, control) = (found.element()?, found.control()?);
        if !control.enabled {
            return Err(switched_off());
        }
        if takes_text(control.role) {
            return self.take_focus(found, false, signal).map(|()| None);
        }
        for way in ways(control.role) {
            signal.check()?;
            found.is_in_front()?;
            match way(element) {
                Err(Failed::Unknown) => {}
                sent => return after_sending(sent, found.window()?),
            }
        }
        self.click(found, Button::Left, 1, signal)
    }

    /// The pixel in the middle of the part that can be seen, if a click there would reach it.
    fn middle_of(&self, found: &Found, element: &Element) -> Result<(i32, i32), Trouble> {
        let window = system::seen(found.window()?).ok_or(Trouble::Gone)?;
        let middle = visible(element, window)?.middle();
        let hit = self.uia.at(middle)?;
        if !self.uia.is_inside(&hit, element) && !self.uia.is_inside(element, &hit) {
            return Err(covered());
        }
        Ok(middle)
    }

    fn click(&mut self, found: &Found, button: Button, times: usize, signal: &Signal) -> Done {
        if !found.control()?.enabled {
            return Err(switched_off());
        }
        let middle = self.middle_of(found, found.element()?)?;
        self.send_clicks(found, button, middle, times, signal)
    }

    fn send_clicks(
        &mut self,
        found: &Found,
        button: Button,
        at: (i32, i32),
        times: usize,
        signal: &Signal,
    ) -> Done {
        // SAFETY: takes nothing and only reads a setting.
        let together = Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
        if let Some((last, place)) = self.clicked.take()
            && place.0.abs_diff(at.0) < 10
            && place.1.abs_diff(at.1) < 10
        {
            // Windows gives no sign for the end of that time.
            let end = last + together;
            while Instant::now() < end {
                signal.check()?;
                listen(
                    end.saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(50)),
                );
            }
        }
        found.send(&[clicks(button, at, times)], signal)?;
        self.clicked = Some((Instant::now(), at));
        Ok(None)
    }

    fn drag(&mut self, found: &Found, signal: &Signal) -> Done {
        if !found.control()?.enabled {
            return Err(switched_off());
        }
        let from = self.middle_of(found, found.element()?)?;
        let to = self.middle_of(found, found.drop.as_ref().ok_or(Trouble::Gone)?)?;
        let inputs = drag(from, to);
        let mut sent = 0;
        let done = input::send(
            &inputs,
            signal,
            || found.is_in_front(),
            |input| {
                if sent > 0 {
                    // Apps that see all of the way at once notice no movement. Nothing tells when they have.
                    listen(Duration::from_millis(20));
                }
                sent += 1;
                post(input)
            },
        );
        if done.is_err() && (1..inputs.len()).contains(&sent) {
            let undo = undo_drag(from);
            // Escape only where the drag began. In another window it could close something.
            let first = usize::from(found.is_in_front().is_err());
            for input in &undo[first..] {
                let _ = post(input);
            }
        }
        done.map(|()| None)
    }

    /// Whether a key would arrive in the control that was judged. `anywhere` also accepts a window in which nothing has the
    /// focus.
    fn has_keys(&self, found: &Found, anywhere: bool) -> Result<(), Trouble> {
        found.is_in_front()?;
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
        let is_nowhere = Some(&focus) == found.root.as_ref();
        if anywhere && is_nowhere {
            return Ok(());
        }
        Err(Trouble::LostFocus(focus.text(UIA_NamePropertyId)))
    }

    /// Puts the focus into the control if it is not there yet.
    fn take_focus(
        &mut self,
        found: &Found,
        anywhere: bool,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let first = self.has_keys(found, anywhere);
        if !matches!(first, Err(Trouble::LostFocus(_))) {
            return first;
        }
        found.is_in_front()?;
        signal.check()?;
        // SAFETY: the element belongs to this thread.
        let set = unsafe { found.element()?.raw.SetFocus() };
        if set.is_ok() && wait_until(SIGN / 2, || self.has_keys(found, false).is_ok()) {
            return Ok(());
        }
        if takes_text(found.control()?.role) {
            self.click(found, Button::Left, 1, signal)?;
            if wait_until(SIGN / 2, || self.has_keys(found, false).is_ok()) {
                return Ok(());
            }
        }
        self.has_keys(found, false)
    }

    fn send_keys(
        &self,
        found: &Found,
        inputs: &[Input],
        anywhere: bool,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let window = found.window()?;
        let mut last: Option<&Input> = None;
        let mut next = inputs.iter();
        let check = || {
            let before = std::mem::replace(&mut last, next.next());
            if before.is_some_and(input::can_move_focus) {
                self.wait_for_reaction();
            }
            if !has_kept_up(window, SIGN) {
                return Err(Trouble::NoAnswer);
            }
            if !wait_until(SIGN, || !is_person_holding()) {
                return Err(Trouble::Failed(
                    "Someone holds a key on the keyboard.".into(),
                ));
            }
            self.has_keys(found, anywhere)
        };
        input::send(inputs, signal, check, post)
    }

    /// Windows does not say when an app has taken in a key. What says it is the first thing that changes.
    fn wait_for_reaction(&self) {
        let Some(watch) = &self.watch else {
            return listen(REACTION);
        };
        let end = Instant::now() + REACTION;
        let mut news = watch.listen(REACTION);
        while !news.is_empty() && Instant::now() < end {
            news = watch.listen(Duration::from_millis(20));
        }
    }

    fn set_value(&mut self, found: &Found, wanted: &str, signal: &Signal) -> Done {
        let (element, control) = (found.element()?, found.control()?);
        if !control.enabled {
            return Err(switched_off());
        }
        match control.role {
            Role::TextField | Role::TextArea => self.replace_text(found, wanted, signal),
            Role::Slider => {
                let wanted = number_in(wanted)?;
                signal.check()?;
                found.is_in_front()?;
                after_sending(set_number(element, wanted)?, found.window()?)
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
            _ => Err(Trouble::Failed("This control has no value to set.".into())),
        }
    }

    fn replace_text(&mut self, found: &Found, wanted: &str, signal: &Signal) -> Done {
        let element = found.element()?;
        let read = || element.content(LONGEST_TEXT * 2).ok();
        let before = read();
        let is_there = || read().is_some_and(|it| is_same_text(&it, wanted));
        if is_there() {
            return Ok(None);
        }
        let value: Result<IUIAutomationValuePattern, _> = element.pattern(UIA_ValuePatternId);
        // SAFETY: only asks.
        let value = value
            .ok()
            .filter(|it| unsafe { it.CurrentIsReadOnly() }.is_ok_and(|it| !it.as_bool()));
        if let Some(value) = value {
            signal.check()?;
            found.is_in_front()?;
            // SAFETY: Windows copies the text.
            let set = unsafe { value.SetValue(&BSTR::from(wanted)) }.map_err(Failed::from);
            if set == Err(Failed::NoAnswer) {
                after_sending(set, found.window()?)?;
            }
            // Some fields take the text and change its form, such as a date. That is for the next look to judge.
            if wait_until(SIGN, || is_there() || read() != before) {
                return Ok(None);
            }
        }
        // The field did not take it that way, so type over what is there.
        self.take_focus(found, false, signal)?;
        signal.check()?;
        select_all(element)?;
        let all = before.unwrap_or_default();
        let is_selected = || {
            element
                .selected_text(LONGEST_TEXT * 2)
                .unwrap_or_default()
                .trim_end()
                == all.trim_end()
        };
        if !wait_until(SIGN, is_selected) {
            return Err(Trouble::Failed(
                "The old text could not be selected.".into(),
            ));
        }
        let inputs = match wanted {
            "" => vec![key(BACKSPACE)],
            _ => typing(&pieces(wanted)),
        };
        self.send_keys(found, &inputs, false, signal)?;
        if wait_until(SIGN, is_there) {
            Ok(None)
        } else {
            Err(Trouble::Unclear)
        }
    }

    fn type_text(&mut self, found: &Found, text: &str, signal: &Signal) -> Done {
        let element = found.element()?;
        if !takes_text(found.control()?.role) {
            return Err(Trouble::Failed("This control takes no text.".into()));
        }
        let pieces = pieces(text);
        if pieces.is_empty() {
            return Ok(None);
        }
        self.take_focus(found, false, signal)?;
        // The content of a password field is never read, not even its length.
        let is_secret = found.control()?.role == Role::PasswordField;
        let read = || {
            (!is_secret)
                .then(|| element.content(LONGEST_TEXT * 2).ok())
                .flatten()
        };
        let before = read();
        self.send_keys(found, &typing(&pieces), false, signal)?;
        // After Return the field may be empty again, because the message has gone.
        let cannot_tell = before.is_none() || !pieces.iter().all(|it| matches!(it, Piece::Text(_)));
        if cannot_tell || wait_until(SIGN, || read() != before) {
            Ok(None)
        } else {
            Err(Trouble::Unclear)
        }
    }

    fn press_keys(&mut self, found: &Found, keys: &Keys, signal: &Signal) -> Done {
        let (thread, _) = system::thread_and_process(found.window()?);
        let (code, needs_shift) = code(&keys.key, on_keyboard(thread))
            .ok_or_else(|| Trouble::Failed("This keyboard does not have this key.".into()))?;
        self.take_focus(found, true, signal)?;
        let input = chord(keys, code, needs_shift);
        self.send_keys(found, &[input], true, signal).map(|()| None)
    }

    fn read_text(&self, found: &Found) -> Result<String, Trouble> {
        let (element, control) = (found.element()?, found.control()?);
        if control.role == Role::PasswordField {
            return Err(Trouble::Failed("openctrl does not read passwords.".into()));
        }
        if takes_text(control.role) {
            return Ok(kind::cut(&element.content(LONGEST_TEXT + 1)?, LONGEST_TEXT));
        }
        let limits = Limits {
            until: Instant::now() + LOOK,
            most: MOST_NODES,
            all: true,
        };
        let roots = Roots {
            first: element,
            menus: &[],
            focus: None,
            scale: system::scale(found.window()?),
            browser: false,
        };
        let text = around::words(&read(&self.uia, &roots, &limits)?.nodes, 0).join("\n");
        Ok(kind::cut(&text, LONGEST_TEXT))
    }

    fn scroll(&self, found: &Found, direction: Direction, pages: f32, signal: &Signal) -> Done {
        if !is_a_distance(pages) {
            return Err(Trouble::Failed("This is no distance to scroll.".into()));
        }
        let window = found.window()?;
        let start = found
            .element
            .as_ref()
            .or(found.root.as_ref())
            .ok_or(Trouble::Gone)?;
        let bar = self.scrolled_by(start, direction);
        if let Some(bar) = &bar
            && let Some(done) = bar.scroll(direction, pages, found, signal)?
        {
            after_sending(done, window)?;
            return Ok(None);
        }
        let all = system::seen(window).ok_or(Trouble::Gone)?;
        let area = visible(bar.as_ref().map_or(start, |it| &it.element), all)?;
        let middle = area.middle();
        let view = system::scale(window).place(bar.as_ref().map_or(all, |_| area));
        let turns = points::turns(direction, pages, view);
        let turns =
            turns.ok_or_else(|| Trouble::Failed("This is no distance to scroll.".into()))?;
        let (x, y) = middle;
        // The wheel turns whatever is under the pointer.
        if system::at(middle).is_none_or(|it| app_of(it) != found.target.app.pid) {
            return Err(covered());
        }
        let turns = turns
            .into_iter()
            .map(|(down, right)| vec![Event::Move { x, y }, Event::Wheel { down, right }]);
        found
            .send(&turns.collect::<Vec<_>>(), signal)
            .map(|()| None)
    }

    /// The nearest thing around it that scrolls in this direction. For the window itself, the first one in it.
    fn scrolled_by(&self, element: &Element, direction: Direction) -> Option<Bar> {
        let mut next = Some(element.clone());
        for _ in 0..20 {
            let Some(element) = next else { break };
            if let Some(bar) = Bar::of(&element, direction) {
                return Some(bar);
            }
            next = self.uia.parent(&element);
        }
        None
    }
}

/// Something that scrolls.
struct Bar {
    element: Element,
    pattern: IUIAutomationScrollPattern,
    /// In percent: how far it is, and how much can be seen at once.
    now: f64,
    seen: f64,
}

impl Bar {
    fn of(element: &Element, direction: Direction) -> Option<Bar> {
        let pattern: IUIAutomationScrollPattern = element.pattern(UIA_ScrollPatternId).ok()?;
        // SAFETY: only asks.
        let (scrolls, now, seen) = unsafe {
            match direction {
                Direction::Up | Direction::Down => (
                    pattern.CurrentVerticallyScrollable(),
                    pattern.CurrentVerticalScrollPercent(),
                    pattern.CurrentVerticalViewSize(),
                ),
                Direction::Left | Direction::Right => (
                    pattern.CurrentHorizontallyScrollable(),
                    pattern.CurrentHorizontalScrollPercent(),
                    pattern.CurrentHorizontalViewSize(),
                ),
            }
        };
        if !scrolls.is_ok_and(|it| it.as_bool()) {
            return None;
        }
        Some(Bar {
            element: element.clone(),
            pattern,
            now: now.ok()?,
            seen: seen.ok()?,
        })
    }

    /// Nothing if it does not let itself be moved this way. Then the wheel can still do it.
    fn scroll(
        &self,
        direction: Direction,
        pages: f32,
        found: &Found,
        signal: &Signal,
    ) -> Result<Option<Result<(), Failed>>, Trouble> {
        const LEAVE: f64 = -1.0;
        let forward = matches!(direction, Direction::Down | Direction::Right);
        let upright = matches!(direction, Direction::Up | Direction::Down);
        let Some(wanted) = scrolled(self.now, self.seen, pages, forward) else {
            return Ok(None);
        };
        if (wanted - self.now).abs() < 0.01 {
            // It is at the end already.
            return Ok(Some(Ok(())));
        }
        signal.check()?;
        found.is_in_front()?;
        // SAFETY: only sets numbers between 0 and 100.
        let sent = unsafe {
            match upright {
                true => self.pattern.SetScrollPercent(LEAVE, wanted),
                false => self.pattern.SetScrollPercent(wanted, LEAVE),
            }
        };
        match sent.map_err(Failed::from) {
            Err(Failed::NoAnswer) => Ok(Some(Err(Failed::NoAnswer))),
            Err(_) => Ok(None),
            Ok(()) => {
                let has_moved =
                    || Bar::of(&self.element, direction).is_some_and(|it| it.now != self.now);
                Ok(wait_until(SIGN / 2, has_moved).then_some(Ok(())))
            }
        }
    }
}

impl Found {
    fn element(&self) -> Result<&Element, Trouble> {
        self.element.as_ref().ok_or(Trouble::Gone)
    }

    fn control(&self) -> Result<&Control, Trouble> {
        self.target.control.as_ref().ok_or(Trouble::Gone)
    }

    fn window(&self) -> Result<HWND, Trouble> {
        self.window.ok_or(Trouble::Gone)
    }

    /// Whether the window that was judged is still the one in front.
    fn is_in_front(&self) -> Result<(), Trouble> {
        let window = self.window()?;
        match front_window() {
            Some(front) if front == window => Ok(()),
            Some(front) => Err(Trouble::LostFocus(system::title(front))),
            None => Err(Trouble::LostFocus("another app".into())),
        }
    }

    /// For the mouse, which reaches whatever is in front.
    fn send(&self, inputs: &[Input], signal: &Signal) -> Result<(), Trouble> {
        input::send(inputs, signal, || self.is_in_front(), post)
    }
}

/// The type has to be the one that belongs to the number.
fn pattern<T: Interface>(element: &Element, id: UIA_PATTERN_ID) -> Result<T, Failed> {
    element.pattern(id).map_err(|failed| match failed {
        // Whatever goes wrong with this question, nothing was done yet.
        Failed::Other(_) => Failed::Unknown,
        failed => failed,
    })
}

type Way = fn(&Element) -> Result<(), Failed>;

/// How a control lets itself be pressed, the best way first. A way that it does not know does nothing.
fn ways(role: Role) -> &'static [Way] {
    match role {
        Role::Row => &[select, invoke],
        Role::RadioButton | Role::Tab => &[select, invoke],
        Role::CheckBox | Role::Switch => &[toggle, invoke],
        Role::PopUpButton => &[expand, invoke, toggle],
        _ => &[invoke, toggle, expand, select],
    }
}

fn invoke(element: &Element) -> Result<(), Failed> {
    let pattern: IUIAutomationInvokePattern = pattern(element, UIA_InvokePatternId)?;
    // SAFETY: the element belongs to this thread, here and in the functions below.
    sent(unsafe { pattern.Invoke() })
}

fn toggle(element: &Element) -> Result<(), Failed> {
    let pattern: IUIAutomationTogglePattern = pattern(element, UIA_TogglePatternId)?;
    sent(unsafe { pattern.Toggle() })
}

fn select(element: &Element) -> Result<(), Failed> {
    let pattern: IUIAutomationSelectionItemPattern = pattern(element, UIA_SelectionItemPatternId)?;
    sent(unsafe { pattern.Select() })
}

/// Opens it, or closes it if it is open.
fn expand(element: &Element) -> Result<(), Failed> {
    let pattern: IUIAutomationExpandCollapsePattern =
        pattern(element, UIA_ExpandCollapsePatternId)?;
    let state = unsafe { pattern.CurrentExpandCollapseState() };
    if state == Ok(ExpandCollapseState_LeafNode) {
        return Err(Failed::Unknown);
    }
    match state == Ok(ExpandCollapseState_Expanded) {
        true => sent(unsafe { pattern.Collapse() }),
        false => sent(unsafe { pattern.Expand() }),
    }
}

/// An app that says after the call that it does not know it may still have done something.
fn sent(result: windows::core::Result<()>) -> Result<(), Failed> {
    result.map_err(|error| match Failed::from(error) {
        Failed::Unknown => Failed::Other(0),
        failed => failed,
    })
}

fn open_menu(item: &Element, window: HWND) -> Result<(), Trouble> {
    // As it is now, and not as it was when the item was read.
    let state = item
        .now(UIA_ExpandCollapseExpandCollapseStatePropertyId)
        .ok();
    if state.as_ref().and_then(number) == Some(ExpandCollapseState_Expanded.0) {
        return Ok(());
    }
    let opens = match expand(item) {
        Err(Failed::Unknown) => invoke(item),
        done => done,
    };
    after_sending(opens, window).map(|_| ())
}

/// What came of something that was sent.
///
/// An app that opens a question answers only after it is closed, so no answer in time is normal. It takes in what it is sent in
/// order. So once it answers a later question, it has got this.
fn after_sending(sent: Result<(), Failed>, window: HWND) -> Done {
    match sent {
        Ok(()) => Ok(None),
        Err(failed @ (Failed::NotPermitted | Failed::SwitchedOff)) => Err(failed.into()),
        Err(Failed::NoAnswer) => match wait_until(BUSY, || has_kept_up(window, ANSWER)) {
            true => Ok(None),
            false => Err(Trouble::Unclear),
        },
        Err(_) => Err(Trouble::Unclear),
    }
}

fn wait_until(limit: Duration, mut is_so: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    loop {
        if is_so() {
            return true;
        }
        if Instant::now() > end {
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

/// Puts this window in front, or the question that it waits for.
pub fn bring(window: HWND, signal: &Signal) -> Result<(), Trouble> {
    signal.check()?;
    // SAFETY: a window that is gone only gives an error, here and below.
    unsafe {
        if system::is_minimized(window) {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
    }
    let wanted = match system::is_enabled(window) {
        true => window,
        false => unsafe { GetLastActivePopup(window) },
    };
    let is_there = || front_window().is_some_and(|it| it == window || it == wanted);
    let end = Instant::now() + SIGN * 2;
    while !is_there() {
        signal.check()?;
        if Instant::now() > end {
            let name = front_window().map(system::title);
            return Err(Trouble::LostFocus(name.unwrap_or_default()));
        }
        take_part();
        let _ = unsafe { SetForegroundWindow(wanted) };
        wait_until(SIGN / 4, is_there);
    }
    Ok(())
}

/// Asks the app to close its windows, as a person does with the cross in the corner. It can still ask what to do with unsaved
/// work.
fn close_app(found: &Found, signal: &Signal) -> Done {
    let pid = found.target.app.pid;
    let mut windows = system::app_windows();
    windows.retain(|it| app_of(*it) == pid);
    if windows.is_empty() {
        return Err(Trouble::Gone);
    }
    for (sent, window) in windows.iter().enumerate() {
        if let Err(trouble) = signal.check() {
            let half_done = sent > 0 && trouble != Trouble::Stopped;
            return Err(if half_done { Trouble::Unclear } else { trouble });
        }
        // SAFETY: the message carries nothing.
        if let Err(error) = unsafe { PostMessageW(Some(*window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            && error.code() == E_ACCESSDENIED
        {
            return Err(Trouble::NotPermitted(ABOVE_US.into()));
        }
    }
    let is_closed = |it: &HWND| !system::exists(*it) || !system::is_visible(*it);
    // Switched off while it waits for an answer.
    let asks = |it: &HWND| !system::is_enabled(*it);
    if wait_until(BUSY, || windows.iter().all(|it| is_closed(it) || asks(it))) {
        Ok(None)
    } else {
        Err(Trouble::Unclear)
    }
}

fn arrange(window: HWND, position: Position, signal: &Signal) -> Done {
    let has = |style: u32| system::style(window) & style != 0;
    let fixed = || Trouble::Failed("This window does not let itself be arranged.".into());
    signal.check()?;
    // SAFETY: a window that is gone only gives an error, here and below.
    let is_full = || unsafe { IsZoomed(window) }.as_bool();
    let show = |how| {
        let _ = unsafe { ShowWindowAsync(window, how) };
    };
    match position {
        Position::Full if !has(WS_MAXIMIZEBOX.0) => return Err(fixed()),
        Position::Full => show(SW_MAXIMIZE),
        Position::Minimized => show(SW_MINIMIZE),
        Position::Left | Position::Right if is_full() || system::is_minimized(window) => {
            show(SW_SHOWNORMAL)
        }
        Position::Left | Position::Right => {}
    }
    let is_so = match position {
        Position::Full => wait_until(SIGN * 2, is_full),
        Position::Minimized => wait_until(SIGN * 2, || system::is_minimized(window)),
        _ => {
            wait_until(SIGN * 2, || !is_full() && !system::is_minimized(window))
                && to_the_side(window, position, has(WS_THICKFRAME.0), signal)?
        }
    };
    if is_so { Ok(None) } else { Err(fixed()) }
}

fn to_the_side(
    window: HWND,
    position: Position,
    resizes: bool,
    signal: &Signal,
) -> Result<bool, Trouble> {
    let (_, free) = system::areas(system::display(window)).ok_or(Trouble::Gone)?;
    // The second time with the borders that the window has at its new place.
    for _ in 0..2 {
        signal.check()?;
        let (Some(outer), Some(seen)) = (system::outer(window), system::seen(window)) else {
            return Err(Trouble::Gone);
        };
        let to = arranged(position, free, outer, seen).ok_or(Trouble::Gone)?;
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
        let flags = if resizes { flags } else { flags | SWP_NOSIZE };
        // SAFETY: only sets a place.
        unsafe {
            SetWindowPos(
                window,
                None,
                to.left,
                to.top,
                to.width(),
                to.height(),
                flags,
            )
        }
        .map_err(|_| Trouble::Failed("This window does not let itself be arranged.".into()))?;
        let is_there = || {
            system::seen(window).is_some_and(|now| match resizes {
                true => is_arranged(position, free, now),
                false => now.top.abs_diff(free.top) < 4 && now != seen || now == seen,
            })
        };
        if wait_until(SIGN, is_there) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn number_in(wanted: &str) -> Result<f64, Trouble> {
    let number: Option<f64> = wanted.trim().parse().ok();
    number
        .filter(|it| it.is_finite())
        .ok_or_else(|| Trouble::Failed("This control takes a number.".into()))
}

fn set_number(element: &Element, wanted: f64) -> Result<Result<(), Failed>, Trouble> {
    let range: Result<IUIAutomationRangeValuePattern, _> =
        pattern(element, UIA_RangeValuePatternId);
    let Ok(range) = range else {
        let value: IUIAutomationValuePattern = pattern(element, UIA_ValuePatternId)?;
        // SAFETY: Windows copies the text.
        return Ok(sent(unsafe {
            value.SetValue(&BSTR::from(wanted.to_string()))
        }));
    };
    // SAFETY: only asks, and then sets a number that the control accepts.
    unsafe {
        let (least, most) = (range.CurrentMinimum(), range.CurrentMaximum());
        if let (Ok(least), Ok(most)) = (least, most)
            && most > least
            && !(least..=most).contains(&wanted)
        {
            return Err(Trouble::Failed(format!(
                "This control takes a number from {least} to {most}."
            )));
        }
        Ok(sent(range.SetValue(wanted)))
    }
}

fn select_all(element: &Element) -> Result<(), Trouble> {
    let text: Result<IUIAutomationTextPattern, _> = element.pattern(UIA_TextPatternId);
    // SAFETY: only changes what is selected.
    let selected =
        text.is_ok_and(|it| unsafe { it.DocumentRange().and_then(|it| it.Select()) }.is_ok());
    if selected {
        return Ok(());
    }
    let classic = element
        .handle()
        .filter(|it| system::class(*it).to_lowercase().contains("edit"));
    let field = classic
        .ok_or_else(|| Trouble::Failed("This field does not let itself be filled in.".into()))?;
    let limit = ANSWER.as_millis() as u32;
    // SAFETY: the message carries two numbers: from the beginning to the end.
    unsafe {
        SendMessageTimeoutW(
            field,
            EM_SETSEL,
            WPARAM(0),
            LPARAM(-1),
            SMTO_ABORTIFHUNG,
            limit,
            None,
        )
    };
    Ok(())
}

fn is_on(wanted: &str) -> Result<&'static str, Trouble> {
    match wanted.trim().to_lowercase().as_str() {
        "on" | "true" | "yes" | "1" | "checked" | "selected" => Ok("on"),
        "off" | "false" | "no" | "0" | "unchecked" => Ok("off"),
        _ => Err(Trouble::Failed("This control is either on or off.".into())),
    }
}

/// Line breaks look different in every app, and some always have one at the end.
fn is_same_text(a: &str, b: &str) -> bool {
    let plain = |text: &str| {
        let text = text.replace("\r\n", "\n").replace(['\r', '\u{2028}'], "\n");
        text.trim_end_matches('\n').to_string()
    };
    plain(a) == plain(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_is_set_and_not_turned_over() {
        assert_eq!(is_on("On"), Ok("on"));
        assert_eq!(is_on("false"), Ok("off"));
        assert!(is_on("maybe").is_err());
    }

    #[test]
    fn a_text_is_the_same_with_other_line_breaks() {
        assert!(is_same_text("a\r\nb\rc", "a\nb\nc"));
        assert!(is_same_text("a\r", "a"));
        assert!(!is_same_text("a b", "a\nb"));
    }

    #[test]
    fn a_number_that_makes_no_sense_is_not_sent() {
        assert_eq!(number_in(" 20 "), Ok(20.0));
        for wanted in ["", "loud", "NaN", "inf"] {
            assert!(number_in(wanted).is_err(), "{wanted}");
        }
    }

    #[test]
    fn something_sent_to_a_window_that_is_gone_is_unclear() {
        let nobody = HWND::default();
        assert_eq!(after_sending(Ok(()), nobody), Ok(None));
        assert_eq!(
            after_sending(Err(Failed::Other(1)), nobody),
            Err(Trouble::Unclear)
        );
        assert_eq!(
            after_sending(Err(Failed::Gone), nobody),
            Err(Trouble::Unclear)
        );
    }
}
