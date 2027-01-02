//! Everything that openctrl keeps about the screen between two calls. Lives on one thread, because UI Automation, the listeners
//! and the way of counting pixels belong to a thread.

use super::act::{bring, uncover};
use super::aside::Aside;
use super::find::Found;
use super::habits::{is_ready, up_to};
use super::known;
use super::matching::{self, Note};
use super::picture::{self, Shot};
use super::pixels::Pixels;
use super::points::{Area, Scale};
use super::post::{NextKey, has_kept_up};
use super::quiet::{Deed, Quiet};
use super::read::{Limits, Reading, Roots, is_secret, read, read_steadily};
use super::same::is_same_window;
use super::system;
use super::tree;
use super::typed::History;
use super::uia::{ABOVE_US, ANSWER, Element, Failed, Uia, number};
use super::watch::{Watch, listen};
use super::window::{Windows, popups};
use crate::screenshot::Whose;
use crate::seen::reading;
use crate::seen::terminal;
use openctrl_core::App;
use openctrl_core::action::Action;
use openctrl_core::safety::{Approved, Rules, is_terminal};
use openctrl_core::screen::{
    Control, ControlId, Look, Place, Running, Settled, Signal, Target, Trouble, Window, WindowId,
};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ControlTypePropertyId, UIA_DocumentControlTypeId, UIA_PaneControlTypeId,
    UIA_ProcessIdPropertyId, UIA_WindowControlTypeId,
};

/// As many as can get a number. An AI gets fewer of them, and the task loop sees to that.
const MOST_CONTROLS: usize = 400;
/// For one look at a window, whatever is in it.
pub const LOOK: Duration = Duration::from_secs(1);
/// For everything that belongs to one dialog or form.
pub const AROUND: Duration = Duration::from_secs(1);
pub const MOST_NODES: usize = 3000;
/// To ask what covers something. The numbers wait for it.
const SIGHT: Duration = Duration::from_millis(300);
const LONGEST_SELECTION: usize = 4000;
/// An AI plans many steps from one look, and after each of them comes another look.
const LOOKS_KEPT: usize = 64;
/// Browsers, and apps that are made of web pages, get their page ready for others only from the first question on.
pub const WAKING: Duration = Duration::from_millis(1500);
/// An app that has answered before can be busy for a moment, too.
const PATIENCE: Duration = Duration::from_millis(500);
/// Before an app that was too slow is asked once more.
const MOMENT: Duration = Duration::from_millis(150);
/// While one window closes and the next one comes, there is none in front.
const CHANGE: Duration = Duration::from_millis(300);

pub struct Desk {
    pub uia: Uia,
    number: u64,
    pub windows: Windows,
    pub kept: VecDeque<Kept>,
    found: Option<Found>,
    pub watch: Option<Watch>,
    /// When something was last done, and what had been moving by itself until then.
    deed: Deed,
    /// Found once, because that takes a moment.
    pub apps: Vec<App>,
    /// The processes, with the time of their start, whose menus are in English.
    pub english: Vec<(u32, Option<u64>)>,
    /// The processes that have been read before.
    awake: Vec<u32>,
    /// Two clicks at one place must not become a double click.
    pub clicked: Option<(Instant, (i32, i32))>,
    /// What openctrl wrote into fields itself.
    pub typed: History<Element>,
    /// During one step: the control that has just said that it has the focus, and where the next key went then. Only where nobody
    /// says so any more, see `take_focus`.
    pub confirmed: Option<(Element, NextKey)>,
    /// Tests see and touch no other app than this one.
    pub only: Option<u32>,
    /// What they hide is in no picture of the whole screen.
    pub rules: Rules,
}

/// What belongs to a look but is of no use to anybody else.
pub struct Kept {
    number: u64,
    window: Place,
    /// Of each control, in the order of the look.
    controls: Vec<(Element, Note)>,
    /// Of the newest look only, because it is large.
    pub pixels: Option<(Pixels, Area)>,
}

