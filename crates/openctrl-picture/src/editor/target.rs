//! What "on Save", "top left" or "below the price" means in this picture.

use super::find::{Found, named};
use super::private::{self, kind_called};
use super::room::ninth;
use super::shape::{box_of, corner, middle, moved, square};
use super::words::{plain, short};
use super::{Asked, Editor, Stop};
use crate::mark::{Kind, Mark};
use crate::sheet::Thing;
use openctrl_core::editor::{Area, At, Point, Side, Spot, Tool, Which};
use std::borrow::Cow;

/// Whoever goes on after "hide the price" relies on it, above all before sending the picture.
const NOT_READ: &str = "I could not read the words in this picture, so I could miss something. Say where it is, such as the top right, \
                        or draw around it.";
const UNREAD: &str = "I cannot read one of the pictures in here, so I could miss something. Say where it is, such as the top right, or \
                      draw around it.";

/// One place for one mark.
#[derive(Clone, Debug)]
pub enum Target {
    /// Nobody said where.
    Free,
    /// Something that has to be seen, so nothing is put over it without need.
    On(Found),
    Beside(Found, Side),
    /// From one to the other. `true` if that is the way of an arrow, and not only the place between them.
    Between(Box<Target>, Box<Target>, bool),
    Spot(Spot),
    Point(Point),
    /// Exactly this.
    Area(Area),
    Stroke(Vec<Point>),
}

impl Target {
    /// What it covers in the picture. Nothing if nobody said where.
    pub fn area(&self, picture: &Area) -> Option<Area> {
        Some(match self {
            Target::Free => return None,
            Target::On(found) => found.area,
            Target::Beside(found, side) => neighbour(&found.area, *side).shared_with(picture)?,
            Target::Between(one, other, false) => {
                let (one, other) = (one.area(picture)?, other.area(picture)?);
                let center = middle(one.center(), other.center());
                let gap = gap(&one, &other).shared_with(picture);
                gap.unwrap_or_else(|| square(center, 0.0))
            }
            Target::Between(one, other, true) => one.area(picture)?.with(&other.area(picture)?),
            Target::Spot(spot) => third(*spot, picture),
            Target::Point(point) => square(*point, 0.0),
            Target::Area(area) => *area,
            Target::Stroke(points) => box_of(points),
        })
    }

    /// Its name, if it has one.
    pub fn name(&self) -> Option<String> {
        let name = match self {
            Target::On(found) => format!("on {}", found.name),
            Target::Beside(found, _) => format!("beside {}", found.name),
            Target::Between(one, other, _) => match (&**one, &**other) {
                (Target::On(one), Target::On(other)) => {
                    format!("from {} to {}", one.name, other.name)
                }
                _ => return None,
            },
            _ => return None,
        };
        Some(name)
    }
}

/// A corner, the middle, or all of the picture along one side. If somebody hides "the top", nothing beside the middle of it may stay.
fn third(spot: Spot, picture: &Area) -> Area {
    let area = ninth(spot, picture);
    match spot {
        Spot::Top | Spot::Bottom => Area {
            x: picture.x,
            width: picture.width,
            ..area
        },
        Spot::Left | Spot::Right => Area {
            y: picture.y,
            height: picture.height,
            ..area
        },
        _ => area,
    }
}

fn half(side: Side, picture: &Area) -> Area {
    let (width, height) = (picture.width / 2.0, picture.height / 2.0);
    match side {
        Side::Left => Area { width, ..*picture },
        Side::Right => Area {
            x: picture.x + width,
            width,
            ..*picture
        },
        Side::Above => Area { height, ..*picture },
        Side::Below => Area {
            y: picture.y + height,
            height,
            ..*picture
        },
    }
}

/// As big as the area, on this side of it.
fn neighbour(area: &Area, side: Side) -> Area {
    let (x, y) = match side {
        Side::Left => (area.x - area.width, area.y),
        Side::Right => (area.right(), area.y),
        Side::Above => (area.x, area.y - area.height),
        Side::Below => (area.x, area.bottom()),
    };
    Area { x, y, ..*area }
}

