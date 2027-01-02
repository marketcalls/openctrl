//! Reads what a window holds, within a limit of time and number, because an app that hangs must not hang openctrl.

use super::date_field::{self, small_fields};
use super::habits::{leave_out_frames, looks_like_an_address, up_to};
use super::kind::{self, Part, Told, is, kind};
use super::points::{Area, Scale};
pub use super::reading::{LONGEST_READ, Limits, MOST_READ, READ, read_steadily};
use super::sheet::{Sheet, sheets};
use super::tree::{Node, called, is_usable, takes_text};
use super::uia::{Element, Failed, Uia, decimal, flag, text};
use super::{reading, system};
use crate::seen::page::{beyond, goes_on};
use crate::seen::words;
use openctrl_core::screen::{Beyond, Role};
use std::collections::{HashSet, VecDeque};
use std::time::Instant;
use windows::Win32::UI::Accessibility::*;

pub type Reading = reading::Reading<Element>;

/// What a reading begins with.
pub struct Roots<'a> {
    pub first: &'a Element,
    /// Menus that opened beside it. They may be closed again by now.
    pub menus: &'a [Element],
    pub focus: Option<&'a Element>,
    pub scale: Scale,
    /// Every document in a browser is a page, also one without an address.
    pub browser: bool,
    /// Its text is read from the end.
    pub terminal: bool,
}

/// An app that was too slow this often is not asked any more.
const MOST_WAITS: usize = 2;
/// Of a list that is too long to be asked for as a whole.
const MOST_STEPS: usize = 200;
/// Rows of a list that are scrolled out of view. A longer list would take too much time in every step.
const MOST_HIDDEN: usize = 200;
/// More than the longest value that is shown.
const LONGEST: usize = 2100;

const STATE_READ_ONLY: i32 = 0x40;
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
    /// Which one it is among all that are directly in the same thing.
    order: usize,
    /// The kind of the parent, in the words of UI Automation.
    inside: i32,
    /// The parent is there for searching.
    searches: bool,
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
    let all = std::iter::once((roots.first, false)).chain(roots.menus.iter().map(|it| (it, true)));
    let queue = all.map(|(element, menu)| Next {
        element: element.clone(),
        parent: None,
        order: 0,
        inside: 0,
        searches: false,
        view: EVERYWHERE,
        menu,
    });
    let mut reader = Reader {
        uia,
        roots,
        limits,
        nodes: Vec::new(),
        elements: Vec::new(),
        known: HashSet::new(),
        hidden: VecDeque::new(),
        frames: Vec::new(),
        waits: 0,
        complete: true,
        changed: false,
        cut: false,
        late: false,
    };
    reader.read(queue.collect())?;
    let (count, complete) = (reader.nodes.len(), reader.complete);
    let hidden = std::mem::take(&mut reader.hidden);
    if limits.by_row {
        reader.read_by_row(hidden, complete);
    } else if complete && !hidden.is_empty() {
        let few_enough = hidden.len() <= MOST_HIDDEN;
        let is_read = few_enough && reader.read(hidden).is_ok();
        if !is_read || !reader.complete || !reader.hidden.is_empty() {
            // All or none, because another part of them each time would look like a window that changes.
            reader.nodes.truncate(count);
            reader.elements.truncate(count);
            (reader.complete, reader.cut, reader.waits) = (false, false, 0);
        }
    }
    Ok(reader.finish())
}

struct Reader<'a> {
    uia: &'a Uia,
    roots: &'a Roots<'a>,
    limits: &'a Limits,
    nodes: Vec<Node>,
    elements: Vec<Element>,
    known: HashSet<Vec<i32>>,
    /// Rows for later, if there is time left.
    hidden: VecDeque<Next>,
    /// Pages that say they have no address and hold exactly one thing.
    frames: Vec<usize>,
    waits: usize,
    complete: bool,
    changed: bool,
    cut: bool,
    late: bool,
}