/// The app in front.
pub struct Front {
    pub app: Running,
    pub handle: HWND,
    /// Without the invisible borders, in pixels.
    pub area: Area,
    pub scale: Scale,
    pub browser: bool,
    pub root: Element,
    pub window: Window,
    pub focus: Option<Element>,
    /// Menus and lists that opened beside the window.
    pub popups: Vec<HWND>,
    menus: Vec<Element>,
    /// Until then the app may still get ready for the first questions.
    waking: Instant,
}

/// A control of a look, and what this computer knows about it besides.
#[derive(Clone)]
pub struct Remembered {
    pub control: Control,
    /// The number of the look.
    pub look: u64,
    pub window: Place,
    pub element: Element,
    pub note: Note,
    /// The app took too long for that look, or there was too much to read.
    pub in_part: bool,
}

impl Desk {
    /// COM has to be ready on this thread.
    pub fn new(only: Option<u32>) -> windows::core::Result<Desk> {
        Ok(Desk {
            uia: Uia::new()?,
            number: 0,
            windows: Windows::default(),
            kept: VecDeque::new(),
            found: None,
            watch: None,
            deed: Deed::default(),
            apps: Vec::new(),
            english: Vec::new(),
            awake: Vec::new(),
            clicked: None,
            typed: History::default(),
            confirmed: None,
            only,
            rules: Rules::default(),
        })
    }

    /// The window in front that does not belong to openctrl.
    pub fn front_window(&self) -> Result<HWND, Trouble> {
        let end = Instant::now() + CHANGE;
        let front = loop {
            match system::front_window() {
                Some(window) => break window,
                None if Instant::now() > end => {
                    return Err(no_app());
                }
                None => listen(Duration::from_millis(15)),
            }
        };
        let pid = system::app_of(front);
        match self.only {
            Some(only) if only == pid => Ok(front),
            Some(_) => Err(Trouble::LostFocus("another app".into())),
            None if !system::is_own(pid) => Ok(front),
            None => {
                let mut others = system::app_windows().into_iter();
                let is_next =
                    |it: &HWND| !system::is_own(system::app_of(*it)) && !system::is_minimized(*it);
                // The person sees the question that it waits for, and not the window behind that.
                let next = others.find(is_next).map(system::asking);
                next.ok_or_else(no_app)
            }
        }
    }

    pub fn front(&mut self) -> Result<Front, Trouble> {
        let handle = self.front_window()?;
        let pid = system::app_of(handle);
        if system::is_above_us(pid) {
            return Err(Trouble::OutOfReach(ABOVE_US.into()));
        }
        // Once for all of these questions, so that the look as a whole stays within its limit.
        let waking = match self.awake.contains(&pid) {
            true => Instant::now() + PATIENCE,
            false => Instant::now() + WAKING,
        };
        let root = patiently(waking, || Ok(self.uia.window(handle)?))?;
        let window = self.windows.describe(handle, Some(&root));
        let popups = popups(handle);
        let menus = popups.iter().filter_map(|it| self.uia.window(*it).ok());
        Ok(Front {
            app: window.app.clone(),
            handle,
            area: system::seen(handle).unwrap_or_default(),
            scale: system::scale(handle),
            browser: self.windows.is_browser(pid),
            focus: patiently(waking, || self.focus(pid))?,
            menus: menus.collect(),
            popups,
            root,
            window,
            waking,
        })
    }

    /// Where a key would arrive. Nothing if nobody knows, as while a window of openctrl itself has the focus.
    fn focus(&self, pid: u32) -> Result<Option<Element>, Trouble> {
        let focus = match self.uia.focus() {
            Err(Failed::NoAnswer) => return Err(Trouble::NoAnswer),
            focus => focus.ok(),
        };
        let is_ours = |it: &Element| {
            let process = it.now(UIA_ProcessIdPropertyId).ok();
            process.as_ref().and_then(number) == i32::try_from(std::process::id()).ok()
        };
        Ok(focus.filter(|it| system::is_own(pid) || !is_ours(it)))
    }

