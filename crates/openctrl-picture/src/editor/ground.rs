//! Changes the size and the form of the picture itself. Everything on it and in it keeps its place, and what lies wholly outside
//! afterwards is gone.

use super::covering::has_something_in_it;
use super::look;
use super::shape::{Ruler, box_of, corners, full_turns_off, moved, sized, turned};
use super::stays_hidden::covered_again;
use super::{Editor, Neighbor, Stop};
use crate::draw::Painter;
use crate::mark::{Kind, Mark};
use crate::pixels;
use crate::sheet::{Thing, Whole, only};
use openctrl_core::editor::{Across, Area, At, Color, Crop, EdgeForm, Point, Ratio, Tool, Turn};
use std::sync::Arc;
use tiny_skia::Pixmap;

/// Of one side, in pixels. No display and hardly any page is larger.
const LONGEST_SIDE: f32 = 30_000.0;
/// A picture of this size takes 400 MB of the memory.
const MOST_PIXELS: f32 = 100_000_000.0;
/// Around the picture if somebody only wants more room, in points.
const MORE_ROOM: f32 = 40.0;
const WIDEST_GAP: f32 = 200.0;

impl Editor {
    pub(super) fn crop(&mut self, crop: &Crop) -> Result<String, Stop> {
        let picture = self.picture();
        let middle = || {
            let part = self.now.part.as_ref().map(|part| part.bounds());
            part.unwrap_or(picture).center()
        };
        let area = match crop {
            Crop::To(at) => self.area_at(at, Tool::Crop)?,
            Crop::Off(at) => largest_rest(&picture, &self.area_at(at, Tool::Crop)?)?,
            Crop::Ratio(ratio) => of_ratio(&picture, *ratio, middle())?,
            Crop::Size(width, height) => around(&picture, middle(), *width as f32, *height as f32),
        };
        self.crop_to(&area)
    }

    fn crop_to(&mut self, area: &Area) -> Result<String, Stop> {
        let picture = self.picture();
        let (left, top) = (area.x.floor().max(0.0), area.y.floor().max(0.0));
        let whole = Area {
            x: left,
            y: top,
            width: area.right().ceil().min(picture.width) - left,
            height: area.bottom().ceil().min(picture.height) - top,
        };
        if whole.width < 1.0 || whole.height < 1.0 {
            return Err(Stop::Not("Nothing of the picture would be left.".into()));
        }
        if whole == picture {
            return Err(Stop::Not("That is the whole picture already.".into()));
        }
        let ground = pixels::crop(&self.now.sheet.ground, whole).ok_or_else(no_room)?;
        let map = |point: Point| moved(point, -left, -top);
        let new = |ruler: &Ruler, mark: &Mark| Some(ruler.mapped(mark, &map));
        let size = (whole.width, whole.height);
        self.remake(ground, size, &map, &new, |_| false);
        Ok("Cropped".into())
    }

    /// Cuts off the edges with nothing on them. A mark there counts as something.
    pub(super) fn trim(&mut self) -> Result<String, Stop> {
        let full = pixels::without_empty_edges(&self.now.sheet.ground);
        let (ruler, picture) = (self.ruler(), self.picture());
        let marks = self.now.sheet.marks.iter().map(|mark| ruler.bounds(mark));
        let all = marks.fold(full, |all, mark| all.with(&mark));
        let all = all.shared_with(&picture).unwrap_or(picture);
        if all == picture {
            return Err(Stop::Not("The picture has no empty edges.".into()));
        }
        self.crop_to(&all)?;
        Ok("Empty edges are cut off".into())
    }