impl Reader<'_> {
    fn read(&mut self, mut queue: VecDeque<Next>) -> Result<(), Failed> {
        let limits = self.limits;
        while let Some(next) = queue.pop_front() {
            if self.nodes.len() >= limits.most
                || Instant::now() >= limits.until
                || self.waits >= MOST_WAITS
            {
                (self.complete, self.cut) = (false, true);
                self.late |= self.nodes.len() < limits.most;
                break;
            }
            // An open list can be both inside its field and a window of its own.
            let id = next.element.id();
            if !id.is_empty() && !self.known.insert(id.to_vec()) {
                continue;
            }
            let mut understood = match understand(&next, self.roots, limits.all) {
                Ok(understood) => understood,
                Err(beyond) => {
                    if let Some((beyond, parent)) = beyond.zip(next.parent) {
                        goes_on(&mut self.nodes, parent, beyond);
                    }
                    continue;
                }
            };
            let mut children = match understood.has_children {
                false => Vec::new(),
                true => match self.inside(&next.element) {
                    Ok(children) => children,
                    Err(failed) if self.nodes.is_empty() => return Err(failed),
                    // A menu that was closed in the meantime.
                    Err(Failed::Gone) if next.parent.is_none() => continue,
                    Err(failed) => {
                        self.miss(failed);
                        match failed {
                            Failed::NoAnswer => step_by_step(self.uia, &next.element, limits.until),
                            // What it says about itself is known, but not what is in it.
                            _ => Vec::new(),
                        }
                    }
                },
            };
            children.retain(|it| !is_beside_the_list(understood.kind, it));
            let children = match understood.may_hold_a_field {
                true => understood.around_a_field(children),
                false => children,
            };
            if let Some(failed) = understood.gap {
                self.miss(failed);
            }
            let is_list = matches!(
                understood.kind,
                is::LIST | is::TREE | is::TABLE | is::DATA_GRID
            );
            if limits.all && is_list && has_unmade(&next.element, &children) {
                self.complete = false;
            }
            if understood.nameless && children.len() == 1 {
                self.frames.push(self.nodes.len());
            }
            let understood_at = self.nodes.len();
            let parent = Some(understood_at);
            for (order, element) in children.into_iter().enumerate() {
                let is_hidden =
                    is_list && limits.all && element.flag(UIA_IsOffscreenPropertyId) == Some(true);
                let queue = if is_hidden {
                    &mut self.hidden
                } else {
                    &mut queue
                };
                queue.push_back(Next {
                    element,
                    parent,
                    order,
                    inside: understood.kind,
                    searches: understood.searches,
                    view: understood.view,
                    menu: false,
                });
            }
            let beyond = match is_list && !limits.all {
                true => rows_beyond(&next.element),
                false => Beyond::default(),
            };
            self.nodes.push(Node {
                parent: next.parent,
                order: next.order,
                focused: self.roots.focus == Some(&next.element),
                ..understood.node
            });
            self.elements.push(next.element);
            if beyond.is_any() {
                goes_on(&mut self.nodes, understood_at, beyond);
            }
        }
        Ok(())
    }

    fn inside(&self, element: &Element) -> Result<Vec<Element>, Failed> {
        element
            .children()
            .map_or_else(|| self.uia.inside(element), Ok)
    }

    /// Each of them with all that is in it, until the limit.
    fn read_by_row(&mut self, rows: VecDeque<Next>, mut goes_on: bool) {
        self.complete &= goes_on || rows.is_empty();
        for row in reading::below_first(rows, &self.nodes, |it| (it.parent, it.order)) {
            let read = self.nodes.len();
            if !goes_on {
                return;
            }
            let is_read = self.read([row].into()).is_ok() && !self.cut;
            if !is_read {
                self.nodes.truncate(read);
                self.elements.truncate(read);
                goes_on = false;
            }
            for node in &mut self.nodes[read..] {
                node.out_of_view = true;
            }
            // A list in a row that is out of view itself
            self.complete &= is_read && self.hidden.is_empty();
            self.hidden.clear();
        }
    }

    /// Something did not say what it is or what it holds.
    fn miss(&mut self, failed: Failed) {
        self.waits += usize::from(failed == Failed::NoAnswer);
        self.late |= failed == Failed::NoAnswer;
        self.changed |= failed == Failed::Gone;
        self.complete = false;
    }

    /// The cells of a spreadsheet app come as the rows of a list, and without what is in them. If that cannot be learned, they stay
    /// rows, in which nothing can be typed. Otherwise a full cell would look like an empty one.
    fn fill_sheets(&mut self) {
        for Sheet {
            table,
            cells,
            headings,
        } in sheets(&self.nodes)
        {
            let mut values = match self.uia.in_cells(&self.elements[table]) {
                Ok(values) => values,
                Err(failed) => {
                    self.miss(failed);
                    continue;
                }
            };
            for &it in cells.iter().chain(&headings) {
                let node = &mut self.nodes[it];
                (node.role, node.part) = (Role::Cell, Part::Plain);
                node.selected = node.value.take().is_some();
                node.value = values.remove(self.elements[it].id());
            }
            self.merge_the_open_cell(&cells);
        }
    }

    /// While a cell is filled in, there is a field in it, and a window without a name beside the sheet has the focus. For whoever
    /// looks at it, both are the cell, with what is typed so far.
    fn merge_the_open_cell(&mut self, cells: &[usize]) {
        if cells.iter().any(|it| self.nodes[*it].focused) {
            return;
        }
        // Only the cell that is chosen can be open.
        let chosen = |it: usize| self.nodes[it].parent.filter(|it| self.nodes[*it].selected);
        let has_focus = |it: usize| {
            let answer = self.elements[it].now(UIA_HasKeyboardFocusPropertyId);
            answer.is_ok_and(|it| flag(&it) == Some(true))
        };
        let mut inside = (0..self.nodes.len()).filter_map(|it| Some((it, chosen(it)?)));
        let Some((field, cell)) = inside.find(|it| has_focus(it.0)) else {
            return;
        };
        let typed = self.elements[field].content(LONGEST).ok();
        self.nodes[field] = Node {
            parent: Some(cell),
            ..Node::default()
        };
        self.nodes.iter_mut().for_each(|it| it.focused = false);
        let cell = &mut self.nodes[cell];
        cell.focused = true;
        cell.value = typed.or(cell.value.take());
    }

    /// A field for a date or a time on a page says the old one after it was changed. The small fields in it know the new one.
    fn fill_dates(&mut self) {
        for index in 0..self.elements.len() {
            let element = &self.elements[index];
            let has_text = element.flag(UIA_IsTextPatternAvailablePropertyId) == Some(true);
            let is_on_page = || !element.text(UIA_AriaRolePropertyId).is_empty();
            if self.nodes[index].role != Role::TextField || has_text || !is_on_page() {
                continue;
            }
            if Instant::now() >= self.limits.until || self.waits >= MOST_WAITS {
                (self.complete, self.cut) = (false, true);
                return;
            }
            let small = self.uia.inside(element).and_then(small_fields);
            let value = small.and_then(|it| it.as_ref().map(date_field::in_words).transpose());
            match value {
                Ok(None) => {}
                Ok(value) => self.nodes[index].value = value,
                // The old one would be wrong, and nothing at all would look like an empty field.
                Err(failed) => {
                    self.nodes[index].value = None;
                    self.miss(failed);
                }
            }
        }
    }

    fn finish(mut self) -> Reading {
        self.fill_sheets();
        self.fill_dates();
        self.frames.retain(|it| *it < self.nodes.len());
        leave_out_frames(&mut self.nodes, &self.frames);
        let mut read = Reading {
            complete: self.complete,
            changed: self.changed,
            cut: self.cut || !self.complete && self.waits > 0,
            late: self.late,
            ..Reading::new(self.nodes, self.elements)
        };
        let is_known = read.nodes.iter().any(|it| it.focused);
        if let Some(focus) = self.roots.focus.filter(|_| !is_known) {
            focus_around(self.uia, &mut read.nodes, &read.elements, focus);
        }
        read
    }
}

