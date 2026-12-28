//! Reads what a window holds, within a limit of time and number, because an app that hangs must not hang openctrl.

use super::ax::{Element, Failed, Names, Value};
use super::kind::{self, Part, Words, kind};
use super::tree::{Node, above, in_reading_order, is_usable, name_by_content, takes_text};
use openctrl_core::screen::{Place, Role};
use std::collections::VecDeque;
use std::time::Instant;

/// What was read, in reading order.
pub struct Reading {
    pub nodes: Vec<Node>,
    /// The same positions as in `nodes`.
    pub elements: Vec<Element>,
    /// Everything that was asked for has been read.
    pub complete: bool,
}

pub struct Limits {
    pub until: Instant,
    pub most: usize,
    /// Also what is scrolled out of view.
    pub all: bool,
}

/// An app that was too slow this often is not asked any more.
const MOST_WAITS: usize = 2;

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
    /// The role of the parent, in the words of macOS.
    inside: String,
    /// The part of the screen in which a person can see it.
    view: Place,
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
    let names = Names::new(&FIRST);
    let mut nodes: Vec<Node> = Vec::new();
    let mut elements: Vec<Element> = Vec::new();
    let (mut waits, mut complete) = (0, true);
    let roots = std::iter::once(root).chain(menus);
    let mut queue: VecDeque<Next> = roots
        .map(|element| Next {
            element: element.clone(),
            parent: None,
            inside: String::new(),
            view: EVERYWHERE,
        })
        .collect();
    while let Some(next) = queue.pop_front() {
        if nodes.len() >= limits.most || Instant::now() >= limits.until || waits >= MOST_WAITS {
            complete = false;
            break;
        }
        let answers = match next.element.get_all(&names) {
            Ok(answers) => answers,
            Err(failed) if nodes.is_empty() => return Err(failed),
            Err(Failed::NoAnswer) => {
                (waits, complete) = (waits + 1, false);
                continue;
            }
            // It went away in the meantime.
            Err(_) => continue,
        };
        let Some((node, children, role)) = understand(&next, answers, limits.all) else {
            continue;
        };
        let view = match (role.as_str(), node.part) {
            _ if limits.all => EVERYWHERE,
            // These reach beyond the window.
            (_, Part::Menu | Part::Dialog) => EVERYWHERE,
            ("AXScrollArea", _) => overlap(next.view, node.place).unwrap_or(next.view),
            _ => next.view,
        };
        let parent = Some(nodes.len());
        queue.extend(children.into_iter().map(|element| Next {
            element,
            parent,
            inside: role.clone(),
            view,
        }));
        nodes.push(Node {
            focused: focus == Some(&next.element),
            ..node
        });
        elements.push(next.element);
    }
    let (mut nodes, from) = in_reading_order(nodes);
    name_by_content(&mut nodes);
    let mut elements: Vec<_> = elements.into_iter().map(Some).collect();
    Ok(Reading {
        elements: from.iter().filter_map(|&it| elements[it].take()).collect(),
        nodes,
        complete,
    })
}

/// What the answers mean, what is inside it, and its role in the words of macOS. Nothing if nobody can see it.
fn understand(
    next: &Next,
    answers: Vec<Option<Value>>,
    all: bool,
) -> Option<(Node, Vec<Element>, String)> {
    let mut answers = answers.into_iter();
    let mut take = || answers.next().flatten();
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
        words.label = label.map_or(String::new(), |it| label_text(&it));
    }
    let (mut name, mut hint) = words.name_and_hint();
    let secret = kind::is_password(role_here, &subrole, &name)
        || kind::is_password(role_here, &subrole, &hint);
    let role_here = if secret {
        Role::PasswordField
    } else {
        role_here
    };
    let mut value = (!secret && has_value(role_here))
        .then(|| next.element.get("AXValue").ok())
        .flatten()
        .and_then(|it| said(role_here, it));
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
    if selected && value.is_none() {
        value = Some("selected".into());
    }
    let address = (part == Part::Page).then(|| next.element.text("AXURL"));
    let rows = rows.map_or(Vec::new(), Value::many);
    let children = if matches!(role_here, Role::PasswordField | Role::TextField) {
        // On a page this is the same text once more, also for a password.
        Vec::new()
    } else if rows.is_empty() {
        children.map_or(Vec::new(), Value::many)
    } else {
        rows
    };
    let node = Node {
        parent: next.parent,
        role: role_here,
        part,
        name,
        value,
        hint,
        address: address.flatten(),
        disabled,
        place,
        ..Node::default()
    };
    Some((node, children, role))
}

fn label_text(label: &Element) -> String {
    let text = label.text("AXValue").filter(|it| !it.is_empty());
    text.or_else(|| label.text("AXTitle")).unwrap_or_default()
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
