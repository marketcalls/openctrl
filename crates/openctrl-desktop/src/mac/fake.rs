//! An app that exists only in a test. Whatever asks the system about a control asks here instead, so that a test can let an app
//! hang, lose the focus or change its list at exactly the wrong moment. Nothing here reaches the screen or another app.

use super::ax::{Answer, Element, Failed, Value};
use super::clipboard::{Item, Lent};
use super::input::Event;
use super::page::overlap;
use super::read::place;
use super::system::Listed;
use crate::session;
use openctrl_core::screen::{Place, Running};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// No process ever has such a number. The things in the app get the numbers after it.
pub const APP: u32 = 2_000_000_000;
const RETURN: u16 = 36;

#[derive(Default)]
struct Screen {
    things: HashMap<Element, HashMap<String, Answer>>,
    /// What belongs to another app than the one in front.
    owners: HashMap<Element, u32>,
    traps: Vec<Trap>,
    done: Vec<(String, Element)>,
    made: u32,
    keys: Keys,
    /// What the system knows about the apps, if that matters.
    apps: HashMap<u32, Playing>,
    /// The windows of the whole screen, from the front to the back. Without them there is only the one with the focus.
    listed: Option<Vec<Listed>>,
    /// Fields that take a text without showing it.
    quiet: Vec<Element>,
    /// Lists in which only one row can be selected.
    single: Vec<Element>,
    /// Controls that never have the focus.
    unfocused: Vec<Element>,
    /// How long a window takes to get to its new place, and what is on its way.
    slow: Duration,
    narrowest: f64,
    coming: Vec<(Instant, Element, String, Value)>,
    /// Beside the first one.
    second_display: Option<Place>,
    /// How often an app has begun to drag something with the help of the system.
    drags: isize,
    /// What the app does when it is asked to quit.
    quits: Option<Spring>,
    /// What comes of it when the system ends the app.
    ends: Option<Spring>,
    clipboard: Option<Clipboard>,
}

struct Clipboard {
    /// Empty if nothing was copied.
    text: String,
    times: isize,
    stays: bool,
    lent: Option<Spring>,
    pasted: Option<Spring>,
}

#[derive(Clone, Default)]
struct Playing {
    name: String,
    id: String,
    program: Option<PathBuf>,
    ended: bool,
    browser: bool,
}

/// The keys of an app that is slower than openctrl. It still answers questions, and takes a key now and then.
#[derive(Default)]
struct Keys {
    /// How many questions it answers for each key that it takes. With 0 it takes every key at once.
    questions: usize,
    asked: usize,
    waiting: VecDeque<Event>,
    /// The process that got each of them.
    to: Vec<u32>,
    /// What a field makes of what is typed.
    makes: Option<fn(&str) -> String>,
    /// So many texts or movements from now on, and what happens then.
    sent: Option<(usize, Spring)>,
    taken: Option<(usize, Spring)>,
}

type Spring = Box<dyn FnOnce()>;

/// Something that happens in the moment in which somebody asks for this.
struct Trap {
    element: Element,
    name: String,
    spring: Spring,
}

