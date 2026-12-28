//! Reads what a window holds, within a limit of time and number, because an app that hangs must not hang openctrl.

use super::ax::{Answer, Element, Failed, Names, Value, sure};
use super::kind::{self, Part, Words, kind};
use super::tree::{Node, above, in_reading_order, is_usable, name_by_content, takes_text};
use openctrl_core::screen::{Place, Role};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// What was read, in reading order.
pub struct Reading {
    pub nodes: Vec<Node>,
    /// The same positions as in `nodes`.
    pub elements: Vec<Element>,
    /// Everything that was asked for has been read. No text is missing.
    pub complete: bool,
    /// Something went away while it was read, so what came in its place may be missing. Another try can help.
    pub changed: bool,
    /// The app took too long, or there was too much of it. So a large part can be missing.
    pub cut: bool,
}

pub struct Limits {
    pub until: Instant,
    pub most: usize,
    /// Also what is scrolled out of view.
    pub all: bool,
}

impl Limits {
    pub fn new(time: Duration, most: usize, all: bool) -> Limits {
        Limits {
            until: Instant::now() + time,
            most,
            all,
        }
    }
}

/// An app that was too slow this often is not asked any more.
const MOST_WAITS: usize = 2;
/// Rows of a list that are scrolled out of view. A longer list would take too much time in every step.
const MOST_HIDDEN: usize = 200;

/// The value is not among them, because it is not known yet whether this is a password field.
const FIRST: [&str; 13] = [
    "AXRole",
    "AXSubrole",
    "AXTitle",
    "AXDescription",
    "AXHelp",
    "AXPlaceholderValue",
    "AXEnabled",
    "AXPosition",
    "AXSize",
    "AXSelected",
    "AXTitleUIElement",
    "AXVisibleRows",
    "AXChildren",
];

/// Still to be read.
struct Next {
    element: Element,
    parent: Option<usize>,
    /// Which one it is among all that are directly in the same thing.
    order: usize,
    /// The role of the parent, in the words of macOS.
    inside: String,
    /// The part of the screen in which a person can see it.
    view: Place,
}

/// Something directly in something else.
struct Child {
    element: Element,
    order: usize,
    /// The list says that this row is scrolled out of view.
    hidden: bool,
}

const EVERYWHERE: Place = Place {
    x: -1e6,
    y: -1e6,
    width: 2e6,
    height: 2e6,
};

pub fn read(root: &Element, focus: Option<&Element>, limits: &Limits) -> Result<Reading, Failed> {
    read_all(root, &[], focus, limits)
}

/// The first one has to answer. The others are menus that opened beside it and may be closed again by now.
pub fn read_all(
    root: &Element,
    menus: &[Element],
    focus: Option<&Element>,
    limits: &Limits,
) -> Result<Reading, Failed> {
    let roots = std::iter::once(root).chain(menus);
    let roots = roots.map(|element| Next {
        element: element.clone(),
        parent: None,
        order: 0,
        inside: String::new(),
        view: EVERYWHERE,
    });
    let mut reader = Reader::new(limits, focus);
    reader.read(roots.collect())?;
    let (nodes, complete) = (reader.nodes.len(), reader.complete);
    let hidden = std::mem::take(&mut reader.hidden);
    if complete && !hidden.is_empty() {
        let few_enough = hidden.len() <= MOST_HIDDEN;
        let is_read = few_enough && reader.read(hidden).is_ok();
        if !is_read || !reader.complete || !reader.hidden.is_empty() {
            // All or none, because another part of them each time would look like a window that changes.
            reader.nodes.truncate(nodes);
            reader.elements.truncate(nodes);
            (reader.complete, reader.cut, reader.waits) = (false, false, 0);
        }
    }
    Ok(reader.finish())
}

struct Reader<'a> {
    names: Names,
    limits: &'a Limits,
    focus: Option<&'a Element>,
    nodes: Vec<Node>,
    elements: Vec<Element>,
    /// Rows for later, if there is time left.
    hidden: VecDeque<Next>,
    waits: usize,
    complete: bool,
    changed: bool,
    cut: bool,
}