    /// A window of openctrl itself can be in front, such as after the person has said yes there. Then the one that was judged
    /// comes back first, because only it can say what has the focus in it.
    fn give_back(&self, window: HWND, signal: &Signal) -> Result<(), Trouble> {
        let ours = |it: HWND| system::is_own(system::app_of(it));
        if ours(window) || !system::front_window().is_some_and(ours) {
            return Ok(());
        }
        if !system::exists(window) {
            return Err(Trouble::Gone);
        }
        bring(window, signal)?;
        let end = Instant::now() + CHANGE;
        while self.focus(system::app_of(window))?.is_none() && Instant::now() < end {
            listen(Duration::from_millis(15));
        }
        Ok(())
    }

    pub fn read(&self, front: &Front) -> Result<Reading, Trouble> {
        let limits = || Limits::new(LOOK, MOST_NODES, false);
        let roots = Roots {
            first: &front.root,
            menus: &front.menus,
            focus: front.focus.as_ref(),
            scale: front.scale,
            browser: front.browser,
            terminal: is_terminal(&front.app.id),
        };
        let mut read = read_steadily(|| read(&self.uia, &roots, &limits()))?;
        terminal::by_its_end(&front.app.id, &mut read.nodes);
        Ok(read)
    }

    /// What a window of an earlier look says now, also if it is behind others.
    pub fn texts_in(&mut self, window: WindowId) -> Result<Vec<String>, Trouble> {
        let handle = self.windows.handle(window).ok_or(Trouble::Gone)?;
        let pid = system::app_of(handle);
        if system::is_above_us(pid) {
            return Err(Trouble::OutOfReach(ABOVE_US.into()));
        }
        let focus = self.focus(pid)?;
        // "Export is complete" often comes in a window of its own.
        let front = system::front_window().filter(|it| system::app_of(*it) == pid);
        let mut windows = vec![handle, system::asking(handle)];
        windows.extend(front);
        windows.dedup();
        let mut texts = Vec::new();
        for handle in windows {
            let root = self.uia.window(handle)?;
            let app = self.windows.describe(handle, Some(&root)).app.id;
            let roots = Roots {
                first: &root,
                menus: &[],
                focus: focus.as_ref(),
                scale: system::scale(handle),
                browser: self.windows.is_browser(pid),
                terminal: is_terminal(&app),
            };
            let limits = || Limits::new(LOOK, MOST_NODES, false);
            let mut read = read_steadily(|| read(&self.uia, &roots, &limits()))?;
            terminal::to_watch(&app, &mut read.nodes);
            texts.extend(tree::said_by(&read.nodes).map(str::to_owned));
        }
        Ok(texts)
    }

    /// Reads, and gives an app that was never asked before the time to get ready.
    fn read_awake(&mut self, front: &Front) -> Result<Reading, Trouble> {
        let mut read = patiently(front.waking, || self.read(front))?;
        if self.awake.contains(&front.app.pid) {
            // Windows shows an empty page, and says nothing about it, if the part of the app that has it did not answer in time.
            let is_whole = |it: &Reading| !it.late && is_ready(&it.nodes, front.browser);
            let again = || self.read(front);
            return Ok(once_more(read, is_whole, || listen(MOMENT), again));
        }
        // Counted from the first question on, so that a slow app cannot make the look longer than it may be.
        let end = (front.waking + WAKING).min(Instant::now() + WAKING);
        while !is_ready(&read.nodes, front.browser) && Instant::now() < end {
            match &self.watch {
                Some(watch) => drop(watch.listen(Duration::from_millis(100))),
                None => listen(Duration::from_millis(100)),
            }
            read = patiently(end, || self.read(front))?;
        }
        self.awake.push(front.app.pid);
        Ok(read)
    }

    /// Listens to this window from now on.
    fn watch(&mut self, pid: u32, window: HWND) {
        if self.watch.as_ref().is_none_or(|it| !it.is_for(pid, window)) {
            // The old one ends first, because both use the same place of this thread.
            self.watch = None;
            self.watch = Some(Watch::new(&self.uia, pid, window));
        }
    }