thread_local! {
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

fn screen<T>(look: impl FnOnce(&mut Screen) -> T) -> Option<T> {
    SCREEN.with_borrow_mut(|screen| screen.as_mut().map(look))
}

/// While this lives, the thread of the test sees only this app.
pub struct Fake {
    pub app: Element,
    pub window: Element,
}

impl Fake {
    /// In front, with one empty window that has the focus.
    pub fn new() -> Fake {
        SCREEN.set(Some(Screen::default()));
        is_locked(false);
        let whole = Element::whole_system();
        let app = Element::app(APP);
        for element in [&whole, &app] {
            screen(|it| it.things.insert(element.clone(), HashMap::new()));
        }
        set(&whole, "AXFocusedApplication", Value::One(app.clone()));
        set(&app, "AXRole", text("AXApplication"));
        set(&app, "AXFrontmost", Value::Flag(true));
        let window = window("Things");
        Fake { app, window }
    }

    /// Puts what is drawn into the window. Gives back one element for each line.
    pub fn draw(&self, drawing: &str) -> Vec<Element> {
        draw(&self.window, drawing)
    }

    pub fn menu_bar(&self, drawing: &str) -> Vec<Element> {
        let bar = thing("AXMenuBar", None);
        set(&self.app, "AXMenuBar", Value::One(bar.clone()));
        draw(&bar, drawing)
    }

    /// From now on it plays the app with this id.
    pub fn is_app(&self, id: &str) {
        playing(APP, |it| (it.name, it.id) = ("Things".into(), id.into()));
    }

    /// From now on it plays a browser.
    pub fn is_browser(&self) {
        self.is_app("com.example.browser");
        runs_as_browser(APP);
    }

    pub fn focus(&self, element: &Element) {
        set(&self.app, "AXFocusedUIElement", Value::One(element.clone()));
    }

    /// From now on it answers so many questions before it takes the next key.
    pub fn is_behind(&self, questions: usize) {
        screen(|it| it.keys.questions = questions);
    }

    /// Takes all keys that still wait, as it would after a while.
    pub fn catch_up(&self) {
        while take_key() {}
    }

    pub fn waiting(&self) -> usize {
        screen(|it| it.keys.waiting.len()).unwrap_or_default()
    }

    /// What its fields make of what is typed.
    pub fn makes(&self, of: fn(&str) -> String) {
        screen(|it| it.keys.makes = Some(of));
    }

    /// Everything that was sent, and what it went to.
    pub fn done(&self) -> Vec<(String, Element)> {
        screen(|it| it.done.clone()).unwrap_or_default()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        SCREEN.set(None);
        session::pretend::LOCKED.set(None);
    }
}

/// From now on the screen is locked or not.
pub fn is_locked(locked: bool) {
    session::pretend::LOCKED.set(Some(locked));
}

pub fn text(text: &str) -> Value {
    Value::Text(text.into())
}

/// A new window that comes to the front at once.
pub fn window(title: &str) -> Element {
    let window = window_behind(APP, title);
    set(
        &Element::app(APP),
        "AXFocusedWindow",
        Value::One(window.clone()),
    );
    window
}

/// One of this app that stays where it is.
pub fn window_behind(pid: u32, title: &str) -> Element {
    let window = thing("AXWindow", None);
    set(&window, "AXSubrole", text("AXStandardWindow"));
    set(&window, "AXTitle", text(title));
    set(&window, "AXPosition", Value::Point(0.0, 0.0));
    set(&window, "AXSize", Value::Size(900.0, 900.0));
    screen(|it| it.owners.insert(window.clone(), pid));
    window
}

/// Another app, which is not in front.
pub fn other_app(pid: u32, name: &str) -> Element {
    let app = Element::app(pid);
    screen(|it| {
        it.things.insert(app.clone(), HashMap::new());
        it.owners.insert(app.clone(), pid);
    });
    set(&app, "AXRole", text("AXApplication"));
    set(&app, "AXFrontmost", Value::Flag(false));
    playing(pid, |it| {
        (it.name, it.id) = (name.into(), format!("com.example.{pid}"));
    });
    app
}

fn playing(pid: u32, change: impl FnOnce(&mut Playing)) {
    screen(|it| change(it.apps.entry(pid).or_default()));
}

/// The file that this app runs.
pub fn runs(pid: u32, program: impl Into<PathBuf>) {
    playing(pid, |it| it.program = Some(program.into()));
}

pub fn runs_as_browser(pid: u32) {
    runs(pid, "/Applications/Browser.app/Contents/MacOS/Browser");
    playing(pid, |it| it.browser = true);
}

pub fn has_ended(pid: u32) {
    playing(pid, |it| it.ended = true);
}

/// All windows of the screen, from the front to the back.
pub fn lists(windows: &[(u32, Place)]) {
    let listed = windows
        .iter()
        .zip(1..)
        .map(|((pid, place), number)| Listed {
            number,
            pid: *pid,
            layer: 0,
            place: *place,
        });
    lists_in_layers(listed.collect());
}

pub fn lists_in_layers(windows: Vec<Listed>) {
    screen(|it| it.listed = Some(windows));
}

pub fn never_has_the_focus(element: &Element) {
    screen(|it| it.unfocused.push(element.clone()));
}

/// From now on windows need so long to get to a new place.
pub fn moves_slowly(time: Duration) {
    screen(|it| it.slow = time);
}

/// No window gets narrower than that.
pub fn stays_as_wide_as(width: f64) {
    screen(|it| it.narrowest = width);
}

/// An app begins to drag something with the help of the system, as from one window to another.
pub fn begins_to_drag() {
    screen(|it| it.drags += 1);
}

/// Does this when the app is asked to quit.
pub fn when_asked_to_quit(spring: impl FnOnce() + 'static) {
    screen(|it| it.quits = Some(Box::new(spring)));
}

/// Does this when the system is told to end the app.
pub fn when_ended(spring: impl FnOnce() + 'static) {
    screen(|it| it.ends = Some(Box::new(spring)));
}

fn thing(role: &str, inside: Option<&Element>) -> Element {
    let number = screen(|it| {
        it.made += 1;
        it.made
    });
    let element = Element::app(APP + number.unwrap());
    screen(|it| it.things.insert(element.clone(), HashMap::new()));
    set(&element, "AXRole", text(role));
    if let Some(parent) = inside {
        set(&element, "AXParent", Value::One(parent.clone()));
        let mut children = parent.many("AXChildren");
        children.push(element.clone());
        set(parent, "AXChildren", Value::Many(children));
    }
    element
}

/// Two spaces more on the left mean inside the line above. `AXButton Save` has this name, and `AXTextField To=Sam` this
/// content.
pub fn draw(inside: &Element, drawing: &str) -> Vec<Element> {
    let mut open: Vec<(usize, Element)> = Vec::new();
    let mut all = Vec::new();
    for line in drawing.lines().filter(|it| !it.trim().is_empty()) {
        let depth = line.len() - line.trim_start().len();
        open.retain(|(other, _)| *other < depth);
        let (role, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let (name, content) = rest
            .split_once('=')
            .map_or((rest, None), |it| (it.0, Some(it.1)));
        let parent = open.last().map_or(inside, |it| &it.1).clone();
        let element = thing(role, Some(&parent));
        if !name.is_empty() {
            set(&element, "AXTitle", text(name));
        }
        if let Some(content) = content {
            set(&element, "AXValue", text(content));
        }
        open.push((depth, element.clone()));
        all.push(element);
    }
    lay_out(inside);
    all
}

/// Everything in the window below each other, in the order in which it is read.
fn lay_out(inside: &Element) {
    fn walk(element: &Element, line: &mut u32) {
        for child in element.many("AXChildren") {
            set(
                &child,
                "AXPosition",
                Value::Point(10.0, 30.0 * f64::from(*line)),
            );
            set(&child, "AXSize", Value::Size(100.0, 20.0));
            *line += 1;
            walk(&child, line);
        }
    }
    let mut window = inside.clone();
    while let Some(parent) = window.one("AXParent") {
        window = parent;
    }
    walk(&window, &mut 1);
}

/// Takes it off the screen. Whatever stood below it moves up.
pub fn remove(element: &Element) {
    if let Some(parent) = element.one("AXParent") {
        let mut children = parent.many("AXChildren");
        children.retain(|it| it != element);
        set(&parent, "AXChildren", Value::Many(children));
        lay_out(&parent);
    }
    screen(|it| it.things.remove(element));
}

/// Puts the last thing in this list before all others, like a new message.
pub fn move_to_the_top(element: &Element) {
    let Some(parent) = element.one("AXParent") else {
        return;
    };
    let mut children = parent.many("AXChildren");
    children.retain(|it| it != element);
    children.insert(0, element.clone());
    set(&parent, "AXChildren", Value::Many(children));
    lay_out(&parent);
}

pub fn set(element: &Element, name: &str, value: Value) {
    answer(element, name, Ok(value));
}

/// The same after some time.
pub fn set_after(time: Duration, element: &Element, name: &str, value: Value) {
    let coming = (Instant::now() + time, element.clone(), name.into(), value);
    screen(|it| it.coming.push(coming));
}

pub fn answer(element: &Element, name: &str, answer: Answer) {
    screen(|it| {
        let known = it.things.entry(element.clone()).or_default();
        known.insert(name.into(), answer);
    });
}

/// From now on this field says that it takes a text or a place for the caret, and does nothing with it.
pub fn takes_quietly(field: &Element) {
    screen(|it| it.quiet.push(field.clone()));
}

/// From now on only one row can be selected in this list.
pub fn takes_only_the_last(list: &Element) {
    screen(|it| it.single.push(list.clone()));
}

/// Does this directly before the next answer to this question.
pub fn when_asked(element: &Element, name: &str, spring: impl FnOnce() + 'static) {
    let trap = Trap {
        element: element.clone(),
        name: name.into(),
        spring: Box::new(spring),
    };
    screen(|it| it.traps.push(trap));
}

/// Does this when openctrl has sent so many texts, taken or not.
pub fn when_sent(texts: usize, spring: impl FnOnce() + 'static) {
    screen(|it| it.keys.sent = Some((texts, Box::new(spring))));
}

/// Does this when the app has taken so many texts.
pub fn when_taken(texts: usize, spring: impl FnOnce() + 'static) {
    screen(|it| it.keys.taken = Some((texts, Box::new(spring))));
}

/// Somebody has copied this. Without it, there is no clipboard.
pub fn has_copied(words: &str) {
    screen(|it| match &mut it.clipboard {
        Some(there) => (there.text, there.times) = (words.into(), there.times + 1),
        None => {
            it.clipboard = Some(Clipboard {
                text: words.into(),
                times: 1,
                stays: false,
                lent: None,
                pasted: None,
            });
        }
    });
}

fn clipboard<T>(look: impl FnOnce(&mut Clipboard) -> T) -> T {
    let there = screen(|it| it.clipboard.as_mut().map(look)).flatten();
    there.expect("nobody has copied anything")
}

pub fn copied() -> String {
    clipboard(|it| it.text.clone())
}

pub fn times_copied() -> isize {
    clipboard(|it| it.times)
}

/// What is on it cannot be kept and given back.
pub fn keeps_its_clipboard() {
    clipboard(|it| it.stays = true);
}

/// Does this as soon as the text of openctrl is on the clipboard.
pub fn when_lent(spring: impl FnOnce() + 'static) {
    clipboard(|it| it.lent = Some(Box::new(spring)));
}

pub fn when_pasted(spring: impl FnOnce() + 'static) {
    clipboard(|it| it.pasted = Some(Box::new(spring)));
}

/// So long that whatever openctrl put off has happened.
pub fn time_goes_by() {
    crate::keep::give_back_now();
}

/// The outer one is nothing outside of a test with a pretend app.
pub fn lend(words: &str) -> Option<Option<Lent>> {
    let lent = screen(|it| {
        let there = it.clipboard.as_mut().filter(|it| !it.stays)?;
        let old: Vec<Item> = match there.text.as_str() {
            "" => Vec::new(),
            text => vec![vec![("text".into(), text.into())]],
        };
        let before = there.times;
        (there.text, there.times) = (words.into(), before + 1);
        let lent = Lent {
            old,
            before,
            number: there.times,
        };
        Some((lent, there.lent.take()))
    })?;
    Some(lent.map(|(lent, spring)| {
        if let Some(spring) = spring {
            spring();
        }
        lent
    }))
}

pub fn give_back(lent: &Lent) -> Option<Option<isize>> {
    screen(|it| {
        let there = it.clipboard.as_mut();
        let there = there.filter(|it| it.times == lent.number)?;
        let old = lent.old.first().map(|it| it[0].1.clone());
        there.text = String::from_utf8(old.unwrap_or_default()).unwrap();
        there.times += 1;
        Some(there.times)
    })
}

pub fn is_lent(lent: &Lent) -> Option<bool> {
    screen(|it| {
        let there = it.clipboard.as_ref();
        there.is_some_and(|it| it.times == lent.number)
    })
}

/// One text less until it happens.
fn count(of: impl FnOnce(&mut Keys) -> &mut Option<(usize, Spring)>) {
    let spring = screen(|it| {
        let next = of(&mut it.keys);
        let (left, spring) = next.take()?;
        if left > 1 {
            *next = Some((left - 1, spring));
            return None;
        }
        Some(spring)
    });
    if let Some(spring) = spring.flatten() {
        spring();
    }
}

// What stands in for the system. Nothing if no test wants that.

pub fn is_on() -> bool {
    screen(|_| ()).is_some()
}

pub fn get(element: &Element, name: &str) -> Option<Answer> {
    let is_time = screen(|it| {
        it.keys.asked += 1;
        !it.keys.waiting.is_empty() && it.keys.asked >= it.keys.questions
    })?;
    if is_time {
        take_key();
    }
    let trap = screen(|it| {
        let found = it
            .traps
            .iter()
            .position(|it| it.element == *element && it.name == name);
        found.map(|it_is| it.traps.remove(it_is))
    })?;
    if let Some(trap) = trap {
        (trap.spring)();
    }
    arrive();
    let is_selected = name == "AXSelectedText" && own(element, name).is_none();
    if is_selected && own(element, "AXSelectedTextRange").is_some() {
        return Some(Ok(text(&selected(element))));
    }
    screen(|it| match it.things.get(element) {
        Some(known) => known.get(name).cloned().unwrap_or(Err(Failed::Unknown)),
        None => Err(Failed::Gone),
    })
}

pub fn part(element: &Element, start: usize, count: usize) -> Option<Answer> {
    const NAME: &str = "AXStringForRange";
    let answer = get(element, NAME)?;
    if screen(|it| {
        it.things
            .get(element)
            .is_some_and(|it| it.contains_key(NAME))
    })? {
        return Some(answer);
    }
    let text = own_text(element, "AXValue").unwrap_or_default();
    let text: Vec<u16> = text.encode_utf16().collect();
    let part = text.get(start..start + count).map(String::from_utf16_lossy);
    Some(part.map(Value::Text).ok_or(Failed::Unknown))
}

/// Everything that has been on its way for long enough.
fn arrive() {
    let now = Instant::now();
    let there = screen(|it| {
        let (there, left) = std::mem::take(&mut it.coming)
            .into_iter()
            .partition(|coming| coming.0 <= now);
        it.coming = left;
        there
    });
    let there: Vec<(Instant, Element, String, Value)> = there.unwrap_or_default();
    for (_, element, name, value) in there {
        set(&element, &name, value);
    }
}

fn app(pid: u32) -> Option<Playing> {
    screen(|it| it.apps.get(&pid).cloned())?
}

pub fn running(pid: u32) -> Option<Running> {
    let app = app(pid).filter(|it| !it.id.is_empty())?;
    Some(Running {
        name: app.name,
        id: app.id,
        pid,
    })
}

pub fn is_called(pid: u32, id: &str) {
    playing(pid, |it| it.id = id.into());
}

/// The processes that got something from openctrl since the last question.
pub fn went_to() -> Vec<u32> {
    let mut to = screen(|it| std::mem::take(&mut it.keys.to)).unwrap_or_default();
    to.dedup();
    to
}

/// The numbers of all apps.
pub fn pids() -> Option<Vec<u32>> {
    let mut pids: Vec<u32> = screen(|it| it.apps.keys().copied().collect())?;
    pids.sort_unstable();
    Some(pids)
}

pub fn program(pid: u32) -> Option<PathBuf> {
    app(pid)?.program
}

pub fn started(pid: u32) -> Option<Option<u64>> {
    screen(|_| ())?;
    Some(app(pid).filter(|it| !it.ended).map(|_| 1))
}

/// The folders of all browsers.
pub fn browsers() -> Option<Vec<PathBuf>> {
    let apps: Vec<_> = screen(|it| it.apps.values().cloned().collect())?;
    let programs = apps.into_iter().filter(|it| it.browser);
    let folders = programs.filter_map(|it| super::system::app_of(&it.program?));
    Some(folders.collect())
}

pub fn displays() -> Option<Vec<Place>> {
    let second = screen(|it| it.second_display)?;
    let first = Place {
        x: 0.0,
        y: 30.0,
        width: 1000.0,
        height: 700.0,
    };
    Some([Some(first), second].into_iter().flatten().collect())
}

/// From now on there is one more.
pub fn has_a_second_display(place: Place) {
    screen(|it| it.second_display = Some(place));
}

pub fn drags() -> Option<isize> {
    screen(|it| it.drags)
}

pub fn quit(pid: u32) -> Option<bool> {
    let spring = screen(|it| {
        it.done.push(("quit".into(), Element::app(pid)));
        it.quits.take()
    })?;
    if let Some(spring) = spring {
        spring();
    }
    Some(true)
}

pub fn end(pid: u32) -> Option<bool> {
    let spring = screen(|it| {
        it.done.push(("end".into(), Element::app(pid)));
        it.ends.take()
    })?;
    if let Some(spring) = spring {
        spring();
    }
    Some(true)
}

fn place_of(element: &Element) -> Place {
    place(own(element, "AXPosition"), own(element, "AXSize"))
}

/// The window that has the focus, if the test does not say more.
pub fn windows() -> Option<Vec<Listed>> {
    if let Some(listed) = screen(|it| it.listed.clone())? {
        return Some(listed);
    }
    let window = Element::app(APP).one("AXFocusedWindow");
    let listed = |window: Element| Listed {
        number: 1,
        pid: APP,
        layer: 0,
        place: place_of(&window),
    };
    Some(window.map(listed).into_iter().collect())
}

/// What lies on top there. What is drawn later lies over what was there before.
pub fn at(x: f32, y: f32) -> Option<Result<Element, Failed>> {
    fn topmost(element: Element, dot: Place) -> Option<Element> {
        let children = element.many("AXChildren").into_iter().rev();
        let inside = children.filter_map(|it| topmost(it, dot)).next();
        inside.or_else(|| overlap(place_of(&element), dot).map(|_| element))
    }
    let dot = Place {
        x,
        y,
        width: 1.0,
        height: 1.0,
    };
    screen(|_| ())?;
    let window = Element::app(APP).one("AXFocusedWindow");
    Some(
        window
            .and_then(|it| topmost(it, dot))
            .ok_or(Failed::Unknown),
    )
}

pub fn pid(element: &Element) -> Option<Option<u32>> {
    screen(|it| {
        let owner = it.owners.get(element).copied();
        it.things
            .contains_key(element)
            .then(|| owner.unwrap_or(APP))
    })
}

pub fn actions(element: &Element) -> Option<Vec<String>> {
    let role = get(element, "AXRole")?.ok().and_then(Value::text);
    let pressed = matches!(
        role.as_deref(),
        Some("AXButton" | "AXMenuItem" | "AXMenuBarItem" | "AXCheckBox")
    );
    Some(pressed.then(|| "AXPress".into()).into_iter().collect())
}

pub fn perform(element: &Element, action: &str) -> Option<Result<(), Failed>> {
    screen(|it| it.done.push((action.into(), element.clone())))?;
    match (action, element.text("AXRole").as_deref()) {
        ("AXPress", Some("AXMenuBarItem" | "AXMenuItem")) => press_in_menu(element),
        ("AXCancel", Some("AXMenu")) => close_menus(),
        _ => {}
    }
    Some(Ok(()))
}

/// It opens the menu that it leads to. Without one, all menus close.
fn press_in_menu(item: &Element) {
    if item.many("AXChildren").is_empty() {
        return close_menus();
    }
    let beside = item.one("AXParent").map(|it| it.many("AXChildren"));
    for other in beside.unwrap_or_default() {
        set(&other, "AXSelected", Value::Flag(other == *item));
    }
}

fn close_menus() {
    let things = screen(|it| it.things.keys().cloned().collect::<Vec<_>>());
    for thing in things.unwrap_or_default() {
        let role = thing.text("AXRole");
        if matches!(role.as_deref(), Some("AXMenuBarItem" | "AXMenuItem")) {
            set(&thing, "AXSelected", Value::Flag(false));
        }
    }
}

pub fn can_set(element: &Element, name: &str) -> Option<bool> {
    let role = get(element, "AXRole")?.ok().and_then(Value::text);
    if name == "AXSelectedRows" {
        return Some(matches!(role.as_deref(), Some("AXOutline" | "AXTable")));
    }
    let takes_text = matches!(role.as_deref(), Some("AXTextField" | "AXTextArea"));
    Some(takes_text && matches!(name, "AXValue" | "AXFocused" | "AXSelectedTextRange"))
}

/// A field with one line selects all of its text when it gets the focus, as macOS does it. One with several lines still has its
/// caret where it was.
pub fn put(element: &Element, name: &str, value: &Value) -> Option<Result<(), Failed>> {
    let role = get(element, "AXRole")?.ok().and_then(Value::text);
    if name == "AXFocused" {
        if screen(|it| it.unfocused.contains(element))? {
            return Some(Err(Failed::Unknown));
        }
        set(
            &Element::app(APP),
            "AXFocusedUIElement",
            Value::One(element.clone()),
        );
        let length = length(element);
        let all = match (role.as_deref(), own(element, "AXSelectedTextRange")) {
            (Some("AXTextField"), _) => Value::Range(0, length),
            (_, Some(caret)) => caret,
            _ => Value::Range(length, 0),
        };
        set(element, "AXSelectedTextRange", all);
        return Some(Ok(()));
    }
    if name == "AXFrontmost" && screen(|it| it.unfocused.contains(element))? {
        return Some(Err(Failed::Unknown));
    }
    screen(|it| it.done.push((format!("set {name}"), element.clone())));
    let (slow, narrowest) = screen(|it| (it.slow, it.narrowest))?;
    let is_single = screen(|it| it.single.contains(element))?;
    let value = &match value {
        Value::Many(rows) if is_single => Value::Many(rows.last().cloned().into_iter().collect()),
        Value::Size(width, height) => Value::Size(width.max(narrowest), *height),
        value => value.clone(),
    };
    if matches!(name, "AXPosition" | "AXSize") && !slow.is_zero() {
        let coming = (
            Instant::now() + slow,
            element.clone(),
            name.into(),
            value.clone(),
        );
        screen(|it| it.coming.push(coming));
        return Some(Ok(()));
    }
    let is_quiet = matches!(name, "AXValue" | "AXSelectedTextRange")
        && screen(|it| it.quiet.contains(element))?;
    if !is_quiet {
        set(element, name, value.clone());
    }
    Some(Ok(()))
}

fn length(element: &Element) -> usize {
    own_text(element, "AXValue")
        .unwrap_or_default()
        .encode_utf16()
        .count()
}

/// The words that are selected in this field.
pub fn selected(field: &Element) -> String {
    let text = own_text(field, "AXValue").unwrap_or_default();
    let text: Vec<u16> = text.encode_utf16().collect();
    match own(field, "AXSelectedTextRange") {
        Some(Value::Range(start, count)) => String::from_utf16_lossy(&text[start..start + count]),
        _ => String::new(),
    }
}

/// What the app itself knows, without anybody asking for it.
fn own(element: &Element, name: &str) -> Option<Value> {
    screen(|it| it.things.get(element)?.get(name)?.clone().ok()).flatten()
}

fn own_text(element: &Element, name: &str) -> Option<String> {
    own(element, name).and_then(Value::text)
}

/// Every key first waits until the app takes it.
pub fn post(event: &Event, pid: u32) -> Option<()> {
    screen(|it| {
        it.keys.waiting.push_back(event.clone());
        it.keys.to.push(pid);
    })?;
    if matches!(
        event,
        Event::Drag { .. }
            | Event::Key {
                text: Some(_),
                down: true,
                ..
            }
    ) {
        count(|it| &mut it.sent);
    }
    if screen(|it| it.keys.questions == 0)? {
        while take_key() {}
    }
    Some(())
}

/// Whether there was one. It counts as one with its way up.
fn take_key() -> bool {
    let event = screen(|it| {
        it.keys.asked = 0;
        it.keys.waiting.pop_front()
    });
    let Some(event) = event.flatten() else {
        return false;
    };
    // Reading the field must not take the next one.
    let others = screen(|it| std::mem::take(&mut it.keys.waiting)).unwrap_or_default();
    take(&event);
    screen(|it| it.keys.waiting = others);
    match event {
        Event::Key { down: true, .. } => take_key(),
        _ => true,
    }
}

/// Types into whatever has the focus at this moment, over what is selected there.
fn take(event: &Event) -> Option<()> {
    let focus = own(&Element::app(APP), "AXFocusedUIElement").and_then(Value::one);
    let what = match event {
        Event::Key {
            text: Some(text),
            down: true,
            ..
        } => {
            if let Some(field) = &focus {
                let makes = screen(|it| it.keys.makes)?;
                insert(field, &makes.map_or(text.clone(), |it| it(text)));
            }
            count(|it| &mut it.taken);
            format!("typed {text}")
        }
        Event::Key {
            code: RETURN,
            down: true,
            ..
        } => "return".into(),
        Event::Key {
            held, down: true, ..
        } if held.main && screen(|it| it.clipboard.is_some())? => {
            // As it is, because an editor closes only brackets that somebody types.
            if let Some(field) = &focus {
                insert(field, &copied());
            }
            if let Some(spring) = clipboard(|it| it.pasted.take()) {
                spring();
            }
            "pasted".into()
        }
        Event::Key {
            code, down: true, ..
        } => {
            // Backspace takes out what is selected.
            let field = focus.as_ref().filter(|it| !selected(it).is_empty());
            if let (51, Some(field)) = (*code, field) {
                insert(field, "");
            }
            format!("key {code}")
        }
        Event::Mouse {
            x, y, down, adds, ..
        } => {
            if !down {
                select_at(*x, *y, *adds);
            }
            let way = if *down { "down" } else { "up" };
            format!("{way} {x} {y}")
        }
        Event::Drag { x, y } => format!("drag {x} {y}"),
        Event::Move { x, y } => format!("move {x} {y}"),
        _ => return Some(()),
    };
    let to = focus.unwrap_or_else(|| Element::app(APP));
    screen(|it| it.done.push((what, to)))
}

/// A click on an icon in a list selects it. With Command held the others stay selected, or this one goes.
fn select_at(x: f32, y: f32, adds: bool) -> Option<()> {
    let mut item = at(x, y)?.ok()?;
    let list = loop {
        let above = item.one("AXParent")?;
        if above.text("AXRole").as_deref() == Some("AXList") {
            break above;
        }
        item = above;
    };
    let before = list.many("AXSelectedChildren");
    let mut now: Vec<_> = before.iter().filter(|_| adds).cloned().collect();
    now.retain(|it| *it != item);
    if !(adds && before.contains(&item)) {
        now.push(item);
    }
    set(&list, "AXSelectedChildren", Value::Many(now));
    Some(())
}

fn insert(field: &Element, typed: &str) {
    let before = own_text(field, "AXValue").unwrap_or_default();
    // The words that say what an empty field is for make room for the first letter.
    let is_own = own_text(field, "AXPlaceholderValue").as_ref() != Some(&before);
    let before: Vec<u16> = before.encode_utf16().filter(|_| is_own).collect();
    let (start, count) = match own(field, "AXSelectedTextRange") {
        Some(Value::Range(start, count)) => (start, count),
        _ => (before.len(), 0),
    };
    let typed: Vec<u16> = typed.encode_utf16().collect();
    let after = [&before[..start], &typed, &before[start + count..]].concat();
    set(field, "AXValue", text(&String::from_utf16_lossy(&after)));
    set(
        field,
        "AXSelectedTextRange",
        Value::Range(start + typed.len(), 0),
    );
}
