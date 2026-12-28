//! Reads what a window holds, within a limit of time and number, because an app that hangs must not hang openctrl.

use super::kind::{self, Part, Told, is, kind};
use super::page::looks_like_an_address;
use super::points::{Area, Scale};
use super::system;
use super::tree::{Node, in_reading_order, is_usable, name_by_content, takes_text};
use super::uia::{Element, Failed, Uia, decimal, text};
use openctrl_core::screen::Role;
use std::collections::{HashSet, VecDeque};
use std::time::Instant;
use windows::Win32::UI::Accessibility::*;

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

/// What a reading begins with.
pub struct Roots<'a> {
    pub first: &'a Element,
    /// Menus that opened beside it. They may be closed again by now.
    pub menus: &'a [Element],
    pub focus: Option<&'a Element>,
    pub scale: Scale,
    /// Every document in a browser is a page, also one without an address.
    pub browser: bool,
}

/// An app that was too slow this often is not asked any more.
const MOST_WAITS: usize = 2;
/// Of a list that is too long to be asked for as a whole.
const MOST_STEPS: usize = 200;
/// More than the longest value that is shown, so that it still says that it was cut.
const LONGEST: usize = 2100;

const STATE_BUSY: i32 = 0x800;
const STATE_PROTECTED: i32 = 0x2000_0000;
const FORM: i32 = 80001;
const NO_HEADING: i32 = 80050;
const EXPANDED: i32 = 1;
/// The style of a classic field with several lines, and of one that nobody can write in.
const ES_MULTILINE: u32 = 0x4;
const ES_READONLY: u32 = 0x800;
/// The style of a classic list that opens, and the only kind of it without a field to write in.
const CBS_KIND: u32 = 0x3;
const CBS_DROPDOWNLIST: u32 = 0x3;

/// Still to be read.
struct Next {
    element: Element,
    parent: Option<usize>,
    /// The kind of the parent, in the words of UI Automation.
    inside: i32,
    /// The part of the screen in which a person can see it.
    view: Area,
    /// Opened beside the window.
    menu: bool,
}

const EVERYWHERE: Area = Area {
    left: -1_000_000,
    top: -1_000_000,
    right: 1_000_000,
    bottom: 1_000_000,
};

/// Fails only if the first one does not answer.
pub fn read(uia: &Uia, roots: &Roots, limits: &Limits) -> Result<Reading, Failed> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut elements: Vec<Element> = Vec::new();
    let (mut waits, mut complete) = (0, true);
    let mut known: HashSet<Vec<i32>> = HashSet::new();
    let all = std::iter::once((roots.first, false)).chain(roots.menus.iter().map(|it| (it, true)));
    let mut queue: VecDeque<Next> = all
        .map(|(element, menu)| Next {
            element: element.clone(),
            parent: None,
            inside: 0,
            view: EVERYWHERE,
            menu,
        })
        .collect();
    while let Some(next) = queue.pop_front() {
        if nodes.len() >= limits.most || Instant::now() >= limits.until || waits >= MOST_WAITS {
            complete = false;
            break;
        }
        // An open list can be both inside its field and a window of its own.
        if !next.element.id().is_empty() && !known.insert(next.element.id().to_vec()) {
            continue;
        }
        let Some(understood) = understand(&next, roots, limits.all) else {
            continue;
        };
        let children = match understood.has_children {
            false => Ok(Vec::new()),
            true => next
                .element
                .children()
                .map_or_else(|| uia.inside(&next.element), Ok),
        };
        let children = match children {
            Ok(children) => children,
            Err(failed) if nodes.is_empty() => return Err(failed),
            Err(Failed::NoAnswer) => {
                (waits, complete) = (waits + 1, false);
                step_by_step(uia, &next.element, limits.until)
            }
            // It went away in the meantime.
            Err(_) => continue,
        };
        let parent = Some(nodes.len());
        queue.extend(children.into_iter().map(|element| Next {
            element,
            parent,
            inside: understood.kind,
            view: understood.view,
            menu: false,
        }));
        nodes.push(Node {
            parent: next.parent,
            focused: roots.focus == Some(&next.element),
            ..understood.node
        });
        elements.push(next.element);
    }
    let (mut nodes, from) = in_reading_order(nodes);
    name_by_content(&mut nodes);
    let mut elements: Vec<_> = elements.into_iter().map(Some).collect();
    let elements: Vec<_> = from.iter().filter_map(|&it| elements[it].take()).collect();
    if let Some(focus) = roots.focus.filter(|_| nodes.iter().all(|it| !it.focused)) {
        focus_around(uia, &mut nodes, &elements, focus);
    }
    Ok(Reading {
        nodes,
        elements,
        complete,
    })
}