/// What lies between two areas that do not touch.
fn gap(one: &Area, other: &Area) -> Area {
    let along = |(from, to): (f32, f32), (begin, end): (f32, f32)| {
        // Side by side, or the part that both have.
        let (low, high) = (to.min(end), from.max(begin));
        (low.min(high), (high - low).abs())
    };
    let (x, width) = along((one.x, one.right()), (other.x, other.right()));
    let (y, height) = along((one.y, one.bottom()), (other.y, other.bottom()));
    Area {
        x,
        y,
        width,
        height,
    }
}

/// Everything on one side of an area, up to the edge of the picture.
pub fn beyond(area: &Area, side: Side, picture: &Area) -> Area {
    let all = *picture;
    match side {
        Side::Left => Area {
            width: area.x.max(0.0),
            ..all
        },
        Side::Right => Area {
            x: area.right(),
            width: (all.width - area.right()).max(0.0),
            ..all
        },
        Side::Above => Area {
            height: area.y.max(0.0),
            ..all
        },
        Side::Below => Area {
            y: area.bottom(),
            height: (all.height - area.bottom()).max(0.0),
            ..all
        },
    }
}

fn is_finite(point: &Point) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

impl Editor {
    /// Every place that is meant. At least one, or the reason why not.
    pub(super) fn targets(&self, at: &At, tool: Tool) -> Result<Vec<Target>, Stop> {
        if tool == Tool::Hide && goes_by_name(at) && self.now.sheet.has_an_unread_part() {
            return Err(Stop::Not(UNREAD.into()));
        }
        let picture = self.picture();
        let one = |target: Target| Ok(vec![target]);
        match at {
            At::Free => match &self.now.part {
                Some(part) => one(Target::Area(self.cut(part.bounds())?)),
                None => one(Target::Free),
            },
            At::Named(name) => self.by_name(name, tool),
            At::Each(all) => self.each(all, tool),
            At::Spot(spot) => one(Target::Spot(*spot)),
            At::Half(side) => one(Target::Area(half(*side, &picture))),
            At::Point(point) if is_finite(point) => {
                one(Target::Point(self.empty_room().nearest_in(*point)))
            }
            At::Point(_) => Err(outside()),
            At::Area(area) => one(Target::Area(self.cut(*area)?)),
            At::Stroke(points) => {
                let room = self.empty_room();
                let points = points.iter().filter(|point| is_finite(point));
                let points: Vec<Point> = points.map(|point| room.nearest_in(*point)).collect();
                if points.is_empty() {
                    return Err(outside());
                }
                one(Target::Stroke(points))
            }
            At::Mark(which) => self.on_marks(which, tool),
            At::Beside(at, side) => {
                let all = self.targets(at, tool)?.into_iter();
                let beside = all.map(|target| Ok(Target::Beside(self.as_found(target)?, *side)));
                beside.collect()
            }
            At::Between(from, to) => self.between_two(from, to, tool, is_line(tool)),
            At::FromTo(from, to) => self.between_two(from, to, tool, true),
            At::Beyond(at, side) => {
                let of = self.area_at(at, tool)?;
                one(Target::Area(self.cut(beyond(&of, *side, &picture))?))
            }
            At::Everything => one(Target::Area(picture)),
            At::Private => {
                // Some of it may have a name all the same, but nobody would look for the rest.
                if let Some(why) = self.may_miss() {
                    return Err(Stop::Not(why));
                }
                let found = private::all(&self.things_for(tool), &picture, None);
                if found.is_empty() {
                    let words = "I see nothing here that looks private. Say what to hide, or draw \
                                 around it.";
                    return Err(Stop::Not(words.into()));
                }
                Ok(found.into_iter().map(Target::On).collect())
            }
        }
    }

