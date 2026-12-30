//! Where each part of a sketch stands. Everything here counts in points from the top left corner of the display.

use crate::place::{Display, on};
use gpui::{Bounds, Pixels, Point, Size, point, px, size};
use openctrl_core::drawing::Spot;
use openctrl_core::screen::Place;
use openctrl_core::sketch::{BOARD, Board, Color, Corner, Drawn, Mark, Shape};

/// A mark leaves what it is about free.
const AROUND: Pixels = px(5.0);
/// Between a mark and its words.
const GAP: Pixels = px(6.0);
/// From the edge of the display to a board.
const FROM_EDGE: Pixels = px(24.0);
/// How far an arrow goes if nobody said from where.
const REACH: (f32, f32) = (96.0, 64.0);
/// For the thickness of a line at the edge of the window.
const ROOM: Pixels = px(8.0);

const WIDEST: Pixels = px(240.0);
pub const BESIDE_WORDS: Pixels = px(9.0);
const ABOVE_WORDS: Pixels = px(4.0);

pub const PADDING: Pixels = px(20.0);
pub const BETWEEN: Pixels = px(12.0);
pub const HINT: Pixels = px(18.0);

/// How large a text is, for the layout and for the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Label,
    Title,
    Text,
}

impl Kind {
    /// Of a letter and of a line.
    pub fn size(self) -> (Pixels, Pixels) {
        match self {
            Kind::Label => (px(13.0), px(18.0)),
            Kind::Title => (px(15.0), px(20.0)),
            Kind::Text => (px(14.0), px(20.0)),
        }
    }
}

/// What a text takes if it can be this wide at most.
pub type Measure<'a> = &'a dyn Fn(&str, Kind, Pixels) -> Size<Pixels>;

#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Frame(Bounds<Pixels>),
    Circle(Bounds<Pixels>),
    Arrow {
        from: Point<Pixels>,
        to: Point<Pixels>,
    },
    Lines(Vec<Vec<Point<Pixels>>>),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub place: Bounds<Pixels>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub form: Form,
    pub color: Color,
    pub label: Option<Label>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub place: Bounds<Pixels>,
    pub title: String,
    /// The part that is drawn on, if there is a drawing.
    pub drawing: Option<Bounds<Pixels>>,
    pub pieces: Vec<Piece>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// In units of the system.
    pub window: Bounds<Pixels>,
    /// The corner of the window.
    pub corner: Point<Pixels>,
    pub marks: Vec<Piece>,
    pub card: Option<Card>,
}

impl Layout {
    pub fn nothing() -> Layout {
        Layout {
            window: Bounds::default(),
            corner: Point::default(),
            marks: Vec::new(),
            card: None,
        }
    }

