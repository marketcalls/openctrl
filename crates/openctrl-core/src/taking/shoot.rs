//! Takes the picture that a person asked for, and decides what may be in it.

use super::choose::ground::INSIDE;
use super::shot::{grown, shared, size};
use super::wait::wait;
use super::{
    Camera, Display, NotTaken, Of, Seen, Shot, Shown, ShownWindow, Subject, Take, Taken, What,
    page, seen,
};
use crate::safety::{Rules, Told};
use crate::screen::{Control, Desktop, InFront, Look, Place, Signal, Trouble, Unreadable, Window};
use crate::spoken::plain_words;
use crate::task::Hands;
use crate::touch::called;
use std::sync::Mutex;
use std::thread;

/// Around a control, in points, so that one sees where it is.
const ROOM: f32 = 16.0;
/// Another window can come to the front just when the picture is taken.
const TRIES: usize = 3;
/// A smaller area was a click and no area.
const SMALLEST: f32 = 2.0;
const NO_WINDOW: &str = "There is no window in front that I could take a picture of.";

/// The area that was taken last. Nobody wants to draw it again for every picture of a row.
static LAST_AREA: Mutex<Option<Place>> = Mutex::new(None);

pub fn last_area() -> Option<Place> {
    *LAST_AREA.lock().unwrap_or_else(|it| it.into_inner())
}

/// The area to take for a control at this place.
pub fn with_room(place: Place) -> Place {
    grown(place, ROOM)
}

/// Takes the picture. `rules` are those of the settings, because what the person hid is in no picture. `told` counts only for
/// scrolling through a long page. Blocks for as long as the person wants it to wait, so never on the UI thread.
pub fn take(
    take: &Take,
    told: &Told,
    rules: &Rules,
    hands: &mut Hands,
    camera: &mut dyn Camera,
) -> Result<Taken, NotTaken> {
    let what = match &take.what {
        What::AreaByHand => return Err(NotTaken::ByHand),
        What::LastArea => What::Area(last_area().ok_or_else(|| {
            failed(
                "There is no last area yet. Say \u{201c}take a picture of an area\u{201d} first.",
            )
        })?),
        what => what.clone(),
    };
    wait(take.wait, hands.person, hands.signal)?;
    let mut taker = Taker {
        pointer: take.pointer,
        told,
        rules,
        hands,
        camera,
    };
    let taken = match what {
        What::Front | What::AreaByHand | What::LastArea => taker.window(),
        What::App(name) => taker.app(&name),
        What::Control(name) => taker.control(&name),
        What::LongPage => page::take(&mut taker),
        What::Screen => taker.screen(Of::Screen),
        What::Display(number) => taker.display(number),
        What::Area(place) => taker.area(place),
    }?;
    // Whoever says stop does not want it, also if it is there. A long page ends itself.
    match taker.hands.signal.check() {
        Err(Trouble::Stopped) if taken.incomplete.is_none() => Err(Trouble::Stopped.into()),
        _ => Ok(taken),
    }
}

fn failed(why: impl Into<String>) -> NotTaken {
    Trouble::Failed(why.into()).into()
}

/// The whole screen for files that the person gets without having seen the pictures: one of each display if they go `apart`, and one
/// of all otherwise. What the rules keep out of pictures is not in them. `look` is that of the desktop, at the same moment.
pub fn screenshots(
    apart: bool,
    rules: &Rules,
    signal: &Signal,
    camera: &mut dyn Camera,
    look: impl FnOnce() -> Result<Look, Trouble>,
) -> Result<Vec<Shot>, Trouble> {
    let of = match apart {
        true => {
            let displays = camera.shown()?.displays.into_iter();
            displays.map(|it| Of::Area(it.place)).collect()
        }
        false => vec![Of::Screen],
    };
    let (shots, _) = of_screen(of, false, rules, camera, look)?;
    match signal.check() {
        Err(Trouble::Stopped) => Err(Trouble::Stopped),
        _ => Ok(shots),
    }
}