    /// `others` says whether it also lists the windows of all other apps.
    pub fn look(&mut self, picture: bool, others: bool) -> Result<Look, Trouble> {
        let front = self.front()?;
        self.watch(front.app.pid, front.handle);
        // At the same time as the controls are read, so that both show the same moment.
        let shot = picture.then(|| picture::take(front.handle, &front.popups, front.scale, None));
        let read = self.read_awake(&front)?;
        let (chosen, cut) = tree::choose(&read.nodes, MOST_CONTROLS);
        let notes = matching::notes(&read.nodes, &chosen);
        let elements = chosen
            .iter()
            .map(|(index, _)| read.elements[*index].clone());
        let elements = elements.zip(notes).collect();
        self.typed.note(&read.elements, &read.nodes);
        self.number += 1;
        let shot = shot.and_then(picture::Coming::wait);
        let focus = front
            .focus
            .as_ref()
            .filter(|it| !is_secret(it, front.scale));
        let others = match others {
            true => self.windows.others(&self.uia, front.handle, self.only),
            false => Vec::new(),
        };
        let look = Look {
            number: self.number,
            front: front.app.clone(),
            window: Some(Window {
                address: self.windows.address(&self.uia, front.handle, &read),
                title: known::title(&front.window, &read),
                ..front.window.clone()
            }),
            others,
            // All windows are in the list, and one that came too late says itself that nobody knows its page.
            silent_browsers: Vec::new(),
            controls: chosen.into_iter().map(|(_, control)| control).collect(),
            cut: cut || read.cut,
            selection: focus.and_then(selection),
            before_caret: focus.and_then(Element::before_caret),
            picture: shot.as_ref().map(|it| it.picture.clone()),
            // An open menu is a part of the window here.
            menu: Vec::new(),
        };
        self.keep(&look, elements, shot);
        Ok(look)
    }

    fn keep(&mut self, look: &Look, controls: Vec<(Element, Note)>, shot: Option<Shot>) {
        for old in &mut self.kept {
            old.pixels = None;
        }
        self.kept.push_back(Kept {
            number: look.number,
            window: look.window.as_ref().map_or(Place::default(), |it| it.place),
            controls,
            pixels: shot.map(|it| (it.pixels, it.area)),
        });
        if self.kept.len() > LOOKS_KEPT {
            self.kept.pop_front();
        }
        self.typed
            .forget(self.kept.front().map_or(0, |it| it.number));
    }

    pub fn remember(&self, id: ControlId, look: &Look) -> Result<Remembered, Trouble> {
        let position = look.controls.iter().position(|it| it.id == id);
        let position = position.ok_or(Trouble::Gone)?;
        // Without these notes nothing makes sure that it is the same one.
        let kept = self.kept.iter().find(|it| it.number == look.number);
        let kept = kept.ok_or(Trouble::Gone)?;
        let (element, note) = kept.controls.get(position).cloned().ok_or(Trouble::Gone)?;
        Ok(Remembered {
            control: look.controls[position].clone(),
            look: look.number,
            window: kept.window,
            element,
            note,
            in_part: look.cut,
        })
    }

    /// Which of these something else covers, in the middle and beside it, or lie on no display. If in doubt, they can be seen.
    pub fn out_of_sight(&self, look: &Look, controls: &[ControlId]) -> Vec<ControlId> {
        let end = Instant::now() + SIGHT;
        let window = look.window.as_ref();
        let Some(window) = window.and_then(|it| self.windows.handle(it.id)) else {
            return Vec::new();
        };
        let area = system::seen(window).unwrap_or_default();
        let known = controls.iter().filter_map(|id| {
            let known = self.remember(*id, look).ok()?;
            let all = known.element.area();
            let part = all.overlap(area).filter(|_| !known.control.in_menu);
            let [middle, beside, ..] = part.unwrap_or(all).spots();
            Some((*id, known, [middle, beside]))
        });
        let known: Vec<_> = known.collect();
        let places: Vec<_> = known.iter().flat_map(|(_, _, spots)| *spots).collect();
        // Openctrl's own bar covers nothing.
        let _aside = Aside::new(window, &places);
        let is_hidden = |known: &Remembered, spots: [(i32, i32); 2]| {
            let is_away = known.control.in_menu && !system::is_on_a_display(spots[0]);
            let is_covered =
                |spot| Instant::now() < end && self.lies_under(&known.element, window, spot);
            is_away || spots.into_iter().all(is_covered)
        };
        let hidden = known
            .into_iter()
            .filter(|(_, known, spots)| is_hidden(known, *spots));
        hidden.map(|(id, ..)| id).collect()
    }