    /// Nothing if there is no display, or if nothing of it can be seen there.
    pub fn of(displays: &[Display], drawn: &Drawn, measure: Measure) -> Option<Layout> {
        let marks = &drawn.sketch.marks;
        let about = marks.iter().find_map(|mark| mark.shape.at().copied());
        let about = drawn.window.filter(|it| it.width > 0.0).or(about);
        let has_it = |display: &&Display| {
            about.is_some_and(|it| display.all.contains(&on(display, it).center()))
        };
        let display = displays.iter().find(has_it).or(displays.first())?;
        let scale = display.scale;
        let first = display.all.origin;
        let in_points = |it: Bounds<Pixels>| {
            let corner = (it.origin - first).map(|side| side / scale);
            Bounds::new(corner, it.size.map(|side| side / scale))
        };
        let (all, area) = (in_points(display.all), in_points(display.area));
        let here = |it: Place| in_points(on(display, it));
        let mut marks = Marks {
            all,
            taken: Vec::new(),
            measure,
        }
        .place(marks, here);
        marks.retain(|piece| all.intersects(&piece.bounds()));
        let covers = |place: &Bounds<Pixels>| {
            let shared = |other: Bounds<Pixels>| {
                let both = place.intersect(&other).size;
                let (width, height) = (
                    f32::from(both.width).max(0.0),
                    f32::from(both.height).max(0.0),
                );
                width * height
            };
            let window = drawn.window.map(here);
            // What fills the window is only what everything else stands on.
            let is_thing = |it: &Bounds<Pixels>| {
                window.is_none_or(|window| {
                    it.size.width * 2.0 < window.size.width
                        || it.size.height * 4.0 < window.size.height
                })
            };
            let things = drawn.things.iter().map(|it| here(*it)).filter(is_thing);
            let marked = marks.iter().map(|piece| shared(piece.bounds()));
            marked.sum::<f32>() * 100.0
                + things.map(shared).sum::<f32>()
                + window.map_or(0.0, shared) * 0.1
        };
        let board = drawn.sketch.board.as_ref();
        let card = board.map(|board| Card::of(board, area, covers, measure));
        let window = marks
            .iter()
            .map(Piece::bounds)
            .chain(card.as_ref().map(|card| card.place));
        let window = window.reduce(|one, other| one.union(&other))?;
        let window = window.dilate(ROOM).intersect(&all);
        Some(Layout {
            window: Bounds::new(
                first + window.origin.map(|side| side * scale),
                window.size.map(|side| side * scale),
            ),
            corner: window.origin,
            marks,
            card,
        })
    }
}

impl Piece {
    fn bounds(&self) -> Bounds<Pixels> {
        let form = match &self.form {
            Form::Frame(it) | Form::Circle(it) => Some(*it),
            Form::Arrow { from, to } => Some(around([*from, *to].iter())),
            Form::Lines(lines) => Some(around(lines.iter().flatten())),
            Form::Nothing => None,
        };
        let label = self.label.as_ref().map(|label| label.place);
        let both = form.into_iter().chain(label);
        both.reduce(|one, other| one.union(&other))
            .unwrap_or_default()
    }
}

/// The marks on what is there. Their words stand on a small ground of their own.
struct Marks<'a> {
    all: Bounds<Pixels>,
    /// Where the words of the next mark would hide something.
    taken: Vec<Bounds<Pixels>>,
    measure: Measure<'a>,
}