/// Whatever is at these places, apart from what the rules keep out of pictures, and what the desktop says at the same moment.
fn of_screen(
    of: Vec<Of>,
    pointer: bool,
    rules: &Rules,
    camera: &mut dyn Camera,
    look: impl FnOnce() -> Result<Look, Trouble>,
) -> Result<(Vec<Shot>, Option<Look>), Trouble> {
    let without = hidden(rules, &camera.shown()?, None);
    let subjects = of.into_iter().map(|of| Subject {
        of,
        pointer,
        without: without.clone(),
    });
    let subjects: Vec<_> = subjects.collect();
    let shoot = |camera: &mut dyn Camera| -> Vec<Result<Shot, Trouble>> {
        subjects.iter().map(|it| camera.shoot(it)).collect()
    };
    let (shots, look) = at_once(camera, shoot, look);
    let look = match look {
        Ok(look) => Some(look),
        Err(trouble @ (Trouble::Stopped | Trouble::Locked)) => return Err(trouble),
        // Which pages are open is not known then, and one of them may be hidden.
        Err(trouble) if !rules.hidden.is_empty() => return Err(trouble),
        Err(_) => None,
    };
    let shots = shots.ok_or_else(broken)?.into_iter().zip(subjects);
    let shots =
        shots.map(|(shot, subject)| without_hidden(shot, subject, rules, camera, look.as_ref()));
    Ok((shots.collect::<Result<_, _>>()?, look))
}

/// Takes the picture again if something is in it that must not be: a hidden page, whose address is known only after the look,
/// or a window that opened meanwhile. Both are rare, so the first picture waits for neither.
fn without_hidden(
    mut shot: Result<Shot, Trouble>,
    mut subject: Subject,
    rules: &Rules,
    camera: &mut dyn Camera,
    look: Option<&Look>,
) -> Result<Shot, Trouble> {
    for _ in 0..TRIES {
        let mut more = hidden(rules, &camera.shown()?, look);
        more.retain(|it| !subject.without.contains(it));
        if more.is_empty() {
            return shot;
        }
        subject.without.extend(more);
        shot = camera.shoot(&subject);
    }
    Err(Trouble::Failed(
        "Windows opened while I took the picture. Say it again.".into(),
    ))
}

/// What the camera does, or nothing if that broke, and what the desktop says at the same moment.
fn at_once<S: Send, T>(
    camera: &mut dyn Camera,
    shoot: impl FnOnce(&mut dyn Camera) -> S + Send,
    read: impl FnOnce() -> T,
) -> (Option<S>, T) {
    thread::scope(|scope| {
        let shot = scope.spawn(move || shoot(camera));
        let read = read();
        (shot.join().ok(), read)
    })
}

fn broken() -> Trouble {
    Trouble::Failed("The picture could not be taken. Try it again.".into())
}

/// Everything that it takes for one picture.
pub(super) struct Taker<'a, 'b> {
    pub pointer: bool,
    pub told: &'a Told,
    pub rules: &'a Rules,
    pub hands: &'a mut Hands<'b>,
    pub camera: &'a mut dyn Camera,
}

/// The window in front, and what is in it.
pub(super) struct Front {
    pub window: InFront,
    pub look: Look,
    pub shot: Shot,
}

impl Taker<'_, '_> {
    /// The picture, and what the desktop says at the same moment. An error of the picture comes last, because what the desktop
    /// says can mean that there must be none.
    fn at_once<T>(
        &mut self,
        subject: &Subject,
        read: impl FnOnce(&mut dyn Desktop) -> T,
    ) -> (Result<Shot, Trouble>, T) {
        let desktop = &mut *self.hands.desktop;
        let shoot = |camera: &mut dyn Camera| camera.shoot(subject);
        let (shot, read) = at_once(self.camera, shoot, || read(desktop));
        (shot.unwrap_or_else(|| Err(broken())), read)
    }

    /// Nothing that the rules keep out of pictures.
    pub fn front(&mut self, pointer: bool) -> Result<Front, NotTaken> {
        let mut in_front = String::new();
        for _ in 0..TRIES {
            let window = self.hands.desktop.in_front().filter(|it| it.window != 0);
            let window = window.ok_or_else(|| failed(NO_WINDOW))?;
            let subject = Subject {
                of: Of::Window(window.window),
                pointer,
                without: Vec::new(),
            };
            let (shot, look) = self.at_once(&subject, |desktop| desktop.look_at_front(false));
            let look = look?;
            if self.hands.signal.check() == Err(Trouble::Stopped) {
                return Err(Trouble::Stopped.into());
            }
            if self.hands.desktop.in_front() != Some(window) {
                in_front = look.front.name;
                continue;
            }
            if let Some(why) = self.rules.hides(&look.front, look.window.as_ref()) {
                return Err(NotTaken::Refused(why));
            }
            let shot = shot?;
            return Ok(Front { window, look, shot });
        }
        Err(Trouble::LostFocus(in_front).into())
    }