/// While the list of a classic box to choose from is open, Windows says that everything behind that list is in the box as well: the
/// taskbar and the windows of all other apps. Only the list is.
fn is_beside_the_list(inside: i32, element: &Element) -> bool {
    let is_list = || {
        let kind = element.number(UIA_ControlTypePropertyId);
        kind.is_some_and(|it| matches!(it, is::LIST | is::TREE))
    };
    let is_window = || element.handle().is_some_and(|it| system::root(it) == it);
    std::env::var_os("TRY_OLD").is_none() && inside == is::COMBO_BOX && !is_list() && is_window()
}

/// Many apps make the rows of a long list only when they come into view, and bringing them there would move what the person
/// sees. Such a list has fewer rows than its rows say, or does not tell how many there are. On older systems its rows say nothing
/// at all, but it scrolls although none of them is out of view.
fn has_unmade(list: &Element, rows: &[Element]) -> bool {
    let count = |it: &Element| it.number(UIA_SizeOfSetPropertyId).filter(|it| *it > 0);
    let unmade =
        |it: &Element| it.flag(UIA_IsVirtualizedItemPatternAvailablePropertyId) == Some(true);
    match rows.iter().filter_map(count).max() {
        Some(all) => rows.iter().filter_map(count).count() < all.cast_unsigned() as usize,
        None => {
            let is_hidden = |it: &Element| it.flag(UIA_IsOffscreenPropertyId) == Some(true);
            let scrolls = list.flag(UIA_ScrollVerticallyScrollablePropertyId) == Some(true);
            rows.iter().any(unmade) || scrolls && !rows.iter().any(is_hidden)
        }
    }
}