    pub(super) fn cut_out(
        &mut self,
        at: &At,
        across: Across,
        edge: Option<EdgeForm>,
        gap: f32,
    ) -> Result<String, Stop> {
        let area = self.area_at(at, Tool::CutOut)?;
        let picture = self.picture();
        let down = across == Across::LeftToRight;
        let (from, to, size) = if down {
            (area.y, area.bottom(), picture.height)
        } else {
            (area.x, area.right(), picture.width)
        };
        // A mark can hang over the edge, and there is nothing to cut out beside the picture.
        let (from, to) = (from.round().max(0.0), to.round().min(size));
        if to - from < 1.0 {
            return Err(Stop::Not("This strip is too narrow to cut out.".into()));
        }
        if to - from >= size {
            return Err(Stop::Not("Nothing of the picture would be left.".into()));
        }
        // At the edge of the picture there is no second side, so there is no gap either.
        let has_two_sides = from >= 1.0 && to <= size - 1.0;
        let gap = if has_two_sides && gap.is_finite() {
            gap
        } else {
            0.0
        };
        let gap = (gap.clamp(0.0, WIDEST_GAP) * self.now.sheet.scale).round();
        let ground = &self.now.sheet.ground;
        let ground = pixels::cut_out(ground, (from, to), across, edge, gap).ok_or_else(no_room)?;
        let along = move |place: f32| {
            if place <= from {
                place
            } else if place >= to {
                place - (to - from) + gap
            } else {
                from + gap * (place - from) / (to - from)
            }
        };
        let map = move |point: Point| {
            if down {
                Point {
                    y: along(point.y),
                    ..point
                }
            } else {
                Point {
                    x: along(point.x),
                    ..point
                }
            }
        };
        let left = size - (to - from) + gap;
        let (width, height) = if down {
            (picture.width, left)
        } else {
            (left, picture.height)
        };
        let is_cut = move |area: &Area| {
            let (begin, end) = if down {
                (area.y, area.bottom())
            } else {
                (area.x, area.right())
            };
            begin >= from && end <= to
        };
        let things = self.now.sheet.things.iter();
        let things = things.filter(|thing| !is_cut(&thing.area)).cloned();
        let things: Arc<[Thing]> = things.collect();
        self.watch_through(&things, <[_]>::to_vec);
        self.now.sheet.things = things;
        let new = |ruler: &Ruler, mark: &Mark| {
            let bounds = ruler.bounds(mark);
            match is_cut(&bounds) {
                // What it hides can lie on something that keeps its size, so it may still be needed there.
                true if !mark.hides().is_empty() => Some(Mark {
                    kind: Kind::Hide(Vec::new()),
                    ..mark.clone()
                }),
                true => None,
                false => Some(closed_up(ruler, mark, bounds.center(), &map)),
            }
        };
        self.remake(ground, (width, height), &map, &new, has_something_in_it);
        Ok("Strip is cut out".into())
    }

    pub(super) fn turn_picture(&mut self, turn: Turn) -> Result<String, Stop> {
        let old = self.picture();
        // A million turns are hard to count exactly, and then the covers would not lie where the picture does.
        let turn = match turn {
            Turn::Degrees(degrees) if degrees.is_finite() => Turn::Degrees(full_turns_off(degrees)),
            turn => turn,
        };
        let degrees = match turn {
            Turn::Right => 90.0,
            Turn::Left => -90.0,
            Turn::Degrees(degrees) if degrees.is_finite() => degrees,
            Turn::Degrees(_) => {
                return Err(Stop::Not("I did not hear how far to turn it.".into()));
            }
            Turn::MirrorAcross | Turn::MirrorDown => return self.mirror(turn),
        };
        if full_turns_off(degrees) == 0.0 {
            return Err(Stop::Not("That turns it once around to the same.".into()));
        }
        let ground = pixels::turned(&self.now.sheet.ground, turn).ok_or_else(no_room)?;
        let is_quarter = matches!(turn, Turn::Right | Turn::Left);
        // How much room a picture that lies askew needs, only the one who draws it knows.
        let (width, height) = if is_quarter {
            (old.height, old.width)
        } else {
            (ground.width() as f32, ground.height() as f32)
        };
        let center = old.center();
        let map = |point: Point| {
            let point = turned(point, center, degrees);
            moved(point, width / 2.0 - center.x, height / 2.0 - center.y)
        };
        let (right, down) = (width / 2.0 - center.x, height / 2.0 - center.y);
        let new = |ruler: &Ruler, mark: &Mark| {
            let mut new = match &mark.kind {
                // A box that covers all of it, because what is hidden has to stay hidden.
                Kind::Hide(areas) => {
                    let around = ruler.area(mark).center();
                    let all = areas.iter().map(|area| {
                        let corners = corners(area, 0.0);
                        box_of(&corners.map(|it| map(turned(it, around, mark.turned))))
                    });
                    Mark {
                        kind: Kind::Hide(all.collect()),
                        turned: 0.0,
                        ..mark.clone()
                    }
                }
                Kind::Magnify { .. } if is_quarter => ruler.mapped(mark, &map),
                _ => {
                    let turned = ruler.turned(mark, center, degrees);
                    ruler.shifted(&turned, right, down)
                }
            };
            match (&mut new.kind, &mark.kind) {
                (Kind::Bubble { tip, .. }, Kind::Bubble { tip: old, .. }) => *tip = map(*old),
                (Kind::Magnify { from, .. }, Kind::Magnify { from: old, .. }) if !is_quarter => {
                    let center = map(old.center());
                    *from = sized(center, (old.width, old.height));
                }
                _ => {}
            }
            Some(new)
        };
        self.remake(ground, (width, height), &map, &new, |_| false);
        Ok("Picture is turned".into())
    }

