//! New marks: what each tool makes of the place that somebody named.

use super::find::{around, lines};
use super::look::{self, BIGGEST_MARKER, LEAST_BIGGER, SMALLEST_LETTERS};
use super::room::{Room, along, edge};
use super::shape::{box_of, corner, middle, moved, sized, square};
use super::target::Target;
use super::{Editor, Stop};
use crate::mark::{Kind, Mark, MarkId, Style};
use crate::sheet::ThingKind;
use openctrl_core::editor::{
    Across, Area, At, BubbleForm, Crop, Form, Point, Setting, Side, Spot, Tool,
};
use std::sync::Arc;

/// All in points.
const AROUND_A_THING: f32 = 6.0;
const OVER_A_WORD: f32 = 3.0;
const BESIDE: f32 = 8.0;
const ROOM_FOR_A_TIP: f32 = 30.0;
const UNDER_A_LINE: f32 = 3.0;
const LINE_LENGTH: f32 = 160.0;
const USUAL_SHAPE: (f32, f32) = (160.0, 100.0);
const WIDEST_BUBBLE: f32 = 260.0;
const LEAST_BUBBLE: (f32, f32) = (64.0, 36.0);
const LEAST_MAGNIFIED: f32 = 48.0;
/// In letters. More would be no mark any more, and takes long to set.
const LONGEST_WORDS: usize = 5_000;
/// A text without words could not be seen, so nobody could choose it any more.
const NO_WORDS: &str = "Text";

/// Words longer than this are refused, because nothing of them may be lost silently.
pub(super) fn check_words(settings: &[Setting]) -> Result<(), Stop> {
    let is_long = |setting: &Setting| match setting {
        Setting::Words(words) => words.chars().count() > LONGEST_WORDS,
        _ => false,
    };
    if settings.iter().any(is_long) {
        return Err(Stop::Not(format!(
            "That is too long for a picture. At most {LONGEST_WORDS} letters fit into one mark."
        )));
    }
    Ok(())
}

impl Editor {
    /// The same for tools that leave no mark: with a place, they do what they are there for.
    pub(super) fn put_any(
        &mut self,
        tool: Tool,
        settings: &[Setting],
        at: &At,
    ) -> Result<String, Stop> {
        let color = settings.iter().find_map(|setting| match setting {
            Setting::Color(color) => Some(*color),
            _ => None,
        });
        match tool {
            Tool::Area => {
                let form = settings.iter().find_map(|setting| match setting {
                    Setting::Form(form) => Some(*form),
                    _ => None,
                });
                self.area_part(form.unwrap_or(self.style_of(tool).form), at)
            }
            Tool::SameColor => {
                let which = color.ok_or_else(|| at.clone());
                self.same_color(&which, settings, false)
            }
            Tool::Crop => self.crop(&Crop::To(at.clone())),
            Tool::CutOut => self.cut_out(at, Across::default(), None, 0.0),
            Tool::Fill => {
                let color = color.unwrap_or(self.style_of(tool).color);
                self.fill(color, at, settings)
            }
            Tool::Eraser => self.erase(at, settings),
            Tool::Move | Tool::MyStyles => {
                let words = format!("{} puts nothing on the picture.", tool.name());
                Err(Stop::Not(words))
            }
            _ => {
                let words = self.put(tool, settings, at)?;
                Ok(self.warned(words))
            }
        }
    }

    /// Puts one mark on every place. Nothing is put if one of them cannot be found.
    pub(super) fn put(
        &mut self,
        tool: Tool,
        settings: &[Setting],
        at: &At,
    ) -> Result<String, Stop> {
        check_words(settings)?;
        let targets = self.targets(at, tool)?;
        let mut style = self.style_of(tool).clone();
        look::apply(&mut style, tool, settings);
        let number = settings.iter().find_map(|setting| match setting {
            Setting::Number(number) => Some(*number),
            _ => None,
        });
        if let Some(number) = number.filter(|_| tool == Tool::Steps) {
            self.now.next_step = number;
        }
        let mut new = Vec::new();
        for target in &targets {
            new.push(self.put_on(tool, style.clone(), target)?);
        }
        let words = self.words_for(tool, &targets, &new);
        self.choose_new(new);
        Ok(words)
    }

