//! The Mac, as the task loop sees it.
//!
//! What decides something (which controls to show, whether it is still the same one, when an app is done) only computes and is
//! tested without a screen: everything in `seen`, which Windows uses too, and here `keys` and `pixels`. The rest talks to the
//! system.

mod act;
mod arrange;
mod ax;
mod clipboard;
pub(crate) mod closed;
mod dates;
mod dials;
#[cfg(test)]
pub(crate) mod fake;
mod files;
mod find;
mod folders;
mod input;
pub(crate) mod keep;
mod keys;
mod kind;
mod layout;
pub(crate) mod listener;
mod menu;
mod more;
#[cfg(test)]
pub(crate) mod on_screen;
pub(crate) mod person;
mod picture;
mod pixels;
mod pointer;
mod print;
mod read;
mod selected;
mod settings;
pub(crate) mod system;
pub(crate) mod taking;
pub(crate) mod text;
mod trash;
mod wake;
pub(crate) mod watch;
pub(crate) mod window;
#[cfg(test)]
mod without_screen;

use crate::apps;
use crate::permissions::{Permission, granted};
use crate::screenshot::Whose;
use crate::seen::{
    aim, around, drawing, look, matching, menus, near, page, quiet, reading, terminal, tree, typed,
    words,
};
use crate::session::Session;
use act::give_way;
use ax::{ANSWER, Element, Failed, Value, sure};
use find::{Aim, Found};
use matching::Note;
use openctrl_core::App;
use openctrl_core::action::Action;
use openctrl_core::hands::PersonDid;
use openctrl_core::safety::{Approved, Rules};
use openctrl_core::screen::{
    Control, ControlId, Desktop, InFront, Left, Look, MenuItem, Picture, Place, Role, Running,
    Settled, Signal, Target, Trouble, Unreadable, Window, WindowId, Word,
};
use picture::Shot;
use pixels::Pixels;
use quiet::{Deed, Quiet};
use read::{Limits, Reading, read_steadily};
use std::collections::VecDeque;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use typed::History;
use wake::Wake;
use watch::{Watch, listen};
use window::Windows;

pub use input::marker;

/// As many as can get a number. An AI gets fewer of them, and the task loop sees to that.
const MOST_CONTROLS: usize = 400;
/// For one look at a window, whatever is in it.
const LOOK: Duration = Duration::from_secs(1);
/// To ask what covers something. The numbers wait for it.
const SIGHT: Duration = Duration::from_millis(300);
const MOST_NODES: usize = 3000;
const LONGEST_SELECTION: usize = 4000;
/// An AI plans many steps from one look, and after each of them comes another look.
const LOOKS_KEPT: usize = 64;

/// Reads the apps on this Mac and works in them. Belongs to the thread that made it.
pub struct Mac {
    number: u64,
    windows: Windows,
    kept: VecDeque<Kept>,
    found: Option<Found>,
    wake: Wake,
    watch: Option<Watch>,
    /// When something was last done, and what had been moving by itself until then.
    deed: Deed,
    /// Found once, because that takes a moment.
    apps: Vec<App>,
    /// The apps that show their menus in English, with the moment in which they started.
    english: Vec<(u32, Option<u64>)>,
    typed: History<Element>,
    session: Session,
    /// What they hide is in no picture of the whole screen.
    rules: Rules,
    /// Tests see and touch no other app than this one.
    only: Option<u32>,
}

/// What the next desktop needs to find again what this one has shown. Everything else belongs to this thread or is found anew.
struct Past {
    number: u64,
    windows: Windows,
    kept: VecDeque<Kept>,
    typed: History<Element>,
}

// SAFETY: nothing in it but the elements is not `Send` by itself, because `leaves` takes the pixels out. An element is a name for
// something in another process. It never changes, belongs to no thread, and the system counts its owners in a way that holds on every
// thread. And only one desktop at a time has this.
unsafe impl Send for Past {}

/// What belongs to a look but is of no use to anybody else.
struct Kept {
    number: u64,
    window: Place,
    /// Of each control, in the order of the look.
    controls: Vec<(Element, Note)>,
    /// Of the newest look only, because it is large.
    pixels: Option<(Pixels, Place)>,
}

