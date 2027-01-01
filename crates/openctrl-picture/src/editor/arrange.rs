//! Moves, resizes, turns, orders and groups marks.

use super::look;
use super::room::is_in;
use super::shape::around_all;
use super::target::Target;
use super::{Editor, Stop};
use crate::mark::{Kind, Mark, MarkId};
use openctrl_core::editor::{
    Amount, Area, At, Layer, LineUp, Point, Setting, Shift, Side, Tool, Which,
};
use std::collections::HashMap;
use std::sync::Arc;

/// In points. "A little" is half of it. In a small picture less, so that nothing jumps across it.
const STEP: f32 = 40.0;
const PART_OF_PICTURE: f32 = 0.1;
/// Between one and its copy, in points.
const BESIDE_A_COPY: f32 = 12.0;
/// In pixels. Smaller, nobody could see or choose it any more.
const SMALLEST: f32 = 4.0;

impl Editor {
    pub(super) fn change(&mut self, id: MarkId, change: impl FnOnce(&Mark) -> Mark) {
        let marks = &mut self.now.sheet.marks;
        if let Some(mark) = marks.iter_mut().find(|mark| mark.id == id) {
            let new = change(mark);
            if new != **mark {
                *mark = Arc::new(new);
            }
        }
    }

    /// "Arrow is changed" or "3 marks are changed".
    pub(super) fn said(&self, ids: &[MarkId], done: &str) -> String {
        match ids {
            [id] => {
                let tool = self
                    .mark(*id)
                    .map_or("Mark", |mark| mark.kind.tool().name());
                format!("{tool} is {done}")
            }
            all => format!("{} marks are {done}", all.len()),
        }
    }

    /// A changed mark, moved as little as possible so that it lies in the picture, and smaller if it is larger than that. What was
    /// outside before, because the picture was cropped, can stay there.
    pub(super) fn brought_in(&self, new: Mark, old: &Mark) -> Mark {
        let (ruler, picture) = (self.ruler(), self.picture());
        let was = ruler.bounds(old);
        let whole = if is_in(&picture, &was) {
            picture
        } else {
            picture.with(&was)
        };
        let mut mark = new;
        // Sizes are round numbers, and words do not become smaller by exactly as much as their letters. So a little more each time.
        for more in [1.0, 0.98, 0.95, 0.9] {
            let bounds = ruler.bounds(&mark);
            let by =
                (whole.width / bounds.width.max(1.0)).min(whole.height / bounds.height.max(1.0));
            if by >= 0.9999 {
                break;
            }
            mark = self.resized(&mark, by * more);
        }
        let bounds = ruler.bounds(&mark);
        let shift = |from: f32, size: f32, (start, end): (f32, f32)| {
            from.clamp(start, (end - size).max(start)) - from
        };
        let right = shift(bounds.x, bounds.width, (whole.x, whole.right()));
        let down = shift(bounds.y, bounds.height, (whole.y, whole.bottom()));
        // Less than that is rounding, and no reason to touch it.
        if right.abs() < 0.001 && down.abs() < 0.001 {
            return mark;
        }
        ruler.shifted(&mark, right, down)
    }

    /// How far all of them together can go in this direction until one meets the edge of the picture.
    pub(super) fn limited_shift(&self, all: &Area, right: f32, down: f32) -> (f32, f32) {
        let picture = self.picture();
        let limit = |by: f32, from: f32, size: f32, whole: f32| {
            let room = whole - size;
            // What is outside already may come in, and does not go further out.
            let least = room.min(0.0).min(from);
            let most = room.max(0.0).max(from);
            (from + by).clamp(least, most) - from
        };
        (
            limit(right, all.x, all.width, picture.width),
            limit(down, all.y, all.height, picture.height),
        )
    }

    /// Forgets what is chosen if it is gone.
    pub(super) fn keep_what_is_there(&mut self) {
        let marks = &self.now.sheet.marks;
        let is_there = |id: &MarkId| marks.iter().any(|mark| mark.id == *id);
        self.now.chosen.retain(is_there);
        self.now.last.retain(is_there);
    }