    pub(super) fn choose_new(&mut self, new: Vec<MarkId>) {
        self.now.part = None;
        self.now.last.clone_from(&new);
        self.now.chosen = new;
    }

    fn words_for(&self, tool: Tool, targets: &[Target], new: &[MarkId]) -> String {
        let number = |id: &MarkId| self.mark(*id).map_or(0, |mark| mark.style.number);
        match (tool, targets, new) {
            // What is hidden is not said aloud and not written anywhere.
            (Tool::Hide, [_], _) => "Hidden".into(),
            (Tool::Hide, all, _) => format!("Hidden in {} places", all.len()),
            (Tool::Steps, [one], [id]) => {
                let name = one
                    .name()
                    .map(|name| format!(" {name}"))
                    .unwrap_or_default();
                format!("Step {}{name}", number(id))
            }
            (Tool::Steps, _, [first, .., last]) => {
                format!("Steps {} to {}", number(first), number(last))
            }
            (_, [one], _) => match one.name() {
                Some(name) => format!("{} {name}", tool.name()),
                None => tool.name().into(),
            },
            (_, all, _) => format!("{} in {} places", tool.name(), all.len()),
        }
    }

    /// The mark is the front one from now on.
    pub(super) fn put_on(
        &mut self,
        tool: Tool,
        mut style: Style,
        target: &Target,
    ) -> Result<MarkId, Stop> {
        if tool == Tool::Steps {
            style.number = self.now.next_step;
            self.now.next_step = style.number.saturating_add(1);
        }
        let kind = self.kind(tool, &mut style, target, &[])?;
        Ok(self.add(kind, style))
    }

    pub(super) fn add(&mut self, kind: Kind, style: Style) -> MarkId {
        let id = self.new_id();
        self.now.sheet.marks.push(Arc::new(Mark {
            id,
            kind,
            style,
            turned: 0.0,
            group: None,
            fixed: false,
        }));
        id
    }

    /// What the tool makes at this place. `without` are marks that are not in the way, because they are about to move.
    pub(super) fn kind(
        &self,
        tool: Tool,
        style: &mut Style,
        target: &Target,
        without: &[MarkId],
    ) -> Result<Kind, Stop> {
        let room = self.room(without);
        let picture = room.picture;
        let area = || target.area(&picture);
        Ok(match tool {
            Tool::Arrow => {
                let (from, to) = arrow(&room, target);
                let bend = style.curved.then(|| bend(&room, from, to));
                Kind::Arrow { from, to, bend }
            }
            Tool::Line => {
                let (from, to) = line(&room, target);
                let bend = style.curved.then(|| bend(&room, from, to));
                Kind::Line { from, to, bend }
            }
            Tool::Pen => Kind::Pen(match target {
                Target::Stroke(points) => points.clone(),
                _ => by_hand(line(&room, target), &room),
            }),
            Tool::Marker => self.marker(style, target, &room)?,
            Tool::Shape => Kind::Shape(shape(&room, style.form, target)),
            Tool::Symbol => {
                let side = side_of(style, &room);
                Kind::Symbol(stand(&room, target, (side, side)))
            }
            Tool::Text => self.text(style, target, &room),
            Tool::Bubble => self.bubble(style, target, &room),
            Tool::Steps => {
                let side = side_of(style, &room);
                Kind::Step(step(&room, target, side))
            }
            Tool::Magnify => magnify(&room, style, target),
            Tool::Hide => Kind::Hide(hide(&room, target).ok_or_else(|| {
                let words = "Say what to hide, or draw around it.";
                Stop::Not(words.into())
            })?),
            Tool::Simplify => self.simplify(style, area().unwrap_or(picture))?,
            _ => {
                let words = format!("{} puts nothing on the picture.", tool.name());
                return Err(Stop::Not(words));
            }
        })
    }

