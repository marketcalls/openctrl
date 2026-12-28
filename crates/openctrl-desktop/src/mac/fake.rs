//! An app that exists only in a test. Whatever asks the system about a control asks here instead, so that a test can let an app
//! hang, lose the focus or change its list at exactly the wrong moment. Nothing here reaches the screen or another app.

use super::ax::{Answer, Element, Failed, Value};
use super::input::Event;
use std::cell::RefCell;
use std::collections::HashMap;

/// No process ever has such a number. The things in the app get the numbers after it.
pub const APP: u32 = 2_000_000_000;
const RETURN: u16 = 36;

#[derive(Default)]
struct Screen {
    things: HashMap<Element, HashMap<String, Answer>>,
    traps: Vec<Trap>,
    done: Vec<(String, Element)>,
    made: u32,
}

/// Something that happens in the moment in which somebody asks for this.
struct Trap {
    element: Element,
    name: String,
    spring: Box<dyn FnOnce()>,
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

    pub fn focus(&self, element: &Element) {
        set(&self.app, "AXFocusedUIElement", Value::One(element.clone()));
    }

    /// Everything that was sent, and what it went to.
    pub fn done(&self) -> Vec<(String, Element)> {
        screen(|it| it.done.clone()).unwrap_or_default()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        SCREEN.set(None);
    }
}

pub fn text(text: &str) -> Value {
    Value::Text(text.into())
}

/// A new window that comes to the front at once.
pub fn window(title: &str) -> Element {
    let window = thing("AXWindow", None);
    set(&window, "AXSubrole", text("AXStandardWindow"));
    set(&window, "AXTitle", text(title));
    set(&window, "AXPosition", Value::Point(0.0, 0.0));
    set(&window, "AXSize", Value::Size(900.0, 900.0));
    set(
        &Element::app(APP),
        "AXFocusedWindow",
        Value::One(window.clone()),
    );
    window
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

pub fn answer(element: &Element, name: &str, answer: Answer) {
    screen(|it| {
        let known = it.things.entry(element.clone()).or_default();
        known.insert(name.into(), answer);
    });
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

// What stands in for the system. Nothing if no test wants that.

pub fn is_on() -> bool {
    screen(|_| ()).is_some()
}

pub fn get(element: &Element, name: &str) -> Option<Answer> {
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
    screen(|it| match it.things.get(element) {
        Some(known) => known.get(name).cloned().unwrap_or(Err(Failed::Unknown)),
        None => Err(Failed::Gone),
    })
}

pub fn pid(element: &Element) -> Option<Option<u32>> {
    screen(|it| it.things.contains_key(element).then_some(APP))
}

pub fn actions(element: &Element) -> Option<Vec<String>> {
    let role = get(element, "AXRole")?.ok().and_then(Value::text);
    let pressed = matches!(
        role.as_deref(),
        Some("AXButton" | "AXMenuItem" | "AXCheckBox")
    );
    Some(pressed.then(|| "AXPress".into()).into_iter().collect())
}

pub fn perform(element: &Element, action: &str) -> Option<Result<(), Failed>> {
    screen(|it| it.done.push((action.into(), element.clone())))?;
    Some(Ok(()))
}

pub fn can_set(element: &Element, name: &str) -> Option<bool> {
    let role = get(element, "AXRole")?.ok().and_then(Value::text);
    let takes_text = matches!(role.as_deref(), Some("AXTextField" | "AXTextArea"));
    Some(takes_text && matches!(name, "AXValue" | "AXFocused" | "AXSelectedTextRange"))
}

/// A field with one line selects all of its text when it gets the focus, as macOS does it. One with several lines does not.
pub fn put(element: &Element, name: &str, value: &Value) -> Option<Result<(), Failed>> {
    let role = get(element, "AXRole")?.ok().and_then(Value::text);
    if name == "AXFocused" {
        set(
            &Element::app(APP),
            "AXFocusedUIElement",
            Value::One(element.clone()),
        );
        let length = length(element);
        let start = if role.as_deref() == Some("AXTextField") {
            0
        } else {
            length
        };
        set(
            element,
            "AXSelectedTextRange",
            Value::Range(start, length - start),
        );
        return Some(Ok(()));
    }
    screen(|it| it.done.push((format!("set {name}"), element.clone())));
    set(element, name, value.clone());
    Some(Ok(()))
}

fn length(element: &Element) -> usize {
    element
        .text("AXValue")
        .unwrap_or_default()
        .encode_utf16()
        .count()
}

/// Types into whatever has the focus, over what is selected there.
pub fn post(event: &Event) -> Option<()> {
    let focus = get(&Element::app(APP), "AXFocusedUIElement")?
        .ok()
        .and_then(Value::one);
    let what = match event {
        Event::Key {
            text: Some(text),
            down: true,
            ..
        } => {
            if let Some(field) = &focus {
                insert(field, text);
            }
            format!("typed {text}")
        }
        Event::Key {
            code: RETURN,
            down: true,
            ..
        } => "return".into(),
        Event::Key {
            code, down: true, ..
        } => format!("key {code}"),
        Event::Mouse { down: true, .. } => "click".into(),
        _ => return Some(()),
    };
    let to = focus.unwrap_or_else(|| Element::app(APP));
    screen(|it| it.done.push((what, to)))
}

fn insert(field: &Element, typed: &str) {
    let before = field.text("AXValue").unwrap_or_default();
    // The words that say what an empty field is for make room for the first letter.
    let is_own = field.text("AXPlaceholderValue").as_ref() != Some(&before);
    let before: Vec<u16> = before.encode_utf16().filter(|_| is_own).collect();
    let (start, count) = match field.get("AXSelectedTextRange") {
        Ok(Value::Range(start, count)) => (start, count),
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