impl Marks<'_> {
    fn place(
        mut self,
        marks: &[Mark<Place>],
        here: impl Fn(Place) -> Bounds<Pixels>,
    ) -> Vec<Piece> {
        let about = marks.iter().filter_map(|mark| mark.shape.at());
        self.taken = about.map(|it| here(*it).dilate(AROUND)).collect();
        let spot = |(x, y): Spot| {
            here(Place {
                x,
                y,
                ..Place::default()
            })
            .origin
        };
        let pieces = marks.iter().map(|mark| {
            let (form, label) = match &mark.shape {
                Shape::Frame(at) | Shape::Circle(at) => {
                    let at = here(*at).dilate(AROUND);
                    let label = self.beside(at, &mark.words);
                    let form = match mark.shape {
                        Shape::Frame(_) => Form::Frame(at),
                        _ => Form::Circle(at),
                    };
                    (form, label)
                }
                Shape::Arrow { from, to } => self.arrow(from.map(spot), here(*to), &mark.words),
                Shape::Lines(lines) => {
                    let line = |line: &Vec<Spot>| line.iter().copied().map(spot).collect();
                    let lines: Vec<Vec<_>> = lines.iter().map(line).collect();
                    let label = self.beside(around(lines.iter().flatten()), &mark.words);
                    (Form::Lines(lines), label)
                }
                Shape::Words(at) => {
                    let size = self.size(&mark.words);
                    let place = inside(self.all, Bounds::new(spot(*at), size));
                    (Form::Nothing, Some(self.takes(&mark.words, place)))
                }
            };
            Piece {
                form,
                color: mark.color,
                label,
            }
        });
        pieces.collect()
    }

    /// With the ground around them.
    fn size(&self, words: &str) -> Size<Pixels> {
        let measured = |widest| (self.measure)(words, Kind::Label, widest);
        let mut text = measured(WIDEST);
        if text.height > Kind::Label.size().1 {
            // As narrow as it can be without one more row.
            let narrower = (14..24).map(|tens| measured(px(tens as f32 * 10.0)));
            text = { narrower }
                .find(|it| it.height == text.height)
                .unwrap_or(text);
        }
        size(
            text.width + BESIDE_WORDS * 2.0,
            text.height + ABOVE_WORDS * 2.0,
        )
    }

    fn takes(&mut self, words: &str, place: Bounds<Pixels>) -> Label {
        self.taken.push(place);
        Label {
            text: words.into(),
            place,
        }
    }

    fn is_free(&self, place: &Bounds<Pixels>) -> bool {
        place.is_contained_within(&self.all) && !self.taken.iter().any(|it| it.intersects(place))
    }

    /// Below it, or where there is room.
    fn beside(&mut self, at: Bounds<Pixels>, words: &str) -> Option<Label> {
        if words.is_empty() {
            return None;
        }
        let size = self.size(words);
        let corners = [
            point(at.left(), at.bottom() + GAP),
            point(at.left(), at.top() - GAP - size.height),
            point(at.right() + GAP, at.top()),
            point(at.left() - GAP - size.width, at.top()),
            point(at.right() - size.width, at.bottom() + GAP),
            point(at.right() - size.width, at.top() - GAP - size.height),
        ];
        let mut places = corners.map(|corner| Bounds::new(corner, size)).into_iter();
        let place = places.clone().find(|it| self.is_free(it));
        // Then rather on something else than out of sight.
        let place = place.or(places.next().map(|it| inside(self.all, it)))?;
        Some(self.takes(words, place))
    }

    /// Its words stand where it begins.
    fn arrow(
        &mut self,
        from: Option<Point<Pixels>>,
        to: Bounds<Pixels>,
        words: &str,
    ) -> (Form, Option<Label>) {
        let size = match words.is_empty() {
            true => Size::default(),
            false => self.size(words),
        };
        let around = |middle: Point<Pixels>| {
            let corner = point(middle.x - size.width / 2.0, middle.y - size.height / 2.0);
            Bounds::new(corner, size)
        };
        let to = to.dilate(AROUND);
        let from = from.unwrap_or_else(|| {
            // Towards the middle of the display there is the most room.
            let (at, middle) = (to.center(), self.all.center());
            let right = if at.x < middle.x { 1.0 } else { -1.0 };
            let down = if at.y < middle.y { 1.0 } else { -1.0 };
            let ways = [
                (right, down),
                (-right, down),
                (right, -down),
                (-right, -down),
            ];
            let away = |(right, down): (f32, f32)| {
                let across = to.size.width / 2.0 + px(REACH.0) + size.width / 2.0;
                let along = to.size.height / 2.0 + px(REACH.1) + size.height / 2.0;
                point(
                    at.x + across.min(self.all.size.width / 3.0) * right,
                    at.y + along.min(self.all.size.height / 3.0) * down,
                )
            };
            let mut ends = ways.map(away).into_iter();
            let free = ends.clone().find(|end| self.is_free(&around(*end)));
            free.or(ends.next()).unwrap_or_default()
        });
        let label = (!words.is_empty()).then(|| {
            let place = inside(self.all, around(from));
            self.takes(words, place)
        });
        let start = label
            .as_ref()
            .map_or(Bounds::new(from, Size::default()), |label| {
                label.place.dilate(GAP / 2.0)
            });
        let form = Form::Arrow {
            from: edge(start, to.center()),
            to: edge(to, start.center()),
        };
        (form, label)
    }
}

