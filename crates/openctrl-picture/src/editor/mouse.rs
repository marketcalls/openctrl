//! Works the picture with the mouse: drawing, choosing, moving and pulling. Everything from pressing to letting go is one step for
//! undo, and can be seen in the picture all the time.

mod grips;
mod snap;

use super::find::{Found, at_place};
use super::part::Part;
use super::shape::{between, box_of, curve, sized, to_area};
use super::target::Target;
use super::{Done, Editor, Frame, Grip, Hit, Moment, Stop, refused};
use crate::mark::{Kind, Mark, MarkId, Style};
use openctrl_core::editor::{Across, Area, At, Crop, Form, Point, Tool};
use snap::Lines;
use std::sync::Arc;

/// How far the lines of the grid are apart, in points.
pub const GRID: f32 = 10.0;

/// How the tool Area chooses with the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AreaBy {
    /// Pulls the form of the tool over it, such as a box or a circle.
    #[default]
    Form,
    /// Every click is a corner. One on the first corner closes the line.
    Corners,
    /// Draws around it.
    Hand,
}

pub(super) enum Hand {
    Free,
    Down(Box<Drag>),
}

/// From pressing the button to letting it go.
pub(super) struct Drag {
    before: Moment,
    start: Point,
    at: Point,
    reach: f32,
    /// Further than a hand shakes during a click.
    has_moved: bool,
    what: What,
    lines: Lines,
}

enum What {
    /// The tool draws something new. Nothing until there is something to see.
    New(Option<MarkId>, Vec<Point>),
    /// A part of the picture for the tools that need one. The line can be drawn by hand.
    Part(Vec<Point>),
    Erase(Vec<Point>),
    /// Something at one place, with a click.
    Click {
        more: bool,
    },
    /// A frame that chooses what it touches, in addition to these.
    Band(Vec<MarkId>),
    Move {
        ids: Vec<MarkId>,
        bounds: Area,
        /// This one alone is chosen if nothing was moved.
        alone: Option<MarkId>,
    },
    Pull(Arc<Mark>, Grip),
    /// One of the places that wait for an answer.
    Answer(usize),
}

impl Editor {
    /// The button of the mouse went down. `reach` is how far beside something still counts, in pixels of the picture. `more`
    /// chooses this one, too.
    pub fn press(&mut self, at: Point, reach: f32, more: bool) {
        self.release();
        self.end_series();
        if !at.x.is_finite() || !at.y.is_finite() {
            return;
        }
        let reach = if reach.is_finite() {
            reach.max(0.0)
        } else {
            0.0
        };
        let number = self
            .waiting()
            .iter()
            .position(|area| to_area(area, at) <= reach);
        if number.is_none() {
            self.give_up_question();
        }
        let before = self.now.clone();
        // Drawing can begin beside the picture, and then it begins at its edge.
        let inside = self.empty_room().nearest_in(at);
        let what = match number {
            Some(place) => What::Answer(place + 1),
            None => match self.tool {
                Tool::Move | Tool::MyStyles => self.press_with_move(at, reach, more),
                Tool::Area | Tool::Crop | Tool::CutOut => What::Part(vec![inside]),
                Tool::SameColor | Tool::Fill => What::Click { more },
                Tool::Eraser => What::Erase(vec![inside]),
                _ => {
                    self.now.chosen.clear();
                    self.now.part = None;
                    What::New(None, vec![inside])
                }
            },
        };
        let lines = self.lines_for(&what);
        self.hand = Hand::Down(Box::new(Drag {
            before,
            start: at,
            at,
            reach,
            has_moved: false,
            what,
            lines,
        }));
    }