/// The app in front.
struct Front {
    app: Running,
    element: Element,
    window: Option<(Element, Window)>,
    focus: Option<Element>,
    /// What belongs to the app and not to a window, such as the menu after a right click.
    over: Vec<Element>,
}

impl Mac {
    /// `notes` is a file in openctrl's own folder. It lists the apps that openctrl has switched to show their controls, so that
    /// this can be taken back after a crash.
    pub fn new(notes: &Path) -> Mac {
        ax::limit_answers(ANSWER);
        Mac {
            number: 0,
            windows: Windows::default(),
            kept: VecDeque::new(),
            found: None,
            wake: Wake::new(notes),
            watch: None,
            deed: Deed::default(),
            apps: Vec::new(),
            english: Vec::new(),
            typed: History::default(),
            session: Session::default(),
            rules: Rules::default(),
            only: None,
        }
    }

    /// Every step is judged before it comes here. Only what may be in a picture of the whole screen shows after it was taken.
    pub fn with_rules(self, rules: Rules) -> Mac {
        Mac { rules, ..self }
    }

    fn front_pid(&self) -> Result<u32, Trouble> {
        let nobody = || Trouble::LostFocus("another app".into());
        match self.only {
            Some(only) => system::is_front(only).then_some(only).ok_or_else(nobody),
            None => {
                system::front_pid().ok_or_else(|| Trouble::Failed("No app is in front.".into()))
            }
        }
    }

    fn front(&mut self) -> Result<Front, Trouble> {
        if !may_control_apps() {
            return Err(Failed::NotPermitted.into());
        }
        let pid = self.front_pid()?;
        let app = system::running(pid);
        let element = Element::app(pid);
        let window = match front_window(&element)? {
            Some(window) => {
                let described = self.windows.describe(&window, &app)?;
                Some((window, described))
            }
            None => None,
        };
        let focus = focus(&element)?;
        Ok(Front {
            over: over_windows(&element, focus.as_ref()),
            focus,
            app,
            element,
            window,
        })
    }

    fn read(window: &Element, front: &Front) -> Result<Reading, Trouble> {
        let limits = || Limits::new(LOOK, MOST_NODES, false);
        let focus = front.focus.as_ref();
        let mut read = read_steadily(|| read::read_all(window, &front.over, focus, &limits()))?;
        terminal::by_its_end(&front.app.id, &mut read.nodes);
        Ok(read)
    }

    /// Listens to this app from now on.
    fn watch(&mut self, pid: u32) {
        if self.watch.as_ref().is_none_or(|it| it.pid != pid) {
            self.watch = Watch::new(pid);
        }
    }

    fn keep(&mut self, look: &Look, controls: Vec<(Element, Note)>, shot: Option<Shot>) {
        for old in &mut self.kept {
            old.pixels = None;
        }
        self.kept.push_back(Kept {
            number: look.number,
            window: look.window.as_ref().map_or(Place::default(), |it| it.place),
            controls,
            pixels: shot.map(|it| (it.pixels, it.picture.place)),
        });
        if self.kept.len() > LOOKS_KEPT {
            self.kept.pop_front();
        }
        self.typed
            .forget(self.kept.front().map_or(0, |it| it.number));
    }

    /// Whether the app has taken in everything it was sent and is not loading a page.
    fn has_finished(&mut self, pid: u32) -> bool {
        match Element::app(pid).get("AXFocusedWindow") {
            Ok(Value::One(window)) => !self.windows.is_loading(&window, pid),
            answer => answer != Err(Failed::NoAnswer),
        }
    }
}

