//! What the screen shows, as numbers that can only be compared. So a saved task holds nothing of the screen that its steps do
//! not need.

use super::fixed::is_usual;
use super::request::Request;
use super::spot::{Spot, is_used, state};
use crate::screen::{Control, Look, Role, Window};

/// The same texts always give the same number, also in the next version of openctrl.
pub(super) fn mark<'a>(texts: impl IntoIterator<Item = &'a str>) -> u64 {
    let mut mark = 0xcbf2_9ce4_8422_2325;
    let mut add = |byte: u8| mark = (mark ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    for text in texts {
        text.bytes().for_each(&mut add);
        add(0xff); // in no text, so that "a", "bc" is not "ab", "c"
    }
    mark
}

pub(super) fn mark_all(marks: impl IntoIterator<Item = u64>) -> u64 {
    let marks: Vec<_> = marks.into_iter().map(|mark| mark.to_string()).collect();
    mark(marks.iter().map(String::as_str))
}

pub(super) struct Sight {
    /// The app, the window or document, and the website.
    pub place: u64,
    /// The same, with everything in it that the request names. "Reply to Sam" is only right while Sam is on the screen.
    pub window: u64,
    pub selected: Option<u64>,
    /// Every control with its state.
    pub things: Vec<u64>,
    /// What can be set or filled in, and how it is.
    pub states: Vec<(u64, u64)>,
}

impl Sight {
    /// Nothing if it is not clear which window this is, or if it asks for a password.
    pub fn of(look: &Look, request: &Request) -> Option<Sight> {
        let secret = |control: &Control| control.role == Role::PasswordField;
        if look.controls.iter().any(secret) {
            return None;
        }
        let window = look.window.as_ref();
        let place = place(window?)?;
        let selected = look.selection.as_deref().filter(|text| !text.is_empty());
        let thing = |control| mark_all([Spot::of(control, window).mark(), state(control)]);
        Some(Sight {
            place,
            window: mark_all([place].into_iter().chain(named(look, request))),
            selected: selected.map(|text| mark([text])),
            things: look.controls.iter().map(thing).collect(),
            states: states(look, place),
        })
    }
}

/// Which window this is. Nothing if that is not certain.
pub(super) fn place(window: &Window) -> Option<u64> {
    let address = match &window.address {
        None => "",
        Some(Ok(address)) => address,
        Some(Err(_)) => return None,
    };
    let dialog = if window.dialog { "dialog" } else { "" };
    let known = !window.app.id.is_empty();
    known.then(|| mark([window.app.id.as_str(), &window.title, address, dialog]))
}

fn named(look: &Look, request: &Request) -> Vec<u64> {
    let named = |control: &Control| {
        let value = control.value.as_deref().unwrap_or_default();
        // How something is set is compared on its own.
        let value = if is_used(control.role) { "" } else { value };
        let role = format!("{:?}", control.role);
        // Buttons that every app has say nothing about what the request is about, however many there are.
        let usual = is_used(control.role) && is_usual(&control.name);
        let found = (request.names(&control.name) && !usual) || request.names(value);
        found.then(|| mark([role.as_str(), &control.name, value]))
    };
    let mut named: Vec<_> = look.controls.iter().filter_map(named).collect();
    named.sort_unstable();
    // A chat shows the same message as often as it was sent.
    named.dedup();
    named
}

fn states(look: &Look, place: u64) -> Vec<(u64, u64)> {
    let window = look.window.as_ref();
    let set = |control: &&Control| is_used(control.role) && control.value.is_some();
    let one = |control| {
        let which = mark_all([place, Spot::of(control, window).mark()]);
        (which, state(control))
    };
    let all: Vec<_> = look.controls.iter().filter(set).map(one).collect();
    let once = |which: u64| all.iter().filter(|(other, _)| *other == which).count() == 1;
    let known = all.iter().filter(|(which, _)| once(*which));
    known.copied().collect()
}