impl<'a> Reader<'a> {
    fn new(limits: &'a Limits, focus: Option<&'a Element>) -> Reader<'a> {
        Reader {
            names: Names::new(&FIRST),
            limits,
            focus,
            nodes: Vec::new(),
            elements: Vec::new(),
            hidden: VecDeque::new(),
            waits: 0,
            complete: true,
            changed: false,
            cut: false,
        }
    }

    fn read(&mut self, mut queue: VecDeque<Next>) -> Result<(), Failed> {
        let limits = self.limits;
        while let Some(next) = queue.pop_front() {
            if self.nodes.len() >= limits.most
                || Instant::now() >= limits.until
                || self.waits >= MOST_WAITS
            {
                (self.complete, self.cut) = (false, true);
                break;
            }
            let answers = match next.element.get_all(&self.names) {
                Ok(answers) => answers,
                Err(failed) if self.nodes.is_empty() => return Err(failed),
                // A menu that was closed in the meantime.
                Err(Failed::Gone) if next.parent.is_none() => continue,
                Err(failed) => {
                    self.miss(failed);
                    continue;
                }
            };
            let Some((node, children, role, gap)) = understand(&next, answers, limits.all) else {
                continue;
            };
            if let Some(failed) = gap {
                self.miss(failed);
            }
            let view = match (role.as_str(), node.part) {
                _ if limits.all => EVERYWHERE,
                // These reach beyond the window.
                (_, Part::Menu | Part::Dialog) => EVERYWHERE,
                ("AXScrollArea", _) => overlap(next.view, node.place).unwrap_or(next.view),
                _ => next.view,
            };
            for child in children {
                let queue = if child.hidden {
                    &mut self.hidden
                } else {
                    &mut queue
                };
                queue.push_back(Next {
                    element: child.element,
                    parent: Some(self.nodes.len()),
                    order: child.order,
                    inside: role.clone(),
                    view,
                });
            }
            self.nodes.push(Node {
                focused: self.focus == Some(&next.element),
                ..node
            });
            self.elements.push(next.element);
        }
        Ok(())
    }

    /// Something did not say what it is or what it holds.
    fn miss(&mut self, failed: Failed) {
        self.waits += usize::from(failed == Failed::NoAnswer);
        self.changed |= failed == Failed::Gone;
        self.complete = false;
    }

    fn finish(self) -> Reading {
        let (mut nodes, from) = in_reading_order(self.nodes);
        name_by_content(&mut nodes);
        let mut elements: Vec<_> = self.elements.into_iter().map(Some).collect();
        Reading {
            elements: from.iter().filter_map(|&it| elements[it].take()).collect(),
            nodes,
            complete: self.complete,
            changed: self.changed,
            cut: self.cut || !self.complete && self.waits > 0,
        }
    }
}

/// Once more if something went away in the meantime, because what came in its place may have been missed.
pub fn read_steadily(mut read: impl FnMut() -> Result<Reading, Failed>) -> Result<Reading, Failed> {
    let first = read()?;
    if first.complete || !first.changed {
        return Ok(first);
    }
    read()
}

