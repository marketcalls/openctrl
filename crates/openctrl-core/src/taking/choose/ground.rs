//! What lies under the area: the displays and the windows on them.

use crate::screen::Place;
use crate::spoken::plain_words;
use crate::spoken::usual::sounds_like;
use crate::taking::ShownWindow;
use crate::taking::shot::shared;

/// Less of a window is no more than an edge that looks out from behind another one, in points.
const SEEN: f32 = 24.0;
/// So near to an edge a corner is still on the display inside.
pub(in crate::taking) const INSIDE: f32 = 0.05;

/// A display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// In units of the system.
    pub place: Place,
    /// Units for one point. Always 1 on macOS.
    pub unit: f32,
    /// Pixels for one unit. Always 1 on Windows.
    pub pixels: f32,
}

impl Screen {
    /// The same in points, which begin to count in its corner.
    fn in_points(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let Place {
            x: left, y: top, ..
        } = self.place;
        (left + (x - left) / self.unit, top + (y - top) / self.unit)
    }

    /// This place in points.
    fn place_in_points(&self) -> Place {
        Place {
            width: self.place.width / self.unit,
            height: self.place.height / self.unit,
            ..self.place
        }
    }

    fn in_units(&self, place: Place) -> Place {
        let Place { x, y, .. } = self.place;
        Place {
            x: x + (place.x - x) * self.unit,
            y: y + (place.y - y) * self.unit,
            width: place.width * self.unit,
            height: place.height * self.unit,
        }
    }

    fn out_of_points(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let Place {
            x: left, y: top, ..
        } = self.place;
        (left + (x - left) * self.unit, top + (y - top) * self.unit)
    }
}

/// How far this point is from a place.
pub(in crate::taking) fn distance(place: Place, (x, y): (f32, f32)) -> f32 {
    let beyond = |at: f32, from: f32, size: f32| (from - at).max(at - from - size).max(0.0);
    beyond(x, place.x, place.width).hypot(beyond(y, place.y, place.height))
}

/// A window that a person can see.
#[derive(Clone, Debug)]
struct Framed {
    /// By which the system knows it.
    number: u64,
    app: String,
    title: String,
    /// Only what is on the screen.
    place: Place,
    /// The largest piece of it that nothing lies over.
    free: Place,
}

/// The number of a window and the corner where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub number: usize,
    pub at: (f32, f32),
}

#[derive(Clone, Debug)]
pub struct Ground {
    /// At least one.
    screens: Vec<Screen>,
    /// Where the person is.
    here: usize,
    /// From the front to the back, and the first one has the number 1.
    windows: Vec<Framed>,
    all: Place,
}

impl Ground {
    pub fn new(mut screens: Vec<Screen>, here: usize, windows: &[ShownWindow]) -> Ground {
        if screens.is_empty() {
            // Nobody can draw on that, and nothing divides by it.
            screens.push(Screen {
                place: Place::default(),
                unit: 1.0,
                pixels: 1.0,
            });
        }
        let places = screens.iter().map(|it| it.place);
        let mut ground = Ground {
            here: here.min(screens.len() - 1),
            all: places.reduce(around).unwrap_or_default(),
            screens,
            windows: Vec::new(),
        };
        let mut above: Vec<Place> = Vec::new();
        for window in windows {
            let Some(place) = ground.seen(ground.in_units(window.place)) else {
                continue;
            };
            let free = without(place, &above);
            above.push(place);
            let size = |it: &Place| it.width * it.height;
            let free = free.into_iter().max_by(|a, b| size(a).total_cmp(&size(b)));
            let least = SEEN * ground.screens[ground.here(Some(place))].unit;
            let free = free.filter(|it| it.width >= least && it.height >= least);
            if let Some(free) = free.filter(|_| !window.is_beside) {
                ground.windows.push(Framed {
                    number: window.number,
                    app: window.app.name.clone(),
                    title: window.title.clone(),
                    place: super::change::rounded(place),
                    free,
                });
            }
        }
        ground
    }

    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    /// Around all displays. Between them there can be a corner that belongs to none.
    pub fn all(&self) -> Place {
        self.all
    }