    /// Words stay as they can be read, only their place changes.
    fn mirror(&mut self, turn: Turn) -> Result<String, Stop> {
        let old = self.picture();
        let ground = pixels::turned(&self.now.sheet.ground, turn).ok_or_else(no_room)?;
        let map = mirrored(turn, (old.width, old.height));
        let new = |ruler: &Ruler, mark: &Mark| {
            let mut new = ruler.mapped(mark, &map);
            new.turned = full_turns_off(-mark.turned);
            if let Kind::Piece {
                pixels: piece,
                things,
                ..
            } = &mut new.kind
                && let Some(other) = pixels::turned(piece, turn)
            {
                let map = mirrored(turn, (other.width() as f32, other.height() as f32));
                let place = |it: &Thing| Some(box_of(&corners(&it.area, 0.0).map(&map)));
                *things = things.as_ref().map(|all| only(all, place).into());
                *piece = Arc::new(other);
            }
            Some(new)
        };
        let can_be_read =
            |mark: &Mark| matches!(mark.kind, Kind::Text { .. } | Kind::Bubble { .. });
        self.remake(ground, (old.width, old.height), &map, &new, can_be_read);
        Ok("Picture is mirrored".into())
    }

    /// As many pixels as somebody wants to have in the finished picture, with its border and background.
    pub(super) fn picture_size(
        &mut self,
        width: Option<u32>,
        height: Option<u32>,
    ) -> Result<String, Stop> {
        let layout = Painter::new(self.letters.clone()).layout(&self.now.sheet);
        let part = |new: Option<u32>, old: f32| new.map(|new| new as f32 / old.max(1.0));
        let (wide, high) = (part(width, layout.width), part(height, layout.height));
        match (wide.or(high), high.or(wide)) {
            (Some(wide), Some(high)) => self.stretch(wide, high),
            _ => Err(Stop::Not("Say a width or a height in pixels.".into())),
        }
    }

    pub(super) fn picture_percent(&mut self, percent: f32) -> Result<String, Stop> {
        if !percent.is_finite() || percent <= 0.0 {
            let words = "Say how many percent, for example: 50 percent.";
            return Err(Stop::Not(words.into()));
        }
        self.stretch(percent / 100.0, percent / 100.0)
    }

    fn stretch(&mut self, across: f32, down: f32) -> Result<String, Stop> {
        let old = self.picture();
        let (width, height) = (
            (old.width * across).round().max(1.0),
            (old.height * down).round().max(1.0),
        );
        check_size(width, height)?;
        if (width, height) == (old.width, old.height) {
            return Err(Stop::Not("The picture has this size already.".into()));
        }
        let ground = &self.now.sheet.ground;
        let ground = pixels::resized(ground, width as u32, height as u32).ok_or_else(no_room)?;
        let (across, down) = (width / old.width, height / old.height);
        let map = move |point: Point| Point {
            x: point.x * across,
            y: point.y * down,
        };
        let by = (across * down).sqrt();
        let new = |ruler: &Ruler, mark: &Mark| {
            let mut new = ruler.mapped(mark, &map);
            look::scaled(&mut new.style, mark.kind.tool(), by);
            Some(new)
        };
        scale_effects(&mut self.now.sheet.whole, by);
        self.remake(ground, (width, height), &map, &new, has_something_in_it);
        Ok(format!("Picture is {width} by {height} pixels"))
    }