/// What the answers mean, what is inside it, its role in the words of macOS, and why something of it may be missing. Nothing if
/// nobody can see it.
fn understand(
    next: &Next,
    answers: Vec<Answer>,
    all: bool,
) -> Option<(Node, Vec<Child>, String, Option<Failed>)> {
    let mut gap = answers.iter().find_map(|it| failure(it.as_ref().err()));
    let is_known = answers
        .iter()
        .take(2)
        .all(|it| failure(it.as_ref().err()).is_none());
    let mut answers = answers.into_iter();
    let mut take = || answers.next()?.ok();
    let mut text = || take().and_then(Value::text).unwrap_or_default();
    let (role, subrole) = (text(), text());
    let mut words = Words {
        title: text(),
        description: text(),
        help: text(),
        placeholder: text(),
        label: String::new(),
    };
    let disabled = take().and_then(Value::flag) == Some(false);
    let place = place(take(), take());
    let selected = take().and_then(Value::flag) == Some(true);
    let label = take().and_then(Value::one);
    let (rows, children) = (take(), take());
    let has_size = place.width > 0.0 && place.height > 0.0;
    let hidden = has_size && !all && overlap(next.view, place).is_none();
    if kind::is_empty_shell(&role) || hidden && next.parent.is_some() {
        return None;
    }
    let (role_here, part) = kind(&role, &subrole, &next.inside);
    if is_usable(role_here) && words.title.is_empty() {
        words.label = label
            .map_or(Ok(String::new()), |it| label_text(&it))
            .unwrap_or_else(|failed| {
                gap = gap.or(Some(failed));
                String::new()
            });
    }
    let (mut name, mut hint) = words.name_and_hint();
    let secret = kind::is_password(role_here, &subrole, &name)
        || kind::is_password(role_here, &subrole, &hint);
    let role_here = if secret {
        Role::PasswordField
    } else {
        role_here
    };
    // Without all answers nobody knows whether this is a password field, so its content is not asked for.
    let is_harmless = gap.is_none() || is_known && !takes_text(role_here);
    let mut value = None;
    if !secret && is_harmless && (has_value(role_here) || all && role_here == Role::Other) {
        let answer = next.element.get("AXValue");
        gap = gap.or(failure(answer.as_ref().err()));
        value = answer.ok().and_then(|it| said(role_here, it));
    }
    if role_here == Role::Text {
        // Here the value is the text itself.
        if let Some(text) = value.take().filter(|it| !it.trim().is_empty()) {
            hint = [hint, std::mem::replace(&mut name, text)].join(" ");
            hint = hint.trim().into();
        }
    }
    if name.is_empty() {
        name = window_button(&subrole).into();
    }
    if selected && value.is_none() && !takes_text(role_here) {
        value = Some("selected".into());
    }
    let address = (part == Part::Page).then(|| next.element.get("AXURL"));
    gap = gap.or(address.as_ref().and_then(|it| failure(it.as_ref().err())));
    let rows = rows.map_or(Vec::new(), Value::many);
    let is_plain_field =
        role == "AXTextField" && role_here == Role::TextField && part == Part::Plain;
    let holds_more = is_plain_field && value.as_deref().is_none_or(kind::stands_for_more);
    let children = if matches!(role_here, Role::PasswordField | Role::TextField) && !holds_more {
        // On a page this is the same text once more, also for a password.
        Vec::new()
    } else {
        let children = children.map_or(Vec::new(), Value::many);
        in_order(children, rows, all)
    };
    let node = Node {
        parent: next.parent,
        order: next.order,
        role: role_here,
        part,
        name,
        value,
        hint,
        address: address.and_then(Result::ok).and_then(Value::text),
        disabled,
        place,
        ..Node::default()
    };
    Some((node, children, role, gap))
}

/// A list with many rows says which ones can be seen. Without `all` the others do not matter.
fn in_order(children: Vec<Element>, visible: Vec<Element>, all: bool) -> Vec<Child> {
    let (in_view, others) = match (visible.is_empty(), all) {
        (true, _) => (children, Vec::new()),
        (false, false) => (visible, Vec::new()),
        (false, true) => (visible, children),
    };
    let child = |(order, element): (usize, Element)| Child {
        element,
        order,
        hidden: false,
    };
    if others.is_empty() {
        return in_view.into_iter().enumerate().map(child).collect();
    }
    let mut children: Vec<_> = others.into_iter().enumerate().map(child).collect();
    for child in &mut children {
        child.hidden = !in_view.contains(&child.element);
    }
    children
}

fn failure(failed: Option<&Failed>) -> Option<Failed> {
    failed.copied().filter(|it| !it.is_nothing())
}

fn label_text(label: &Element) -> Result<String, Failed> {
    let ask = |name| {
        Ok(sure(label.get(name))?
            .and_then(Value::text)
            .unwrap_or_default())
    };
    let text = ask("AXValue")?;
    if text.is_empty() {
        ask("AXTitle")
    } else {
        Ok(text)
    }
}