    pub fn place_of(&self, screen: usize) -> Place {
        self.screens[screen].place
    }

    /// The display with the largest part of the area. Without one it is where the person is.
    pub fn here(&self, area: Option<Place>) -> usize {
        let on = |it: &Screen| {
            let both = shared(it.place, area?)?;
            Some(both.width * both.height)
        };
        let shares = self.screens.iter().map(on).enumerate();
        let shares = shares.filter_map(|(at, share)| Some((at, share?)));
        // The first one of two that have the same.
        let most = shares.reduce(|a, b| if b.1 > a.1 { b } else { a });
        most.map_or(self.here, |(at, _)| at)
    }

    /// Where a display is in the list. People count from 1.
    pub fn display(&self, number: Option<usize>) -> Result<usize, String> {
        let Some(number) = number else {
            return Ok(self.here);
        };
        let found = number.checked_sub(1).filter(|at| *at < self.screens.len());
        found.ok_or_else(|| match self.screens.len() {
            1 => "There is only one screen. Say “the whole screen”.".into(),
            count => format!("There are {count} screens. Say “screen one” or “the whole screen”."),
        })
    }

    pub fn window(&self, number: usize) -> Result<Place, String> {
        self.window_with(number).map(|(place, _)| place)
    }

    /// Where it is, and the number by which the system knows it.
    pub fn window_with(&self, number: usize) -> Result<(Place, u64), String> {
        let found = number.checked_sub(1).and_then(|at| self.windows.get(at));
        found
            .map(|it| (it.place, it.number))
            .ok_or_else(|| match self.windows.len() {
                0 => super::NO_WINDOW.into(),
                1 => "There is only one window. Say “window one”.".into(),
                count => format!("There are {count} windows. Each one shows its number."),
            })
    }

    /// Around all of them, in whatever order they were named.
    pub fn windows(&self, first: usize, last: usize) -> Result<Place, String> {
        let (low, high) = (first.min(last), first.max(last));
        let (from, to) = (self.window(low)?, self.window(high)?);
        Ok(around(from, to))
    }

    pub fn in_front(&self) -> Option<Place> {
        self.windows.first().map(|it| it.place)
    }

    /// The numbers of the windows of this app, or else those with the words in their title.
    pub fn named(&self, name: &str) -> Vec<usize> {
        let wanted = plain_words(name);
        let has = |text: &str| {
            let words = plain_words(text);
            let is_in = |word: &String| {
                words
                    .iter()
                    .any(|it| it == word || sounds_like(word, it).is_some())
            };
            !wanted.is_empty() && wanted.iter().all(is_in)
        };
        let of = |text: fn(&Framed) -> &str| -> Vec<usize> {
            let all = self.windows.iter().enumerate();
            let fits = all.filter(|(_, it)| has(text(it)));
            fits.map(|(at, _)| at + 1).collect()
        };
        let apps = of(|it| &it.app);
        match apps.is_empty() {
            true => of(|it| &it.title),
            false => apps,
        }
    }

    pub fn unknown(&self, name: &str) -> String {
        match self.windows.is_empty() {
            true => super::NO_WINDOW.into(),
            false => format!("I see no window “{name}”. Say “window one”, or another number."),
        }
    }

    pub fn numbers(&self) -> Vec<Number> {
        let all = self.windows.iter().enumerate();
        all.map(|(at, it)| Number {
            number: at + 1,
            at: (it.free.x, it.free.y),
        })
        .collect()
    }