    fn press_with_move(&mut self, at: Point, reach: f32, more: bool) -> What {
        let id = match self.hit(at, reach) {
            Hit::Grip(id, grip) => match self.mark(id) {
                Some(mark) => return What::Pull(mark.clone(), grip),
                None => return What::Click { more },
            },
            Hit::Mark(id) => id,
            Hit::Nothing => {
                self.now.part = None;
                if !more {
                    self.now.chosen.clear();
                }
                return What::Band(self.now.chosen.clone());
            }
        };
        let group = self.with_groups(&[id]);
        let was_chosen = self.now.chosen.contains(&id);
        self.now.part = None;
        if more && was_chosen {
            self.now.chosen.retain(|id| !group.contains(id));
        } else if more {
            let all = [&self.now.chosen[..], &group].concat();
            self.now.chosen = self.with_groups(&all);
        } else if !was_chosen {
            self.now.chosen = group;
        }
        self.now.last.clone_from(&self.now.chosen);
        let moves = |id: &MarkId| self.mark(*id).is_some_and(|mark| !mark.fixed);
        let ids: Vec<MarkId> = self.now.chosen.iter().copied().filter(moves).collect();
        What::Move {
            bounds: self.bounds_of(&ids),
            ids,
            alone: (was_chosen && !more).then_some(id),
        }
    }

    /// What edges can snap to. Looked up once, because it does not change while something moves.
    fn lines_for(&self, what: &What) -> Lines {
        let moving: &[MarkId] = match what {
            What::Move { ids, .. } => ids,
            What::Pull(mark, _) => &[mark.id],
            What::New(..) | What::Part(_) => &[],
            _ => return Lines::default(),
        };
        if !self.snap {
            return Lines::default();
        }
        let ruler = self.ruler();
        let others = self.now.sheet.marks.iter();
        let others = others.filter(|mark| !moving.contains(&mark.id));
        let marks = others.map(|mark| ruler.bounds(mark));
        let things = self.now.sheet.things.iter().map(|thing| thing.area);
        let things = things.filter_map(|area| area.shared_with(&self.picture()));
        Lines::of(marks.chain(things).chain([self.picture()]))
    }

    /// `straight` keeps the shape, or the line to steps of 45 degrees.
    pub fn drag(&mut self, to: Point, straight: bool) {
        if !to.x.is_finite() || !to.y.is_finite() {
            return;
        }
        let Hand::Down(mut drag) = std::mem::replace(&mut self.hand, Hand::Free) else {
            return;
        };
        drag.at = to;
        drag.has_moved |= between(drag.start, to) > drag.reach / 2.0;
        drag.lines.let_go();
        if drag.has_moved {
            self.pull_on(&mut drag, straight);
        }
        self.hand = Hand::Down(drag);
    }

    fn pull_on(&mut self, drag: &mut Drag, straight: bool) {
        let inside = self.empty_room().nearest_in(drag.at);
        match &mut drag.what {
            What::New(..) => self.draw_new(drag, straight),
            What::Part(points) => {
                let is_by_hand = self.tool == Tool::Area && self.area_by == AreaBy::Hand;
                if is_by_hand {
                    add_point(points, inside);
                    return;
                }
                let end = self.snapped(&mut drag.lines, inside, drag.reach);
                let start = self.empty_room().nearest_in(drag.start);
                let area = Area::between(start, squared(start, end, straight));
                *points = self.part_drawn(area);
            }
            What::Erase(points) => {
                if straight {
                    points.truncate(1);
                }
                let to = if straight {
                    steps_of_45(drag.start, inside)
                } else {
                    inside
                };
                add_point(points, to);
            }
            What::Band(before) => {
                let band = Area::between(drag.start, drag.at);
                let ruler = self.ruler();
                let touched = self.now.sheet.marks.iter().filter(|mark| {
                    let bounds = ruler.bounds(mark).grown(0.5);
                    !mark.fixed && bounds.shared_with(&band).is_some()
                });
                let touched: Vec<MarkId> = touched.map(|mark| mark.id).collect();
                let all = [&before[..], &touched].concat();
                self.now.chosen = self.with_groups(&all);
            }
            What::Move { ids, bounds, .. } => {
                let (ids, bounds) = (ids.clone(), *bounds);
                let to = if straight {
                    steps_of_45(drag.start, drag.at)
                } else {
                    drag.at
                };
                let (right, down) = (to.x - drag.start.x, to.y - drag.start.y);
                let new = Area {
                    x: bounds.x + right,
                    y: bounds.y + down,
                    ..bounds
                };
                let (more_right, more_down) = if straight {
                    (0.0, 0.0)
                } else {
                    drag.lines.for_box(&new, drag.reach, self.grid())
                };
                let (right, down) =
                    self.limited_shift(&bounds, right + more_right, down + more_down);
                self.now.sheet.marks.clone_from(&drag.before.sheet.marks);
                self.shift(&ids, right, down);
            }
            What::Pull(mark, grip) => {
                let (mark, grip) = (mark.clone(), *grip);
                let moves_an_edge = !matches!(grip, Grip::Rotate | Grip::Bend | Grip::Aim);
                let to = if moves_an_edge && !straight && mark.turned == 0.0 {
                    self.snapped(&mut drag.lines, inside, drag.reach)
                } else if grip == Grip::Rotate {
                    drag.at
                } else {
                    inside
                };
                let new = self.pulled(&mark, grip, (drag.start, to), straight, drag.reach);
                self.change(mark.id, |_| new);
            }
            What::Click { .. } | What::Answer(_) => {}
        }
    }