    fn window(&mut self) -> Result<Taken, NotTaken> {
        let front = self.front(self.pointer)?;
        self.finish(front.shot, Some(&front.look), true)
    }

    fn control(&mut self, name: &str) -> Result<Taken, NotTaken> {
        let Front { look, shot, .. } = self.front(self.pointer)?;
        let in_sight: Vec<Control> = look
            .controls
            .iter()
            .filter(|it| shot.shows(it.place).is_some())
            .cloned()
            .collect();
        let mut found: Vec<&Control> = Vec::new();
        for control in called(name, &in_sight) {
            // A link and the text in it, for example.
            let is_inside = |other: &&Control| {
                let both = shared(other.place, control.place).map_or(0.0, size);
                both > 0.8 * size(other.place).min(size(control.place))
            };
            if !found.iter().any(is_inside) {
                found.push(control);
            }
        }
        let control = match &found[..] {
            [] => {
                return Err(failed(format!(
                    "I see nothing called \u{201c}{name}\u{201d} in this window. Say \u{201c}show numbers\u{201d} to see what is there."
                )));
            }
            [only] => *only,
            _ => {
                let mut all: Vec<Seen> = found.iter().map(|it| seen::with_its_place(it)).collect();
                all.sort_by(|a, b| {
                    let (a, b) = (a.place, b.place);
                    a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
                });
                return Err(NotTaken::Which(all));
            }
        };
        let shot = shot.cut_to(with_room(control.place)).ok_or(Trouble::Gone)?;
        self.finish(shot, Some(&look), false)
    }

    fn app(&mut self, name: &str) -> Result<Taken, NotTaken> {
        let shown = self.camera.shown()?;
        let found = window_of(name, &shown.windows)?;
        if self.hands.desktop.in_front().map(|it| it.window) == Some(found.number) {
            return self.window();
        }
        let subject = Subject {
            of: Of::Window(found.number),
            pointer: self.pointer,
            without: Vec::new(),
        };
        let (shot, look) = self.at_once(&subject, |desktop| desktop.look(false));
        let window = match &look {
            Ok(look) => described(found, look, &shown),
            Err(trouble @ (Trouble::Stopped | Trouble::Locked)) => {
                return Err(trouble.clone().into());
            }
            // Which page is open is not known then, and it may be the hidden one.
            Err(trouble) if !self.rules.hidden.is_empty() => return Err(trouble.clone().into()),
            Err(_) => without_address(found),
        };
        if let Some(why) = self.rules.hides_in_background(&window) {
            return Err(NotTaken::Refused(why));
        }
        if hidden(self.rules, &shown, look.as_ref().ok()).contains(&found.number) {
            let why = "This window belongs to a page that you hid from openctrl.";
            return Err(NotTaken::Refused(why.into()));
        }
        let taken = self.finish(shot?, None, true)?;
        Ok(Taken {
            app: found.app.name.clone(),
            title: found.title.clone(),
            ..taken
        })
    }

    fn display(&mut self, number: usize) -> Result<Taken, NotTaken> {
        let displays = self.camera.shown()?.displays;
        let display = number.checked_sub(1).and_then(|it| displays.get(it));
        let display = display.ok_or_else(|| {
            failed(match displays.len() {
                0 | 1 => "This computer has only one display.".into(),
                count => format!("This computer has {count} displays."),
            })
        })?;
        self.screen(Of::Area(display.place))
    }

    fn area(&mut self, place: Place) -> Result<Taken, NotTaken> {
        let displays = self.camera.shown()?.displays;
        let is_large = place.width >= SMALLEST && place.height >= SMALLEST;
        let is_there = displays.iter().any(|it| shared(it.place, place).is_some());
        // Between two displays the camera knows the size, because it counts in pixels.
        if !(is_large && is_there || is_over_two(place, &displays)) {
            return Err(failed(
                "This area is on no display. Say \u{201c}take a picture of an area\u{201d} and draw it again.",
            ));
        }
        let taken = self.screen(Of::Area(place))?;
        *LAST_AREA.lock().unwrap_or_else(|it| it.into_inner()) = Some(place);
        Ok(taken)
    }

