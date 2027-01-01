//! Chooses a part of the picture itself, and changes its pixels: takes it out, fills it, erases it or makes a mark of it.

use super::look;
use super::part::{Part, only_in, outline};
use super::shape::{box_of, square};
use super::target::Target;
use super::{Editor, Stop};
use crate::draw::as_it_may_be_seen;
use crate::mark::{Kind, Mark, Style};
use crate::pixels;
use crate::sheet::Thing;
use openctrl_core::editor::{Area, At, Behind, Color, Form, Point, Setting, Tool};
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::{Mask, Pixmap};

impl Editor {
    pub(super) fn choose_part(&mut self, part: Part) -> String {
        self.now.chosen.clear();
        self.now.part = Some(part);
        "Part is chosen".into()
    }

    pub(super) fn area_part(&mut self, form: Form, at: &At) -> Result<String, Stop> {
        let targets = self.targets(at, Tool::Area)?;
        if let [Target::Stroke(points)] = &targets[..] {
            return self.corners(points);
        }
        let area = self.area_at(at, Tool::Area)?;
        if area.width < 1.0 || area.height < 1.0 {
            return Err(Stop::Not("This part is too small to choose.".into()));
        }
        Ok(self.choose_part(Part::of(form, area)))
    }

    pub(super) fn corners(&mut self, points: &[Point]) -> Result<String, Stop> {
        let room = self.empty_room();
        let finite = points
            .iter()
            .filter(|it| it.x.is_finite() && it.y.is_finite());
        let points: Vec<Point> = finite.map(|point| room.nearest_in(*point)).collect();
        let area = box_of(&points);
        if points.len() < 3 || area.width < 1.0 || area.height < 1.0 {
            return Err(Stop::Not("A part needs at least three corners.".into()));
        }
        Ok(self.choose_part(Part::along(points)))
    }

    /// `more` adds it to what is chosen already.
    pub(super) fn same_color(
        &mut self,
        which: &Result<Color, At>,
        settings: &[Setting],
        more: bool,
    ) -> Result<String, Stop> {
        let mut style = self.style_of(Tool::SameColor).clone();
        look::apply(&mut style, Tool::SameColor, settings);
        let ground = self.safe_ground();
        let (color, from) = match which {
            Ok(color) => (*color, None),
            Err(at) => {
                let point = self.area_at(at, Tool::SameColor)?.center();
                (self.color_in(&ground, point)?, Some(point))
            }
        };
        let from = from.filter(|_| !style.everywhere);
        let mask = pixels::same_color(&ground, color, from, style.alike);
        let part = mask.and_then(Part::of_pixels);
        let Some(part) = part else {
            return Err(Stop::Not("I see nothing in this color here.".into()));
        };
        let both = self.now.part.as_ref().filter(|_| more).and_then(|old| {
            let (width, height) = (ground.width(), ground.height());
            old.with(&part, width, height)
        });
        Ok(self.choose_part(both.unwrap_or(part)))
    }

    fn color_in(&self, ground: &Pixmap, point: Point) -> Result<Color, Stop> {
        // The right edge belongs to the last pixel.
        let last = |place: f32, size: u32| place.min(size as f32 - 1.0);
        let point = Point {
            x: last(point.x, ground.width()),
            y: last(point.y, ground.height()),
        };
        pixels::color_at(ground, point)
            .ok_or_else(|| Stop::Not("There is no color at this place.".into()))
    }

    /// The color of the picture itself there, also below a mark. Only what a mark hides stays hidden.
    pub fn color_at(&self, point: Point) -> Option<Color> {
        let is_in = self.picture().has(point);
        is_in.then(|| self.color_in(&self.safe_ground(), point).ok())?
    }

