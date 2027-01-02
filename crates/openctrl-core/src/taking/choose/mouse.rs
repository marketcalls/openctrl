//! What the mouse does with the area: it draws one, moves it, pulls at its grips, and chooses the window below.

use super::change::rounded;
use super::ground::{Edge, Ground};
use super::{Before, Choice, Chosen, Done};
use crate::screen::Place;

/// So far beside a side or a grip a press still counts, in points.
const REACH: f32 = 8.0;
/// So near an edge of a window takes the area to itself, in points.
const SNAPS: f32 = 6.0;
/// Less is a click with a hand that is not quite still, in points.
const A_DRAG: f32 = 4.0;

/// The sides that go with the mouse: one, or two in a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grip {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

/// What a press at a point would be about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    Grip(Grip),
    /// The area, to be moved.
    Area,
    /// A click chooses it, and a drag draws an area.
    Window(Place),
    Nothing,
}

/// What the mouse does as long as its button is down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pull {
    from: (f32, f32),
    what: Pulls,
    before: Before,
    /// It went further than a hand that is not quite still.
    is_drag: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pulls {
    Draws,
    Moves(Place),
    Grips(Grip, Place),
}

impl Choice {
    /// `clicks` is 2 for the second press of a double click. That begins at once, but not if the first one has only just brought a
    /// picture back: with only sound the screen is not dark, so they may have meant a file that lies there.
    pub fn press(&mut self, at: (f32, f32), clicks: usize) -> Done {
        self.asks = false;
        let has_it = self.area().is_some_and(|area| area.has(at.0, at.1));
        if clicks == 2 && has_it && !self.pressed_without_picture {
            self.pull = None;
            return Done::Takes;
        }
        self.pressed_without_picture = self.is_only_sound();
        let what = match (self.under(at), self.with_grips()) {
            (Under::Grip(grip), Some(area)) => Pulls::Grips(grip, area),
            (Under::Area, Some(area)) => Pulls::Moves(area),
            _ => Pulls::Draws,
        };
        self.pull = Some(Pull {
            from: at,
            what,
            before: Before {
                chosen: self.chosen,
                is_video: self.is_video(),
            },
            is_drag: false,
        });
        Done::Yes
    }

    /// The mouse is here now. With `freely`, no edge takes the area to itself.
    pub fn drag(&mut self, at: (f32, f32), freely: bool) {
        let Some(mut pull) = self.pull else { return };
        let unit = self.ground.screens()[self.ground.here(self.area())].unit;
        let (across, down) = (at.0 - pull.from.0, at.1 - pull.from.1);
        pull.is_drag |= across.abs().max(down.abs()) >= A_DRAG * unit;
        self.pull = Some(pull);
        if !pull.is_drag {
            return;
        }
        let reach = if freely { 0.0 } else { SNAPS * unit };
        let area = match pull.what {
            Pulls::Draws => {
                let from = self.ground.snapped(pull.from, pull.from, reach);
                corners(from, self.ground.snapped(at, from, reach))
            }
            Pulls::Moves(area) => {
                let to = Place {
                    x: area.x + across,
                    y: area.y + down,
                    ..area
                };
                self.ground.inside(self.ground.along(to, reach))
            }
            Pulls::Grips(grip, area) => self.ground.pulled(area, grip, at, reach),
        };
        if let Some(area) = self.ground.seen(area) {
            self.chosen = Chosen::Area(rounded(area));
        }
    }

    /// Without a drag it was a click, and that chooses what lies there.
    pub fn release(&mut self, at: (f32, f32)) {
        let Some(pull) = self.pull.take() else { return };
        if !pull.is_drag {
            self.click(pull.what, at);
        }
        self.fits_video();
        self.has_left(pull.before);
    }

    /// The hand has come too late: what is said counts, also if the button of the mouse is still down. What was drawn until then is a
    /// step of its own.
    pub(super) fn lets_go(&mut self) {
        if let Some(pull) = self.pull.take() {
            self.has_left(pull.before);
        }
    }

    fn click(&mut self, on: Pulls, at: (f32, f32)) {
        match (on, self.chosen) {
            (Pulls::Grips(..), _) | (Pulls::Moves(_), Chosen::Area(_)) => {}
            (_, Chosen::Screen | Chosen::Display(_)) => {
                let screen = self.ground.screen_at(at);
                self.chosen = screen.map_or(self.chosen, Chosen::Display);
            }
            _ => {
                let window = self.ground.window_at(at);
                let window = window.and_then(|number| self.window(number).ok());
                self.chosen = window.unwrap_or(self.chosen);
            }
        }
    }

    pub fn is_pulled(&self) -> bool {
        self.pull.is_some()
    }

