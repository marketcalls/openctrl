//! Carries out what was approved. Whatever it sends goes to the control that was judged, or nowhere.

mod close;
mod displays;
mod field;
mod keyboard;
mod more;

use super::aim;
use super::around;
use super::aside::{self, Aside};
use super::desk::Desk;
use super::drawing::{PAUSE, covers, fits, strokes, way};
use super::find::{Aim, Found, covered, switched_off, visible};
use super::input::{
    self, Button, Event, Input, clicks, drag, half_done, places, stroke, undo_drag, up,
};
use super::kind::{self, Part};
use super::menu::{self, How};
use super::menus::{self, Entry};
use super::names::without_keys;
use super::picture;
use super::pixels::same_around;
use super::points::{self, Scale, arranged, is_a_distance, is_arranged, scrolled};
use super::post::{has_kept_up, has_taken, is_person_holding, post, take_part};
use super::read::{LONGEST_READ, Limits, MOST_READ, READ, Roots, read, what_it_is};
use super::system::{self, app_of, front_window};
use super::tree::{self, above, takes_text};
use super::uia::{ANSWER, Element, Failed, number};
use super::watch::listen;
use super::{dials, folders, show};
use crate::seen::number::{is_between, number_in};
use crate::seen::places::in_full_screen;
use crate::seen::terminal;
use openctrl_core::action::{Action, Click, Direction, Position};
use openctrl_core::drawing::{Drawing, Spot};
use openctrl_core::screen::{Control, Role, Signal, Trouble};
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    IsZoomed, PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
    SetForegroundWindow, SetWindowPos, ShowWindowAsync, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_THICKFRAME,
};
use windows::core::{BSTR, Interface, Result as Answer};

/// How long to wait for a sign that something has worked.
const SIGN: Duration = Duration::from_millis(800);
/// How long an app may be busy with what it was sent.
const BUSY: Duration = Duration::from_secs(4);
const LONGEST_TEXT: usize = 20_000;
/// Around a point that is clicked, in points.
const REACH: f32 = 24.0;

type Done = Result<Option<String>, Trouble>;

