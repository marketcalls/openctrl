//! What is done with the mouse beside clicking: drawing, moving things, and pointing at something.
//!
//! Drawing and moving go to the app alone, so the person keeps their pointer. Only to point at something, it moves there. All three
//! wait a moment for a hand that moves the mouse: over the same window, a page gets its movements in between those of openctrl, and
//! many pages take a movement without a button for the end of a line.

use super::act::{Done, place_of};
use super::aim;
use super::ax::{ANSWER, Element, Value};
use super::drawing::{PAUSE, covers, fits, same_place, strokes, way};
use super::files::FILE_MANAGER;
use super::find::{Aim, Found, is_inside, is_within, switched_off};
use super::input::{self, Event, Held, Input, half_done, key};
use super::kind::kind;
use super::page::overlap;
use super::read::{Limits, read};
use super::system::{self, Listed, windows};
use super::watch::listen;
use crate::hands::Patience;
use openctrl_core::drawing::{Drawing, Spot};
use openctrl_core::screen::{Control, NEEDS_POINTER, Place, Signal, Trouble};
use std::time::Instant;

const ESCAPE: u16 = 53;

/// Where a click on this control goes: the middle of the part that can be seen, or beside something else that is pressed there.
pub fn spot_on(found: &Found, element: &Element, control: &Control) -> Result<Spot, Trouble> {
    let mut there = None;
    for spot in aim::spots(in_view(found, control)?) {
        match reached(found, element, spot) {
            Ok(hit) => match another(&hit, element, &control.name)? {
                Some(name) => there = there.or(Some(name)),
                None => return Ok(spot),
            },
            // Something lies over the middle.
            Err(trouble) if there.is_none() => return Err(trouble),
            Err(_) => {}
        }
    }
    Err(aim::lies_on_it(&there.unwrap_or_default()))
}

/// The same for what presses nothing.
fn middle_of(found: &Found, element: &Element, control: &Control) -> Result<Spot, Trouble> {
    let spot = middle(in_view(found, control)?);
    reached(found, element, spot).map(|_| spot)
}

fn in_view(found: &Found, control: &Control) -> Result<Place, Trouble> {
    let window = found.target.window.as_ref().ok_or(Trouble::Gone)?;
    let seen = overlap(control.place, window.place);
    seen.ok_or_else(|| Trouble::Failed("It is out of view.".into()))
}

/// What the mouse finds there, if it belongs to this element.
fn reached(found: &Found, element: &Element, (x, y): Spot) -> Result<Element, Trouble> {
    let hit = found.owner().at(x, y)?;
    let is_it = is_inside(&hit, element) || is_inside(element, &hit);
    is_it.then_some(hit).ok_or_else(covered)
}

/// The name of something in this element that is pressed by itself and would get the click.
fn another(hit: &Element, element: &Element, wanted: &str) -> Result<Option<String>, Trouble> {
    if !is_inside(hit, element) {
        return Ok(None);
    }
    let mut next = hit.clone();
    while next != *element {
        let text = |name| next.text(name).unwrap_or_default();
        let (role, _) = kind(&text("AXRole"), &text("AXSubrole"), "");
        if aim::is_another(role, "", wanted) {
            let limits = Limits {
                until: Instant::now() + ANSWER,
                most: 50,
                all: false,
                by_row: false,
            };
            let name = read(&next, None, &limits)?.nodes.swap_remove(0).name;
            if aim::is_another(role, &name, wanted) {
                return Ok(Some(name));
            }
        }
        let Ok(Value::One(above)) = next.get("AXParent") else {
            break;
        };
        next = above;
    }
    Ok(None)
}

/// Whether the mouse would find something else there, in the middle and beside it. If the app gives no clear answer, it can be
/// seen.
pub fn is_covered(app: &Element, element: &Element, place: Place) -> bool {
    let [middle, beside, ..] = aim::spots(place);
    let is_covered = |(x, y): Spot| app.at(x, y).is_ok_and(|hit| lies_over(&hit, element));
    is_covered(middle) && is_covered(beside)
}

