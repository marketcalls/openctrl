//! A grid of numbers over the window in front, for places where nothing has a name: a drawing, a game, a map, or an app that shows
//! its controls to nobody. The first number brings a finer grid, the second one clicks.

use super::{How, MOVED, Numbered, Touched, from_to, how, nth};
use crate::action::{Action, Click};
use crate::drawing::Spot;
use crate::local;
use crate::pixels::differ;
use crate::safety::Told;
use crate::screen::{Look, Picture, Place, WindowId};
use crate::task::{Hands, Outcome, System, written_at};

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    window: Option<WindowId>,
    /// What the person saw when they chose.
    picture: Picture,
    /// The first one has the 1.
    cells: Vec<Place>,
    /// So fine that a number means a click.
    is_fine: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chosen {
    /// A finer grid in this cell.
    Closer(Place),
    Press(Place, How),
    Drag(Place, Place),
}

/// About the size of a cell, in points.
const COARSE: (f32, f32) = (120.0, 90.0);
/// Two digits have just enough room, and the smallest buttons are not much smaller.
const FINE: (f32, f32) = (30.0, 24.0);
/// Three digits take longer to say, and are heard wrong more often.
const MOST: usize = 99;

const CHANGED: &str = "It looks different there now. Say \u{201c}show grid\u{201d} again.";
const OTHER_WINDOW: &str =
    "The window has moved, or another one is in front. Say \u{201c}show grid\u{201d} again.";

/// Over all of the window in front.
pub(super) fn over(look: &Look, system: Option<System>) -> Touched {
    let grid = look.picture.as_ref().and_then(|picture| {
        let cells = cells(picture.place, COARSE);
        (!cells.is_empty()).then(|| Grid::new(look, picture, cells, false))
    });
    match grid {
        Some(grid) => Touched::Which(Numbered::Points(grid)),
        None => {
            let help = match system {
                Some(System::Mac) => {
                    "\nIn the settings of your Mac, openctrl needs the permission for Screen Recording."
                }
                _ => "",
            };
            says(&format!(
                "I cannot see this window, so I cannot put a grid over it.{help}"
            ))
        }
    }
}

fn says(text: &str) -> Touched {
    Touched::Over(Outcome::Said(text.into()))
}

impl Grid {
    fn new(look: &Look, picture: &Picture, cells: Vec<Place>, is_fine: bool) -> Grid {
        Grid {
            window: look.window.as_ref().map(|window| window.id),
            picture: picture.clone(),
            cells,
            is_fine,
        }
    }

    /// The numbers stand in the middle, just where a click goes.
    pub(super) fn points(&self) -> impl Iterator<Item = Place> {
        self.cells.iter().map(|cell| {
            let (x, y) = middle(*cell);
            Place {
                x,
                y,
                ..Place::default()
            }
        })
    }

    pub(super) fn read(&self, words: &[&str]) -> Option<Chosen> {
        let one = |words: &[&str]| nth(words, &self.cells).copied();
        if let Some((from, to)) = from_to(drawn(words).as_deref().unwrap_or(words), one) {
            return Some(Chosen::Drag(from, to));
        }
        match how(words) {
            Some((how, number)) => Some(Chosen::Press(one(number)?, how)),
            None if self.is_fine => Some(Chosen::Press(one(words)?, How::Press)),
            None => Some(Chosen::Closer(one(words)?)),
        }
    }

    pub(super) fn carry_out(
        &self,
        chosen: Chosen,
        look: &Look,
        told: &Told,
        hands: &mut Hands,
    ) -> Touched {
        let window = look.window.as_ref().map(|window| window.id);
        let now = match &look.picture {
            Some(now) if window == self.window && now.place == self.picture.place => now,
            _ => return says(OTHER_WINDOW),
        };
        let (action, ends, done) = match chosen {
            Chosen::Closer(cell) => {
                let finer = Grid::new(look, now, cells(cell, FINE), true);
                return Touched::Which(Numbered::Points(finer));
            }
            Chosen::Press(cell, how) => {
                let (x, y) = middle(cell);
                let (click, done) = match how {
                    // Nobody knows what is there, so there is no list to select more in.
                    How::Press | How::Also | How::WithControl => (Click::Once, "Clicked there"),
                    How::DoubleClick => (Click::Twice, "Double-clicked there"),
                    How::RightClick => (Click::Right, "Right-clicked there"),
                };
                let action = Action::ClickAt { x, y, how: click };
                (action, vec![cell], done)
            }
            Chosen::Drag(from, to) => {
                let (ends, from, to) = (vec![from, to], middle(from), middle(to));
                (Action::DragAt { from, to }, ends, MOVED)
            }
        };
        // Meanwhile the page may have moved on, and something else stands under the number.
        if differ(&self.picture, now, &ends) {
            return says(CHANGED);
        }
        let mut told = told.clone();
        told.written_there = hands.desktop.words(now).ok().and_then(|lines| {
            let written = ends.iter().map(|cell| {
                let (x, y) = middle(*cell);
                written_at(&lines, x, y)
            });
            written.reduce(|one, other| one.and(other))
        });
        told.points_there = true;
        let end = local::step(&action, look, &told, hands);
        Touched::Over(end.map_or_else(|end| end, |_| Outcome::Done(done.into())))
    }
}

/// "Draw a line from 7 to 12" is the same movement.
fn drawn<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    let rest = match words {
        ["draw", "a" | "one", "line", rest @ ..]
        | ["draw", "line", rest @ ..]
        | ["draw", rest @ ..] => rest,
        _ => return None,
    };
    Some(
        std::iter::once("drag")
            .chain(rest.iter().copied())
            .collect(),
    )
}

fn middle(place: Place) -> Spot {
    (place.x + place.width / 2.0, place.y + place.height / 2.0)
}

/// Line by line. Nothing for something without a size.
fn cells(area: Place, (mut width, mut height): (f32, f32)) -> Vec<Place> {
    let sides = [area.width, area.height];
    if !sides.iter().all(|side| side.is_finite() && *side >= 1.0) {
        return Vec::new();
    }
    let parts = |side: f32, cell: f32| (side / cell).round().max(1.0) as usize;
    while parts(area.width, width) * parts(area.height, height) > MOST {
        (width, height) = (width * 1.05, height * 1.05);
    }
    let (columns, lines) = (parts(area.width, width), parts(area.height, height));
    let (width, height) = (area.width / columns as f32, area.height / lines as f32);
    let cell = |line: usize, column: usize| Place {
        x: area.x + column as f32 * width,
        y: area.y + line as f32 * height,
        width,
        height,
    };
    let all = (0..lines).flat_map(|line| (0..columns).map(move |column| (line, column)));
    all.map(|(line, column)| cell(line, column)).collect()
}