fn step_by_step(uia: &Uia, list: &Element, until: Instant) -> Vec<Element> {
    let mut found: Vec<Element> = Vec::new();
    while found.len() < MOST_STEPS && Instant::now() < until {
        let from = found.last().unwrap_or(list);
        match uia.step(from, found.is_empty()) {
            Ok(next) => found.push(next),
            Err(_) => break,
        }
    }
    found
}

/// Some fields are made of several parts, and the focus is on one that is not in the list.
fn focus_around(uia: &Uia, nodes: &mut [Node], elements: &[Element], focus: &Element) {
    let mut next = uia.parent(focus);
    for _ in 0..4 {
        let Some(element) = next else { return };
        if let Some(index) = elements.iter().position(|it| *it == element) {
            nodes[index].focused = takes_text(nodes[index].role);
            return;
        }
        next = uia.parent(&element);
    }
}

struct Understood {
    node: Node,
    kind: i32,
    has_children: bool,
    view: Area,
}

/// What the app says about it. Nothing if nobody can see it.
fn understand(next: &Next, roots: &Roots, all: bool) -> Option<Understood> {
    let element = &next.element;
    let area = element.area();
    let (told, hint) = tell(element, roots.scale, roots.browser);
    if kind::is_empty_shell(&told) {
        return None;
    }
    let (role, mut part) = kind(&told, next.inside);
    let is_open_list = next.inside == is::COMBO_BOX && matches!(told.kind, is::LIST | is::TREE);
    if part == Part::Plain && (next.menu || is_open_list) {
        part = Part::Menu;
    }
    // These reach beyond the window and beyond what they are in.
    let is_free = all || matches!(part, Part::Menu | Part::Dialog);
    let is_leaf = is_usable(role) || matches!(role, Role::Text | Role::Heading | Role::Image);
    let is_outside = !area.is_empty() && next.view.overlap(area).is_none();
    // A row that is scrolled out of view often says so and has no place at all.
    let hides = is_leaf || role == Role::Row && area.is_empty();
    let is_off = hides && element.flag(UIA_IsOffscreenPropertyId) == Some(true);
    if !is_free && next.parent.is_some() && (is_outside || is_off) {
        return None;
    }
    let scrolls = element.flag(UIA_IsScrollPatternAvailablePropertyId) == Some(true);
    let view = match () {
        () if is_free => EVERYWHERE,
        () if scrolls || part == Part::Page => next.view.overlap(area).unwrap_or(next.view),
        () => next.view,
    };
    let (mut name, mut hint, mut value) = (told.name.clone(), hint, None);
    if role != Role::PasswordField {
        value = value_of(element, role, &told);
    }
    if role == Role::Text
        && let Some(text) = value
            .take()
            .filter(|it| !it.trim().is_empty() && *it != name)
    {
        // A cell is named after its column, and what is in it is its value.
        hint = [hint, std::mem::replace(&mut name, text)].join(" ");
        hint = hint.trim().into();
    }
    if let Some(button) = kind::window_button(&told.id, next.inside) {
        name = button.into();
    }
    if name.is_empty() && is_usable(role) {
        name.clone_from(&hint);
    }
    if value.is_none() && element.flag(UIA_SelectionItemIsSelectedPropertyId) == Some(true) {
        value = Some("selected".into());
    }
    let closed_list = told.kind == is::COMBO_BOX
        && element.number(UIA_ExpandCollapseExpandCollapseStatePropertyId) != Some(EXPANDED);
    let has_none = matches!(
        role,
        Role::TextField | Role::PasswordField | Role::Text | Role::Image
    );
    Some(Understood {
        node: Node {
            role,
            part,
            name,
            value,
            hint,
            address: (part == Part::Page).then(|| address(element)).flatten(),
            disabled: element.flag(UIA_IsEnabledPropertyId) == Some(false),
            place: roots.scale.place(area),
            ..Node::default()
        },
        kind: told.kind,
        // On a page the inside of a field is the same text once more, also for a password.
        has_children: !(has_none || closed_list || told.kind == is::SLIDER),
        view,
    })
}

/// Whether nothing that is in it may be read.
pub fn is_secret(element: &Element, scale: Scale) -> bool {
    kind::is_password(&tell(element, scale, false).0)
}