    /// Whether something in the picture is called so, or several things. Otherwise an order that names it cannot be carried out.
    pub fn knows(&self, name: &str) -> bool {
        !matches!(self.by_name(name, Tool::Move), Err(Stop::Not(_)))
    }

    /// One area for all of it, for what is done to the picture itself.
    pub(super) fn area_at(&self, at: &At, tool: Tool) -> Result<Area, Stop> {
        let picture = self.picture();
        let all = self.targets(at, tool)?;
        let areas = all.iter().filter_map(|target| target.area(&picture));
        let all = areas.reduce(|one, other| one.with(&other));
        all.ok_or_else(|| {
            let words = "Say which part you mean, or choose it with the tool Area first.";
            Stop::Not(words.into())
        })
    }

    /// As much of it as lies in the picture.
    fn cut(&self, area: Area) -> Result<Area, Stop> {
        let all = [area.x, area.y, area.width, area.height];
        if !all.iter().all(|side| side.is_finite()) {
            return Err(outside());
        }
        let picture = self.picture();
        if area.width > 0.0 && area.height > 0.0 {
            return area.shared_with(&picture).ok_or_else(outside);
        }
        // Drawn without moving the mouse, or only in one direction, it still has a place.
        let end = moved(corner(&area), area.width, area.height);
        let area = Area::between(corner(&area), end);
        let touches = area.x <= picture.right()
            && area.y <= picture.bottom()
            && area.right() >= 0.0
            && area.bottom() >= 0.0;
        if !touches {
            return Err(outside());
        }
        let room = self.empty_room();
        let end = room.nearest_in(moved(corner(&area), area.width, area.height));
        Ok(Area::between(room.nearest_in(corner(&area)), end))
    }