impl Desk {
    pub fn carry_out(&mut self, found: &Found, signal: &Signal) -> Done {
        self.give_way(found, signal)?;
        match &found.action {
            Action::OpenApp(_) => self.open_app(found, signal),
            Action::OpenUrl(address) => {
                let browser = &found.target.app.id;
                show::page(&mut self.windows.programs, address, browser, signal).map(|()| None)
            }
            Action::OpenFolder(folder) => {
                folders::open(&mut self.windows.programs, *folder, signal).map(|()| None)
            }
            Action::CloseApp(_) => self.close_app(found, signal),
            Action::EndApp(_) => self.end_app(found, signal),
            Action::FocusWindow(_) => bring(found.window()?, signal).map(|()| None),
            Action::Arrange(_, position) => match position {
                Position::FullScreen => displays::full_screen(found, true, signal),
                Position::NoFullScreen => displays::full_screen(found, false, signal),
                Position::Minimized => arrange(found.window()?, None, *position, signal),
                _ if displays::is_full_screen(found.window()?) => Err(in_full_screen()),
                Position::NextDisplay => displays::next_display(found, signal),
                Position::RightOf(other) => {
                    let other = self.windows.handle(*other).ok_or(Trouble::Gone)?;
                    arrange(found.window()?, Some(other), Position::Right, signal)
                }
                _ => arrange(found.window()?, None, *position, signal),
            },
            Action::Adjust(dial) => dials::turn(*dial, signal),
            Action::Photograph(..) => dials::photograph(&found.windows, signal).map(Some),
            Action::Menu(names) => self.choose(found, names, signal),
            Action::ShowMenu(_) => Err(Trouble::Gone),
            Action::WaitFor(words, limit) => self.wait_for(found, words, *limit, signal),
            Action::ClickAt { x, y, how } => self.click_at(found, (*x, *y), *how, signal),
            Action::DragAt { from, to } => self.drag_at(found, *from, *to, signal),
            Action::Press(_) => self.press(found, signal),
            Action::Also(_) => self.add(found, signal),
            Action::DoubleClick(_) => self.click(found, Button::Left, 2, signal),
            Action::RightClick(_) => self.click(found, Button::Right, 1, signal),
            Action::Hover(_) => {
                let element = found.element()?;
                let (x, y) = self.middle_of(found, element)?;
                let is_there = || self.reaches(found, element, (x, y));
                found
                    .send(&[vec![Event::Move { x, y }]], is_there, signal)
                    .map(|()| None)
            }
            Action::Drag { .. } => self.drag(found, signal),
            Action::Draw(_, drawing) => self.draw(found, drawing, signal),
            Action::SetValue(_, value) => self.set_value(found, value, signal),
            Action::Type(_, text) => self.type_text(found, text, signal),
            Action::Replace { old, new, .. } => self.replace_words(found, old, new, signal),
            Action::Select(_, words) => self.select_words(found, words, signal).map(|_| None),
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
        show::app(&mut self.windows.programs, path, id, signal).map(|()| None)
    }

    /// Until these words are somewhere in the window, or in a dialog of the same app.
    fn wait_for(&mut self, found: &Found, words: &str, limit: Duration, signal: &Signal) -> Done {
        let words = kind::tidy(words, usize::MAX).to_lowercase();
        let end = Instant::now() + limit;
        loop {
            signal.check()?;
            let front = self.front();
            let read = front.and_then(|front| match front.app.pid == found.target.app.pid {
                true => self.read(&front),
                false => Err(Trouble::LostFocus(front.app.name)),
            });
            match read {
                Ok(mut read) => {
                    terminal::to_watch(&found.target.app.id, &mut read.nodes);
                    if tree::shows(&read.nodes, &words) {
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

    fn click_at(&mut self, found: &Found, (x, y): Spot, how: Click, signal: &Signal) -> Done {
        let window = found.window()?;
        let scale = system::scale(window);
        let place = scale.pixel(x, y);
        self.end_last_click(place, signal)?;
        // A picture does not show everything that lies over something else.
        let is_the_same = || {
            let hit = found.hit.as_ref();
            hit.map_or(Ok(()), |it| self.reaches(found, it, place))?;
            self.looks_the_same(window, scale, place)
        };
        let (button, times) = match how {
            Click::Once => (Button::Left, 1),
            Click::Twice => (Button::Left, 2),
            Click::Right => (Button::Right, 1),
        };
        found.send(&[clicks(button, place, times)], is_the_same, signal)?;
        self.clicked = Some((Instant::now(), place));
        Ok(None)
    }

    /// Whether the window still looks like in the last picture around this pixel.
    fn looks_the_same(
        &self,
        window: HWND,
        scale: Scale,
        (column, row): (i32, i32),
    ) -> Result<(), Trouble> {
        let no_picture = || Trouble::Failed("There is no picture of this place.".into());
        let newest = self.kept.back().ok_or_else(no_picture)?;
        let (before, area) = newest.pixels.as_ref().ok_or_else(no_picture)?;
        if !area.holds((column, row)) {
            return Err(no_picture());
        }
        let menus = super::window::popups(window);
        let now = picture::take(window, &menus, scale, Some(*area));
        let now = now.wait().ok_or_else(no_picture)?;
        let smaller = before.width as f32 / area.width().max(1) as f32;
        let at = |it: i32, from: i32| ((it - from) as f32 * smaller) as usize;
        let reach = (REACH * scale.factor * smaller) as usize;
        let is_same = same_around(
            before,
            &now.pixels,
            at(column, area.left),
            at(row, area.top),
            reach,
        );
        is_same.then_some(()).ok_or(Trouble::Gone)
    }

    /// From the menu bar down.
    fn choose(&mut self, found: &Found, names: &[String], signal: &Signal) -> Done {
        let window = found.window()?;
        match found.menu.as_ref().ok_or(Trouble::Gone)? {
            How::Message(to, message, one, other) => {
                found.ready(signal)?;
                // SAFETY: carries only the number of the item, as Windows itself sends it.
                let sent = unsafe { PostMessageW(Some(*to), *message, *one, *other) };
                after_sending(sent.map_err(Failed::from), window)
            }
            How::Bar(first) => {
                let done = self.go_down(found, first, names, signal);
                if done.is_err() && done != Err(Trouble::Unclear) {
                    // Nobody should find a menu open that openctrl gave up on.
                    let menu: Result<IUIAutomationExpandCollapsePattern, _> =
                        pattern(first, UIA_ExpandCollapsePatternId);
                    // SAFETY: the element belongs to this thread.
                    let _ = menu.map(|it| unsafe { it.Collapse() });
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
        // An open menu can be a window of its own, but it belongs to the same app.
        let ready = || {
            let front = front_window().ok_or_else(|| Trouble::LostFocus("another app".into()))?;
            if app_of(front) != found.target.app.pid {
                return Err(Trouble::LostFocus(system::title(front)));
            }
            signal.check()
        };
        let mut item = first.clone();
        // What was in the menus before the last one opened.
        let mut before: Vec<String> = Vec::new();
        for (depth, name) in names.iter().skip(1).enumerate() {
            match depth {
                0 => open_menu(&item, window, &|| found.ready(signal))?,
                _ => open_menu(&item, window, &ready)?,
            }
            let end = Instant::now() + SIGN * 2;
            item = loop {
                signal.check()?;
                match self.in_open_menu(found, name, &names[..=depth], &before) {
                    Err(Trouble::NotInMenu(_) | Trouble::NoAnswer) if Instant::now() < end => {
                        listen(Duration::from_millis(30));
                    }
                    Err(trouble) => return Err(trouble),
                    Ok((element, all)) => {
                        before = all;
                        break element;
                    }
                }
            };
        }
        if item.flag(UIA_IsEnabledPropertyId) == Some(false) {
            return Err(switched_off());
        }
        let choose = invoke(&item)?;
        match names.len() {
            1 => found.ready(signal)?,
            _ => ready()?,
        }
        after_sending(sent(choose()), window)
    }

    /// With the names of everything in the open menus. `path` leads to the last one, and `before` was there without it.
    fn in_open_menu(
        &mut self,
        found: &Found,
        name: &str,
        path: &[String],
        before: &[String],
    ) -> Result<(Element, Vec<String>), Trouble> {
        let front = self.front()?;
        if front.app.pid != found.target.app.pid {
            return Err(Trouble::LostFocus(front.app.name));
        }
        let read = self.read(&front)?;
        let nodes = &read.nodes;
        let is_open = |it: usize| above(nodes, it).any(|it| nodes[it].part == Part::Menu);
        let items = (0..nodes.len()).filter(|&it| nodes[it].role == Role::MenuItem && is_open(it));
        let items: Vec<usize> = items.collect();
        let all = items.iter().map(|&it| nodes[it].name.clone()).collect();
        let entry = |it: usize| Entry {
            name: without_keys(&nodes[it].name).into(),
            enabled: !nodes[it].disabled,
            is_menu: false,
        };
        let title = |&it: &usize| Some(nodes[it].name.clone());
        let item = menu::only(items, name, title, |all| {
            let new = all
                .into_iter()
                .filter(|&it| !before.contains(&nodes[it].name));
            let is_english = found.target.language.is_some();
            menus::no_item(path, is_english, new.map(entry))
        })?;
        Ok((read.elements[item].clone(), all))
    }

    fn press(&mut self, found: &Found, signal: &Signal) -> Done {
        let (element, control) = (found.element()?, found.control()?);
        if !control.enabled {
            return Err(switched_off());
        }
        if takes_text(control.role) {
            return self.take_focus_at_end(found, false, signal).map(|()| None);
        }
        for way in ways(control.role) {
            let press = match way(element) {
                Err(Failed::Unknown) => continue,
                press => press?,
            };
            found.ready(signal)?;
            return after_sending(sent(press()), found.window()?);
        }
        self.click(found, Button::Left, 1, signal)
    }

    /// The pixel in the middle of the part that can be seen, if a click there would reach it.
    fn middle_of(&self, found: &Found, element: &Element) -> Result<(i32, i32), Trouble> {
        let window = system::seen(found.window()?).ok_or(Trouble::Gone)?;
        let middle = visible(element, window)?.middle();
        self.reaches(found, element, middle).map(|()| middle)
    }

    /// Where a click on this control goes: its middle, or beside something else that is pressed there.
    fn spot_on(&self, found: &Found, element: &Element) -> Result<(i32, i32), Trouble> {
        let window = system::seen(found.window()?).ok_or(Trouble::Gone)?;
        let mut there = None;
        for spot in visible(element, window)?.spots() {
            match self.another_at(found, element, spot) {
                Ok(None) => return Ok(spot),
                Ok(name) => there = there.or(name),
                // Something lies over the middle.
                Err(trouble) if there.is_none() => return Err(trouble),
                Err(_) => {}
            }
        }
        Err(aim::lies_on_it(&there.unwrap_or_default()))
    }

    /// The name of something in this element that is pressed by itself and would get the click.
    fn another_at(
        &self,
        found: &Found,
        element: &Element,
        at: (i32, i32),
    ) -> Result<Option<String>, Trouble> {
        self.reaches(found, element, at)?;
        let _aside = Aside::new(found.window()?, &[at]);
        let hit = self.uia.at(at)?;
        if !self.uia.is_inside(&hit, element) {
            return Ok(None);
        }
        let scale = system::scale(found.window()?);
        let wanted = &found.control()?.name;
        let mut next = hit;
        while next != *element {
            let (role, name) = what_it_is(&next, scale);
            if aim::is_another(role, &name, wanted) {
                return Ok(Some(name));
            }
            let Some(above) = self.uia.parent(&next) else {
                break;
            };
            next = above;
        }
        Ok(None)
    }

    /// Whether a click at this pixel would go to it.
    fn reaches(&self, found: &Found, element: &Element, at: (i32, i32)) -> Result<(), Trouble> {
        let _aside = Aside::new(found.window()?, &[at]);
        let hit = self.uia.at(at)?;
        let is_it = self.uia.is_inside(&hit, element) || self.uia.is_inside(element, &hit);
        is_it.then_some(()).ok_or_else(covered)
    }

    fn click(&mut self, found: &Found, button: Button, times: usize, signal: &Signal) -> Done {
        if !found.control()?.enabled {
            return Err(switched_off());
        }
        let element = found.element()?;
        let spot = self.spot_on(found, element)?;
        self.end_last_click(spot, signal)?;
        let is_there = || match self.another_at(found, element, spot)? {
            Some(name) => Err(aim::lies_on_it(&name)),
            None => Ok(()),
        };
        found.send(&[clicks(button, spot, times)], is_there, signal)?;
        self.clicked = Some((Instant::now(), spot));
        Ok(None)
    }

    /// Waits until a click there is no second one of a double click. What is at that place can be something else afterwards.
    fn end_last_click(&mut self, at: (i32, i32), signal: &Signal) -> Result<(), Trouble> {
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
        Ok(())
    }

    fn drag(&mut self, found: &Found, signal: &Signal) -> Done {
        if !found.control()?.enabled {
            return Err(switched_off());
        }
        let window = found.window()?;
        if !has_kept_up(window, SIGN) {
            return Err(Trouble::NoAnswer);
        }
        nobody_holds(signal)?;
        // Only now, because both of that can take a while.
        let from = self.spot_on(found, found.element()?)?;
        let to = self.middle_of(found, found.drop.as_ref().ok_or(Trouble::Gone)?)?;
        // Apps that see all of the way at once notice no movement. Nothing tells when they have.
        self.move_along(found, &drag(from, to), Duration::from_millis(20), signal)
    }

    /// From one point of the picture to another, whatever is there. As careful as a click at both of them.
    fn drag_at(&mut self, found: &Found, from: Spot, to: Spot, signal: &Signal) -> Done {
        let window = found.window()?;
        let scale = system::scale(window);
        let line = way(from, to)?;
        let line: Vec<_> = line.iter().map(|(x, y)| scale.pixel(*x, *y)).collect();
        if !has_kept_up(window, SIGN) {
            return Err(Trouble::NoAnswer);
        }
        nobody_holds(signal)?;
        let (first, last) = (scale.pixel(from.0, from.1), scale.pixel(to.0, to.1));
        self.end_last_click(first, signal)?;
        // Only now, because all of that can take a while.
        for (place, hit) in [(first, &found.hit), (last, &found.drop)] {
            if let Some(hit) = hit {
                self.reaches(found, hit, place)?;
            }
            self.looks_the_same(window, scale, place)?;
        }
        let done = self.move_along(found, &stroke(&line), PAUSE, signal);
        self.clicked = Some((Instant::now(), first));
        done
    }

    /// Holds the button down along these movements. Whatever ends that before, what is moved goes back to where it was.
    fn move_along(
        &self,
        found: &Found,
        inputs: &[Input],
        pause: Duration,
        signal: &Signal,
    ) -> Done {
        let window = found.window()?;
        let places = places(inputs);
        let from = *places.first().ok_or(Trouble::Gone)?;
        let _aside = Aside::new(window, &places);
        let mut sent = 0;
        let done = input::send(
            inputs,
            signal,
            || nobody_holds(signal).and_then(|()| found.is_in_front()),
            |input| {
                if sent > 0 {
                    listen(pause);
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
        done?;
        // It is over only when the app has seen the end of it.
        let is_taken = has_taken(window, 2, BUSY);
        is_taken.then_some(None).ok_or(Trouble::Unclear)
    }

    /// As with a mouse: down, along the line, and up again. Windows has only one pointer, so it moves by itself meanwhile.
    fn draw(&mut self, found: &Found, drawing: &Drawing, signal: &Signal) -> Done {
        let Aim::Control(seen, ..) = &found.aim else {
            return Err(Trouble::Gone);
        };
        let free = fits(drawing, seen.control.free)?;
        let window = found.target.window.as_ref().ok_or(Trouble::Gone)?.place;
        let moved = (window.x - seen.window.x, window.y - seen.window.y);
        let scale = system::scale(found.window()?);
        for (done, line) in strokes(drawing, free, moved).iter().enumerate() {
            let line: Vec<_> = line.iter().map(|(x, y)| scale.pixel(*x, *y)).collect();
            let drawn = self.draw_line(found, &line, scale, signal);
            drawn.map_err(|trouble| half_done(done > 0, trouble))?;
        }
        Ok(None)
    }

    fn draw_line(
        &mut self,
        found: &Found,
        line: &[(i32, i32)],
        scale: Scale,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let (Some(&first), Some(&last)) = (line.first(), line.last()) else {
            return Ok(());
        };
        let window = found.window()?;
        if !has_kept_up(window, SIGN) {
            return Err(Trouble::NoAnswer);
        }
        nobody_holds(signal)?;
        self.end_last_click(first, signal)?;
        // Only now, because all of that can take a while.
        let sheet = found.element()?;
        let inputs = stroke(line);
        let _aside = Aside::new(window, &places(&inputs));
        for at in [first, last] {
            let hit = self.uia.at(at)?;
            let is_layer = || covers(scale.place(hit.area()), scale.place(sheet.area()));
            if !self.uia.is_inside(&hit, sheet) && !self.uia.is_inside(sheet, &hit) && !is_layer() {
                return Err(covered());
            }
        }
        let mut is_down = false;
        let sent = input::send(
            &inputs,
            signal,
            || nobody_holds(signal).and_then(|()| found.is_in_front()),
            |input| {
                is_down = true;
                post(input)?;
                is_down = !input.contains(&up());
                let next = Instant::now() + PAUSE;
                while let Some(left) = next.checked_duration_since(Instant::now()) {
                    listen(left);
                }
                Ok(())
            },
        );
        if is_down {
            // Whatever ended it. Otherwise the app would go on drawing.
            let _ = post(&vec![up()]);
        }
        sent?;
        self.clicked = Some((Instant::now(), first));
        // It is over only when the app has seen the end of it.
        let is_taken = has_taken(window, 2, BUSY);
        is_taken.then_some(()).ok_or(Trouble::Unclear)
    }

    fn set_value(&mut self, found: &Found, wanted: &str, signal: &Signal) -> Done {
        let (element, control) = (found.element()?, found.control()?);
        if !control.enabled {
            return Err(switched_off());
        }
        match control.role {
            Role::TextField | Role::TextArea => self.set_text(found, wanted, signal),
            Role::Slider => {
                let wanted = number_in(wanted)?;
                let set = set_number(element, wanted, || found.ready(signal))?;
                after_sending(set, found.window()?)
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

    fn read_text(&self, found: &Found) -> Result<String, Trouble> {
        let (element, control) = (found.element()?, found.control()?);
        if control.role == Role::PasswordField {
            return Err(Trouble::Failed("openctrl does not read passwords.".into()));
        }
        if terminal::is_in(&found.target) {
            return Ok(terminal::read(&element.ending()?));
        }
        if takes_text(control.role) {
            let text = field::content_up_to(element, LONGEST_READ)?.ok_or(Failed::Unknown)?;
            return Ok(around::beginning(&text, LONGEST_READ));
        }
        let limits = Limits {
            by_row: true,
            ..Limits::new(READ, MOST_READ, true)
        };
        let roots = Roots {
            first: element,
            menus: &[],
            focus: None,
            scale: system::scale(found.window()?),
            browser: false,
            terminal: false,
        };
        let read = read(&self.uia, &roots, &limits)?;
        Ok(around::passage(&read, LONGEST_READ))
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
        let view = found.view.filter(|_| bar.is_none());
        let view = view.unwrap_or_else(|| system::scale(window).place(area));
        let turns = points::turns(direction, pages, view);
        let turns =
            turns.ok_or_else(|| Trouble::Failed("This is no distance to scroll.".into()))?;
        let (x, y) = middle;
        // The wheel turns whatever is under the pointer.
        let is_there = || {
            let is_it =
                aside::at(window, middle).is_some_and(|it| app_of(it) == found.target.app.pid);
            is_it.then_some(()).ok_or_else(covered)
        };
        is_there()?;
        let turns = turns
            .into_iter()
            .map(|(down, right)| vec![Event::Move { x, y }, Event::Wheel { down, right }]);
        let under = || {
            let it = self.uia.at(middle).ok()?;
            Some((it.id().to_vec(), it.area()))
        };
        let before = under();
        found.send(&turns.collect::<Vec<_>>(), is_there, signal)?;
        // Many pages begin to move a moment later, and a busy computer needs longer. At the end of a page nothing moves.
        wait_until(SIGN, || under() != before);
        Ok(None)
    }

    /// The nearest thing around it that says that it scrolls in this direction.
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
        found.ready(signal)?;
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

    /// Directly before anything goes out. The question about the window takes a moment, so whether the person has pressed Stop
    /// comes last.
    fn ready(&self, signal: &Signal) -> Result<(), Trouble> {
        self.is_in_front()?;
        signal.check()
    }

    /// For the mouse, which reaches whatever is in front. An app that is behind would get it later, when something else can be
    /// at that place, so it has to be done with one before it gets the next.
    ///
    /// `is_there` asks what is at that place. It comes after everything that can take a while.
    fn send(
        &self,
        inputs: &[Input],
        is_there: impl Fn() -> Result<(), Trouble>,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let window = self.window()?;
        let places = places(inputs);
        // No longer than for the input itself, because the person may want to press Stop in the bar.
        let aside = Cell::new(None);
        let check = || {
            if !has_kept_up(window, SIGN) {
                return Err(Trouble::NoAnswer);
            }
            nobody_holds(signal)?;
            aside.set(Some(Aside::new(window, &places)));
            is_there()?;
            self.is_in_front()
        };
        input::send(inputs, signal, check, |input| {
            let _aside = aside.take();
            post(input)?;
            // Only now Windows decides which window is there.
            let is_taken = has_taken(window, input.len(), BUSY);
            is_taken.then_some(()).ok_or(Trouble::Unclear)
        })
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

/// Does it, once everything has been asked that takes a moment.
type Press = Box<dyn Fn() -> Answer<()>>;
type Way = fn(&Element) -> Result<Press, Failed>;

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

fn invoke(element: &Element) -> Result<Press, Failed> {
    let pattern: IUIAutomationInvokePattern = pattern(element, UIA_InvokePatternId)?;
    // SAFETY: the element belongs to this thread.
    Ok(Box::new(move || unsafe { pattern.Invoke() }))
}

fn toggle(element: &Element) -> Result<Press, Failed> {
    let pattern: IUIAutomationTogglePattern = pattern(element, UIA_TogglePatternId)?;
    // SAFETY: as in `invoke`.
    Ok(Box::new(move || unsafe { pattern.Toggle() }))
}

fn select(element: &Element) -> Result<Press, Failed> {
    let pattern: IUIAutomationSelectionItemPattern = pattern(element, UIA_SelectionItemPatternId)?;
    // SAFETY: as in `invoke`.
    Ok(Box::new(move || unsafe { pattern.Select() }))
}

/// Opens it, or closes it if it is open.
fn expand(element: &Element) -> Result<Press, Failed> {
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
fn sent(result: Answer<()>) -> Result<(), Failed> {
    result.map_err(|error| match Failed::from(error) {
        Failed::Unknown => Failed::Other(0),
        failed => failed,
    })
}

fn open_menu(
    item: &Element,
    window: HWND,
    ready: &dyn Fn() -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    // As it is now, and not as it was when the item was read.
    let state = item
        .now(UIA_ExpandCollapseExpandCollapseStatePropertyId)
        .ok();
    if state.as_ref().and_then(number) == Some(ExpandCollapseState_Expanded.0) {
        return Ok(());
    }
    let open = match expand(item) {
        Err(Failed::Unknown) => invoke(item)?,
        open => open?,
    };
    ready()?;
    after_sending(sent(open()), window).map(|_| ())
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

/// Waits while the person holds a key that would make a shortcut of a letter, or something else of a click.
fn nobody_holds(signal: &Signal) -> Result<(), Trouble> {
    let is_stopped = || signal.check() == Err(Trouble::Stopped);
    if is_person_holding() && !wait_until(SIGN, || is_stopped() || !is_person_holding()) {
        let why = "Someone holds a key on the keyboard.";
        return Err(Trouble::Failed(why.into()));
    }
    Ok(())
}

fn wait_until(limit: Duration, mut is_so: impl FnMut() -> bool) -> bool {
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

/// Puts this window in front, or the question that it waits for.
pub fn bring(window: HWND, signal: &Signal) -> Result<(), Trouble> {
    signal.check()?;
    // SAFETY: a window that is gone only gives an error, here and below.
    unsafe {
        if system::is_minimized(window) {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
    }
    // One that is still minimized can count as the one in front, and nobody sees it.
    let is_there = || {
        let wanted = [window, system::asking(window)];
        front_window().is_some_and(|it| wanted.contains(&it)) && !system::is_minimized(window)
    };
    let end = Instant::now() + SIGN * 2;
    while !is_there() {
        signal.check()?;
        if Instant::now() > end {
            let name = front_window().map(system::title);
            return Err(Trouble::LostFocus(name.unwrap_or_default()));
        }
        take_part();
        // The question of a window that was minimized shows only now.
        // SAFETY: a window that is gone only gives an error.
        let _ = unsafe { SetForegroundWindow(system::asking(window)) };
        wait_until(SIGN / 4, is_there);
    }
    Ok(())
}

/// On the display of the window `beside`, or on its own.
fn arrange(window: HWND, beside: Option<HWND>, position: Position, signal: &Signal) -> Done {
    let has = |style: u32| system::style(window) & style != 0;
    let fixed = || Trouble::Failed("This window does not let itself be arranged.".into());
    signal.check()?;
    // SAFETY: a window that is gone only gives an error, here and below.
    let is_full = || unsafe { IsZoomed(window) }.as_bool();
    let show = |how| {
        // SAFETY: a window that is gone only gives an error.
        let _ = unsafe { ShowWindowAsync(window, how) };
    };
    match position {
        Position::Full if !has(WS_MAXIMIZEBOX.0) => return Err(fixed()),
        // It has no button in the task bar, so nobody would find it again.
        Position::Minimized if !has(WS_MINIMIZEBOX.0) && system::owner(window).is_some() => {
            return Err(fixed());
        }
        Position::Full => show(SW_MAXIMIZE),
        Position::Minimized => show(SW_MINIMIZE),
        Position::Left | Position::Right if is_full() || system::is_minimized(window) => {
            show(SW_SHOWNORMAL)
        }
        // The others are not for here.
        _ => {}
    }
    let is_so = match position {
        Position::Full => wait_until(SIGN * 2, is_full),
        Position::Minimized => wait_until(SIGN * 2, || system::is_minimized(window)),
        _ => {
            wait_until(SIGN * 2, || !is_full() && !system::is_minimized(window))
                && to_the_side(window, beside, position, has(WS_THICKFRAME.0), signal)?
        }
    };
    if is_so { Ok(None) } else { Err(fixed()) }
}

fn to_the_side(
    window: HWND,
    beside: Option<HWND>,
    position: Position,
    resizes: bool,
    signal: &Signal,
) -> Result<bool, Trouble> {
    let display = system::display(beside.unwrap_or(window));
    let (_, free) = system::areas(display).ok_or(Trouble::Gone)?;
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

/// Line breaks look different in every app, and some always have one at the end. Web pages write some spaces in another way.
fn is_same_text(a: &str, b: &str) -> bool {
    let plain = |text: &str| {
        let text = text.replace("\r\n", "\n").replace(['\r', '\u{2028}'], "\n");
        let text = text.replace('\u{a0}', " ");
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
        assert!(is_same_text("a\u{a0}b", "a b"));
        assert!(!is_same_text("a b", "a\nb"));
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