    /// Whatever is at this place, apart from what the rules keep out of pictures.
    fn screen(&mut self, of: Of) -> Result<Taken, NotTaken> {
        let desktop = &mut *self.hands.desktop;
        let look = || desktop.look(false);
        let (shots, look) = of_screen(vec![of], self.pointer, self.rules, self.camera, look)?;
        let shot = shots.into_iter().next().ok_or_else(broken)?;
        // What is in a hidden window has no name here either.
        let look = look.filter(|it| self.rules.hides(&it.front, it.window.as_ref()).is_none());
        self.finish(shot, look.as_ref(), true)
    }

    /// `recognizes` the words in it if nothing else says what is there.
    pub fn finish(
        &mut self,
        shot: Shot,
        look: Option<&Look>,
        recognizes: bool,
    ) -> Result<Taken, NotTaken> {
        let window = look.and_then(|it| it.window.as_ref());
        let is_in_window = window.is_some_and(|it| {
            let all = size(shot.place());
            shared(it.place, shot.place()).map_or(0.0, size) > 0.9 * all
        });
        let named = look.filter(|_| is_in_window);
        let mut taken = Taken {
            scale: shot.scale(),
            place: shot.place(),
            seen: look
                .map(|it| seen::controls_in(it, &shot))
                .unwrap_or_default(),
            app: named.map(|it| it.front.name.clone()).unwrap_or_default(),
            title: named
                .and(window)
                .map(|it| it.title.clone())
                .unwrap_or_default(),
            time: self.camera.now(),
            incomplete: None,
            unread: None,
            secrets: look
                .map(|it| seen::secrets_in(it, &shot))
                .unwrap_or_default(),
            width: shot.width,
            height: shot.height,
            rgba: shot.rgba,
        };
        let tells = look.is_some_and(seen::tells_names) && !taken.seen.is_empty();
        if recognizes && !tells {
            self.recognize(&mut taken);
        }
        Ok(taken)
    }

    /// Without words the picture is still a good one.
    pub fn recognize(&mut self, taken: &mut Taken) {
        if self.hands.signal.check() != Err(Trouble::Stopped) {
            let _ = seen::recognize(taken, &mut |it| self.hands.desktop.words(it));
        }
    }
}

/// The first one of an app that is called so. The whole name counts more than a word of it, and a window more than a menu. Videos
/// find their window by it too.
pub fn window_of<'a>(name: &str, windows: &'a [ShownWindow]) -> Result<&'a ShownWindow, NotTaken> {
    let said = plain_words(name);
    let words = |it: &ShownWindow| plain_words(&it.app.name);
    let (beside, own): (Vec<_>, Vec<_>) = windows.iter().partition(|it| it.is_beside);
    let windows = || own.iter().chain(&beside).copied();
    let is_called = |it: &&ShownWindow| !said.is_empty() && words(it) == said;
    if let Some(window) = windows().find(is_called) {
        return Ok(window);
    }
    let has_all = |it: &&ShownWindow| {
        let words = words(it);
        !said.is_empty() && said.iter().all(|word| words.contains(word))
    };
    let mut found = windows().filter(has_all);
    let first = found.next().ok_or_else(|| {
        failed(format!(
            "I see no window of \u{201c}{name}\u{201d}. Open it first, and say it again."
        ))
    })?;
    match found.find(|it| it.app.name != first.app.name) {
        None => Ok(first),
        Some(other) => Err(failed(format!(
            "{} and {} are both open. Say the whole name.",
            first.app.name, other.app.name
        ))),
    }
}

/// The windows that are in no picture, as far as their app, their title and a look tell, with what opened out of them.
pub(crate) fn hidden(rules: &Rules, shown: &Shown, look: Option<&Look>) -> Vec<u64> {
    let is_hidden = |it: &&ShownWindow| rules.hides(&it.app, Some(&without_address(it))).is_some();
    let windows = shown.windows.iter().chain(&shown.around);
    let windows = windows.filter(is_hidden);
    let mut numbers: Vec<u64> = windows.map(|it| it.number).collect();
    if let Some(look) = look {
        numbers.extend(hidden_pages(rules, look, shown));
    }
    let more = opened_by(&numbers, shown, look);
    numbers.extend(more);
    numbers
}