    /// A stroke for each line of text. A stroke by hand keeps to the lines below it, if the person wants that.
    fn marker(&self, style: &mut Style, target: &Target, room: &Room) -> Result<Kind, Stop> {
        let on_lines = |areas: Vec<Area>, style: &mut Style| {
            let high = areas.iter().map(|line| line.height).fold(0.0, f32::max);
            style.width = (high / room.scale).clamp(2.0, BIGGEST_MARKER);
            let stroke = |line: &Area| {
                let y = line.center().y;
                let at = |x: f32| Point { x, y };
                vec![at(line.x), at(line.right())]
            };
            Kind::Marker(areas.iter().map(stroke).collect())
        };
        Ok(match target {
            Target::On(found) | Target::Beside(found, _) => on_lines(found.lines.clone(), style),
            Target::Stroke(points) => {
                let lines = if style.follows_text {
                    self.lines_below(points, room)
                } else {
                    Vec::new()
                };
                if lines.is_empty() {
                    Kind::Marker(vec![points.clone()])
                } else {
                    on_lines(lines, style)
                }
            }
            Target::Free => {
                let words = "Say which words to mark, or draw over them.";
                return Err(Stop::Not(words.into()));
            }
            other => {
                let area = other.area(&room.picture).unwrap_or(room.picture);
                let lines = self.text_in(&area);
                on_lines(if lines.is_empty() { vec![area] } else { lines }, style)
            }
        })
    }

    /// The parts of the lines of text that a stroke goes over.
    fn lines_below(&self, points: &[Point], room: &Room) -> Vec<Area> {
        let area = box_of(points);
        // A stroke is never quite straight, so a line counts if the stroke comes close to its middle.
        let near = |line: &Area| {
            let middle = line.center().y;
            let reach = line.height * 0.3;
            (area.y - reach..=area.bottom() + reach).contains(&middle)
        };
        let all = Area {
            x: area.x,
            width: area.width.max(room.px(4.0)),
            ..room.picture
        };
        let parts = self.text_in(&all).into_iter().filter(near);
        parts.collect()
    }

    /// Every line of text in an area, as far as it lies there. Of recognized words always the whole word.
    fn text_in(&self, area: &Area) -> Vec<Area> {
        let sheet = &self.now.sheet;
        let words = lines(&sheet.things, &self.picture());
        let words = words.iter().filter_map(|line| {
            let inside = line.iter().map(|word| word.area);
            around(inside.filter(|word| is_mostly_in(word, area)))
        });
        let words: Vec<Area> = words.collect();
        if !words.is_empty() {
            return words;
        }
        let texts = sheet.things.iter().filter(|it| it.kind == ThingKind::Text);
        texts.filter_map(|it| it.area.shared_with(area)).collect()
    }

    /// Gets smaller letters if it does not fit into the picture.
    fn text(&self, style: &mut Style, target: &Target, room: &Room) -> Kind {
        if style.words.trim().is_empty() {
            style.words = NO_WORDS.into();
        }
        let drawn = match target {
            Target::Area(area) if area.width > room.px(style.size) => Some(area.width),
            _ => None,
        };
        let (width, size) = self.fit(style, drawn, (room.picture.width, room.picture.height));
        let area = match target {
            // Nobody said where, but the arrow that was just put has nothing at its end yet.
            Target::Free => match self.end_of_last_arrow() {
                Some(end) => room.beside(&end, size, None, BESIDE),
                None => room.free(size),
            },
            Target::Area(area) => room.inside(Area {
                width: size.0,
                height: size.1,
                ..*area
            }),
            // It begins where somebody clicked.
            Target::Point(point) => room.inside(Area {
                x: point.x,
                y: point.y - size.1 / 2.0,
                width: size.0,
                height: size.1,
            }),
            _ => stand(room, target, size),
        };
        Kind::Text {
            at: corner(&area),
            width,
        }
    }

    fn end_of_last_arrow(&self) -> Option<Area> {
        let mark = self.mark(*self.now.last.last()?)?;
        match &mark.kind {
            Kind::Arrow { from, .. } => Some(square(*from, self.now.sheet.scale)),
            _ => None,
        }
    }