    /// More room around the picture, which stays in the middle of it.
    pub(super) fn canvas(
        &mut self,
        width: Option<u32>,
        height: Option<u32>,
        color: Option<Color>,
    ) -> Result<String, Stop> {
        let old = self.picture();
        let wanted = |side: Option<u32>, old: f32| side.map_or(old, |side| side as f32);
        let (mut new_width, mut new_height) =
            (wanted(width, old.width), wanted(height, old.height));
        if new_width < old.width || new_height < old.height {
            let words = "The canvas cannot be smaller than the picture. Crop it instead.";
            return Err(Stop::Not(words.into()));
        }
        if width.is_none() && height.is_none() && color.is_none() {
            let more = (2.0 * MORE_ROOM * self.now.sheet.scale).round();
            (new_width, new_height) = (old.width + more, old.height + more);
        }
        check_size(new_width, new_height)?;
        let at = Point {
            x: ((new_width - old.width) / 2.0).floor(),
            y: ((new_height - old.height) / 2.0).floor(),
        };
        let size = (new_width as u32, new_height as u32);
        let ground = &self.now.sheet.ground;
        let ground = pixels::on_canvas(ground, size, at, color).ok_or_else(no_room)?;
        let map = move |point: Point| moved(point, at.x, at.y);
        let new = |ruler: &Ruler, mark: &Mark| Some(ruler.mapped(mark, &map));
        let size = (new_width, new_height);
        self.remake(ground, size, &map, &new, |_| false);
        Ok(format!("Canvas is {new_width} by {new_height} pixels"))
    }

    /// Another picture to the right of this one, as a mark that can be moved.
    pub(super) fn put_beside(&mut self, other: Neighbor) -> Result<String, Stop> {
        let Neighbor {
            picture,
            scale,
            things,
        } = other;
        const GAP: f32 = 24.0;
        let old = self.picture();
        let by = if scale.is_finite() && scale > 0.0 {
            self.now.sheet.scale / scale
        } else {
            1.0
        };
        let gap = (GAP * self.now.sheet.scale).round();
        let area = Area {
            x: old.width + gap,
            y: 0.0,
            width: (picture.width() as f32 * by).round().max(1.0),
            height: (picture.height() as f32 * by).round().max(1.0),
        };
        let (width, height) = (area.right(), old.height.max(area.height));
        check_size(width, height)?;
        let size = (width as u32, height as u32);
        let ground = &self.now.sheet.ground;
        let ground = pixels::on_canvas(ground, size, Point::default(), None).ok_or_else(no_room)?;
        self.now.sheet.ground = Arc::new(ground);
        let kind = Kind::Piece {
            pixels: picture,
            area,
            things,
        };
        let id = self.add(kind, self.style_of(Tool::Area).clone());
        self.choose_new(vec![id]);
        Ok("Picture is beside this one".into())
    }