    fn snapped(&self, lines: &mut Lines, point: Point, reach: f32) -> Point {
        let at = sized(point, (0.0, 0.0));
        let (right, down) = lines.for_box(&at, reach, self.grid());
        self.empty_room().nearest_in(Point {
            x: point.x + right,
            y: point.y + down,
        })
    }

    /// What the tools make of a box that somebody pulls up.
    fn part_drawn(&self, area: Area) -> Vec<Point> {
        let picture = self.picture();
        let (form, area) = match self.tool {
            Tool::Area => (self.style_of(Tool::Area).form, area),
            // The strip goes from one edge of the picture to the other, and across the way the mouse was pulled.
            Tool::CutOut if area.height >= area.width => (
                Form::Box,
                Area {
                    y: area.y,
                    height: area.height,
                    ..picture
                },
            ),
            Tool::CutOut => (
                Form::Box,
                Area {
                    x: area.x,
                    width: area.width,
                    ..picture
                },
            ),
            _ => (Form::Box, area),
        };
        super::part::outline(form, &area)
    }

    /// Draws the new mark again and again from where the button went down to where the mouse is.
    fn draw_new(&mut self, drag: &mut Drag, straight: bool) {
        let tool = self.tool;
        let inside = self.empty_room().nearest_in(drag.at);
        let start = self.empty_room().nearest_in(drag.start);
        let has_edges = matches!(
            tool,
            Tool::Shape | Tool::Hide | Tool::Magnify | Tool::Simplify | Tool::Text
        );
        let end = if has_edges && !straight {
            self.snapped(&mut drag.lines, inside, drag.reach)
        } else {
            inside
        };
        let What::New(id, points) = &mut drag.what else {
            return;
        };
        if straight {
            points.truncate(1);
            add_point(points, steps_of_45(start, inside));
        } else {
            add_point(points, inside);
        }
        let mut style = match id.and_then(|id| self.mark(id)) {
            // The number of a step is counted only once.
            Some(mark) if tool == Tool::Steps => mark.style.clone(),
            _ => self.style_of(tool).clone(),
        };
        let without: Vec<MarkId> = id.iter().copied().collect();
        let drawn = self.drawn(&mut style, (start, end), points, straight, &without);
        let Ok(kind) = drawn else {
            // Nothing to see yet, such as no word below the box of Simplify.
            if let Some(id) = id.take() {
                self.now.sheet.marks.retain(|mark| mark.id != id);
            }
            return;
        };
        match *id {
            Some(id) => self.change(id, |mark| Mark {
                kind,
                style,
                ..mark.clone()
            }),
            None => {
                if tool == Tool::Steps {
                    style.number = self.now.next_step;
                    self.now.next_step = style.number.saturating_add(1);
                }
                *id = Some(self.add(kind, style));
            }
        }
    }