/// How far a list is scrolled. Rows that are out of view often have no place that could say so, or do not exist yet.
fn rows_beyond(list: &Element) -> Beyond {
    /// Nearly at the end counts as the end, because some lists round.
    const NEARLY: f64 = 0.5;
    let scrolls = list.flag(UIA_ScrollVerticallyScrollablePropertyId) == Some(true);
    let far = list.decimal(UIA_ScrollVerticalScrollPercentPropertyId);
    let far = far.filter(|_| scrolls);
    Beyond {
        above: far.is_some_and(|it| it > NEARLY),
        below: far.is_some_and(|it| (0.0..100.0 - NEARLY).contains(&it)),
    }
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
    /// It holds a field for searching.
    searches: bool,
    has_children: bool,
    /// It calls itself a list to choose from, and is nothing but what is around a field if it has one.
    may_hold_a_field: bool,
    /// A page that says it has no address.
    nameless: bool,
    view: Area,
    /// Why something of it may be missing.
    gap: Option<Failed>,
}

impl Understood {
    /// Leaves out what is in it if that is no field. Then it is a list that is closed.
    fn around_a_field(&mut self, mut children: Vec<Element>) -> Vec<Element> {
        let is_field = |it: &Element| it.number(UIA_ControlTypePropertyId) == Some(is::EDIT);
        match children.iter().any(is_field) {
            true => (self.node.role, self.node.value) = (Role::Group, None),
            false => children.clear(),
        }
        children
    }
}