    /// The width at which the lines break, if they have to, and how big the words are then.
    pub(super) fn fit(
        &self,
        style: &mut Style,
        width: Option<f32>,
        most: (f32, f32),
    ) -> (Option<f32>, (f32, f32)) {
        const SMALLER: f32 = 0.85;
        let scale = self.now.sheet.scale;
        loop {
            let mut broken = width.map(|width| width.min(most.0));
            let mut size = self.letters.size(style, scale, broken);
            if broken.is_none() && size.0 > most.0 {
                broken = Some(most.0);
                size = self.letters.size(style, scale, broken);
            }
            let size = (size.0.max(broken.unwrap_or(0.0)), size.1);
            if (size.0 <= most.0 && size.1 <= most.1) || style.size <= SMALLEST_LETTERS {
                return (broken, size);
            }
            style.size = (style.size * SMALLER).max(SMALLEST_LETTERS);
        }
    }

    /// The box that a bubble needs for its words. The letters become smaller if the picture has no room for it.
    pub(super) fn bubble_size(&self, style: &mut Style) -> (f32, f32) {
        let (scale, picture) = (self.now.sheet.scale, self.picture());
        // One line with its room around it is about three times as high as its letters.
        let highest = picture.width.min(picture.height) / scale / 3.0;
        style.size = style.size.min(highest.max(SMALLEST_LETTERS));
        let stretch = stretch(style.bubble);
        loop {
            let (across, down) = bubble_room(style);
            let (across, down) = (across * scale, down * scale);
            let most = (
                (WIDEST_BUBBLE * scale).min((picture.width - 2.0 * across) / stretch),
                (picture.height - 2.0 * down) / stretch,
            );
            let size = style.size;
            let (_, words) = self.fit(style, None, (most.0.max(1.0), most.1.max(1.0)));
            // With smaller letters it needs less room around them, too.
            if style.size < size {
                continue;
            }
            let side = |words: f32, room: f32, least: f32, whole: f32| {
                (words * stretch + 2.0 * room).max(least * scale).min(whole)
            };
            return (
                side(words.0, across, LEAST_BUBBLE.0, picture.width),
                side(words.1, down, LEAST_BUBBLE.1, picture.height),
            );
        }
    }

    fn bubble(&self, style: &mut Style, target: &Target, room: &Room) -> Kind {
        let size = self.bubble_size(style);
        let with_tip_to = |of: &Area, side: Option<Side>| {
            let area = room.beside(of, size, side, ROOM_FOR_A_TIP);
            let way = (
                area.center().x - of.center().x,
                area.center().y - of.center().y,
            );
            Kind::Bubble {
                area,
                tip: room.nearest_in(edge(of, way)),
            }
        };
        match target {
            Target::On(found) => with_tip_to(&found.area, None),
            Target::Beside(found, side) => with_tip_to(&found.area, Some(*side)),
            Target::Point(point) => with_tip_to(&square(*point, 0.0), None),
            _ => {
                let area = match target {
                    Target::Area(area) if area.width >= size.0 && area.height >= size.1 => *area,
                    _ => stand(room, target, size),
                };
                let below = Point {
                    x: area.x + area.width * 0.25,
                    y: area.bottom() + room.px(ROOM_FOR_A_TIP) * 0.8,
                };
                Kind::Bubble {
                    area,
                    tip: room.nearest_in(below),
                }
            }
        }
    }

