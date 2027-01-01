//! What stands on a part of the picture leaves with it. Otherwise openctrl would look for the price where it was, and say that it is
//! hidden there, while everybody can read it at its new place.

use super::Editor;
use crate::sheet::{Thing, ThingKind, hidden_by, only};
use openctrl_core::editor::Area;
use tiny_skia::Mask;

/// A word of which less is on a part cannot be read there.
const SOME: f32 = 0.2;
/// The rest is the edge of its box, or a line that was not drawn quite around it.
const ALL: f32 = 0.9;

impl Editor {
    /// What can be read on a part that is lifted, by its place on that. What is hidden is not in the pixels of the part either.
    pub(super) fn things_on(&self, mask: &Mask, part: &Area) -> Vec<Thing> {
        let sheet = &self.now.sheet;
        let is_hidden = hidden_by(&sheet.marks);
        only(&sheet.things, |thing| {
            let shared = thing.area.shared_with(part)?;
            let is_there = !is_hidden(thing) && is_some_of(thing, mask, part);
            is_there.then_some(Area {
                x: shared.x - part.x,
                y: shared.y - part.y,
                ..shared
            })
        })
    }

    /// The picture does not have them any more. Those that are hidden stay in the list, because nobody may read them in the title of
    /// the window either.
    pub(super) fn things_leave(&mut self, mask: &Mask) {
        let sheet = &self.now.sheet;
        let is_hidden = hidden_by(&sheet.marks);
        let goes = |thing: &Thing| {
            let size = counted(&thing.area, mask);
            !is_hidden(thing) && size.1 > 0.0 && size.0 >= ALL * size.1
        };
        if !sheet.things.iter().any(goes) {
            return;
        }
        let rest = only(&sheet.things, |thing| (!goes(thing)).then_some(thing.area));
        let rest = rest.into();
        self.watch_through(&rest, <[_]>::to_vec);
        self.now.sheet.things = rest;
    }
}

/// A part can be one line of a long text. A button is there only if enough of the button itself is: what lies around the part, such
/// as a list, has not come along.
fn is_some_of(thing: &Thing, mask: &Mask, part: &Area) -> bool {
    let (inside, all) = counted(&thing.area, mask);
    let least = match thing.kind {
        ThingKind::Word { .. } | ThingKind::Text => all.min(part.width * part.height),
        ThingKind::Control | ThingKind::Image => all,
    };
    inside > 0.0 && inside >= SOME * least
}

/// How many pixels of an area are in the mask, and how many it has.
fn counted(area: &Area, mask: &Mask) -> (f32, f32) {
    let (width, height) = (mask.width() as usize, mask.height() as usize);
    let side = |from: f32, to: f32, most: usize| {
        let from = (from.round().max(0.0) as usize).min(most);
        from..(to.round().max(0.0) as usize).clamp(from, most)
    };
    let (across, down) = (
        side(area.x, area.right(), width),
        side(area.y, area.bottom(), height),
    );
    let all = across.len() * down.len();
    let rows = down.map(|row| &mask.data()[row * width..][across.clone()]);
    let inside: usize = rows
        .map(|row| row.iter().filter(|share| **share > 127).count())
        .sum();
    (inside as f32, all as f32)
}