    pub(super) fn bounds_of(&self, ids: &[MarkId]) -> Area {
        let ruler = self.ruler();
        let marks = ids.iter().filter_map(|id| self.mark(*id));
        let all = marks.map(|mark| ruler.bounds(mark));
        all.reduce(|one, other| one.with(&other))
            .unwrap_or_default()
    }

    pub(super) fn shift(&mut self, ids: &[MarkId], right: f32, down: f32) {
        for id in ids {
            let Some(mark) = self.mark(*id).cloned() else {
                continue;
            };
            let new = self.ruler().shifted(&mark, right, down);
            self.change(*id, |_| new);
        }
    }

    /// "It" can also be the chosen part of the picture, which becomes a mark for that.
    pub(super) fn move_any(&mut self, which: &Which, shift: &Shift) -> Result<String, Stop> {
        if self.means_part(which) {
            self.lift(self.style_of(Tool::Area).behind)?;
        }
        self.move_by(which, shift)
    }

    fn means_part(&self, which: &Which) -> bool {
        *which == Which::Chosen && self.now.chosen.is_empty() && self.now.part.is_some()
    }

    fn move_by(&mut self, which: &Which, shift: &Shift) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        let scale = self.now.sheet.scale;
        let (right, down) = match shift {
            Shift::By(x, y) if x.is_finite() && y.is_finite() => (x * scale, y * scale),
            Shift::By(..) => (0.0, 0.0),
            Shift::Steps(side, steps) => self.steps(*side, *steps),
            Shift::To(at) => return self.move_to(&ids, at),
        };
        let (right, down) = self.limited_shift(&self.bounds_of(&ids), right, down);
        if right == 0.0 && down == 0.0 {
            return Err(Stop::Not("There is no more room on this side.".into()));
        }
        self.shift(&ids, right, down);
        self.now.last.clone_from(&ids);
        Ok(self.said(&ids, "moved"))
    }

    fn steps(&self, side: Side, steps: f32) -> (f32, f32) {
        if !steps.is_finite() {
            return (0.0, 0.0);
        }
        let picture = self.picture();
        let step = STEP * self.now.sheet.scale;
        let step = step.min(picture.width.min(picture.height) * PART_OF_PICTURE) * steps;
        match side {
            Side::Left => (-step, 0.0),
            Side::Right => (step, 0.0),
            Side::Above => (0.0, -step),
            Side::Below => (0.0, step),
        }
    }

    /// "Move it to Cancel": an arrow points to it then, a box goes around it. Several marks, and those drawn by hand, keep their
    /// form and only change their place.
    fn move_to(&mut self, ids: &[MarkId], at: &At) -> Result<String, Stop> {
        let tool = match ids {
            [id] => self.mark(*id).map(|mark| mark.kind.tool()),
            _ => None,
        };
        let targets = self.targets(at, tool.unwrap_or(Tool::Move))?;
        let Some(target) = targets.first() else {
            return Err(Stop::Not("I did not hear where to.".into()));
        };
        let again = match (ids, target) {
            ([id], Target::On(_) | Target::Beside(..) | Target::Between(..)) => self.mark(*id),
            _ => None,
        };
        let keeps_form = |mark: &Mark| {
            matches!(
                mark.kind,
                Kind::Pen(_) | Kind::Piece { .. } | Kind::Simplify { .. }
            )
        };
        if let Some(mark) = again.cloned().filter(|mark| !keeps_form(mark)) {
            let mut style = mark.style.clone();
            let kind = self.kind(mark.kind.tool(), &mut style, target, ids)?;
            self.change(mark.id, |mark| Mark {
                kind,
                style,
                turned: 0.0,
                ..mark.clone()
            });
        } else {
            let bounds = self.bounds_of(ids);
            let center = match target {
                Target::Spot(spot) => {
                    let room = self.room(ids);
                    room.at_spot(*spot, (bounds.width, bounds.height)).center()
                }
                other => match other.area(&self.picture()) {
                    Some(area) => area.center(),
                    None => return Err(Stop::Not("Say where to move it.".into())),
                },
            };
            let old = bounds.center();
            let (right, down) = (center.x - old.x, center.y - old.y);
            let (right, down) = self.limited_shift(&bounds, right, down);
            self.shift(ids, right, down);
        }
        self.now.last = ids.to_vec();
        let place = target.name().map(|name| format!(" {name}"));
        Ok(format!(
            "{}{}",
            self.said(ids, "moved"),
            place.unwrap_or_default().replace(" on ", " to ")
        ))
    }

    pub(super) fn resize(&mut self, which: &Which, by: Amount) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        let factor = look::factor(by);
        let before = self.now.sheet.marks.clone();
        for id in &ids {
            let Some(mark) = self.mark(*id).cloned() else {
                continue;
            };
            let new = self.brought_in(self.resized(&mark, factor), &mark);
            self.change(*id, |_| new);
        }
        self.now.last.clone_from(&ids);
        if before == self.now.sheet.marks {
            return Err(Stop::Not("It goes no further than this.".into()));
        }
        Ok(self.said(&ids, if factor > 1.0 { "bigger" } else { "smaller" }))
    }

    /// So many times as big around its middle, or as big as fits into the picture.
    pub(super) fn resized(&self, mark: &Mark, factor: f32) -> Mark {
        let (ruler, picture) = (self.ruler(), self.picture());
        let bounds = ruler.bounds(mark);
        let (wide, high) = (bounds.width.max(1.0), bounds.height.max(1.0));
        let most = (picture.width / wide).min(picture.height / high).max(1.0);
        let least = (SMALLEST / wide.max(high)).min(1.0);
        let factor = factor.clamp(least, most);
        let mut style = mark.style.clone();
        let by = match &mark.kind {
            // As much as the letters can, so that the words still fit into their box.
            Kind::Text { .. } | Kind::Step(_) | Kind::Symbol(_) | Kind::Bubble { .. } => {
                let size = [Setting::Size(Amount::To(style.size * factor))];
                look::apply(&mut style, mark.kind.tool(), &size);
                // The box of a bubble goes on when its letters have reached their limit.
                let is_bubble = matches!(mark.kind, Kind::Bubble { .. });
                if is_bubble {
                    factor
                } else {
                    style.size / mark.style.size
                }
            }
            Kind::Magnify { .. } => {
                let bigger = [Setting::Bigger(Amount::To(style.bigger * factor))];
                look::apply(&mut style, Tool::Magnify, &bigger);
                style.bigger / mark.style.bigger
            }
            _ => factor,
        };
        let center = ruler.area(mark).center();
        let mut new = ruler.mapped(mark, &|point| Point {
            x: center.x + (point.x - center.x) * by,
            y: center.y + (point.y - center.y) * by,
        });
        match (&mut new.kind, &mark.kind) {
            (Kind::Bubble { tip, .. }, Kind::Bubble { tip: old, .. }) => *tip = *old,
            (Kind::Magnify { from, .. }, Kind::Magnify { from: old, .. }) => *from = *old,
            // The letters are as small as they can be read, but the lines can still break earlier.
            (Kind::Text { width, .. }, _) if by > factor => {
                *width = width.map(|width| width * factor / by);
            }
            _ => {}
        }
        new.style = style;
        new
    }

    pub(super) fn rotate(&mut self, which: &Which, degrees: f32) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        if !degrees.is_finite() {
            return Err(Stop::Not("I did not hear how far to turn it.".into()));
        }
        let center = self.turning_point(&ids);
        let before = self.now.sheet.marks.clone();
        for id in &ids {
            let Some(mark) = self.mark(*id).cloned() else {
                continue;
            };
            // These belong to what lies below them. Turned, they would show a corner of it.
            if matches!(mark.kind, Kind::Hide(_) | Kind::Simplify { .. }) {
                continue;
            }
            let new = self.ruler().turned(&mark, center, degrees);
            let new = self.brought_in(new, &mark);
            self.change(*id, |_| new);
        }
        if before == self.now.sheet.marks {
            return Err(Stop::Not(
                "That cannot be turned, or it looks the same then.".into(),
            ));
        }
        self.now.last.clone_from(&ids);
        Ok(self.said(&ids, "turned"))
    }

    fn turning_point(&self, ids: &[MarkId]) -> Point {
        match ids {
            [id] => self.mark(*id).map(|mark| self.ruler().area(mark).center()),
            _ => None,
        }
        .unwrap_or_else(|| self.bounds_of(ids).center())
    }

    /// "It" can also be the chosen part of the picture.
    pub(super) fn delete(&mut self, which: &Which) -> Result<String, Stop> {
        if self.means_part(which) {
            return self.take_out(self.style_of(Tool::Area).behind);
        }
        let ids = self.which(which)?;
        let words = self.said(&ids, "deleted");
        self.now.sheet.marks.retain(|mark| !ids.contains(&mark.id));
        self.now.chosen.retain(|id| !ids.contains(id));
        self.now.last.retain(|id| !ids.contains(id));
        Ok(words)
    }

    pub(super) fn repeat(&mut self, which: &Which) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        let bounds = self.bounds_of(&ids);
        let gap = BESIDE_A_COPY * self.now.sheet.scale;
        let place =
            self.room(&[])
                .beside(&bounds, (bounds.width, bounds.height), None, BESIDE_A_COPY);
        let (right, down) = (place.x - bounds.x, place.y - bounds.y);
        let (right, down) = if right.abs().max(down.abs()) < gap / 2.0 {
            // No room beside it, so a part of the old one can be seen behind the copy, if there is room for that.
            let ways = [(gap, gap), (-gap, gap), (gap, -gap), (-gap, -gap)];
            let ways = ways.map(|(right, down)| self.limited_shift(&bounds, right, down));
            let far = |(right, down): &(f32, f32)| right.abs() + down.abs();
            let best = ways
                .into_iter()
                .reduce(|one, other| if far(&other) > far(&one) { other } else { one });
            best.unwrap_or_default()
        } else {
            self.limited_shift(&bounds, right, down)
        };
        let mut groups = HashMap::new();
        let mut new = Vec::new();
        for id in &ids {
            let Some(mark) = self.mark(*id).cloned() else {
                continue;
            };
            let mut copy = self.ruler().shifted(&mark, right, down);
            copy.id = self.new_id();
            copy.fixed = false;
            copy.group = mark
                .group
                .map(|group| *groups.entry(group).or_insert_with(|| self.new_group()));
            if let Kind::Step(_) = copy.kind {
                copy.style.number = self.now.next_step;
                self.now.next_step = copy.style.number.saturating_add(1);
            }
            new.push(copy.id);
            self.now.sheet.marks.push(Arc::new(copy));
        }
        let words = self.said(&new, "repeated");
        self.choose_new(new);
        Ok(words)
    }

    pub(super) fn layer(&mut self, which: &Which, layer: Layer) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        let marks = &mut self.now.sheet.marks;
        let before: Vec<MarkId> = marks.iter().map(|mark| mark.id).collect();
        let is_meant = |mark: &Arc<Mark>| ids.contains(&mark.id);
        match layer {
            Layer::Front => marks.sort_by_key(|mark| is_meant(mark)),
            Layer::Back => marks.sort_by_key(|mark| !is_meant(mark)),
            Layer::Forward => {
                for at in (1..marks.len()).rev() {
                    if is_meant(&marks[at - 1]) && !is_meant(&marks[at]) {
                        marks.swap(at - 1, at);
                    }
                }
            }
            Layer::Backward => {
                for at in 1..marks.len() {
                    if is_meant(&marks[at]) && !is_meant(&marks[at - 1]) {
                        marks.swap(at - 1, at);
                    }
                }
            }
        }
        let is_same = marks.iter().map(|mark| mark.id).eq(before);
        self.now.last.clone_from(&ids);
        let (front, place) = match layer {
            Layer::Front | Layer::Forward => (true, "further in front"),
            Layer::Back | Layer::Backward => (false, "further behind"),
        };
        if is_same {
            let end = if front { "in front of" } else { "behind" };
            return Err(Stop::Not(format!("It is {end} all others already.")));
        }
        Ok(self.said(&ids, place))
    }

    pub(super) fn line_up(&mut self, which: &Which, how: LineUp) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        let blocks = self.blocks(&ids);
        let areas: Vec<Area> = blocks.iter().map(|block| self.bounds_of(block)).collect();
        let shifts = if let LineUp::GapsAcross | LineUp::GapsDown = how {
            if blocks.len() < 3 {
                let words = "For the same gaps I need at least three marks.";
                return Err(Stop::Not(words.into()));
            }
            same_gaps(&areas, how == LineUp::GapsAcross)
        } else {
            // A single one lines up with the picture.
            let whole = match areas.len() {
                1 => self.picture(),
                _ => around_all(&areas),
            };
            areas
                .iter()
                .map(|area| to_line(area, &whole, how))
                .collect()
        };
        for ((block, area), (right, down)) in blocks.iter().zip(&areas).zip(shifts) {
            // A wide one between two small ones could reach beyond both.
            let (right, down) = self.limited_shift(area, right, down);
            self.shift(block, right, down);
        }
        self.now.last.clone_from(&ids);
        Ok(self.said(&ids, "lined up"))
    }

    /// Each group as one, and each other mark by itself.
    fn blocks(&self, ids: &[MarkId]) -> Vec<Vec<MarkId>> {
        let mut blocks: Vec<(Option<u32>, Vec<MarkId>)> = Vec::new();
        for id in ids {
            let group = self.mark(*id).and_then(|mark| mark.group);
            let same = blocks
                .iter_mut()
                .find(|(it, _)| group.is_some() && *it == group);
            match same {
                Some((_, block)) => block.push(*id),
                None => blocks.push((group, vec![*id])),
            }
        }
        blocks.into_iter().map(|(_, block)| block).collect()
    }

    pub(super) fn group(&mut self, which: &Which, together: bool) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        if together && ids.len() < 2 {
            let words = "For a group I need at least two marks. Say their numbers.";
            return Err(Stop::Not(words.into()));
        }
        let group = together.then(|| self.new_group());
        for id in &ids {
            self.change(*id, |mark| Mark {
                group,
                ..mark.clone()
            });
        }
        self.now.last.clone_from(&ids);
        Ok(self.said(&ids, if together { "one group" } else { "apart" }))
    }

    pub(super) fn fix(&mut self, which: &Which, fixed: bool) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        for id in &ids {
            self.change(*id, |mark| Mark {
                fixed,
                ..mark.clone()
            });
        }
        self.now.last.clone_from(&ids);
        let done = if fixed {
            "fixed to the picture"
        } else {
            "free again"
        };
        Ok(self.said(&ids, done))
    }

    pub(super) fn choose(&mut self, which: &Which) -> Result<String, Stop> {
        let ids = self.with_groups(&self.which(which)?);
        let words = self.said(&ids, "chosen");
        self.now.part = None;
        self.now.last.clone_from(&ids);
        self.now.chosen = ids;
        Ok(words)
    }
}