    /// A bar for everything that is a text, and a box for everything that is a picture.
    fn simplify(&self, style: &Style, area: Area) -> Result<Kind, Stop> {
        let mut words = Vec::new();
        let mut pictures = Vec::new();
        for thing in self.now.sheet.things.iter() {
            let Some(shared) = thing.area.shared_with(&area) else {
                continue;
            };
            if !is_mostly_in(&thing.area, &area) {
                continue;
            }
            match thing.kind {
                ThingKind::Word { .. } | ThingKind::Text => words.push(shared),
                ThingKind::Image if style.pictures_too => pictures.push(shared),
                _ => {}
            }
        }
        // A button whose words nobody read has a bar where they are.
        let named = self.now.sheet.things.iter().filter(|thing| {
            thing.kind == ThingKind::Control
                && !thing.name.trim().is_empty()
                && is_mostly_in(&thing.area, &area)
                && !words.iter().any(|word| thing.area.has(word.center()))
        });
        let bars: Vec<Area> = named.map(|thing| bar_in(&thing.area)).collect();
        words.extend(bars.iter().filter_map(|bar| bar.shared_with(&area)));
        if words.is_empty() && pictures.is_empty() {
            let words = "I do not know of any words or pictures there.";
            return Err(Stop::Not(words.into()));
        }
        Ok(Kind::Simplify { words, pictures })
    }

    /// Only the size of the picture, for places that somebody has shown already.
    pub(super) fn empty_room(&self) -> Room {
        Room {
            picture: self.picture(),
            scale: self.now.sheet.scale,
            marks: Vec::new(),
            things: Vec::new(),
        }
    }

    /// Everything that is in the picture, for finding a place.
    pub(super) fn room(&self, without: &[MarkId]) -> Room {
        let (sheet, picture) = (&self.now.sheet, self.picture());
        let ruler = self.ruler();
        let others = sheet
            .marks
            .iter()
            .filter(|mark| !without.contains(&mark.id));
        let things = sheet.things.iter().filter_map(|thing| {
            let area = thing.area.shared_with(&picture)?;
            // A window or a list is no obstacle, because everything lies in it.
            let is_small = area.width * area.height < 0.3 * picture.width * picture.height;
            is_small.then_some(area)
        });
        Room {
            picture,
            scale: sheet.scale,
            marks: others.flat_map(|mark| taken_by(mark, &ruler)).collect(),
            things: things.collect(),
        }
    }
}

/// Of a sign or a circle, in pixels. The size becomes smaller if the picture is.
pub(super) fn side_of(style: &mut Style, room: &Room) -> f32 {
    let most = room.picture.width.min(room.picture.height);
    style.size = style.size.min(most / room.scale);
    style.size * room.scale
}

/// Between the words of a bubble and its edge, in points: to the left and right, and above and below.
pub fn bubble_room(style: &Style) -> (f32, f32) {
    (style.size * 0.7 + 2.0, style.size * 0.45 + 2.0)
}

/// How much larger than its words a bubble is, because its corners are cut off.
pub fn stretch(form: BubbleForm) -> f32 {
    match form {
        BubbleForm::Oval | BubbleForm::Thought | BubbleForm::Cloud => 1.4,
        BubbleForm::Shout => 1.55,
        _ => 1.0,
    }
}

fn is_mostly_in(area: &Area, whole: &Area) -> bool {
    let shared = area.shared_with(whole);
    let size = |it: &Area| it.width * it.height;
    shared.is_some_and(|shared| size(&shared) >= 0.4 * size(area))
}

fn bar_in(control: &Area) -> Area {
    sized(
        control.center(),
        (control.width * 0.6, control.height * 0.45),
    )
}

/// What of a mark nothing else should cover. Through an empty box one still sees everything.
fn taken_by(mark: &Mark, ruler: &super::shape::Ruler) -> Vec<Area> {
    let width = mark.style.width * ruler.scale;
    match &mark.kind {
        Kind::Arrow { from, to, bend } | Kind::Line { from, to, bend } => {
            along(*from, *to, *bend, width * 2.0)
        }
        Kind::Pen(points) => points.iter().map(|point| square(*point, width)).collect(),
        Kind::Shape(area) if mark.style.inside.is_none() => {
            let edge = (mark.style.edge_width * ruler.scale).max(1.0);
            let side = |x: f32, y: f32, width: f32, height: f32| Area {
                x,
                y,
                width,
                height,
            };
            vec![
                side(area.x, area.y, area.width, edge),
                side(area.x, area.bottom() - edge, area.width, edge),
                side(area.x, area.y, edge, area.height),
                side(area.right() - edge, area.y, edge, area.height),
            ]
        }
        Kind::Hide(areas) => areas.clone(),
        _ => vec![ruler.bounds(mark)],
    }
}

