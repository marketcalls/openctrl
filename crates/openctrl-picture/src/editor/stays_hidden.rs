//! What lies below a cover stays below it when the picture gets another form. A cover goes with the picture, but a text or a part of
//! another picture keeps its own size when a strip is cut out, and words can still be read in a picture that is mirrored. Without
//! this, some of it would come out at the side of its cover.

use super::covering::{ROUNDING, has_something_in_it, is_covered, outlines};
use super::shape::{Ruler, box_of, corners};
use crate::mark::{Kind, Mark};
use openctrl_core::editor::Area;
use std::sync::Arc;

/// The `new` marks with covers that reach far enough. `old` are the same as they were, and some of them can be gone. `has_its_way`
/// tells which of them have not simply changed with the picture.
pub(super) fn covered_again(
    old: &[Arc<Mark>],
    new: Vec<Arc<Mark>>,
    ruler: &Ruler,
    has_its_way: fn(&Mark) -> bool,
) -> Vec<Arc<Mark>> {
    let covers = new.iter().map(|cover| {
        let at = old.iter().position(|mark| mark.id == cover.id);
        let Some((below, before)) = at.and_then(|at| Some((&old[..at], old.get(at)?))) else {
            return cover.clone();
        };
        let hidden: Vec<_> = outlines(before, ruler, 0.0);
        let hidden: Vec<Area> = hidden.iter().map(|outline| box_of(outline)).collect();
        if hidden.is_empty() {
            return cover.clone();
        }
        let now = outlines(cover, ruler, ROUNDING);
        let mut missing = Vec::new();
        for mark in below
            .iter()
            .filter(|it| has_something_in_it(it) && has_its_way(it))
        {
            let Some(moved) = new.iter().find(|it| it.id == mark.id) else {
                continue;
            };
            let parts = hidden
                .iter()
                .filter_map(|area| same_part(mark, moved, area, ruler));
            missing.extend(parts.filter(|it| !is_covered(corners(it, 0.0).to_vec(), &now)));
        }
        match missing.is_empty() {
            true => cover.clone(),
            false => Arc::new(with_more(cover, missing, ruler)),
        }
    });
    covers.collect()
}

/// Where the part of a mark is now that this area has hidden.
fn same_part(old: &Mark, new: &Mark, hidden: &Area, ruler: &Ruler) -> Option<Area> {
    let (from, to) = (ruler.bounds(old), ruler.bounds(new));
    let shared = hidden.shared_with(&from)?;
    let same_size = (from.width - to.width).abs() < 0.5 && (from.height - to.height).abs() < 0.5;
    if old.turned != new.turned || old.turned != 0.0 && !same_size {
        return Some(to); // where each part of it went is hard to tell, so all of it is hidden
    }
    let (wide, high) = (to.width / from.width, to.height / from.height);
    Some(Area {
        x: to.x + (shared.x - from.x) * wide,
        y: to.y + (shared.y - from.y) * high,
        width: shared.width * wide,
        height: shared.height * high,
    })
}

fn with_more(cover: &Mark, more: Vec<Area>, ruler: &Ruler) -> Mark {
    let mut new = cover.clone();
    // The same areas as boxes that lie straight, because the new ones do.
    let center = ruler.area(cover).center();
    let straight = |areas: &mut Vec<Area>| {
        for area in areas.iter_mut().filter(|_| cover.turned != 0.0) {
            *area = box_of(&super::covering::around(area, center, cover.turned));
        }
    };
    match &mut new.kind {
        Kind::Hide(areas) => {
            straight(areas);
            areas.extend(more);
        }
        Kind::Simplify { words, pictures } => {
            straight(words);
            straight(pictures);
            words.extend(more);
        }
        _ => {}
    }
    new.turned = 0.0;
    new
}