fn lies_over(hit: &Element, element: &Element) -> bool {
    /// These lie below everything else.
    const GROUND: [&str; 4] = ["AXApplication", "AXWindow", "AXScrollArea", "AXWebArea"];
    /// Pages have many groups in groups.
    const DEEP: usize = 40;
    let role = hit.text("AXRole");
    let is_ground = role.is_none_or(|role| GROUND.contains(&role.as_str()));
    !is_ground && !is_within(hit, element, DEEP) && !is_within(element, hit, DEEP)
}

fn covered() -> Trouble {
    Trouble::Failed("Something else covers it.".into())
}

pub fn middle(place: Place) -> Spot {
    (place.x + place.width / 2.0, place.y + place.height / 2.0)
}

fn dot((x, y): Spot) -> Place {
    Place {
        x,
        y,
        width: 1.0,
        height: 1.0,
    }
}

/// Points at it and presses nothing, for what shows more by that. The pointer stays there, or a menu would close again. It is the one
/// of the person, so a hand that moves it comes first.
pub fn hover(found: &Found, signal: &Signal) -> Done {
    let there = || middle_of(found, found.element()?, found.control()?);
    let (x, y) = Patience::for_a_way().beside_the_hand(signal, there)?;
    let there = [vec![Event::Move { x, y }]];
    send_mouse(found, &there, x, y, signal).map(|()| None)
}

/// Takes something, moves it onto something else and lets go. Whatever ends that before, it goes back to where it was.
pub fn drag(found: &Found, signal: &Signal) -> Done {
    let control = found.control()?;
    if !control.enabled {
        return Err(switched_off());
    }
    let onto = found.target.drop.as_ref().zip(found.drop.as_ref());
    let (onto, onto_element) = onto.ok_or(Trouble::Gone)?;
    let ends = || {
        let from = spot_on(found, found.element()?, control)?;
        let to = middle_of(found, onto_element, onto)?;
        match overlap(control.place, dot(to)) {
            Some(_) => Err(same_place()),
            None => Ok((from, to)),
        }
    };
    drag_between(found, ends, signal)
}

/// The same from one point to another, whatever is there. `ends` says where they are, if the way may still begin.
pub fn drag_between(
    found: &Found,
    ends: impl FnMut() -> Result<(Spot, Spot), Trouble>,
    signal: &Signal,
) -> Done {
    let (from, to) = Patience::for_a_way().beside_the_hand(signal, ends)?;
    let line = way(from, to)?;
    let under = under_mouse(found, from)?;
    let before = system::drags();
    let is_taken_over = || system::drags() != before;
    let check = || {
        found.is_in_front()?;
        if is_taken_over() {
            return Err(needs_pointer(found));
        }
        Ok(())
    };
    let (sent, held) = hold_along(&line, &under, check, signal);
    let is_taken_over = is_taken_over();
    if held.is_some() {
        put_back(from, &under, is_taken_over);
    }
    match sent {
        Ok(()) if is_taken_over => Err(Trouble::Unclear),
        Err(trouble) if is_taken_over && trouble != Trouble::Stopped => Err(needs_pointer(found)),
        sent => sent.map(|()| None),
    }
}

/// Things that can go to another window or app are moved by the system, and it follows only the real pointer.
fn needs_pointer(found: &Found) -> Trouble {
    let otherwise = match found.target.app.id.as_str() {
        FILE_MANAGER => {
            " Files also move without it: copy them, and paste them in the other folder with Option held (main+alt+v)."
        }
        _ => "",
    };
    Trouble::Failed(format!("{NEEDS_POINTER}{otherwise}"))
}