    fn lies_under(&self, element: &Element, window: HWND, spot: (i32, i32)) -> bool {
        /// These lie below everything else.
        const GROUND: [i32; 3] = [
            UIA_WindowControlTypeId.0,
            UIA_PaneControlTypeId.0,
            UIA_DocumentControlTypeId.0,
        ];
        /// Pages have many groups in groups.
        const DEEP: usize = 40;
        self.uia.at(spot).is_ok_and(|hit| {
            let kind = hit.number(UIA_ControlTypePropertyId);
            // A window of another app is no ground of this one. The frame around an app can belong to another program.
            let is_same_app =
                hit.number(UIA_ProcessIdPropertyId) == element.number(UIA_ProcessIdPropertyId);
            let is_own = is_same_app || system::at(spot) == Some(window);
            let is_ground = kind.is_none_or(|kind| GROUND.contains(&kind)) && is_own;
            !is_ground
                && !self.uia.is_within(&hit, element, DEEP)
                && !self.uia.is_within(element, &hit, DEEP)
        })
    }

    pub fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
        let aim = self.aim(action, look)?;
        let found = self.search(action, aim)?;
        let target = found.target.clone();
        self.found = Some(found);
        Ok(target)
    }

    pub fn act(&mut self, approved: &Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        signal.check()?;
        let judged = self.found.take().ok_or(Trouble::Gone)?;
        // An approval for something that was found earlier, or for another action, says nothing about this.
        if judged.action != *approved.action() || judged.target != *approved.target() {
            return Err(Trouble::Gone);
        }
        if let Some(window) = judged.window {
            self.give_back(window, signal)?;
        }
        // The person may have taken a while to say yes.
        let now = self.search(approved.action(), judged.aim.clone());
        let now = now.map_err(matching::before_the_step)?;
        let still_counts = match approved.action() {
            Action::WaitFor(..) => is_same_window(&judged.target, &now.target),
            _ => {
                matching::still_counts(judged.seen(), now.seen())
                    && matching::is_same_focus(judged.focus.as_ref(), now.focus.as_ref())
            }
        };
        if !still_counts {
            tell_differences(&judged.target, &now.target);
            println!("ASK said {:?} now {:?}", judged.said, now.said);
            return Err(matching::missing(judged.late, now.late));
        }
        if let Some(window) = now.window {
            self.watch(now.target.app.pid, window);
        }
        let before = self.watch.as_ref().map(|it| it.listen(Duration::ZERO));
        self.deed.begin(Instant::now(), before.unwrap_or_default());
        let done = self.carry_out(&now, Whose::from(approved), signal);
        // Whatever came of it, the mouse and the keyboard have to work for the person.
        let _ = now.window.map(uncover);
        let role = now.target.control.as_ref().map(|it| it.role);
        let field = now.element.as_ref().map(|it| (it, now.content.clone()));
        self.typed.add(&now.action, role, field, self.number);
        done
    }

    pub fn settle(&mut self, limit: Duration) -> Settled {
        let start = Instant::now();
        let end = start + limit;
        let mut quiet = self.deed.round(start);
        while Instant::now() < end {
            if let Ok(window) = self.front_window() {
                let pid = system::app_of(window);
                if self.watch.as_ref().is_none_or(|it| !it.is_for(pid, window)) {
                    // Another window came to the front. It has to come to rest too.
                    self.watch(pid, window);
                    quiet = Quiet::since(Instant::now(), &[]);
                }
            }
            let now = Instant::now();
            let wait = quiet.left(now).min(end.saturating_duration_since(now));
            match &self.watch {
                Some(watch) => {
                    for (at, source) in watch.listen(wait) {
                        self.deed.hears(&mut quiet, source, at);
                    }
                }
                None => listen(wait),
            }
            if quiet.left(Instant::now()).is_zero() {
                if self.has_finished() {
                    return Settled::Quiet;
                }
                quiet = self.deed.round(Instant::now());
            }
        }
        Settled::StillMoving
    }

    /// Nobody has asked anything for this long.
    pub fn rest(&mut self, idle: Duration) {
        const LONG: Duration = Duration::from_secs(60);
        listen(Duration::ZERO);
        if idle > LONG {
            self.watch = None;
        }
    }

    /// Whether the app in front has taken in everything it was sent and is not loading a page.
    fn has_finished(&mut self) -> bool {
        let Ok(window) = self.front_window() else {
            return true;
        };
        let pid = system::app_of(window);
        // One that runs as administrator answers nobody, and waiting for it changes nothing.
        system::is_above_us(pid)
            || has_kept_up(window, ANSWER) && !self.windows.is_loading(&self.uia, window, pid)
    }
}

