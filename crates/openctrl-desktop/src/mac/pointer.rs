//! What is done with the mouse beside clicking: drawing, moving things, and pointing at something.
//!
//! All of it goes to the app alone, so the person keeps their pointer.

use super::act::{Done, place_of};
use super::ax::Element;
use super::drawing::{PAUSE, covers, fits, strokes};
use super::files::FILE_MANAGER;
use super::find::{Aim, Found, is_inside, switched_off};
use super::input::{self, Event, Held, Input, half_done, key};
use super::page::overlap;
use super::system::{self, Listed, windows};
use super::watch::listen;
use openctrl_core::drawing::{Drawing, Spot};
use openctrl_core::screen::{Control, Place, Signal, Trouble};
use std::time::Instant;

const ESCAPE: u16 = 53;
/// From one movement to the next while something is moved. An app that sees only the ends notices no movement.
const STEP: f32 = 8.0;
/// So that a long way takes at most about two seconds.
const MOST_STEPS: f32 = 250.0;

/// The middle of the part of the control that can be seen, if the mouse would reach the control there.
pub fn spot_on(found: &Found, element: &Element, control: &Control) -> Result<Spot, Trouble> {
    let window = found.target.window.as_ref().ok_or(Trouble::Gone)?;
    let seen = overlap(control.place, window.place);
    let (x, y) = middle(seen.ok_or_else(|| Trouble::Failed("It is out of view.".into()))?);
    let hit = found.owner().at(x, y)?;
    if !is_inside(&hit, element) && !is_inside(element, &hit) {
        return Err(covered());
    }
    Ok((x, y))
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

/// Points at it and presses nothing, for what shows more by that.
pub fn hover(found: &Found, signal: &Signal) -> Done {
    let (x, y) = spot_on(found, found.element()?, found.control()?)?;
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
    let from = spot_on(found, found.element()?, control)?;
    let to = spot_on(found, onto_element, onto)?;
    if overlap(control.place, dot(to)).is_some() {
        // Down and up on the same thing is a click.
        return Err(Trouble::Failed("Both are at the same place.".into()));
    }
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
    let (sent, held) = hold_along(&way(from, to), &under, check, signal);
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
    let why =
        "This can only be moved with the real pointer, and openctrl leaves that to the person.";
    let otherwise = match found.target.app.id.as_str() {
        FILE_MANAGER => {
            " Files also move without it: copy them, and paste them in the other folder with Option held (main+alt+v)."
        }
        _ => "",
    };
    Trouble::Failed(format!("{why}{otherwise}"))
}

/// The way of the mouse in small parts, and a moment over the end of it, because apps look there before they take something.
fn way(from: Spot, to: Spot) -> Vec<Spot> {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let steps = (x.hypot(y) / STEP).ceil().clamp(1.0, MOST_STEPS);
    let part = |it: u16| {
        let part = f32::from(it) / steps;
        (from.0 + x * part, from.1 + y * part)
    };
    let mut line: Vec<Spot> = (0..steps as u16).map(part).collect();
    let beside = (to.0 + 1.0, to.1);
    line.extend([to, beside, to, beside, to]);
    line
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
    for (done, line) in strokes(drawing, free, moved).iter().enumerate() {
        draw_line(found, line, signal).map_err(|trouble| half_done(done > 0, trouble))?;
    }
    Ok(None)
}

fn draw_line(found: &Found, line: &[Spot], signal: &Signal) -> Result<(), Trouble> {
    let (Some(&first), Some(&last)) = (line.first(), line.last()) else {
        return Ok(());
    };
    let sheet = found.element()?;
    for (x, y) in [first, last] {
        let hit = found.owner().at(x, y)?;
        let is_layer = || covers(place_of(&hit), place_of(sheet));
        if !is_inside(&hit, sheet) && !is_inside(sheet, &hit) && !is_layer() {
            return Err(covered());
        }
    }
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
