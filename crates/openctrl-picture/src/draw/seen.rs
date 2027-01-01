//! A part of a picture that somebody looks at closely. All of a long page in its full size would take more memory than a graphics
//! card has, and what is not in view does not have to be drawn.

use super::layer::Region;
use super::marks::{self, Paper};
use super::{Letters, Painter, part};
use crate::editor::{Ruler, is_in, moved};
use crate::mark::Mark;
use crate::pixels::crop;
use crate::sheet::{Sheet, Whole};
use openctrl_core::editor::Area;
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::Pixmap;

/// Filters take a color also from what is around it, and shadows are soft. In points.
const AROUND: f32 = 8.0;
const SHADOW: f32 = 24.0;

/// The pixels of a part, kept for as long as the same part is in view.
pub(super) struct Cut {
    from: Arc<Pixmap>,
    part: Area,
    ground: Arc<Pixmap>,
}

impl Painter {
    /// How much of the sheet has to be drawn, in whole pixels, so that `seen` looks as it does in the whole picture: some marks take
    /// their colors from places that are out of view. Nothing if an effect needs all of it, such as a border or a slant.
    pub fn needed_for(sheet: &Sheet, seen: &Area, letters: &Letters) -> Option<Area> {
        let others = Whole {
            light: None,
            filter: None,
            replaced: None,
            ..sheet.whole.clone()
        };
        if others != Whole::default() {
            return None;
        }
        let all = Region::new(sheet.ground.width(), sheet.ground.height());
        let whole = all.area(1.0);
        let mut needed = seen.grown(AROUND * sheet.scale).shared_with(&whole)?;
        let own = HashMap::new();
        let paper = Paper {
            zoom: 1.0,
            scale: part::sound_scale(sheet.scale),
            letters,
            own: &own,
            limit: all,
        };
        let looking = |mark: &Arc<Mark>| {
            let from = marks::looks_at(mark, &paper)?.area(1.0);
            let drawn = marks::reach(mark, &paper).area(1.0);
            Some((drawn.grown(SHADOW * sheet.scale), from))
        };
        let looking: Vec<(Area, Area)> = sheet.marks.iter().filter_map(looking).collect();
        // What comes with one of them can show the next one.
        while let Some((_, from)) = looking.iter().find(|(drawn, from)| {
            let is_empty = from.width <= 0.0 || from.height <= 0.0;
            !is_empty && drawn.shared_with(&needed).is_some() && !is_in(&needed, from)
        }) {
            needed = needed.with(from);
        }
        let needed = needed.shared_with(&whole)?;
        let (x, y) = (needed.x.floor(), needed.y.floor());
        Some(Area {
            x,
            y,
            width: needed.right().ceil() - x,
            height: needed.bottom().ceil() - y,
        })
    }

    /// Only this part, which `needed_for` has found. Nothing if it does not lie in the picture.
    pub fn draw_part(&mut self, sheet: &Sheet, part: &Area, zoom: f32) -> Option<Pixmap> {
        let kept = self.cut.take();
        let kept = kept.filter(|cut| Arc::ptr_eq(&cut.from, &sheet.ground) && cut.part == *part);
        let cut = match kept {
            Some(cut) => cut,
            None => Cut {
                from: sheet.ground.clone(),
                part: *part,
                ground: Arc::new(crop(&sheet.ground, *part)?),
            },
        };
        let small = on_a_part(sheet, part, cut.ground.clone(), &self.letters);
        self.cut = Some(cut);
        Some(self.draw(&small, zoom))
    }
}

/// The same marks on `ground`, which is this part of the picture.
fn on_a_part(sheet: &Sheet, part: &Area, ground: Arc<Pixmap>, letters: &Letters) -> Sheet {
    let ruler = Ruler {
        scale: sheet.scale,
        letters,
    };
    let here = |mark: &Arc<Mark>| {
        let here = ruler.mapped(mark, &|point| moved(point, -part.x, -part.y));
        Arc::new(here)
    };
    let mut whole = sheet.whole.clone();
    if let Some(only_in) = whole
        .replaced
        .as_mut()
        .and_then(|replaced| replaced.only_in.as_mut())
    {
        (only_in.x, only_in.y) = (only_in.x - part.x, only_in.y - part.y);
    }
    Sheet {
        ground,
        scale: sheet.scale,
        things: sheet.things.clone(),
        marks: sheet.marks.iter().map(here).collect(),
        whole,
        about: sheet.about.clone(),
    }
}

#[cfg(test)]
mod tests;