    /// Where openctrl looks for a name. The eraser and the color go onto the picture itself, below everything that lies on it.
    fn things_for(&self, tool: Tool) -> Cow<'_, [Thing]> {
        match tool {
            Tool::Eraser | Tool::Fill => Cow::Borrowed(&self.now.sheet.things),
            _ => self.now.sheet.everything(),
        }
    }

    fn by_name(&self, name: &str, tool: Tool) -> Result<Vec<Target>, Stop> {
        let (things, picture) = (self.things_for(tool), self.picture());
        let kind = kind_called(name);
        let private = || match kind {
            Some(_) => private::all(&things, &picture, kind),
            None => Vec::new(),
        };
        // Who hides "the mail address" does not mean the words in front of it.
        let hides = tool == Tool::Hide;
        let first = if hides { private() } else { Vec::new() };
        if !first.is_empty() {
            return Ok(first.into_iter().map(Target::On).collect());
        }
        let mut found = named(name, &things, &picture);
        if found.is_empty() {
            found = self.words_on_marks(name);
        }
        if found.is_empty() && !hides {
            found = private();
        }
        if found.is_empty()
            && let Some(why) = self.may_miss()
        {
            return Err(Stop::Not(why));
        }
        Ok(vec![Target::On(self.only(name, found)?)])
    }

    /// "I see nothing of it" would be wrong in a picture that nobody could read.
    fn may_miss(&self) -> Option<String> {
        let why = self.now.sheet.about.unread.as_ref()?;
        Some(format!("{NOT_READ}\n{why}"))
    }

    /// The one that is meant. If there are several, the person has said which, or is asked now.
    fn only(&self, name: &str, mut found: Vec<Found>) -> Result<Found, Stop> {
        /// More numbers than that cover the picture.
        const MOST: usize = 60;
        let asked = Asked::Place(plain(name));
        match found.len() {
            0 if plain(name).is_empty() => {
                Err(Stop::Not("I did not hear which place you mean.".into()))
            }
            0 => {
                let name = short(name);
                Err(Stop::Not(format!(
                    "I see no {name} in this picture. Say where it should go, or show the numbers."
                )))
            }
            1 => Ok(found.remove(0)),
            count if count > MOST => Err(Stop::Not(format!(
                "{} is in the picture {count} times. Say a few more words of it.",
                short(name)
            ))),
            count => match self.answer_to(&asked).filter(|number| *number <= count) {
                Some(number) => Ok(found.swap_remove(number - 1)),
                None => {
                    let places = found.iter().map(|one| one.area).collect();
                    Err(Stop::WhichPlace(asked, places))
                }
            },
        }
    }

    /// "The two dates" are two places with the same name. If there are as many as were said, nobody has to be asked.
    fn each(&self, all: &[At], tool: Tool) -> Result<Vec<Target>, Stop> {
        let mut targets = Vec::new();
        for (place, at) in all.iter().enumerate() {
            if let At::Named(name) = at {
                let same = all.iter().filter(|other| *other == at).count();
                let found = named(name, &self.things_for(tool), &self.picture());
                if same > 1 && found.len() == same {
                    let before = all[..place].iter().filter(|other| *other == at).count();
                    targets.extend(found.into_iter().nth(before).map(Target::On));
                    continue;
                }
            }
            targets.extend(self.targets(at, tool)?);
        }
        if targets.is_empty() {
            return Err(Stop::Not("I did not hear which places you mean.".into()));
        }
        Ok(targets)
    }

    fn between_two(&self, from: &At, to: &At, tool: Tool, goes: bool) -> Result<Vec<Target>, Stop> {
        let first = |at: &At| {
            let all = self.targets(at, tool)?;
            let free = || Target::Point(self.picture().center());
            let first = all.into_iter().next().unwrap_or_else(free);
            Ok(match first {
                Target::Free => free(),
                other => other,
            })
        };
        let (from, to) = (Box::new(first(from)?), Box::new(first(to)?));
        Ok(vec![Target::Between(from, to, goes)])
    }

    fn on_marks(&self, which: &Which, tool: Tool) -> Result<Vec<Target>, Stop> {
        let ids = self.which(which)?;
        let marks = ids.iter().filter_map(|id| self.mark(*id));
        Ok(marks.map(|mark| self.on_mark(mark, tool)).collect())
    }

    /// Words "next to the arrow" belong to where it comes from, and not to what it points to.
    fn on_mark(&self, mark: &Mark, tool: Tool) -> Target {
        let area = match &mark.kind {
            Kind::Arrow { from, .. } if matches!(tool, Tool::Text | Tool::Symbol) => {
                square(*from, self.now.sheet.scale)
            }
            _ => self.ruler().bounds(mark),
        };
        let area = area.shared_with(&self.picture()).unwrap_or(area);
        let name = mark.kind.tool().name().to_lowercase();
        Target::On(Found::new(&format!("the {name}"), area, vec![area]))
    }

    fn words_on_marks(&self, name: &str) -> Vec<Found> {
        let ids = self.saying(name).into_iter();
        let marks = ids.filter_map(|id| self.mark(id));
        let found = marks.map(|mark| {
            let area = self.ruler().bounds(mark);
            let area = area.shared_with(&self.picture()).unwrap_or(area);
            Found::new(&mark.style.words, area, vec![area])
        });
        found.collect()
    }

    /// Anything can have something beside it.
    fn as_found(&self, target: Target) -> Result<Found, Stop> {
        match target {
            Target::On(found) => Ok(found),
            Target::Free => {
                let words = "Say beside what, for example: next to Save.";
                Err(Stop::Not(words.into()))
            }
            other => {
                let area = other.area(&self.picture()).ok_or_else(outside)?;
                Ok(Found::new("this place", area, vec![area]))
            }
        }
    }
}

/// Whether openctrl itself has to find what is meant, and not the person.
fn goes_by_name(at: &At) -> bool {
    match at {
        At::Named(_) | At::Private => true,
        At::Each(all) => all.iter().any(goes_by_name),
        _ => false,
    }
}

fn is_line(tool: Tool) -> bool {
    matches!(tool, Tool::Arrow | Tool::Line | Tool::Pen)
}

fn outside() -> Stop {
    Stop::Not("That place is outside of the picture.".into())
}
