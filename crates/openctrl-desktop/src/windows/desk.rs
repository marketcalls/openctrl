//! Everything that openctrl keeps about the screen between two calls. Lives on one thread, because UI Automation, the listeners
//! and the way of counting pixels belong to a thread.

use super::act::bring;
use super::find::Found;
use super::habits::{is_ready, up_to};
use super::known;
use super::matching::{self, Note};
use super::picture::{self, Shot};
use super::pixels::Pixels;
use super::points::{Area, Scale};
use super::post::has_kept_up;
use super::quiet::{Quiet, Source};
use super::read::{Limits, Reading, Roots, is_secret, read, read_steadily};
use super::same::is_same_window;
use super::system;
use super::tree;
use super::typed::History;
use super::uia::{ABOVE_US, ANSWER, Element, Failed, Uia, number};
use super::watch::{Watch, listen};
use super::window::{Windows, popups};
use openctrl_core::App;
use openctrl_core::action::Action;
use openctrl_core::safety::Approved;
use openctrl_core::screen::{
    Control, ControlId, Look, Place, Running, Settled, Signal, Target, Trouble, Window,
};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UIA_ProcessIdPropertyId;

/// As many as the AI gets at once.
const MOST_CONTROLS: usize = 150;
/// For one look at a window, whatever is in it.
pub const LOOK: Duration = Duration::from_secs(1);
/// For everything that belongs to one dialog or form.
pub const AROUND: Duration = Duration::from_secs(1);
pub const MOST_NODES: usize = 3000;
const LONGEST_SELECTION: usize = 4000;
/// An AI plans many steps from one look, and after each of them comes another look.
const LOOKS_KEPT: usize = 64;
/// Browsers, and apps that are made of web pages, get their page ready for others only from the first question on.
pub const WAKING: Duration = Duration::from_millis(1500);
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
    acted: Option<(Instant, Vec<Source>)>,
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
    /// Tests see and touch no other app than this one.
    pub only: Option<u32>,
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
            acted: None,
            apps: Vec::new(),
            english: Vec::new(),
            awake: Vec::new(),
            clicked: None,
            typed: History::default(),
            only,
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
            true => Instant::now(),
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
        };
        Ok(read_steadily(|| read(&self.uia, &roots, &limits()))?)
    }

    /// Reads, and gives an app that was never asked before the time to get ready.
    fn read_awake(&mut self, front: &Front) -> Result<Reading, Trouble> {
        let mut read = patiently(front.waking, || self.read(front))?;
        if self.awake.contains(&front.app.pid) {
            return Ok(read);
        }
        let end = Instant::now() + WAKING;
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

    pub fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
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
        println!(
            "DIAG pages {:?} complete {}",
            super::page::pages(&read.nodes),
            read.complete
        );
        let begin = Instant::now();
        let look = Look {
            number: self.number,
            front: front.app.clone(),
            window: Some(Window {
                address: self.windows.address(&self.uia, front.handle, &read),
                title: known::title(&front.window, &read),
                ..front.window.clone()
            }),
            others: self.windows.others(&self.uia, front.handle, self.only),
            controls: chosen.into_iter().map(|(_, control)| control).collect(),
            cut: cut || read.cut,
            selection: selection(&front),
            picture: shot.as_ref().map(|it| it.picture.clone()),
        };
        println!(
            "DIAG address, others and the rest took {:?}: {:?}",
            begin.elapsed(),
            look.others
        );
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
        let now = self.search(approved.action(), judged.aim.clone())?;
        let still_counts = match approved.action() {
            Action::WaitFor(..) => is_same_window(&judged.target, &now.target),
            _ => {
                matching::still_counts(judged.seen(), now.seen())
                    && matching::is_same_focus(judged.focus.as_ref(), now.focus.as_ref())
            }
        };
        if !still_counts {
            let (a, b) = (&judged.target, &now.target);
            println!("DIAG window {:?}\nDIAG window {:?}", a.window, b.window);
            println!(
                "DIAG app {} control {} complete {} {} certain {} {}",
                a.app == b.app,
                a.control == b.control,
                a.complete,
                b.complete,
                a.certain,
                b.certain
            );
            println!("DIAG fields {:?}\nDIAG fields {:?}", a.fields, b.fields);
            println!(
                "DIAG inner {:?} {:?} selected {:?} {:?}",
                a.inner_pages, b.inner_pages, a.selected, b.selected
            );
            println!(
                "DIAG language {:?} {:?} runs {:?} {:?}",
                a.language, b.language, a.runs, b.runs
            );
            println!("DIAG around {:?}\nDIAG around {:?}", a.around, b.around);
            println!(
                "DIAG focus {}",
                matching::is_same_focus(judged.focus.as_ref(), now.focus.as_ref())
            );
            return Err(Trouble::Gone);
        }
        if let Some(window) = now.window {
            self.watch(now.target.app.pid, window);
        }
        let before = self.watch.as_ref().map(|it| it.listen(Duration::ZERO));
        let sources = before.unwrap_or_default().into_iter().map(|it| it.1);
        self.acted = Some((Instant::now(), sources.collect()));
        let done = self.carry_out(&now, signal);
        let role = now.target.control.as_ref().map(|it| it.role);
        let field = now.element.as_ref().map(|it| (it, now.content.clone()));
        self.typed.add(&now.action, role, field, self.number);
        done
    }

    pub fn settle(&mut self, limit: Duration) -> Settled {
        let start = Instant::now();
        let end = start + limit;
        let (since, before) = self.acted.take().unwrap_or((start, Vec::new()));
        let mut quiet = Quiet::since(since, &before);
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
                        quiet.changed(source, at);
                    }
                }
                None => listen(wait),
            }
            if quiet.left(Instant::now()).is_zero() {
                if self.has_finished() {
                    return Settled::Quiet;
                }
                quiet = Quiet::since(Instant::now(), &before);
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

/// Asks again until this time if there is no answer. An app that nobody has asked before first has to load what answers, and one
/// that has just opened is busy with itself.
#[track_caller]
fn patiently<T>(until: Instant, mut ask: impl FnMut() -> Result<T, Trouble>) -> Result<T, Trouble> {
    let (start, from) = (Instant::now(), std::panic::Location::caller().line());
    loop {
        let answer = ask();
        println!(
            "DIAG line {from}: ok {} after {:?}",
            answer.is_ok(),
            start.elapsed()
        );
        match answer {
            Err(Trouble::NoAnswer) if Instant::now() < until => {
                listen(Duration::from_millis(15));
            }
            answer => return answer,
        }
    }
}

pub fn no_app() -> Trouble {
    Trouble::Failed("No app is in front.".into())
}

/// What is selected, unless it is in a password field.
fn selection(front: &Front) -> Option<String> {
    let focus = front.focus.as_ref()?;
    if is_secret(focus, front.scale) {
        return None;
    }
    let text = focus.selected_text(LONGEST_SELECTION)?;
    (!text.is_empty()).then(|| up_to(text, LONGEST_SELECTION))
}