impl Card {
    fn of(
        board: &Board,
        area: Bounds<Pixels>,
        covers: impl Fn(&Bounds<Pixels>) -> f32,
        measure: Measure,
    ) -> Card {
        let width = px(BOARD.0);
        let mut below = PADDING;
        if !board.title.is_empty() {
            below += measure(&board.title, Kind::Title, width).height + BETWEEN;
        }
        // Whatever is below the drawing comes up to it.
        let drawing = lowest(board).map(|low| {
            let drawing = Bounds::new(point(PADDING, below), size(width, low));
            below += low + BETWEEN;
            drawing
        });
        if !board.text.is_empty() {
            let lines = board.text.lines().map(|line| {
                let (indent, line) = without_dot(line);
                measure(line, Kind::Text, width - indent)
                    .height
                    .max(Kind::Text.size().1)
            });
            below += lines.fold(px(0.0), |all, line| all + line) + BETWEEN;
        }
        let size = size(width + PADDING * 2.0, below + HINT + PADDING - px(6.0));
        let room = area.dilate(-FROM_EDGE);
        let size = size.min(&room.size);
        let at = |corner: Corner| {
            let (left, top) = (room.left(), room.top());
            let (right, bottom) = (room.right() - size.width, room.bottom() - size.height);
            let corner = match corner {
                Corner::TopLeft => point(left, top),
                Corner::TopRight => point(right, top),
                Corner::BottomLeft => point(left, bottom),
                Corner::BottomRight => point(right, bottom),
            };
            Bounds::new(corner, size)
        };
        const ALL: [Corner; 4] = [
            Corner::TopRight,
            Corner::TopLeft,
            Corner::BottomRight,
            Corner::BottomLeft,
        ];
        let place = board.corner.map(at).unwrap_or_else(|| {
            let places = ALL.map(at).into_iter();
            let least = places.min_by(|one, other| covers(one).total_cmp(&covers(other)));
            least.unwrap_or_default()
        });
        let drawing = drawing.map(|it| it + place.origin);
        let corner = drawing.map_or(place.origin, |it| it.origin);
        let marks = board.marks.iter();
        Card {
            place,
            title: board.title.clone(),
            drawing,
            pieces: marks.map(|mark| on_board(mark, corner, measure)).collect(),
            text: board.text.clone(),
        }
    }
}

/// How high the drawing is. Nothing if there is none.
fn lowest(board: &Board) -> Option<Pixels> {
    let low = |mark: &Mark<Place>| {
        let at = mark.shape.at().map(|at| at.y + at.height);
        let spots = mark.shape.spots().into_iter().map(|(_, y)| y);
        let words = matches!(mark.shape, Shape::Words(_)).then_some(Kind::Label.size().1);
        let low = at.into_iter().chain(spots).fold(0.0, f32::max);
        px(low) + words.unwrap_or_default()
    };
    let low = board
        .marks
        .iter()
        .map(low)
        .reduce(|one, other| one.max(other))?;
    Some((low + px(2.0)).min(px(BOARD.1)))
}

/// A line of a list begins with a dot, and all of its rows stand beside that.
pub fn without_dot(line: &str) -> (Pixels, &str) {
    let rest = ["- ", "* ", "\u{2022} "]
        .iter()
        .find_map(|dot| line.strip_prefix(dot));
    rest.map_or((px(0.0), line), |rest| (px(16.0), rest))
}