impl Mac {
    /// `others` says whether every app is asked for its windows.
    fn look_around(&mut self, picture: bool, others: bool) -> Result<Look, Trouble> {
        self.session.is_open()?;
        let front = self.front()?;
        let shown = front.window.as_ref();
        self.wake.app(front.app.pid, shown.map(|it| &it.0));
        self.watch(front.app.pid);
        // At the same time as the controls are read, so that both show the same moment.
        let shot = shown.filter(|_| picture).map(|(_, window)| {
            let (pids, place) = ([front.app.pid, window.app.pid], window.place);
            thread::spawn(move || picture::capture(&pids, place))
        });
        self.number = look::next();
        let mut look = Look {
            number: self.number,
            front: front.app.clone(),
            ..Look::default()
        };
        let mut elements = Vec::new();
        if let Some(shown) = &front.window {
            let read = Mac::read(&shown.0, &front)?;
            let address = self.windows.address(&front.app, shown, &read);
            if address == Some(Err(Unreadable)) {
                self.wake.has_no_page(front.app.pid);
            }
            let (chosen, cut) = tree::choose(&read.nodes, MOST_CONTROLS);
            let notes = matching::notes(&read.nodes, &chosen);
            let controls = chosen
                .iter()
                .map(|(index, _)| read.elements[*index].clone());
            elements = controls.zip(notes).collect();
            self.typed.note(&read.elements, &read.nodes);
            look.window = Some(Window {
                address,
                ..shown.1.clone()
            });
            look.controls = chosen.into_iter().map(|(_, control)| control).collect();
            look.cut = cut || read.cut;
        }
        look.menu = open_menu(&front.element, &look.controls);
        let shot = shot.and_then(|it| it.join().ok().flatten());
        look.picture = shot.as_ref().map(|it| it.picture.clone());
        let focus = front.focus.as_ref().filter(|it| !is_secret(it));
        look.selection = focus.and_then(selection);
        look.before_caret = focus.and_then(before_caret);
        if others {
            let front_window = front.window.as_ref().map(|it| &it.0);
            let app = front.app.pid;
            let others = self.windows.others(app, front_window, self.only);
            (look.others, look.silent_browsers) = (others.windows, others.silent_browsers);
            if let (Some(window), false) = (&look.window, look.others.is_empty()) {
                arrange::say_where(window, &mut look.others, &arrange::whole_displays());
            }
        }
        self.keep(&look, elements, shot);
        Ok(look)
    }

    /// The person may have taken a while to say yes.
    fn still_there(&mut self, approved: &Approved, judged: &Found) -> Result<Found, Trouble> {
        let now = self.search(approved.action(), judged.aim.clone());
        let now = now.map_err(matching::before_the_step)?;
        if !matching::still_counts(judged.seen(), now.seen())
            || !matching::is_same_focus(judged.focus.as_ref(), now.focus.as_ref())
        {
            return Err(matching::missing(judged.late, now.late));
        }
        Ok(now)
    }
}