    fn drawn(
        &self,
        style: &mut Style,
        (start, end): (Point, Point),
        points: &[Point],
        straight: bool,
        without: &[MarkId],
    ) -> Result<Kind, Stop> {
        let tool = self.tool;
        let area = Area::between(start, squared(start, end, straight));
        let room = self.empty_room();
        let target = match tool {
            Tool::Arrow | Tool::Line | Tool::Pen => Target::Stroke(match (tool, straight) {
                (Tool::Pen, _) => points.to_vec(),
                (_, true) => vec![start, steps_of_45(start, end)],
                _ => vec![start, end],
            }),
            Tool::Marker => {
                // It jumps to the lines of text when the button goes up.
                style.follows_text = false;
                Target::Stroke(points.to_vec())
            }
            Tool::Symbol => {
                let side = (area.width.max(area.height) / room.scale).max(1.0);
                let size =
                    openctrl_core::editor::Setting::Size(openctrl_core::editor::Amount::To(side));
                super::look::apply(style, tool, &[size]);
                Target::Point(area.center())
            }
            Tool::Steps => Target::Point(end),
            Tool::Bubble => {
                let size = self.bubble_size(style);
                return Ok(Kind::Bubble {
                    area: room.inside(sized(end, size)),
                    tip: start,
                });
            }
            _ if area.width < 1.0 || area.height < 1.0 => {
                return Err(Stop::Not(String::new()));
            }
            _ => Target::Area(area),
        };
        self.kind(tool, style, &target, without)
    }

    /// The button went up. Nothing if nothing was changed.
    pub fn release(&mut self) -> Option<Done> {
        let Hand::Down(drag) = std::mem::replace(&mut self.hand, Hand::Free) else {
            return None;
        };
        let tool = self.tool;
        let Drag {
            before,
            start,
            has_moved,
            what,
            ..
        } = *drag;
        let result = match what {
            What::Answer(number) => return Some(self.answer(number)),
            What::Band(_) => {
                self.now.last.clone_from(&self.now.chosen);
                return None;
            }
            What::Move { ids, alone, .. } => {
                if !has_moved {
                    if let Some(id) = alone {
                        self.now.chosen = self.with_groups(&[id]);
                    }
                    return None;
                }
                Ok(self.said(&ids, "moved"))
            }
            What::Pull(mark, _) => Ok(self.said(&[mark.id], "changed")),
            What::New(Some(id), points) => self.finish_new(id, &points),
            What::New(None, _) if has_moved => return None,
            What::New(None, _) => self.click_new(start)?,
            What::Erase(points) => self.erase(&At::Stroke(points), &[]),
            What::Click { more } if tool == Tool::SameColor => {
                self.same_color(&Err(At::Point(start)), &[], more)
            }
            What::Click { .. } if tool == Tool::Fill => {
                let color = self.style_of(Tool::Fill).color;
                self.fill(color, &At::Point(start), &[])
            }
            What::Click { .. } => return None,
            What::Part(points) => self.finish_part(start, &points, has_moved)?,
        };
        let done = match result {
            Ok(words) => Done::Changed(words),
            Err(stop) => {
                self.now = before;
                return Some(refused(stop));
            }
        };
        let is_changed = !self.now.looks_like(&before.sheet);
        self.keep(before);
        is_changed.then_some(done)
    }

    /// Lets go without changing anything, as if the button had never gone down.
    pub fn cancel(&mut self) {
        self.corners_so_far.clear();
        if let Hand::Down(drag) = std::mem::replace(&mut self.hand, Hand::Free) {
            self.now = drag.before;
        }
    }

    /// A tool that was taken once goes back after it has put something.
    fn put_down(&mut self) {
        if !self.keeps_tool {
            self.tool = Tool::Move;
        }
    }