fn to_line(area: &Area, whole: &Area, how: LineUp) -> (f32, f32) {
    let (center, middle) = (area.center(), whole.center());
    match how {
        LineUp::Left => (whole.x - area.x, 0.0),
        LineUp::Center => (middle.x - center.x, 0.0),
        LineUp::Right => (whole.right() - area.right(), 0.0),
        LineUp::Top => (0.0, whole.y - area.y),
        LineUp::Middle => (0.0, middle.y - center.y),
        LineUp::Bottom => (0.0, whole.bottom() - area.bottom()),
        LineUp::GapsAcross | LineUp::GapsDown => (0.0, 0.0),
    }
}

/// The first and the last one stay where they are.
fn same_gaps(areas: &[Area], across: bool) -> Vec<(f32, f32)> {
    let side = |area: &Area| {
        if across {
            (area.x, area.width)
        } else {
            (area.y, area.height)
        }
    };
    let mut order: Vec<usize> = (0..areas.len()).collect();
    let middle = |at: &usize| {
        let (from, size) = side(&areas[*at]);
        from + size / 2.0
    };
    order.sort_by(|one, other| middle(one).total_cmp(&middle(other)));
    let sides: Vec<(f32, f32)> = order.iter().map(|at| side(&areas[*at])).collect();
    let (Some(first), Some(last)) = (sides.first(), sides.last()) else {
        return Vec::new();
    };
    let taken: f32 = sides.iter().map(|(_, size)| size).sum();
    let gap = (last.0 + last.1 - first.0 - taken) / (sides.len().max(2) - 1) as f32;
    let mut shifts = vec![(0.0, 0.0); areas.len()];
    let mut next = first.0;
    for (at, (from, size)) in order.into_iter().zip(sides) {
        let by = next - from;
        shifts[at] = if across { (by, 0.0) } else { (0.0, by) };
        next += size + gap;
    }
    shifts
}