/// What belongs to one of these windows: every menu of the same app, and its windows that lie over it. They say nothing about
/// themselves, and a menu or the preview of a print shows what the page does. Only another page, which has its own address, does not
/// belong to it.
fn opened_by(numbers: &[u64], shown: &Shown, look: Option<&Look>) -> Vec<u64> {
    let all = look
        .into_iter()
        .flat_map(|it| it.window.iter().chain(&it.others));
    let pages: Vec<Place> = all
        .filter(|it| matches!(it.address, Some(Ok(_))))
        .map(|it| it.place)
        .collect();
    let windows = &shown.windows;
    let belongs = |at: usize, it: &ShownWindow| {
        let mut behind = windows.iter().enumerate();
        behind.any(|(other, hidden)| {
            let is_over = at < other && shared(it.place, hidden.place).is_some();
            hidden.app.pid == it.app.pid
                && numbers.contains(&hidden.number)
                && (it.is_beside || is_over && !pages.iter().any(|page| is_at(*page, it.place)))
        })
    };
    let found = windows
        .iter()
        .enumerate()
        .filter(|(at, it)| belongs(*at, it));
    found.map(|(_, it)| it.number).collect()
}

fn without_address(window: &ShownWindow) -> Window {
    Window {
        app: window.app.clone(),
        title: window.title.clone(),
        place: window.place,
        ..Window::default()
    }
}

/// The browser windows with a page that is in no picture. If nobody can tell which of several windows it is, all of that browser.
fn hidden_pages(rules: &Rules, look: &Look, shown: &Shown) -> Vec<u64> {
    let mut numbers = Vec::new();
    let windows = look.window.iter().chain(&look.others);
    for window in windows.filter(|it| !it.minimized && it.address.is_some()) {
        if rules.hides_in_background(window).is_none() {
            continue;
        }
        let of_app = || {
            shown
                .windows
                .iter()
                .filter(|it| it.app.pid == window.app.pid)
        };
        let same: Vec<_> = of_app()
            .filter(|it| is_at(it.place, window.place))
            .collect();
        match &same[..] {
            [] => numbers.extend(of_app().map(|it| it.number)),
            same => numbers.extend(same.iter().map(|it| it.number)),
        }
    }
    let of_silent = shown
        .windows
        .iter()
        .filter(|it| is_unknown(it, look, shown));
    let is_hidden = |it: &&ShownWindow| {
        let page = described(it, look, shown);
        rules.hides_in_background(&page).is_some()
    };
    numbers.extend(of_silent.filter(is_hidden).map(|it| it.number));
    numbers
}

/// Whether it is a window of a browser that did not say in time what is in it.
fn is_unknown(window: &ShownWindow, look: &Look, shown: &Shown) -> bool {
    let pid = window.app.pid;
    let told = look.window.iter().chain(&look.others);
    let told = told.filter(|it| it.app.pid == pid && is_at(it.place, window.place));
    let there = shown.windows.iter();
    let there = there.filter(|it| it.app.pid == pid && is_at(it.place, window.place));
    look.silent_browsers.contains(&pid) && told.count() < there.count()
}

/// The same window, as the system and as the app itself describe it.
fn is_at(a: Place, b: Place) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= 2.0;
    near(a.x, b.x) && near(a.y, b.y) && near(a.width, b.width) && near(a.height, b.height)
}

/// With the address of its page, if it has one.
fn described(window: &ShownWindow, look: &Look, shown: &Shown) -> Window {
    if is_unknown(window, look, shown) {
        return Window {
            address: Some(Err(Unreadable)),
            ..without_address(window)
        };
    }
    let windows = look.window.iter().chain(&look.others);
    let mut of_app = windows.filter(|it| it.app.pid == window.app.pid);
    let same = of_app.find(|it| is_at(it.place, window.place));
    same.cloned().unwrap_or_else(|| without_address(window))
}

#[cfg(test)]
mod tests;

/// Whether its corners lie on two displays.
fn is_over_two(area: Place, displays: &[Display]) -> bool {
    let on = |x: f32, y: f32| displays.iter().position(|it| it.place.has(x, y));
    let first = on(area.x + INSIDE, area.y + INSIDE);
    let (right, bottom) = (area.x + area.width, area.y + area.height);
    let last = on(right - INSIDE, bottom - INSIDE);
    first.is_some() && last.is_some() && first != last
}