    pub fn under(&self, (x, y): (f32, f32)) -> Under {
        let window = || {
            let number = self.ground.window_at((x, y))?;
            self.ground.window(number).ok()
        };
        let below = || window().map_or(Under::Nothing, Under::Window);
        let Some(area) = self
            .area()
            .filter(|_| !matches!(self.chosen, Chosen::Page(_)))
        else {
            return below();
        };
        if let Some(grip) = self.grip_at(area, (x, y)) {
            return Under::Grip(grip);
        }
        // Nobody could draw in it any more if all of it were to be moved.
        let screens = self.ground.screens().iter();
        let is_all = screens
            .filter(|it| it.place.has(x, y))
            .any(|it| has(area, it.place));
        match area.has(x, y) && !is_all {
            true => Under::Area,
            false => below(),
        }
    }

    fn grip_at(&self, area: Place, (x, y): (f32, f32)) -> Option<Grip> {
        let unit = self.ground.screens()[self.ground.here(Some(area))].unit;
        // In the middle of a small area there is room to take hold of all of it.
        let reach = |side: f32| (REACH * unit).min(side / 3.0);
        let near = |at: f32, from: f32, side: f32| {
            let outside = REACH * unit;
            let first = at >= from - outside && at <= from + reach(side);
            let last = at <= from + side + outside && at >= from + side - reach(side);
            (first, last)
        };
        let (left, right) = near(x, area.x, area.width);
        let (top, bottom) = near(y, area.y, area.height);
        let is_beside = |at: f32, from: f32, side: f32| {
            at >= from - REACH * unit && at <= from + side + REACH * unit
        };
        let is_near = is_beside(x, area.x, area.width) && is_beside(y, area.y, area.height);
        let grip = Grip {
            left,
            top,
            right: right && !left,
            bottom: bottom && !top,
        };
        (is_near && (left || right || top || bottom)).then_some(grip)
    }
}

impl Ground {
    pub fn screen_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        self.screens().iter().position(|it| it.place.has(x, y))
    }

    /// The point on the next edge, if one is near. `other` is the corner across from it.
    fn snapped(&self, (x, y): (f32, f32), other: (f32, f32), reach: f32) -> (f32, f32) {
        let [across, down] = self.edges();
        (
            nearest(&[x], &across, (y.min(other.1), y.max(other.1)), reach).map_or(x, |by| x + by),
            nearest(&[y], &down, (x.min(other.0), x.max(other.0)), reach).map_or(y, |by| y + by),
        )
    }

    /// The same area with one of its sides on an edge, if one is near.
    fn along(&self, area: Place, reach: f32) -> Place {
        let [across, down] = self.edges();
        let (right, bottom) = (area.x + area.width, area.y + area.height);
        let by = |sides: [f32; 2], edges: &[Edge], span| {
            nearest(&sides, edges, span, reach).unwrap_or_default()
        };
        Place {
            x: area.x + by([area.x, right], &across, (area.y, bottom)),
            y: area.y + by([area.y, bottom], &down, (area.x, right)),
            ..area
        }
    }

    /// Also if a side was pulled over the one across from it.
    fn pulled(&self, area: Place, grip: Grip, at: (f32, f32), reach: f32) -> Place {
        let (right, bottom) = (area.x + area.width, area.y + area.height);
        let middle = (area.x + area.width / 2.0, area.y + area.height / 2.0);
        let to = self.snapped(at, middle, reach);
        let side = |moves: bool, to: f32, stays: f32| if moves { to } else { stays };
        corners(
            (side(grip.left, to.0, area.x), side(grip.top, to.1, area.y)),
            (
                side(grip.right, to.0, right),
                side(grip.bottom, to.1, bottom),
            ),
        )
    }
}

/// How far one of the sides is from the nearest edge that lies beside it. `span` is how far they reach the other way.
fn nearest(sides: &[f32], edges: &[Edge], span: (f32, f32), reach: f32) -> Option<f32> {
    let beside = edges
        .iter()
        .filter(|edge| edge.from - reach <= span.1 && edge.to + reach >= span.0);
    let ways = beside.flat_map(|edge| sides.iter().map(|side| edge.at - side));
    let near = ways.filter(|by| by.abs() <= reach);
    near.min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

fn corners(a: (f32, f32), b: (f32, f32)) -> Place {
    Place {
        x: a.0.min(b.0),
        y: a.1.min(b.1),
        width: (a.0 - b.0).abs(),
        height: (a.1 - b.1).abs(),
    }
}

fn has(all: Place, part: Place) -> bool {
    all.x <= part.x
        && all.y <= part.y
        && all.x + all.width >= part.x + part.width
        && all.y + all.height >= part.y + part.height
}