/// Gives up a movement that has begun. The button is let go where it went down, so that nothing lands somewhere on the way.
fn put_back((x, y): Spot, (pid, window): &(u32, Listed), by_the_system: bool) {
    let post = |event: &Event| drop(input::post(event, *pid, Some(window)));
    // The system would drop it at the pointer of the person, whatever is there. While it drags, Escape only ends that. At any
    // other time Escape could close something.
    if by_the_system {
        key(ESCAPE, Held::default(), None).iter().for_each(post);
        listen(PAUSE);
    }
    post(&Event::Drag { x, y });
    listen(PAUSE);
    post(&input::up(x, y));
}

/// As with a mouse: down, along the line, and up again.
pub fn draw(found: &Found, drawing: &Drawing, signal: &Signal) -> Done {
    let Aim::Control(seen, ..) = &found.aim else {
        return Err(Trouble::Gone);
    };
    let free = fits(drawing, seen.control.free)?;
    let window = found.target.window.as_ref().ok_or(Trouble::Gone)?.place;
    let moved = (window.x - seen.window.x, window.y - seen.window.y);
    let mut patience = Patience::for_a_way();
    for (done, line) in strokes(drawing, free, moved).iter().enumerate() {
        draw_line(found, line, &mut patience, signal)
            .map_err(|trouble| half_done(done > 0, trouble))?;
    }
    Ok(None)
}

fn draw_line(
    found: &Found,
    line: &[Spot],
    patience: &mut Patience,
    signal: &Signal,
) -> Result<(), Trouble> {
    let (Some(&first), Some(&last)) = (line.first(), line.last()) else {
        return Ok(());
    };
    let sheet = found.element()?;
    patience.beside_the_hand(signal, || {
        for (x, y) in [first, last] {
            let hit = found.owner().at(x, y)?;
            let is_layer = || covers(place_of(&hit), place_of(sheet));
            if !is_inside(&hit, sheet) && !is_inside(sheet, &hit) && !is_layer() {
                return Err(covered());
            }
        }
        Ok(())
    })?;
    let (pid, window) = under_mouse(found, first)?;
    let check = || found.is_in_front();
    let (sent, held) = hold_along(line, &(pid, window), check, signal);
    if let Some((x, y)) = held {
        // Whatever ended it. Otherwise the app would go on drawing.
        let _ = input::post(&input::up(x, y), pid, Some(&window));
    }
    sent
}

/// Holds the button down along this line. If something ends that too early, this also gives back where the button still is down.
fn hold_along(
    line: &[Spot],
    (pid, window): &(u32, Listed),
    check: impl FnMut() -> Result<(), Trouble>,
    signal: &Signal,
) -> (Result<(), Trouble>, Option<Spot>) {
    let mut held = None;
    let sent = input::send(&input::stroke(line), signal, check, |event| {
        input::post(event, *pid, Some(window))?;
        held = match *event {
            Event::Mouse { down: false, .. } => None,
            Event::Mouse { x, y, .. } | Event::Drag { x, y } => Some((x, y)),
            _ => held,
        };
        let next = Instant::now() + PAUSE;
        while let Some(left) = next.checked_duration_since(Instant::now()) {
            listen(left);
        }
        Ok(())
    });
    (sent, held)
}

pub fn send_mouse(
    found: &Found,
    inputs: &[Input],
    x: f32,
    y: f32,
    signal: &Signal,
) -> Result<(), Trouble> {
    let (pid, window) = under_mouse(found, (x, y))?;
    let check = || found.is_in_front();
    input::send(inputs, signal, check, |event| {
        input::post(event, pid, Some(&window))
    })
}

/// The process and the window that get what the mouse does at this point.
fn under_mouse(found: &Found, at: Spot) -> Result<(u32, Listed), Trouble> {
    let pid = found.window.as_ref().and_then(Element::pid);
    let pid = pid.unwrap_or(found.target.app.pid);
    let window = window_at(pid, at).ok_or(Trouble::Gone)?;
    Ok((pid, window))
}

/// The front window of this process at a point.
fn window_at(pid: u32, at: Spot) -> Option<Listed> {
    let mut windows = windows().into_iter().filter(|it| it.pid == pid);
    windows.find(|it| overlap(it.place, dot(at)).is_some())
}