impl Desktop for Mac {
    fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.look_around(picture, true)
    }

    fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.look_around(picture, false)
    }

    fn words(&mut self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        text::lines(picture)
    }

    fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
        self.session.is_open()?;
        let aim = self.aim(action, look)?;
        let found = self.search(action, aim)?;
        let target = found.target.clone();
        self.found = Some(found);
        Ok(target)
    }

    fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        signal.check()?;
        self.session.is_open()?;
        let judged = self.found.take().ok_or(Trouble::Gone)?;
        // An approval for something that was found earlier, or for another action, says nothing about this.
        if judged.action != *approved.action() || judged.target != *approved.target() {
            return Err(Trouble::Gone);
        }
        let now = match judged.aim {
            // What openctrl waits for changes the window, so it is not the same any more. And nothing is sent to it.
            Aim::Now => judged,
            _ => self.still_there(&approved, &judged)?,
        };
        self.watch(now.target.app.pid);
        let before = self.watch.as_ref().map(|it| it.listen(Duration::ZERO));
        self.deed.begin(Instant::now(), before.unwrap_or_default());
        let whose = Whose::from(&approved);
        let done = give_way(&now, signal).and_then(|()| self.carry_out(&now, whose, signal));
        let role = now.target.control.as_ref().map(|it| it.role);
        let field = now.element.as_ref().map(|it| (it, now.content.clone()));
        self.typed.add(&now.action, role, field, self.number);
        done
    }

    fn texts_in(&mut self, window: WindowId) -> Result<Vec<String>, Trouble> {
        self.session.is_open()?;
        let window = self.windows.element(window).ok_or(Trouble::Gone)?;
        let app = window.pid().map(Element::app);
        let id = window
            .pid()
            .map_or(String::new(), |it| system::running(it).id);
        // "Export is complete" often comes in a window of its own.
        let front = app.as_ref().and_then(|it| front_window(it).ok().flatten());
        let focus = app.as_ref().and_then(|it| focus(it).ok().flatten());
        let mut texts = Vec::new();
        for window in std::iter::once(window).chain(front.as_ref().filter(|it| *it != window)) {
            let limits = || Limits::new(LOOK, MOST_NODES, false);
            let mut read = read_steadily(|| read::read(window, focus.as_ref(), &limits()))?;
            terminal::to_watch(&id, &mut read.nodes);
            texts.extend(tree::said_by(&read.nodes).map(str::to_owned));
        }
        Ok(texts)
    }

    fn copies(&mut self) -> Option<u64> {
        u64::try_from(system::copies()).ok()
    }

    fn in_front(&mut self) -> Option<InFront> {
        let pid = self.front_pid().ok()?;
        let window = dials::window_with_the_keys(&system::windows(), pid);
        Some(InFront {
            pid,
            window: window.unwrap_or_default().into(),
        })
    }

    fn person_did(&mut self) -> PersonDid {
        let did = crate::person::did();
        PersonDid {
            holds: did.holds || person::holds_anything(),
            ..did
        }
    }

    fn person_clicked_here(&mut self) -> Option<Instant> {
        let front = self.in_front()?.window;
        crate::person::last_click_into(|window| window == front)
    }

    fn out_of_sight(&mut self, look: &Look, controls: &[ControlId]) -> Vec<ControlId> {
        let end = Instant::now() + SIGHT;
        // Only this app is asked, so openctrl's own bar covers nothing.
        let app = Element::app(look.front.pid);
        let window = look.window.as_ref().map(|it| it.place);
        let is_hidden = |id: &ControlId| {
            let Ok(known) = self.remember(*id, look) else {
                return false;
            };
            let place = known.control.place;
            if known.control.in_menu && !system::is_on_a_display(pointer::middle(place)) {
                return true;
            }
            let seen = window.filter(|_| !known.control.in_menu);
            let seen = seen
                .and_then(|window| page::overlap(place, window))
                .unwrap_or(place);
            Instant::now() < end && pointer::is_covered(&app, &known.element, seen)
        };
        controls.iter().copied().filter(is_hidden).collect()
    }

    fn settle(&mut self, limit: Duration) -> Settled {
        let start = Instant::now();
        let end = start + limit;
        let mut quiet = self.deed.round(start);
        while Instant::now() < end {
            if let Ok(pid) = self.front_pid()
                && self.watch.as_ref().is_none_or(|it| it.pid != pid)
            {
                // Another app came to the front. It has to come to rest too.
                self.watch(pid);
                quiet = Quiet::since(Instant::now(), &[]);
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
                let pid = self.watch.as_ref().map(|it| it.pid);
                if pid.is_none_or(|it| self.has_finished(it)) {
                    return Settled::Quiet;
                }
                quiet = self.deed.round(Instant::now());
            }
        }
        Settled::StillMoving
    }

    fn person_left(&mut self) {
        self.session.person_left();
    }

    fn leaves(&mut self) -> Option<Left> {
        let mut kept = std::mem::take(&mut self.kept);
        for look in &mut kept {
            look.pixels = None; // nobody points at a picture of an earlier call
        }
        Some(Box::new(Past {
            number: self.number,
            windows: std::mem::take(&mut self.windows).only_numbers(),
            kept,
            typed: std::mem::take(&mut self.typed),
        }))
    }

    fn goes_on_with(&mut self, left: Left) {
        let Ok(past) = left.downcast::<Past>() else {
            return; // from another kind of desktop, so its numbers lead nowhere
        };
        let Past {
            number,
            windows,
            kept,
            typed,
        } = *past;
        self.number = number;
        self.windows = windows;
        self.kept = kept;
        self.typed = typed;
    }
}

fn may_control_apps() -> bool {
    #[cfg(test)]
    if fake::is_on() {
        return true;
    }
    granted(Permission::ControlApps)
}

