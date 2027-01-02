//! In which room a thing is, if only its place on the page shows that: the name of the room stands in the same line, or over it.
//!
//! Many pages are built so that nobody can tell. There, this says nothing.

use super::rooms::{self, Room};
use crate::screen::{Control, Look, Place, Role};

/// Two things can stand this far apart and are still in one column.
const SAME: f32 = 8.0;

/// The names of the rooms on a page, all below each other.
struct Rooms<'a> {
    look: &'a Look,
    names: Vec<&'a Control>,
    /// What can be pressed in the same way as the thing.
    things: Vec<&'a Control>,
    /// Each name stands in the line of a thing, and not over it.
    are_beside: bool,
}

/// The room of this thing. Nothing if the room that they `meant` may be it, too.
pub(super) fn room_of(look: &Look, thing: &Control, meant: impl Fn(&Room) -> bool) -> Option<Room> {
    let rooms = Rooms::of(look, thing)?;
    let (name, room) = rooms.of_thing(thing)?;
    // A list of rooms at the side looks the same, with the things of a single room beside it. Only headings are no such list, and no
    // room has the same switch several times.
    let is_heading = name.role == Role::Heading;
    let has_its_own = || {
        let mut same = rooms.things.iter().filter(|it| it.name == thing.name);
        same.any(|it| rooms.of_thing(it).is_some_and(|(_, room)| meant(&room)))
    };
    (is_heading || has_its_own()).then_some(room)
}

impl<'a> Rooms<'a> {
    /// In columns nobody knows which name belongs to which thing.
    fn of(look: &'a Look, thing: &Control) -> Option<Rooms<'a>> {
        let is_name = |it: &&Control| {
            it.role == Role::Heading || it.role == Role::Text && rooms::is_only(&it.name).is_some()
        };
        let names: Vec<_> = look.controls.iter().filter(is_name).collect();
        let first = names.first()?.place.x;
        let is_column = names
            .iter()
            .all(|it| is_same_column(it.place.x, first) && it.place.x <= thing.place.x + SAME);
        let things = look.controls.iter().filter(|it| it.role == thing.role);
        let things: Vec<_> = things.collect();
        let are_beside = things.iter().any(|thing| {
            let mut names = names.iter();
            names.any(|name| is_in_line(name.place, thing.place))
        });
        (is_column && !look.cut).then_some(Rooms {
            look,
            names,
            things,
            are_beside,
        })
    }

    fn of_thing(&self, thing: &Control) -> Option<(&'a Control, Room)> {
        let name = match self.are_beside {
            true => {
                let mut names = self.names.iter();
                names.find(|name| is_in_line(name.place, thing.place))?
            }
            false => self.over(thing)?,
        };
        Some((name, rooms::is_only(&name.name)?))
    }

    /// Nothing if the names stand below their things, as on tiles, or if nothing stands between them.
    fn over(&self, thing: &Control) -> Option<&&'a Control> {
        let top = |all: &[&Control]| all.iter().map(|it| it.place.y).fold(f32::MAX, f32::min);
        let begins_with_a_name = top(&self.names) <= top(&self.things);
        let has_things = |name: &&&Control| {
            let below = |it: &Control| it.place.y >= end(name.place) - SAME;
            let next = self.names.iter().filter(|it| below(it));
            let next = next.map(|it| it.place.y).fold(f32::MAX, f32::min);
            let mut all = self.look.controls.iter().filter(|it| is_a_thing(it));
            all.any(|it| below(it) && it.place.y < next)
        };
        let over = self.names.iter();
        let over = over.filter(|name| end(name.place) <= thing.place.y + SAME);
        let nearest = over.max_by(|a, b| a.place.y.total_cmp(&b.place.y));
        nearest.filter(|_| begins_with_a_name && self.names.iter().all(|it| has_things(&it)))
    }
}

pub(super) fn is_same_column(one: f32, other: f32) -> bool {
    (one - other).abs() < SAME
}

/// Whether the middle of the name lies within the height of the thing.
fn is_in_line(name: Place, thing: Place) -> bool {
    let middle = name.y + name.height / 2.0;
    thing.y <= middle && middle <= end(thing)
}

fn end(place: Place) -> f32 {
    place.y + place.height
}

/// What can stand below the name of its room.
fn is_a_thing(control: &Control) -> bool {
    use Role::*;
    matches!(
        control.role,
        Button | Switch | CheckBox | Slider | PopUpButton
    )
}