fn tell(element: &Element, scale: Scale, browser: bool) -> (Told, String) {
    let class = element.text(UIA_ClassNamePropertyId);
    let properties = element.text(UIA_AriaPropertiesPropertyId);
    let state = element
        .number(UIA_LegacyIAccessibleStatePropertyId)
        .unwrap_or(0);
    let help = element.text(UIA_HelpTextPropertyId);
    let hint = if help.is_empty() {
        element.text(UIA_FullDescriptionPropertyId)
    } else {
        help
    };
    let mut told = Told {
        kind: element.number(UIA_ControlTypePropertyId).unwrap_or(0),
        aria: element.text(UIA_AriaRolePropertyId),
        id: element.text(UIA_AutomationIdPropertyId),
        name: element.text(UIA_NamePropertyId),
        dialog: element.flag(UIA_IsDialogPropertyId) == Some(true),
        form: element.number(UIA_LandmarkTypePropertyId) == Some(FORM),
        heading: element
            .number(UIA_HeadingLevelPropertyId)
            .is_some_and(|it| it > NO_HEADING),
        password: element.flag(UIA_IsPasswordPropertyId) == Some(true)
            || state & STATE_PROTECTED != 0,
        writable: element.flag(UIA_ValueIsReadOnlyPropertyId).map(|it| !it),
        invokes: element.flag(UIA_IsInvokePatternAvailablePropertyId) == Some(true),
        toggles: element.number(UIA_ToggleToggleStatePropertyId).is_some(),
        expands: element
            .number(UIA_ExpandCollapseExpandCollapseStatePropertyId)
            .is_some_and(|it| (0..3).contains(&it)),
        class,
        ..Told::default()
    };
    let classic = element
        .handle()
        .filter(|_| told.class.to_lowercase().contains("edit"))
        .map(system::style);
    if told.writable.is_none() && matches!(told.kind, is::DOCUMENT | is::EDIT) {
        told.writable = classic.map(|it| it & ES_READONLY == 0);
    }
    // Windows says of every classic list that its value can be written.
    let only_picks = |window| system::style(window) & CBS_KIND == CBS_DROPDOWNLIST;
    let is_classic_list =
        told.kind == is::COMBO_BOX && told.class.to_lowercase().contains("combobox");
    if is_classic_list && element.handle().is_some_and(only_picks) {
        told.writable = Some(false);
    }
    told.several_lines = match classic {
        Some(style) => style & ES_MULTILINE != 0,
        None if !properties.is_empty() => properties.contains("multiline=true"),
        // Nothing says it. A field with one line is never that high.
        None => element.area().height() as f32 / scale.factor >= 60.0,
    };
    told.page = told.kind == is::DOCUMENT
        && !told.password
        && (browser || !told.aria.is_empty() || address(element).is_some());
    // The text that stands in an empty field tells what it is for as well as its name.
    let by_hint = Told {
        name: hint.clone(),
        ..told.clone()
    };
    told.password |= kind::is_password(&by_hint);
    (told, hint)
}

/// Of a page, which has it as its value.
fn address(document: &Element) -> Option<String> {
    let value = document.now(UIA_ValueValuePropertyId).ok()?;
    text(&value).filter(|it| looks_like_an_address(it))
}

/// What is in it or how it is set, in words. Never ask this of a password field.
fn value_of(element: &Element, role: Role, told: &Told) -> Option<String> {
    let set = |on: bool| Some(if on { "on" } else { "off" }.to_string());
    if takes_text(role) {
        return element.content(LONGEST).ok();
    }
    if told.toggles {
        return match element.number(UIA_ToggleToggleStatePropertyId)? {
            0 => set(false),
            1 => set(true),
            _ => Some("mixed".into()),
        };
    }
    match role {
        Role::RadioButton | Role::Tab => set(element.flag(UIA_SelectionItemIsSelectedPropertyId)?),
        Role::Slider => {
            let number = element
                .decimal(UIA_RangeValueValuePropertyId)
                .or_else(|| decimal(&element.now(UIA_RangeValueValuePropertyId).ok()?));
            number.map(in_words).or_else(|| plain_value(element, told))
        }
        Role::PopUpButton => plain_value(element, told),
        Role::Text if told.kind != is::TEXT => plain_value(element, told),
        _ => None,
    }
}

fn plain_value(element: &Element, told: &Told) -> Option<String> {
    told.writable?;
    text(&element.now(UIA_ValueValuePropertyId).ok()?)
}

pub fn in_words(number: f64) -> String {
    ((number * 1000.0).round() / 1000.0).to_string()
}

/// Whether the page that this is has not arrived yet.
pub fn is_busy(page: &Element) -> bool {
    page.number(UIA_LegacyIAccessibleStatePropertyId)
        .is_some_and(|it| it & STATE_BUSY != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_said_as_a_person_would() {
        assert_eq!(in_words(20.0), "20");
        assert_eq!(in_words(0.123_456), "0.123");
    }
}