    fn finish_new(&mut self, id: MarkId, points: &[Point]) -> Result<String, Stop> {
        let tool = self.tool;
        if tool == Tool::Marker {
            let mut style = self.style_of(tool).clone();
            let target = Target::Stroke(points.to_vec());
            let kind = self.kind(tool, &mut style, &target, &[id])?;
            self.change(id, |mark| Mark {
                kind,
                style,
                ..mark.clone()
            });
        }
        self.choose_new(vec![id]);
        self.put_down();
        Ok(self.warned(tool.name().into()))
    }

    /// A click puts what has a size of its own. All others go to the thing that is there, such as a box around a button.
    fn click_new(&mut self, at: Point) -> Option<Result<String, Stop>> {
        let tool = self.tool;
        if !self.picture().has(at) {
            return None;
        }
        let target = match tool {
            Tool::Text | Tool::Steps | Tool::Symbol | Tool::Bubble => Target::Point(at),
            Tool::Pen => return None,
            _ => Target::On(self.thing_below(at)?),
        };
        let style = self.style_of(tool).clone();
        let id = match self.put_on(tool, style, &target) {
            Ok(id) => id,
            Err(stop) => return Some(Err(stop)),
        };
        self.choose_new(vec![id]);
        self.put_down();
        Some(Ok(self.warned(tool.name().into())))
    }

    fn thing_below(&self, at: Point) -> Option<Found> {
        at_place(at, &self.now.sheet.everything(), &self.picture())
    }

    /// Nothing if there is nothing to choose or to cut yet.
    fn finish_part(
        &mut self,
        start: Point,
        points: &[Point],
        has_moved: bool,
    ) -> Option<Result<String, Stop>> {
        if self.tool == Tool::Area {
            match self.area_by {
                AreaBy::Corners => return self.add_corner(start),
                AreaBy::Hand if has_moved => return Some(self.corners(points)),
                AreaBy::Form if has_moved => {
                    let part = Part::along(points.to_vec());
                    return Some(Ok(self.choose_part(part)));
                }
                // A click beside everything lets the part go, and one on a thing chooses that.
                _ => {
                    self.now.part = None;
                    let area = self.thing_below(start)?.area;
                    let form = self.style_of(Tool::Area).form;
                    return Some(Ok(self.choose_part(Part::of(form, area))));
                }
            }
        }
        if !has_moved {
            return None;
        }
        let area = At::Area(box_of(points));
        let result = if self.tool == Tool::Crop {
            self.crop(&Crop::To(area))
        } else {
            let is_flat = box_of(points).width >= self.picture().width;
            let across = if is_flat {
                Across::LeftToRight
            } else {
                Across::TopToBottom
            };
            self.cut_out(&area, across, None, 0.0)
        };
        if result.is_ok() {
            self.put_down();
        }
        Some(result)
    }

    fn add_corner(&mut self, at: Point) -> Option<Result<String, Stop>> {
        /// In points. So close to the first corner, the line is closed.
        const CLOSE: f32 = 10.0;
        let near = CLOSE * self.now.sheet.scale;
        let closes = self.corners_so_far.len() > 2 && between(self.corners_so_far[0], at) <= near;
        if closes {
            let points = std::mem::take(&mut self.corners_so_far);
            return Some(self.corners(&points));
        }
        self.corners_so_far.push(self.empty_room().nearest_in(at));
        None
    }

    /// How the tool Area chooses with the mouse.
    pub fn area_by(&self) -> AreaBy {
        self.area_by
    }

    pub fn choose_area_by(&mut self, how: AreaBy) {
        self.corners_so_far.clear();
        self.area_by = how;
    }