    /// The new ground, and everything at its new place on it. `has_its_way` tells which marks do not change as the picture does.
    fn remake(
        &mut self,
        ground: Pixmap,
        (width, height): (f32, f32),
        map: &dyn Fn(Point) -> Point,
        new: &dyn Fn(&Ruler, &Mark) -> Option<Mark>,
        has_its_way: fn(&Mark) -> bool,
    ) {
        let picture = Area {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        let area = |area: &Area| {
            let new = box_of(&corners(area, 0.0).map(map));
            new.shared_with(&picture).map(|_| new)
        };
        let things = self.now.sheet.things.iter().filter_map(|thing| {
            let mut thing = thing.clone();
            thing.area = area(&thing.area)?;
            Some(thing)
        });
        let things: Arc<[Thing]> = things.collect();
        let letters = self.letters.clone();
        let ruler = Ruler {
            scale: self.now.sheet.scale,
            letters: &letters,
        };
        let is_seen = |mark: &Mark| {
            let is_cover = matches!(mark.kind, Kind::Hide(_) | Kind::Simplify { .. });
            if is_cover && mark.hides().is_empty() {
                return false;
            }
            // A line that lies flat has no height, but can be seen.
            let half = (mark.style.width * ruler.scale / 2.0).max(0.5);
            let bounds = ruler.bounds(mark).grown(half);
            bounds.shared_with(&picture).is_some()
        };
        let moved = |marks: &[Arc<Mark>]| {
            let all = marks.iter().filter_map(|mark| new(&ruler, mark));
            let all = all.map(Arc::new).collect();
            let mut all = covered_again(marks, all, &ruler, has_its_way);
            all.retain(|mark| is_seen(mark));
            all
        };
        let marks = moved(&self.now.sheet.marks);
        self.watch_through(&things, moved);
        let sheet = &mut self.now.sheet;
        sheet.ground = Arc::new(ground);
        sheet.things = things;
        sheet.marks = marks;
        sheet.whole.spotlight = sheet.whole.spotlight.and_then(|mut it| {
            it.area = area(&it.area)?.shared_with(&picture)?;
            Some(it)
        });
        sheet.whole.replaced = sheet.whole.replaced.and_then(|mut it| {
            if let Some(only) = it.only_in {
                it.only_in = Some(area(&only)?);
            }
            Some(it)
        });
        self.keep_what_is_there();
        self.now.part = None;
    }
}

/// Where a place is once a picture of this size is mirrored.
fn mirrored(turn: Turn, (width, height): (f32, f32)) -> impl Fn(Point) -> Point + Copy {
    move |point| match turn {
        Turn::MirrorDown => Point {
            y: height - point.y,
            ..point
        },
        _ => Point {
            x: width - point.x,
            ..point
        },
    }
}

/// What has a size of its own keeps it, and only changes its place. Everything else becomes shorter.
fn closed_up(ruler: &Ruler, mark: &Mark, center: Point, map: &dyn Fn(Point) -> Point) -> Mark {
    let to = map(center);
    let (right, down) = (to.x - center.x, to.y - center.y);
    match &mark.kind {
        Kind::Text { .. } | Kind::Symbol(_) | Kind::Step(_) | Kind::Piece { .. } => {
            ruler.shifted(mark, right, down)
        }
        Kind::Bubble { tip, .. } => {
            let mut new = ruler.shifted(mark, right, down);
            if let Kind::Bubble { tip: new, .. } = &mut new.kind {
                *new = map(*tip);
            }
            new
        }
        _ => ruler.mapped(mark, map),
    }
}

/// The largest part that stays if this is cut off on one side.
fn largest_rest(picture: &Area, off: &Area) -> Result<Area, Stop> {
    let parts = [
        Area {
            height: off.y,
            ..*picture
        },
        Area {
            y: off.bottom(),
            height: picture.height - off.bottom(),
            ..*picture
        },
        Area {
            width: off.x,
            ..*picture
        },
        Area {
            x: off.right(),
            width: picture.width - off.right(),
            ..*picture
        },
    ];
    let size = |area: &Area| area.width.max(0.0) * area.height.max(0.0);
    let best = parts
        .into_iter()
        .max_by(|one, other| size(one).total_cmp(&size(other)));
    best.filter(|area| size(area) >= 1.0)
        .ok_or_else(|| Stop::Not("Nothing of the picture would be left.".into()))
}

/// As large as it fits, around this place.
fn of_ratio(picture: &Area, ratio: Ratio, center: Point) -> Result<Area, Stop> {
    if ratio.0 == 0 || ratio.1 == 0 {
        return Err(Stop::Not("Say it like this: 4 to 3.".into()));
    }
    let ratio = ratio.0 as f32 / ratio.1 as f32;
    let width = picture.width.min(picture.height * ratio).round().max(1.0);
    let height = picture.height.min(picture.width / ratio).round().max(1.0);
    Ok(around(picture, center, width, height))
}

/// Whole pixels around a place, as much as the picture has.
fn around(picture: &Area, center: Point, width: f32, height: f32) -> Area {
    let (width, height) = (
        width.clamp(1.0, picture.width),
        height.clamp(1.0, picture.height),
    );
    let from = |center: f32, size: f32, whole: f32| (center - size / 2.0).clamp(0.0, whole - size);
    Area {
        x: from(center.x, width, picture.width).round(),
        y: from(center.y, height, picture.height).round(),
        width,
        height,
    }
}

fn check_size(width: f32, height: f32) -> Result<(), Stop> {
    if width > LONGEST_SIDE || height > LONGEST_SIDE || width * height > MOST_PIXELS {
        return Err(Stop::Not(
            "That would be too large. A picture can have 100 million pixels, and 30000 on one side."
                .into(),
        ));
    }
    Ok(())
}

fn no_room() -> Stop {
    Stop::Not("The memory has no room for that. Close other pictures and try again.".into())
}

/// A border of a picture that becomes half as big is half as wide.
fn scale_effects(whole: &mut Whole, by: f32) {
    if let Some(shadow) = &mut whole.shadow {
        shadow.soft *= by;
        shadow.distance *= by;
    }
    if let Some(border) = &mut whole.border {
        border.width *= by;
    }
    if let Some(edges) = &mut whole.edges {
        edges.size *= by;
    }
    if let Some(curl) = &mut whole.curl {
        curl.size *= by;
    }
    if let Some(watermark) = &mut whole.watermark {
        watermark.size *= by;
    }
    if let Some(background) = &mut whole.background {
        background.room *= by;
        background.corners *= by;
    }
}