    /// The window that one sees at this point.
    pub fn window_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        let at = self.windows.iter().position(|it| it.place.has(x, y))?;
        Some(at + 1)
    }

    /// The lines that an area can lie along: the edges of the windows and of the displays. Left and right ones, each with the piece
    /// of the height that it has, and then the same for above and below.
    pub fn edges(&self) -> [Vec<Edge>; 2] {
        let windows = self.windows.iter().map(|it| it.place);
        let places = windows.chain(self.screens.iter().map(|it| it.place));
        let (mut across, mut down) = (Vec::new(), Vec::new());
        for place in places {
            let (right, bottom) = (place.x + place.width, place.y + place.height);
            across.extend([place.x, right].map(|at| Edge {
                at,
                from: place.y,
                to: bottom,
            }));
            down.extend([place.y, bottom].map(|at| Edge {
                at,
                from: place.x,
                to: right,
            }));
        }
        [across, down]
    }

    pub fn pixels(&self, area: Place) -> (u32, u32) {
        let pixels = self.screens[self.here(Some(area))].pixels;
        let count = |side: f32| (side * pixels).round() as u32;
        (count(area.width), count(area.height))
    }

    /// Only the part of it that is on the screen.
    pub fn seen(&self, place: Place) -> Option<Place> {
        let parts = self.screens.iter();
        let parts = parts.filter_map(|it| shared(it.place, place));
        parts.reduce(around)
    }

    /// Of something that a system or an app has measured in points. The display with most of it says how large a point is.
    pub fn in_units(&self, place: Place) -> Place {
        let share = |it: &Screen| {
            let both = shared(it.place_in_points(), place);
            both.map_or(0.0, |it| it.width * it.height)
        };
        let most = self.screens.iter().reduce(|a, b| {
            let is_more = share(b) > share(a);
            if is_more { b } else { a }
        });
        most.map_or(place, |it| it.in_units(place))
    }

    /// Each corner counts on the display that it is on, as the camera reads it again. See [`What::Area`](crate::taking::What::Area).
    pub fn in_points(&self, area: Place) -> Place {
        self.by_corners(area, |it| it.place, Screen::in_points)
    }

    /// The other way round, for an area that comes back.
    pub fn out_of_points(&self, area: Place) -> Place {
        self.by_corners(area, Screen::place_in_points, Screen::out_of_points)
    }

    fn by_corners(
        &self,
        area: Place,
        place: impl Fn(&Screen) -> Place,
        counts: impl Fn(&Screen, (f32, f32)) -> (f32, f32),
    ) -> Place {
        let nearest = |point: (f32, f32)| {
            let far = |it: &&Screen| distance(place(it), point);
            self.screens
                .iter()
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                .unwrap_or(&self.screens[0])
        };
        let (right, bottom) = (area.x + area.width, area.y + area.height);
        let first = nearest((area.x + INSIDE, area.y + INSIDE));
        let first = counts(first, (area.x, area.y));
        let last = nearest((right - INSIDE, bottom - INSIDE));
        let last = counts(last, (right, bottom));
        Place {
            x: first.0,
            y: first.1,
            width: last.0 - first.0,
            height: last.1 - first.1,
        }
    }
}

/// One side of a window or a display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub at: f32,
    pub from: f32,
    pub to: f32,
}

/// The smallest place with both.
pub fn around(a: Place, b: Place) -> Place {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Place {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

/// The pieces that are left if these lie over it.
fn without(place: Place, above: &[Place]) -> Vec<Place> {
    above.iter().fold(vec![place], |pieces, above| {
        let left = |it: Place| cut(it, *above);
        pieces.into_iter().flat_map(left).collect()
    })
}

fn cut(it: Place, above: Place) -> Vec<Place> {
    let Some(hole) = shared(it, above) else {
        return vec![it];
    };
    let (right, bottom) = (it.x + it.width, it.y + it.height);
    let (from, to) = (hole.x + hole.width, hole.y + hole.height);
    let pieces = [
        // Above and below over the whole width, and the rest at the sides.
        Place {
            height: hole.y - it.y,
            ..it
        },
        Place {
            y: to,
            height: bottom - to,
            ..it
        },
        Place {
            y: hole.y,
            width: hole.x - it.x,
            height: hole.height,
            ..it
        },
        Place {
            x: from,
            y: hole.y,
            width: right - from,
            height: hole.height,
        },
    ];
    let is_there = |it: &Place| it.width >= 1.0 && it.height >= 1.0;
    pieces.into_iter().filter(is_there).collect()
}