fn has_value(role: Role) -> bool {
    use Role::*;
    takes_text(role)
        || matches!(
            role,
            Text | CheckBox | RadioButton | Switch | Tab | PopUpButton | Slider
        )
}

/// The value in words.
fn said(role: Role, value: Value) -> Option<String> {
    let is_switch = matches!(
        role,
        Role::CheckBox | Role::RadioButton | Role::Switch | Role::Tab
    );
    match value {
        Value::Text(text) => Some(text),
        Value::Flag(_) | Value::Number(_) if is_switch => Some(
            match value.number()? {
                0.0 => "off",
                1.0 => "on",
                _ => "mixed",
            }
            .into(),
        ),
        // Such as how far something has come, which is never still.
        _ if role == Role::Other => None,
        other => other.number().map(|it| {
            let rounded = (it * 1000.0).round() / 1000.0;
            rounded.to_string()
        }),
    }
}

/// The three buttons in the corner of a window have only a kind.
fn window_button(subrole: &str) -> &'static str {
    match subrole {
        "AXCloseButton" => "Close window",
        "AXMinimizeButton" => "Minimize window",
        "AXZoomButton" | "AXFullScreenButton" => "Zoom window",
        _ => "",
    }
}

pub fn place(position: Option<Value>, size: Option<Value>) -> Place {
    let (Some(Value::Point(x, y)), Some(Value::Size(width, height))) = (position, size) else {
        return Place::default();
    };
    Place {
        x: x as f32,
        y: y as f32,
        width: width as f32,
        height: height as f32,
    }
}

/// The part that both have, if there is one.
pub fn overlap(a: Place, b: Place) -> Option<Place> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    (right > left && bottom > top).then_some(Place {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

/// The addresses of the pages that are not inside another page.
pub fn pages(nodes: &[Node]) -> Vec<Option<String>> {
    let is_page = |index: usize| nodes[index].part == Part::Page;
    let outer = (0..nodes.len()).filter(|&it| is_page(it) && !above(nodes, it).any(is_page));
    outer.map(|index| nodes[index].address.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_said_in_words() {
        assert_eq!(said(Role::CheckBox, Value::Number(1.0)), Some("on".into()));
        assert_eq!(said(Role::Switch, Value::Flag(false)), Some("off".into()));
        assert_eq!(
            said(Role::CheckBox, Value::Number(2.0)),
            Some("mixed".into())
        );
        assert_eq!(said(Role::Slider, Value::Number(20.0)), Some("20".into()));
        assert_eq!(
            said(Role::Slider, Value::Number(0.123_456)),
            Some("0.123".into())
        );
        assert_eq!(
            said(Role::TextField, Value::Text("a".into())),
            Some("a".into())
        );
    }

    #[test]
    fn what_only_touches_the_view_is_outside_of_it() {
        let place = |x, width| Place {
            x,
            y: 0.0,
            width,
            height: 10.0,
        };
        assert_eq!(overlap(place(0.0, 100.0), place(100.0, 50.0)), None);
        assert_eq!(
            overlap(place(0.0, 100.0), place(90.0, 50.0)),
            Some(place(90.0, 10.0))
        );
    }

    #[test]
    fn only_the_outer_page_gives_the_address() {
        let mut nodes = super::super::tree::tests::tree("group\n  page\n    page\n  page");
        nodes[1].address = Some("https://example.com/".into());
        nodes[2].address = Some("https://ads.example/".into());
        assert_eq!(pages(&nodes), [Some("https://example.com/".into()), None]);
    }

    #[test]
    fn a_process_that_is_gone_is_an_error() {
        let limits = Limits {
            until: Instant::now() + std::time::Duration::from_secs(1),
            most: 10,
            all: false,
        };
        let nobody = Element::app(i32::MAX.cast_unsigned());
        assert!(read(&nobody, None, &limits).is_err());
    }
}