/// From one thing to another, along the line between their centers.
fn from_edge_to_edge(one: &Area, other: &Area) -> (Point, Point) {
    let (from, to) = (one.center(), other.center());
    let way = (to.x - from.x, to.y - from.y);
    (edge(one, way), edge(other, (-way.0, -way.1)))
}

fn ends(room: &Room, target: &Target) -> Option<(Point, Point)> {
    match target {
        Target::Stroke(points) => Some((*points.first()?, *points.last()?)),
        Target::Between(one, other, _) => {
            let (one, other) = (one.area(&room.picture)?, other.area(&room.picture)?);
            Some(from_edge_to_edge(&one, &other))
        }
        _ => None,
    }
}

fn arrow(room: &Room, target: &Target) -> (Point, Point) {
    if let Some(ends) = ends(room, target) {
        return ends;
    }
    match target {
        Target::Beside(found, side) => room.arrow(&found.area, Some(*side)),
        Target::Spot(spot) => {
            let end = super::room::ninth(*spot, &room.picture).center();
            room.arrow(&square(end, 0.0), None)
        }
        _ => {
            let middle = square(room.picture.center(), 0.0);
            room.arrow(&target.area(&room.picture).unwrap_or(middle), None)
        }
    }
}

/// Along one side of something, and below it if nobody said which.
fn line(room: &Room, target: &Target) -> (Point, Point) {
    if let Some(ends) = ends(room, target) {
        return ends;
    }
    let gap = room.px(UNDER_A_LINE);
    let along = |area: &Area, side: Side| {
        let (left, right) = (area.x, area.right());
        let (top, bottom) = (area.y, area.bottom());
        let (from, to) = match side {
            Side::Above => ((left, top - gap), (right, top - gap)),
            Side::Below => ((left, bottom + gap), (right, bottom + gap)),
            Side::Left => ((left - gap, top), (left - gap, bottom)),
            Side::Right => ((right + gap, top), (right + gap, bottom)),
        };
        let inside = |(x, y): (f32, f32)| room.nearest_in(Point { x, y });
        (inside(from), inside(to))
    };
    match target {
        Target::On(found) => along(&found.area, Side::Below),
        Target::Beside(found, side) => along(&found.area, *side),
        Target::Area(area) if area.width > 0.0 => along(area, Side::Below),
        _ => {
            let length = room.px(LINE_LENGTH).min(room.picture.width * 0.8);
            let center = match target {
                Target::Spot(spot) => room.at_spot(*spot, (length, gap)).center(),
                _ => target
                    .area(&room.picture)
                    .map_or(room.picture.center(), |area| area.center()),
            };
            let area = room.inside(sized(center, (length, 0.0)));
            let (y, left) = (area.y, area.x);
            (Point { x: left, y }, Point { x: area.right(), y })
        }
    }
}

/// Where a curve is pulled to: to the side, by a part of its length.
pub(super) fn bend(room: &Room, from: Point, to: Point) -> Point {
    const PART: f32 = 0.22;
    let (x, y) = (to.x - from.x, to.y - from.y);
    let center = middle(from, to);
    let (one, other) = (
        moved(center, y * PART, -x * PART),
        moved(center, -y * PART, x * PART),
    );
    let best = if room.picture.has(one) || !room.picture.has(other) {
        one
    } else {
        other
    };
    room.bend(from, to, best)
}

/// A line that is not quite straight, as a hand draws it.
fn by_hand((from, to): (Point, Point), room: &Room) -> Vec<Point> {
    const STEPS: u8 = 16;
    let high = room.px(1.5);
    let point = |step: u8| {
        let part = f32::from(step) / f32::from(STEPS);
        let wave = (part * 9.0).sin() * high;
        let on_line = moved(from, part * (to.x - from.x), part * (to.y - from.y));
        room.nearest_in(moved(on_line, 0.0, wave))
    };
    (0..=STEPS).map(point).collect()
}