    /// What can be named, without what a mark hides. This is for whoever reads the words of the picture or passes them on.
    pub fn readable(&self) -> Vec<Thing> {
        let sheet = &self.now.sheet;
        let hidden: Vec<Area> = sheet.marks.iter().flat_map(|mark| hides(mark)).collect();
        // The lines of a text lie close together, so a hair of a neighbor does not count.
        let is_hidden = |thing: &Thing| {
            let shared = hidden
                .iter()
                .filter_map(|area| area.shared_with(&thing.area));
            shared
                .into_iter()
                .any(|it| it.width >= 1.0 && it.height > 0.25 * thing.area.height)
        };
        let things = sheet.things.iter().filter(|thing| !is_hidden(thing));
        things.cloned().collect()
    }

    /// The picture with everything covered that is hidden. Or else a color, a part that is moved away or what flows into a hole
    /// would show what lies below.
    fn safe_ground(&self) -> Arc<Pixmap> {
        as_it_may_be_seen(&self.now.sheet, &self.letters)
    }

    /// The chosen part as a mask.
    fn part_mask(&self) -> Result<Arc<Mask>, Stop> {
        let Some(part) = &self.now.part else {
            let words = "Choose a part of the picture first, with the tool Area or by its name.";
            return Err(Stop::Not(words.into()));
        };
        let ground = &self.now.sheet.ground;
        part.mask(ground.width(), ground.height())
            .ok_or_else(|| Stop::Not("This part is too small.".into()))
    }

    pub(super) fn take_out(&mut self, behind: Behind) -> Result<String, Stop> {
        let mask = self.part_mask()?;
        self.take_out_of_ground(&mask, behind);
        self.now.part = None;
        Ok("Part is taken out".into())
    }

    /// What flows into the hole comes from what one may see, and all around it stays as it is.
    fn take_out_of_ground(&mut self, mask: &Mask, behind: Behind) {
        let new = pixels::taken_out(&self.safe_ground(), mask, behind);
        let mut ground = self.now.sheet.ground.clone();
        let pixels = Arc::make_mut(&mut ground).pixels_mut().iter_mut();
        let changed = pixels.zip(new.pixels()).zip(mask.data());
        changed
            .filter(|(_, share)| **share > 0)
            .for_each(|((pixel, new), _)| *pixel = *new);
        self.now.sheet.ground = ground;
    }

    pub(super) fn lift(&mut self, behind: Behind) -> Result<String, Stop> {
        let mask = self.part_mask()?;
        let Some((piece, area)) = pixels::lifted(&self.safe_ground(), &mask) else {
            return Err(Stop::Not("There is nothing in this part.".into()));
        };
        self.take_out_of_ground(&mask, behind);
        let kind = Kind::Piece {
            pixels: Arc::new(piece),
            area,
        };
        let id = self.add(kind, self.style_of(Tool::Area).clone());
        self.choose_new(vec![id]);
        Ok("Part can be moved now".into())
    }

    pub(super) fn fill(
        &mut self,
        color: Color,
        at: &At,
        settings: &[Setting],
    ) -> Result<String, Stop> {
        let mut style = self.style_of(Tool::Fill).clone();
        look::apply(&mut style, Tool::Fill, settings);
        if *at == At::Free {
            let mask = self.part_mask()?;
            self.fill_with(&mask, color, &style);
            return Ok("Filled".into());
        }
        let mut is_filled = false;
        for target in self.targets(at, Tool::Fill)? {
            if let Some(mask) = self.to_fill(&target, &style)? {
                is_filled = true;
                self.fill_with(&mask, color, &style);
            }
        }
        if !is_filled {
            return Err(Stop::Not("I see nothing to fill at this place.".into()));
        }
        Ok("Filled".into())
    }

    fn fill_with(&mut self, mask: &Mask, color: Color, style: &Style) {
        let ground = pixels::filled(&self.now.sheet.ground, mask, color, style.see_through);
        self.now.sheet.ground = Arc::new(ground);
    }