/// The window that gets what is typed. Not every app says which one that is.
fn front_window(app: &Element) -> Result<Option<Element>, Failed> {
    let window = app.ask("AXFocusedWindow")?.and_then(Value::one);
    window.map_or_else(
        || Ok(app.ask("AXMainWindow")?.and_then(Value::one)),
        |it| Ok(Some(it)),
    )
}

fn focus(app: &Element) -> Result<Option<Element>, Failed> {
    Ok(app.ask("AXFocusedUIElement")?.and_then(Value::one))
}

/// What lies over the windows without being in one: menus that are open, though not the menu bar, and the field with the
/// keyboard, such as the one in which a file gets another name.
fn over_windows(app: &Element, focus: Option<&Element>) -> Vec<Element> {
    let mut children = app.many("AXChildren");
    children.retain(|it| match it.text("AXRole").as_deref() {
        Some("AXMenu") => true,
        Some("AXTextField" | "AXTextArea" | "AXComboBox") => focus == Some(it),
        _ => false,
    });
    children
}

/// What the open menu of the menu bar shows. Its items get numbers that no control of the window has.
fn open_menu(app: &Element, controls: &[Control]) -> Vec<MenuItem> {
    // Without an answer nothing is lost: a menu command also works as long as no menu is open.
    let items = menu::shown(app, Instant::now() + LOOK).unwrap_or_default();
    let first = controls.iter().map(|it| it.id.0 + 1).max().unwrap_or(0);
    let control = |item: &menu::Item, id| Control {
        id: ControlId(id),
        role: Role::MenuItem,
        name: item.path.last().cloned().unwrap_or_default(),
        enabled: item.enabled,
        place: item.place(),
        ..Control::default()
    };
    let items = items.into_iter().zip(first..).map(|(item, id)| MenuItem {
        control: control(&item, id),
        is_menu: item.is_menu(),
        path: item.path,
    });
    // The lines between the items have no name.
    let mut items: Vec<_> = items.collect();
    items.retain(|it| !it.control.name.is_empty() && it.control.place.height > 0.0);
    items
}

/// Whether nobody else may see what is in it. Without all of these answers it can be such a field.
fn is_secret(focus: &Element) -> bool {
    let ask = |name| {
        let answer = sure(focus.get(name)).ok()?;
        Some(answer.and_then(Value::text).unwrap_or_default())
    };
    let (Some(role), Some(subrole)) = (ask("AXRole"), ask("AXSubrole")) else {
        return true;
    };
    let (role, _) = kind::kind(&role, &subrole, "");
    let names = ["AXDescription", "AXTitle", "AXPlaceholderValue"];
    let is_password = |name: String| {
        kind::is_password(role, &subrole, &name)
            || tree::takes_text(role) && words::is_secret(&name)
    };
    names
        .into_iter()
        .any(|name| ask(name).is_none_or(is_password))
}

/// What is selected. Never ask this of a password field.
fn selection(focus: &Element) -> Option<String> {
    let text = focus.text("AXSelectedText")?;
    (!text.is_empty()).then(|| kind::cut(&text, LONGEST_SELECTION))
}

/// The letter before the caret, or nothing if the app does not say where that is. Never ask this of a password field.
fn before_caret(focus: &Element) -> Option<String> {
    let Ok(Value::Range(caret, _)) = focus.get("AXSelectedTextRange") else {
        return None;
    };
    if caret == 0 {
        return Some(String::new());
    }
    // Some letters count as two.
    let start = caret.saturating_sub(2);
    let part = match focus.part(start, caret - start) {
        Ok(part) => part.text()?,
        // Not every app gives out a part.
        Err(_) => {
            let text: Vec<_> = focus.text("AXValue")?.encode_utf16().collect();
            String::from_utf16_lossy(text.get(start..caret)?)
        }
    };
    part.chars().next_back().map(String::from)
}

/// A control of a look, and what this Mac knows about it besides.
#[derive(Clone)]
struct Remembered {
    control: Control,
    /// The number of the look.
    look: u64,
    window: Place,
    element: Element,
    note: Note,
    /// The app took too long for that look, or there was too much to read.
    in_part: bool,
}

impl Mac {
    fn remember(&self, id: ControlId, look: &Look) -> Result<Remembered, Trouble> {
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
}