/// What the app says about it. An error if nobody can see it, with the side on which it is scrolled out of view.
fn understand(next: &Next, roots: &Roots, all: bool) -> Result<Understood, Option<Beyond>> {
    let element = &next.element;
    let area = element.area();
    let Telling {
        told,
        hint,
        address,
        nameless,
        mut gap,
    } = tell(element, roots.scale, roots.browser);
    if kind::is_empty_shell(&told) {
        return Err(None);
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
        let [view, place] = [next.view, area].map(|it| roots.scale.place(it));
        return Err(beyond(view, place));
    }
    let scrolls = element.flag(UIA_IsScrollPatternAvailablePropertyId) == Some(true);
    let view = match () {
        () if is_free => EVERYWHERE,
        () if scrolls || part == Part::Page => next.view.overlap(area).unwrap_or(next.view),
        () => next.view,
    };
    let (mut name, mut hint, mut value) = (kind::name(&told, next.searches), hint, None);
    if role != Role::PasswordField && gap.is_none() {
        let answer = value_of(element, role, &told, roots.terminal);
        gap = match (&answer, takes_text(role)) {
            // A field that cannot say what is in it is not an empty one.
            (Err(failed), true) => Some(*failed),
            (answer, _) => failure(answer.as_ref().err()),
        };
        value = answer.unwrap_or_default();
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
    let is_secret = takes_text(role) && (words::is_secret(&told.name) || words::is_secret(&hint));
    let may_hold_a_field = closed_list && kind::may_hold_a_field(&told);
    Ok(Understood {
        node: Node {
            role,
            part,
            name,
            value,
            hint,
            address: address.filter(|_| part == Part::Page),
            disabled: element.flag(UIA_IsEnabledPropertyId) == Some(false),
            place: roots.scale.place(area),
            ..Node::default()
        },
        kind: told.kind,
        searches: kind::holds_a_search(&told),
        // On a page the inside of a field is the same text once more, also for a password.
        has_children: may_hold_a_field
            || !(has_none || is_secret || closed_list || told.kind == is::SLIDER),
        may_hold_a_field,
        nameless: nameless && part == Part::Page,
        view,
        gap,
    })
}

/// Whether nothing that is in it may be read.
pub fn is_secret(element: &Element, scale: Scale) -> bool {
    let Telling { told, hint, .. } = tell(element, scale, false);
    kind::is_password(&told) || words::is_secret(&told.name) || words::is_secret(&hint)
}

struct Telling {
    told: Told,
    hint: String,
    /// If it is a page.
    address: Option<String>,
    /// It may be a page and says that it has no address.
    nameless: bool,
    gap: Option<Failed>,
}

fn failure(failed: Option<&Failed>) -> Option<Failed> {
    failed.copied().filter(|it| !it.is_nothing())
}

/// What this one is and how it is called, without anything around it.
pub fn what_it_is(element: &Element, scale: Scale) -> (Role, String) {
    let Telling { told, hint, .. } = tell(element, scale, false);
    let role = kind(&told, 0).0;
    let name = if told.name.is_empty() {
        hint
    } else {
        called(role, &told.name, &hint).into()
    };
    (role, name)
}

fn tell(element: &Element, scale: Scale, browser: bool) -> Telling {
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
        offers_text: element.flag(UIA_IsTextPatternAvailablePropertyId) == Some(true),
        takes_keys: element.flag(UIA_IsKeyboardFocusablePropertyId) == Some(true),
        locked: state & STATE_READ_ONLY != 0,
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
    let may_be_page = told.kind == is::DOCUMENT && !told.password;
    // A page has it as its value.
    let said = may_be_page.then(|| element.now(UIA_ValueValuePropertyId));
    let mut gap = failure(said.as_ref().and_then(|it| it.as_ref().err()));
    let said = said.and_then(Result::ok).and_then(|it| text(&it));
    let nameless = may_be_page && gap.is_none() && said.as_ref().is_none_or(String::is_empty);
    let address = said.filter(|it| looks_like_an_address(it));
    told.page = may_be_page && (browser || !told.aria.is_empty() || address.is_some());
    if may_be_page && !told.page && told.writable.is_none() && told.offers_text && !told.locked {
        let locked = element.is_locked();
        gap = gap.or(failure(locked.as_ref().err()));
        // Without an answer nobody knows, and then nothing is typed there.
        told.locked = !matches!(locked, Ok(None | Some(false)) | Err(Failed::Unknown));
    }
    // The text that stands in an empty field tells what it is for as well as its name.
    let by_hint = Told {
        name: hint.clone(),
        ..told.clone()
    };
    told.password |= kind::is_password(&by_hint);
    Telling {
        told,
        hint,
        address,
        nameless,
        gap,
    }
}

/// What is in it or how it is set, in words. Never ask this of a password field.
fn value_of(
    element: &Element,
    role: Role,
    told: &Told,
    terminal: bool,
) -> Result<Option<String>, Failed> {
    let set = |on: bool| if on { "on" } else { "off" }.to_string();
    if terminal && role == Role::TextArea {
        return element.ending().map(Some);
    }
    if takes_text(role) {
        return element.content(LONGEST).map(|it| Some(up_to(it, LONGEST)));
    }
    if told.toggles {
        return Ok(element
            .number(UIA_ToggleToggleStatePropertyId)
            .map(|it| match it {
                0 | 1 => set(it == 1),
                _ => "mixed".into(),
            }));
    }
    match role {
        Role::RadioButton | Role::Tab => {
            Ok(element.flag(UIA_SelectionItemIsSelectedPropertyId).map(set))
        }
        Role::Slider => {
            let known = element.decimal(UIA_RangeValueValuePropertyId);
            let number = match known {
                Some(number) => Some(number),
                None => match element.now(UIA_RangeValueValuePropertyId) {
                    Err(failed) if !failed.is_nothing() => return Err(failed),
                    answer => answer.ok().as_ref().and_then(decimal),
                },
            };
            number.map_or_else(|| plain_value(element, told), |it| Ok(Some(in_words(it))))
        }
        Role::PopUpButton => plain_value(element, told),
        Role::Text if told.kind != is::TEXT => plain_value(element, told),
        _ => Ok(None),
    }
}

fn plain_value(element: &Element, told: &Told) -> Result<Option<String>, Failed> {
    match told.writable {
        Some(_) => Ok(text(&element.now(UIA_ValueValuePropertyId)?)),
        None => Ok(None),
    }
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