    /// From a place everything with its color, on a button the color that most of it has, and an area as a whole.
    fn to_fill(&self, target: &Target, style: &Style) -> Result<Option<Mask>, Stop> {
        let ground = &*self.safe_ground();
        let picture = self.picture();
        let mask = match target {
            Target::Point(point) => {
                let from = (!style.everywhere).then_some(*point);
                pixels::same_color(ground, self.color_in(ground, *point)?, from, style.alike)
            }
            Target::On(found) => {
                let Some(color) = most_of(ground, &found.area) else {
                    return Ok(None);
                };
                let all = pixels::same_color(ground, color, None, style.alike);
                all.map(|all| {
                    if style.everywhere {
                        all
                    } else {
                        only_in(all, &found.area)
                    }
                })
            }
            other => {
                let Some(area) = other.area(&picture) else {
                    return Ok(None);
                };
                let mask = Part::of(Form::Box, area).mask(ground.width(), ground.height());
                mask.map(|mask| Mask::clone(&mask))
            }
        };
        Ok(mask.filter(|mask| mask.data().iter().any(|pixel| *pixel > 0)))
    }

    /// A stroke as with an eraser. Something with a name or an area goes as a whole.
    pub(super) fn erase(&mut self, at: &At, settings: &[Setting]) -> Result<String, Stop> {
        let mut style = self.style_of(Tool::Eraser).clone();
        look::apply(&mut style, Tool::Eraser, settings);
        if *at == At::Free {
            return self.take_out(style.behind);
        }
        let scale = self.now.sheet.scale;
        for target in self.targets(at, Tool::Eraser)? {
            let ground = &self.now.sheet.ground;
            let stroke = match &target {
                Target::Stroke(points) => Some(points.clone()),
                Target::Point(point) => Some(vec![*point]),
                _ => None,
            };
            let new = if let Some(stroke) = stroke {
                let width = style.width * scale;
                let soft = style.soft_edge / 100.0;
                pixels::erased(ground, &stroke, width, soft, style.see_through)
            } else {
                let mut outlines = Vec::new();
                match &target {
                    Target::On(found) => {
                        let around = found.cover().iter().map(|area| area.grown(2.0 * scale));
                        outlines.extend(around);
                    }
                    other => outlines.extend(other.area(&self.picture())),
                }
                let size = (ground.width(), ground.height());
                let masks: Vec<_> = outlines
                    .iter()
                    .map(|area| Part::along(outline(Form::Box, area)))
                    .filter_map(|part| part.mask(size.0, size.1))
                    .collect();
                if masks.is_empty() {
                    let words = "There is nothing to erase at this place.";
                    return Err(Stop::Not(words.into()));
                }
                masks
                    .iter()
                    .for_each(|mask| self.take_out_of_ground(mask, style.behind));
                continue;
            };
            self.now.sheet.ground = Arc::new(new);
        }
        Ok("Erased".into())
    }
}

/// The places that nobody may see any more because of this mark.
fn hides(mark: &Mark) -> Vec<Area> {
    match &mark.kind {
        Kind::Hide(areas) => areas.clone(),
        Kind::Simplify { words, pictures } => [&words[..], pictures].concat(),
        _ => Vec::new(),
    }
}

/// The color that most of an area has. Letters on a button are only a small part of it.
fn most_of(picture: &Pixmap, area: &Area) -> Option<Color> {
    const STEPS: u8 = 24;
    let mut counts: HashMap<Color, usize> = HashMap::new();
    for row in 0..STEPS {
        for column in 0..STEPS {
            let part = |step: u8| (f32::from(step) + 0.5) / f32::from(STEPS);
            let point = Point {
                x: area.x + part(column) * area.width,
                y: area.y + part(row) * area.height,
            };
            if let Some(color) = pixels::color_at(picture, point) {
                *counts.entry(color).or_default() += 1;
            }
        }
    }
    let center = pixels::color_at(picture, square(area.center(), 0.0).center());
    // Two that are there equally often: the one in the middle, so that the answer is always the same.
    let order = |(color, count): &(Color, usize)| {
        (*count, Some(*color) == center, (color.0, color.1, color.2))
    };
    let most = counts.into_iter().max_by_key(order);
    most.map(|(color, _)| color)
}