/// Only for trying.
fn tell_differences(a: &Target, b: &Target) {
    macro_rules! each {
        ($($field:ident),*) => {$(
            if a.$field != b.$field {
                println!("ASK other {}: {:?} now {:?}", stringify!($field), a.$field, b.$field);
            }
        )*};
    }
    each!(
        app,
        window,
        control,
        drop,
        names_there,
        around,
        unticked,
        ticked,
        chosen,
        complete,
        certain,
        fields,
        inner_pages
    );
    each!(
        selected,
        selected_text,
        menu_item,
        pressed_by_key,
        language,
        runs
    );
}

/// Asks again until this time if there is no answer. An app that nobody has asked before first has to load what answers, and one
/// that has just opened is busy with itself.
fn patiently<T>(until: Instant, mut ask: impl FnMut() -> Result<T, Trouble>) -> Result<T, Trouble> {
    loop {
        match ask() {
            Err(Trouble::NoAnswer) if Instant::now() < until => {
                listen(Duration::from_millis(15));
            }
            answer => return answer,
        }
    }
}

/// Reads once more if this is not all of the window, such as when a page that has just opened is busy with itself. The better one
/// counts. Reading changes nothing in the app, so this does nothing twice.
fn once_more<E>(
    first: reading::Reading<E>,
    is_whole: impl Fn(&reading::Reading<E>) -> bool,
    pause: impl FnOnce(),
    read: impl FnOnce() -> Result<reading::Reading<E>, Trouble>,
) -> reading::Reading<E> {
    if is_whole(&first) {
        return first;
    }
    pause();
    match read() {
        Ok(again) if is_whole(&again) || again.nodes.len() > first.nodes.len() => again,
        _ => first,
    }
}

pub fn no_app() -> Trouble {
    Trouble::Failed("No app is in front.".into())
}

/// What is selected. Never ask this of a password field.
pub fn selection(focus: &Element) -> Option<String> {
    let text = focus.selected_text(LONGEST_SELECTION)?;
    (!text.is_empty()).then(|| up_to(text, LONGEST_SELECTION))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seen::tree::tests::tree;

    #[test]
    fn a_window_that_was_not_read_as_a_whole_is_read_once_more_and_the_better_one_counts() {
        let read = |text: &str, late| {
            let nodes = tree(text);
            let elements = vec![0; nodes.len()];
            reading::Reading {
                late,
                ..reading::Reading::new(nodes, elements)
            }
        };
        // An empty page that nobody calls late is not the whole window either.
        let is_whole = |it: &reading::Reading<i32>| !it.late && it.nodes.len() > 1;
        let (empty, small, page) = ("group", "group\n  text Hello", "group\n  list\n    row Sam");
        let mut tries = 0;
        let mut look = |first, second| {
            let then = || {
                tries += 1;
                second
            };
            once_more(first, is_whole, || {}, then).nodes.len()
        };
        assert_eq!(look(read(small, true), Ok(read(page, false))), 3);
        assert_eq!(look(read(empty, false), Ok(read(page, false))), 3);
        assert_eq!(look(read(small, true), Ok(read(page, true))), 3);
        assert_eq!(look(read(page, true), Ok(read(empty, false))), 3);
        assert_eq!(look(read(page, true), Err(Trouble::NoAnswer)), 3);
        // The list is gone now, and the app was in time.
        assert_eq!(look(read(page, true), Ok(read(small, false))), 2);
        assert_eq!(look(read(small, false), Ok(read(page, false))), 2);
        assert_eq!(tries, 6, "a whole one is read once");
    }
}