/// How much larger a shape has to be so that a box fits into it.
fn around_a_box(form: Form) -> f32 {
    match form {
        Form::Box | Form::RoundedBox => 1.0,
        Form::Circle => std::f32::consts::SQRT_2,
        Form::Hexagon => 1.4,
        Form::Triangle | Form::Diamond | Form::Drop => 2.0,
        Form::Star => 2.6,
    }
}

/// Around something, with a little room. Where the picture ends, it ends, too.
fn shape(room: &Room, form: Form, target: &Target) -> Area {
    let most = (room.picture.width * 0.5, room.picture.height * 0.5);
    let usual = (
        room.px(USUAL_SHAPE.0).min(most.0),
        room.px(USUAL_SHAPE.1).min(most.1),
    );
    let around = |area: &Area| {
        let by = around_a_box(form);
        let larger = sized(area.center(), (area.width * by, area.height * by));
        let larger = larger.grown(room.px(AROUND_A_THING));
        larger.shared_with(&room.picture).unwrap_or(*area)
    };
    match target {
        Target::On(found) => around(&found.area),
        Target::Between(_, _, true) => match target.area(&room.picture) {
            Some(area) => around(&area),
            None => room.free(usual),
        },
        Target::Area(area) if area.width > 0.0 => *area,
        Target::Stroke(points) => box_of(points),
        _ => stand(room, target, usual),
    }
}

/// Something with a size of its own: beside what it is about, or in the middle of the place.
fn stand(room: &Room, target: &Target, size: (f32, f32)) -> Area {
    match target {
        Target::On(found) => room.beside(&found.area, size, None, BESIDE),
        Target::Beside(found, side) => room.beside(&found.area, size, Some(*side), BESIDE),
        Target::Spot(spot) => room.at_spot(*spot, size),
        Target::Free => room.free(size),
        other => match other.area(&room.picture) {
            Some(area) => room.inside(sized(area.center(), size)),
            None => room.at_spot(Spot::Middle, size),
        },
    }
}

fn step(room: &Room, target: &Target, size: f32) -> Point {
    match target {
        Target::On(found) => room.at_corner(&found.area, size),
        Target::Area(area) if area.width > 0.0 => room.at_corner(area, size),
        _ => stand(room, target, (size, size)).center(),
    }
}

/// Shows something bigger beside it. If the picture has no room for that, it shows it less big.
fn magnify(room: &Room, style: &mut Style, target: &Target) -> Kind {
    const PART: f32 = 0.9;
    let least = room.px(LEAST_MAGNIFIED);
    let area = target.area(&room.picture);
    let area = area.unwrap_or_else(|| square(room.picture.center(), least));
    let area = match target {
        Target::On(found) => found.area.grown(room.px(AROUND_A_THING)),
        _ => area,
    };
    let size = (area.width.max(least), area.height.max(least));
    let most = (room.picture.width * PART, room.picture.height * PART);
    let size = (
        size.0.min(most.0 / LEAST_BIGGER),
        size.1.min(most.1 / LEAST_BIGGER),
    );
    let from = room.inside(sized(area.center(), size));
    let bigger = (most.0 / from.width).min(most.1 / from.height);
    style.bigger = style.bigger.min(bigger).max(LEAST_BIGGER);
    let size = (from.width * style.bigger, from.height * style.bigger);
    let side = match target {
        Target::Beside(_, side) => Some(*side),
        _ => None,
    };
    let at = room.beside(&from, size, side, BESIDE);
    Kind::Magnify { from, at }
}

/// Everything of it, and a little more around, because letters can reach over their line.
fn hide(room: &Room, target: &Target) -> Option<Vec<Area>> {
    let over = |area: &Area| {
        let more = area.grown(room.px(OVER_A_WORD));
        more.shared_with(&room.picture).unwrap_or(*area)
    };
    Some(match target {
        Target::On(found) => found.cover().iter().map(over).collect(),
        Target::Area(area) if area.width > 0.0 => vec![*area],
        Target::Stroke(points) => vec![over(&box_of(points))],
        Target::Free | Target::Point(_) | Target::Area(_) => return None,
        other => vec![other.area(&room.picture)?],
    })
}