    /// The grips of the chosen mark come first, then the marks from the front to the back. The empty middle of a box only counts
    /// if nothing else is there.
    pub fn hit(&self, at: Point, reach: f32) -> Hit {
        if !at.x.is_finite() || !at.y.is_finite() || !reach.is_finite() {
            return Hit::Nothing;
        }
        let grips = self.frames().into_iter().flat_map(|frame| {
            let id = frame.mark;
            frame
                .grips
                .into_iter()
                .map(move |(grip, place)| (id, grip, between(place, at)))
        });
        let near = grips.filter(|(_, _, far)| *far <= reach);
        if let Some((id, grip, _)) = near.min_by(|one, other| one.2.total_cmp(&other.2)) {
            return Hit::Grip(id, grip);
        }
        let ruler = self.ruler();
        for inside in [false, true] {
            let mut marks = self.now.sheet.marks.iter().rev();
            if let Some(mark) = marks.find(|mark| ruler.distance(mark, at, inside) <= reach) {
                return Hit::Mark(mark.id);
            }
        }
        Hit::Nothing
    }

    /// One for each chosen mark. Only a single one can be pulled, and only if it is not fixed.
    pub fn frames(&self) -> Vec<Frame> {
        let ruler = self.ruler();
        let chosen = self.now.chosen.iter().filter_map(|id| self.mark(*id));
        let is_alone = self.now.chosen.len() == 1;
        let frames = chosen.map(|mark| {
            let area = grips::frame(mark, &ruler.area(mark), ruler.scale);
            Frame {
                mark: mark.id,
                area,
                turned: mark.turned,
                grips: if is_alone && !mark.fixed {
                    grips::of(mark, &area, ruler.scale, &self.picture())
                } else {
                    Vec::new()
                },
            }
        });
        frames.collect()
    }

    /// The part of the picture that is chosen, as outlines. Each is a closed line. While the button is down, it is what the tool
    /// will cut, choose or erase.
    pub fn chosen_part(&self) -> Vec<Vec<Point>> {
        if let Hand::Down(drag) = &self.hand
            && let What::Part(points) | What::Erase(points) = &drag.what
            && points.len() > 1
        {
            return vec![points.clone()];
        }
        if self.corners_so_far.len() > 1 {
            return vec![self.corners_so_far.clone()];
        }
        let part = self.now.part.as_ref();
        part.map_or_else(Vec::new, |part| part.outlines.clone())
    }

    /// The frame that is pulled up to choose several marks.
    pub fn band(&self) -> Option<Area> {
        match &self.hand {
            Hand::Down(drag) if drag.has_moved && matches!(drag.what, What::Band(_)) => {
                Some(Area::between(drag.start, drag.at))
            }
            _ => None,
        }
    }

    /// Lines through the picture to which something snaps right now.
    pub fn guides(&self) -> Vec<(Point, Point)> {
        match &self.hand {
            Hand::Down(drag) => drag.lines.shown(&self.picture()),
            Hand::Free => Vec::new(),
        }
    }
}

/// The mouse tells every little movement, and nobody sees a difference below one pixel.
fn add_point(points: &mut Vec<Point>, new: Point) {
    if points.last().is_none_or(|last| between(*last, new) >= 1.0) {
        points.push(new);
    }
}

/// As wide as it is high, if somebody wants that.
fn squared(start: Point, end: Point, straight: bool) -> Point {
    if !straight {
        return end;
    }
    let (x, y) = (end.x - start.x, end.y - start.y);
    // The smaller side, so that it stays in the picture.
    let side = x.abs().min(y.abs());
    Point {
        x: start.x + side.copysign(x),
        y: start.y + side.copysign(y),
    }
}

/// The nearest direction straight across, straight down or exactly between. Never further out than `to`, so it stays in the
/// picture.
pub(super) fn steps_of_45(from: Point, to: Point) -> Point {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let eighth = (y.atan2(x).to_degrees() / 45.0).round() as i32;
    match eighth.rem_euclid(4) {
        0 => Point { y: from.y, ..to },
        2 => Point { x: from.x, ..to },
        _ => squared(from, to, true),
    }
}

/// The middle of a line, also of a curved one.
pub(super) fn middle_of(from: Point, to: Point, bend: Option<Point>) -> Point {
    bend.unwrap_or_else(|| {
        let line = curve(from, to, None);
        box_of(&line).center()
    })
}