fn on_board(mark: &Mark<Place>, corner: Point<Pixels>, measure: Measure) -> Piece {
    let spot = |(x, y): Spot| corner + point(px(x), px(y));
    let place = |it: Place| Bounds::new(spot((it.x, it.y)), size(px(it.width), px(it.height)));
    let words = mark.words.as_str();
    let label = |place: Bounds<Pixels>| {
        (!words.is_empty()).then(|| Label {
            text: words.into(),
            place,
        })
    };
    // Its middle is there.
    let middle = |at: Point<Pixels>| {
        let size = measure(words, Kind::Label, px(BOARD.0) / 2.0);
        let ground = size + gpui::size(px(8.0), px(0.0));
        Bounds::new(at - point(ground.width / 2.0, ground.height / 2.0), ground)
    };
    let (form, label) = match &mark.shape {
        Shape::Frame(at) | Shape::Circle(at) => {
            let at = place(*at);
            let inner = at.size.width - px(8.0);
            let text = measure(words, Kind::Label, inner.max(px(1.0)));
            // A word is never cut in two.
            let whole = |word| measure(word, Kind::Label, px(BOARD.0)).width <= inner;
            let fits = text.height <= at.size.height && words.split_whitespace().all(whole);
            // A narrow bar of a chart has its number above it.
            let above = || {
                let size = middle(at.center()).size;
                let top = (at.top() - size.height - px(2.0)).max(corner.y);
                Bounds::new(point(at.center().x - size.width / 2.0, top), size)
            };
            let form = match mark.shape {
                Shape::Frame(_) => Form::Frame(at),
                _ => Form::Circle(at),
            };
            (form, label(if fits { at } else { above() }))
        }
        Shape::Arrow { from, to } => {
            let from = from.map(spot).unwrap_or(corner);
            let to = place(*to).origin;
            let between = point((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
            (Form::Arrow { from, to }, label(middle(between)))
        }
        Shape::Lines(lines) => {
            let line = |line: &Vec<Spot>| line.iter().copied().map(spot).collect();
            let lines: Vec<Vec<_>> = lines.iter().map(line).collect();
            // Where the last one ends.
            let end = lines.last().and_then(|line| line.last()).copied();
            let size = middle(corner).size;
            let end = end
                .map(|end| Bounds::new(end - point(size.width / 2.0, size.height + px(4.0)), size));
            (Form::Lines(lines), end.and_then(label))
        }
        Shape::Words(at) => {
            let at = spot(*at);
            let right = corner.x + px(BOARD.0) - at.x;
            let size = measure(words, Kind::Label, right.max(px(40.0)));
            (Form::Nothing, label(Bounds::new(at, size)))
        }
    };
    Piece {
        form,
        color: mark.color,
        label,
    }
}

fn around<'a>(points: impl Iterator<Item = &'a Point<Pixels>>) -> Bounds<Pixels> {
    let mut points = points.map(|it| Bounds::new(*it, Size::default()));
    let first = points.next().unwrap_or_default();
    points.fold(first, |all, it| {
        Bounds::from_corners(
            all.origin.min(&it.origin),
            all.bottom_right().max(&it.origin),
        )
    })
}

/// Moved only as far as needed.
fn inside(all: Bounds<Pixels>, it: Bounds<Pixels>) -> Bounds<Pixels> {
    let side = |at: Pixels, long: Pixels, from: Pixels, to: Pixels| at.min(to - long).max(from);
    let corner = point(
        side(it.left(), it.size.width, all.left(), all.right()),
        side(it.top(), it.size.height, all.top(), all.bottom()),
    );
    Bounds::new(corner, it.size)
}

/// Where a line from the middle of this place to there leaves it.
fn edge(place: Bounds<Pixels>, there: Point<Pixels>) -> Point<Pixels> {
    let middle = place.center();
    let (x, y) = (f32::from(there.x - middle.x), f32::from(there.y - middle.y));
    let share = |half: Pixels, way: f32| match way.abs() > f32::EPSILON {
        true => f32::from(half) / way.abs(),
        false => f32::INFINITY,
    };
    let part = share(place.size.width / 2.0, x)
        .min(share(place.size.height / 2.0, y))
        .min(1.0);
    point(middle.x + px(x * part), middle.y + px(y * part))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::sketch::Sketch;

    /// Every letter is 7 points wide.
    fn measure(text: &str, kind: Kind, widest: Pixels) -> Size<Pixels> {
        let wide = px(text.chars().count() as f32 * 7.0);
        let rows = (f32::from(wide) / f32::from(widest)).ceil().max(1.0);
        size(wide.min(widest), kind.size().1 * rows)
    }

    fn at(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    fn display() -> Display {
        Display {
            area: at(0.0, 30.0, 1500.0, 800.0),
            all: at(0.0, 0.0, 1500.0, 900.0),
            scale: 1.0,
        }
    }

    fn mark(shape: Shape<Place>, words: &str) -> Mark<Place> {
        Mark {
            shape,
            color: Color::Pink,
            words: words.into(),
        }
    }

    fn drawn(marks: Vec<Mark<Place>>, board: Option<Board>) -> Drawn {
        Drawn {
            sketch: Sketch { marks, board },
            window: Some(place(100.0, 100.0, 800.0, 600.0)),
            things: vec![],
        }
    }

    fn laid_out(marks: Vec<Mark<Place>>) -> Layout {
        Layout::of(&[display()], &drawn(marks, None), &measure).unwrap()
    }

    fn label(piece: &Piece) -> Bounds<Pixels> {
        piece.label.as_ref().unwrap().place
    }

    #[test]
    fn a_frame_stands_around_a_control_and_its_words_below_it() {
        let about = place(300.0, 200.0, 80.0, 30.0);
        let layout = laid_out(vec![mark(Shape::Frame(about), "Press this")]);
        assert_eq!(
            layout.marks[0].form,
            Form::Frame(at(295.0, 195.0, 90.0, 40.0))
        );
        assert_eq!(label(&layout.marks[0]), at(295.0, 241.0, 88.0, 26.0));
        // The window is no larger than all of it, with a little room.
        assert_eq!(layout.window, at(287.0, 187.0, 106.0, 88.0));
        assert_eq!(layout.corner, layout.window.origin);
        assert_eq!(layout.card, None);
    }

    /// One lonely word in the second one looks like a mistake.
    #[test]
    fn long_words_fill_their_rows_evenly() {
        let about = place(300.0, 200.0, 80.0, 30.0);
        let wide = |letters: usize| {
            let layout = laid_out(vec![mark(Shape::Frame(about), &"x".repeat(letters))]);
            label(&layout.marks[0]).size
        };
        assert_eq!(wide(34), size(px(256.0), px(26.0)));
        assert_eq!(wide(36), size(px(158.0), px(44.0)));
        assert_eq!(wide(60), size(px(228.0), px(44.0)));
        assert_eq!(wide(110).height, px(80.0));
    }

    /// At the edge of the display, and between two marks that lie close together.
    #[test]
    fn words_never_stand_on_another_mark_or_out_of_sight() {
        let low = place(300.0, 860.0, 80.0, 30.0);
        let layout = laid_out(vec![mark(Shape::Frame(low), "Press this")]);
        assert!(label(&layout.marks[0]).bottom() <= px(855.0));
        let right = place(1440.0, 200.0, 50.0, 30.0);
        let layout = laid_out(vec![mark(Shape::Circle(right), "Press this one first")]);
        assert!(label(&layout.marks[0]).right() <= px(1500.0));
        let rows = (0..4).map(|row| place(300.0, 200.0 + 44.0 * row as f32, 80.0, 30.0));
        let marks: Vec<_> = rows
            .map(|row| mark(Shape::Frame(row), "This one"))
            .collect();
        let layout = laid_out(marks);
        let mut places: Vec<_> = layout.marks.iter().map(label).collect();
        places.extend(layout.marks.iter().map(|piece| match piece.form {
            Form::Frame(at) => at,
            _ => panic!(),
        }));
        for (number, one) in places.iter().enumerate() {
            let others = places[..number].iter();
            assert_eq!(
                others.filter(|it| it.intersects(one)).count(),
                0,
                "{number}"
            );
        }
    }

    #[test]
    fn an_arrow_ends_at_the_edge_of_what_it_points_to() {
        let to = place(300.0, 200.0, 80.0, 30.0);
        let from = Some((340.0, 400.0));
        let layout = laid_out(vec![mark(Shape::Arrow { from, to }, "")]);
        let straight = Form::Arrow {
            from: point(px(340.0), px(400.0)),
            to: point(px(340.0), px(235.0)),
        };
        assert_eq!(layout.marks[0].form, straight);
        // With words, it begins at the edge of those.
        let layout = laid_out(vec![mark(Shape::Arrow { from, to }, "Here")]);
        assert_eq!(
            label(&layout.marks[0]).center(),
            point(px(340.0), px(400.0))
        );
        let Form::Arrow { from, .. } = layout.marks[0].form else {
            panic!()
        };
        assert_eq!(from.y, label(&layout.marks[0]).top() - px(3.0));
    }

    /// Nobody said from where.
    #[test]
    fn an_arrow_comes_from_where_there_is_room() {
        for (x, y) in [
            (5.0, 5.0),
            (1400.0, 5.0),
            (5.0, 860.0),
            (1400.0, 860.0),
            (700.0, 400.0),
        ] {
            let to = place(x, y, 80.0, 30.0);
            let from = None;
            let layout = laid_out(vec![mark(Shape::Arrow { from, to }, "This is the one")]);
            let words = label(&layout.marks[0]);
            assert!(
                words.is_contained_within(&display().all),
                "{x} {y}: {words:?}"
            );
            let Form::Arrow { from, to } = layout.marks[0].form else {
                panic!()
            };
            let long = f32::from(to.x - from.x).hypot((to.y - from.y).into());
            assert!((40.0..250.0).contains(&long), "{x} {y}: {long}");
        }
    }

    #[test]
    fn everything_stands_at_the_same_place_on_a_display_with_another_scale() {
        // As Windows counts: its corner in pixels, and everything on it larger.
        let second = Display {
            area: at(1500.0, 0.0, 3000.0, 1700.0),
            all: at(1500.0, 0.0, 3000.0, 1800.0),
            scale: 2.0,
        };
        let about = place(1600.0, 100.0, 80.0, 30.0);
        let words = Shape::Words((1600.0, 300.0));
        let mut drawn = drawn(
            vec![mark(Shape::Frame(about), ""), mark(words, "Hello")],
            None,
        );
        drawn.window = Some(place(1500.0, 0.0, 900.0, 600.0));
        let layout = Layout::of(&[display(), second], &drawn, &measure).unwrap();
        assert_eq!(
            layout.marks[0].form,
            Form::Frame(at(95.0, 95.0, 90.0, 40.0))
        );
        assert_eq!(label(&layout.marks[1]).origin, point(px(100.0), px(300.0)));
        assert_eq!(layout.corner, point(px(87.0), px(87.0)));
        assert_eq!(layout.window.origin, point(px(1674.0), px(174.0)));
        assert_eq!(layout.window.size.width, (px(98.0) + px(8.0)) * 2.0);
    }

    fn rules() -> Board {
        Board {
            title: "Rules".into(),
            text: "- Buy low\n- Sell high".into(),
            ..Board::default()
        }
    }

    #[test]
    fn a_board_goes_where_it_covers_the_least() {
        let board = |things: Vec<Place>, window: Option<Place>, marks| {
            let drawn = Drawn {
                window,
                things,
                ..drawn(marks, Some(rules()))
            };
            Layout::of(&[display()], &drawn, &measure)
                .unwrap()
                .card
                .unwrap()
                .place
        };
        // Beside the window.
        let left = Some(place(0.0, 30.0, 900.0, 800.0));
        assert_eq!(board(vec![], left, vec![]).right(), px(1476.0));
        let right = Some(place(600.0, 30.0, 900.0, 800.0));
        assert_eq!(board(vec![], right, vec![]).left(), px(24.0));
        // The window fills the display, so away from what is in it.
        let all = Some(place(0.0, 30.0, 1500.0, 800.0));
        let video = place(1000.0, 40.0, 400.0, 300.0);
        let first = board(vec![video], all, vec![]);
        assert_eq!((first.left(), first.top()), (px(24.0), px(54.0)));
        // A page is no thing. It is everywhere.
        let page = place(0.0, 30.0, 1500.0, 800.0);
        assert_eq!(board(vec![page, video], all, vec![]), first);
        // And never on a mark.
        let marked = vec![mark(Shape::Frame(place(100.0, 100.0, 80.0, 30.0)), "This")];
        let now = board(vec![video], all, marked);
        assert_eq!(now.bottom(), px(830.0 - 24.0));
        // Not even if there is much more in every other corner.
        let corners = [(1000.0, 40.0), (100.0, 500.0), (1000.0, 500.0)];
        let full = corners.map(|(x, y)| place(x, y, 400.0, 300.0)).to_vec();
        assert_eq!(board(full.clone(), all, vec![]), first);
        let marked = vec![mark(Shape::Frame(place(100.0, 100.0, 80.0, 30.0)), "This")];
        assert_ne!(board(full, all, marked), first);
        let mut there = rules();
        there.corner = Some(Corner::BottomLeft);
        let layout = Layout::of(&[display()], &drawn(vec![], Some(there)), &measure).unwrap();
        let card = layout.card.unwrap().place;
        assert_eq!((card.left(), card.bottom()), (px(24.0), px(806.0)));
    }

    #[test]
    fn a_board_is_as_high_as_what_is_on_it_and_never_higher_than_the_display() {
        let height = |board: Board| {
            let layout = Layout::of(&[display()], &drawn(vec![], Some(board)), &measure);
            layout.unwrap().card.unwrap().place.size.height
        };
        let short = height(rules());
        let mut more = rules();
        more.text += "\n- Wait";
        assert_eq!(height(more.clone()), short + px(20.0));
        more.marks = vec![mark(Shape::Frame(place(0.0, 0.0, 100.0, 90.0)), "A")];
        assert_eq!(height(more), short + px(20.0) + px(92.0) + BETWEEN);
        let long = Board {
            marks: vec![mark(Shape::Frame(place(0.0, 0.0, 440.0, 280.0)), "A")],
            text: ["a".repeat(120).as_str(); 12].join("\n"),
            ..rules()
        };
        assert_eq!(height(long), px(800.0 - 48.0));
    }

    #[test]
    fn on_a_board_words_stand_in_a_box_and_above_a_narrow_one() {
        let marks = vec![
            mark(Shape::Frame(place(10.0, 60.0, 120.0, 40.0)), "Order"),
            mark(Shape::Frame(place(200.0, 60.0, 20.0, 100.0)), "4,200"),
            mark(
                Shape::Arrow {
                    from: Some((130.0, 80.0)),
                    to: place(200.0, 80.0, 0.0, 0.0),
                },
                "",
            ),
            // Two rows would stand out of it.
            mark(
                Shape::Frame(place(300.0, 60.0, 120.0, 20.0)),
                "One two three four five",
            ),
        ];
        let board = Board { marks, ..rules() };
        let layout = Layout::of(&[display()], &drawn(vec![], Some(board)), &measure).unwrap();
        let card = layout.card.unwrap();
        let corner = card.drawing.unwrap().origin;
        assert_eq!(corner.x, card.place.left() + PADDING);
        let first = Bounds::new(
            corner + point(px(10.0), px(60.0)),
            size(px(120.0), px(40.0)),
        );
        assert_eq!(card.pieces[0].form, Form::Frame(first));
        assert_eq!(label(&card.pieces[0]), first);
        let above = label(&card.pieces[1]);
        assert_eq!(above.center().x, corner.x + px(210.0));
        assert!(above.bottom() < corner.y + px(60.0));
        assert_eq!(card.pieces[2].label, None);
        assert!(label(&card.pieces[3]).bottom() < corner.y + px(60.0));
        // The board alone is all that the window shows.
        assert_eq!(layout.window, card.place.dilate(ROOM));
    }

    #[test]
    fn without_a_display_nothing_is_drawn() {
        assert_eq!(
            Layout::of(&[], &drawn(vec![], Some(rules())), &measure),
            None
        );
        let away = mark(Shape::Frame(place(5000.0, 0.0, 10.0, 10.0)), "");
        assert_eq!(
            Layout::of(&[display()], &drawn(vec![away], None), &measure),
            None
        );
    }
}
