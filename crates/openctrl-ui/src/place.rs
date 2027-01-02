//! Where the bar is on the screen. Positions count from the top left of the first display, in the units of the system: points on
//! macOS, pixels on Windows. Sizes are always in points.

use crate::scene_view::ECHO;
use gpui::{App, Bounds, Global, Pixels, Point, Size, point, px, size};
use openctrl_core::{screen::Place, touch};

/// Of the bar and of every card.
pub const WIDTH: Pixels = px(420.0);

/// The bar with one line of text, and the room for the lines of finished steps.
pub const SMALLEST: Size<Pixels> = size(px(433.0), px(63.0));

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    /// The part that no menu bar, dock or task bar covers.
    pub area: Bounds<Pixels>,
    /// With those. An app in full screen covers them, and the pointer can rest there.
    pub all: Bounds<Pixels>,
    /// Units of the system per point. Always 1 on macOS.
    pub scale: f32,
}

/// Whether somebody has put the window elsewhere. The system may round a place to whole pixels, and that is nobody's doing.
pub fn is_elsewhere(now: Point<Pixels>, placed: Point<Pixels>) -> bool {
    const ONE: Pixels = px(1.0);
    let away = now - placed;
    away.x.abs().max(away.y.abs()) >= ONE
}

/// Where a person dragged the bar, in points from the top left of the display it was on.
pub type Moved = Option<Point<Pixels>>;

fn with_pointer(displays: &[Display], pointer: Point<Pixels>) -> Option<&Display> {
    let has_it = displays.iter().find(|d| d.all.contains(&pointer));
    has_it.or(displays.first())
}

/// The number of the display with this place, which is in units of the system.
pub fn display_at(displays: &[(u64, Display)], at: Point<Pixels>) -> Option<u64> {
    let (number, _) = displays.iter().find(|(_, it)| it.all.contains(&at))?;
    Some(*number)
}

/// The number of the display that a picture was taken from, or the most of it. Pictures count in points, also on Windows: each
/// display begins where it does in pixels, and is as large as in points.
pub fn display_of_picture(displays: &[(u64, Display)], picture: &Place) -> Option<u64> {
    let (left, top) = (picture.x, picture.y);
    let (right, bottom) = (left + picture.width, top + picture.height);
    let shared = |display: &Display| {
        let (corner, size) = (display.all.origin, display.all.size);
        let (x, y) = (f32::from(corner.x), f32::from(corner.y));
        let width = f32::from(size.width) / display.scale;
        let height = f32::from(size.height) / display.scale;
        let wide = right.min(x + width) - left.max(x);
        let high = bottom.min(y + height) - top.max(y);
        wide.max(0.0) * high.max(0.0)
    };
    let shared = displays.iter().map(|(number, it)| (*number, shared(it)));
    let most = shared.max_by(|(_, one), (_, other)| one.total_cmp(other))?;
    (most.1 > 0.0).then_some(most.0)
}

/// Where the window belongs when it opens: on the display with the pointer, or else on the first one.
pub fn open_at(displays: &[Display], pointer: Point<Pixels>, moved: Moved) -> Point<Pixels> {
    let Some(display) = with_pointer(displays, pointer) else {
        return Point::default();
    };
    let area = display.area;
    let from_corner = moved.unwrap_or_else(|| {
        // The bar itself is in the middle, a third from the top. The room for finished steps does not count.
        let left = (area.size.width / display.scale - WIDTH) / 2.0;
        point(left - ECHO, area.size.height / display.scale / 3.0 - ECHO)
    });
    let corner = area.origin + from_corner.map(|side| side * display.scale);
    inside(area, corner, in_units(SMALLEST, display.scale))
}

/// Where a window belongs while a person pulls it, and the scale there: under the pointer, and always whole on the display with the
/// pointer. Half on a second display with another scale, Windows would make it larger and smaller again and again.
///
/// `grip` is where they hold it, in points from its corner, and `size` is in points, too.
#[cfg(any(target_os = "windows", test))]
pub fn under_pointer(
    displays: &[Display],
    pointer: Point<Pixels>,
    grip: Point<Pixels>,
    size: Size<Pixels>,
) -> Option<(Bounds<Pixels>, f32)> {
    let display = with_pointer(displays, pointer)?;
    // Windows counts whole pixels, and half a one too many would already be on the next display.
    let size = in_units(size, display.scale).map(|side| side.round());
    let corner = pointer - grip.map(|side| side * display.scale);
    let corner = inside(display.area, corner.map(|side| side.round()), size);
    Some((Bounds::new(corner, size), display.scale))
}

/// Where a person can send the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// How far from the edge, in points.
const FROM_BOTTOM: Pixels = px(72.0);
const FROM_SIDE: Pixels = px(24.0);

/// Where the bar goes on the display that it is on, and what to remember of that. Without an edge it goes back to where it was at
/// first.
pub fn sent(displays: &[Display], corner: Point<Pixels>, edges: &[Edge]) -> (Point<Pixels>, Moved) {
    let Some(display) = display_of(displays, corner) else {
        return (corner, None);
    };
    let area = display.area;
    if edges.is_empty() {
        return (open_at(&[display], area.origin, None), None);
    }
    let size = in_units(SMALLEST, display.scale);
    let (side, bottom) = (FROM_SIDE * display.scale, FROM_BOTTOM * display.scale);
    let mut to = corner;
    for edge in edges {
        match edge {
            Edge::Top => to.y = area.top() + side,
            Edge::Bottom => to.y = area.bottom() - bottom - size.height,
            Edge::Left => to.x = area.left() + side,
            Edge::Right => to.x = area.right() - side - size.width,
        }
    }
    let to = inside(area, to, size);
    (to, moved(displays, to))
}

/// Where it does not cover what is under it: at the top or at the bottom, whichever is further away.
pub fn away(displays: &[Display], corner: Point<Pixels>) -> Edge {
    let is_low = display_of(displays, corner)
        .is_some_and(|it| corner.y > it.area.center().y - SMALLEST.height * it.scale / 2.0);
    if is_low { Edge::Top } else { Edge::Bottom }
}

/// Which of several displays the bar goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Next,
    Left,
    Right,
}

impl Over {
    /// The same words where there is only one display.
    pub fn edge(self) -> Option<Edge> {
        match self {
            Over::Next => None,
            Over::Left => Some(Edge::Left),
            Over::Right => Some(Edge::Right),
        }
    }
}

/// The person has sent the bar to another display than the one with the pointer. Whoever works by voice does not move that, so the
/// bar opens there until the pointer leaves its display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SentOver {
    /// All of the display with the pointer.
    from: Bounds<Pixels>,
    to: Point<Pixels>,
}

/// The one that counts now.
#[derive(Default)]
struct Sent(Option<SentOver>);

impl Global for Sent {}

impl SentOver {
    /// `corner` is that of the bar. Nothing if there is no other display.
    pub fn to(
        displays: &[Display],
        corner: Point<Pixels>,
        over: Over,
        pointer: Point<Pixels>,
    ) -> Option<SentOver> {
        let here = display_of(displays, corner).filter(|_| displays.len() > 1)?;
        let mut from_here = displays.iter().cycle().skip_while(|it| **it != here);
        let left =
            |a: &&Display, b: &&Display| f32::from(a.all.left()).total_cmp(&b.all.left().into());
        let to = match over {
            Over::Next => from_here.nth(1),
            Over::Left => displays.iter().min_by(left),
            Over::Right => displays.iter().max_by(left),
        };
        Some(SentOver {
            from: with_pointer(displays, pointer)?.all,
            to: to?.all.center(),
        })
    }

    fn holds(&self, pointer: Point<Pixels>) -> bool {
        self.from.contains(&pointer)
    }

    /// What counts as the pointer.
    pub fn pointer(&self, displays: &[Display], pointer: Point<Pixels>) -> Point<Pixels> {
        let is_there = displays.iter().any(|it| it.all.contains(&self.to));
        match is_there && self.holds(pointer) {
            true => self.to,
            false => pointer,
        }
    }

    pub fn now(cx: &App) -> Option<SentOver> {
        cx.try_global::<Sent>()?.0
    }

    pub fn set(sent: Option<SentOver>, cx: &mut App) {
        cx.set_global(Sent(sent));
    }
}

/// The pointer, or a place on the display where the person wants the bar.
pub fn pointer(displays: &[Display], pointer: Point<Pixels>, cx: &mut App) -> Point<Pixels> {
    match SentOver::now(cx) {
        Some(sent) if sent.holds(pointer) => sent.pointer(displays, pointer),
        Some(_) => {
            SentOver::set(None, cx);
            pointer
        }
        None => pointer,
    }
}

/// In the middle above the bottom of the display with the pointer, where it hides little of what a person writes.
pub fn at_bottom(
    displays: &[Display],
    pointer: Point<Pixels>,
    size: Size<Pixels>,
) -> Bounds<Pixels> {
    let Some(display) = with_pointer(displays, pointer) else {
        return Bounds::new(Point::default(), size);
    };
    let (area, size) = (display.area, in_units(size, display.scale));
    let left = area.origin.x + (area.size.width - size.width) / 2.0;
    let top = area.bottom() - size.height - FROM_BOTTOM * display.scale;
    Bounds::new(inside(area, point(left, top), size), size)
}

/// Between a note and what it is about.
const GAP: Pixels = px(24.0);
/// The frame leaves what is in it free.
const AROUND: Pixels = px(3.0);
const LINE: Pixels = px(2.0);
/// From the top of a note to the middle of its title.
const TITLE: Pixels = px(21.0);

/// Where a note stands, next to what it is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    display: Display,
    /// In units of the system.
    about: Bounds<Pixels>,
    /// Where the note may be.
    area: Bounds<Pixels>,
    side: Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Below,
    Above,
}

/// The window with the frame and the line. What is in it counts in points from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub window: Bounds<Pixels>,
    pub frame: Bounds<Pixels>,
    pub line: Bounds<Pixels>,
}

impl Spot {
    /// Nothing if no side has room for a note of that size, or if nobody can see what it is about.
    pub fn next_to(displays: &[Display], about: Place, note: Size<Pixels>) -> Option<Spot> {
        let (display, about) = displays.iter().find_map(|display| {
            let about = on(display, about);
            let is_there = display.all.contains(&about.center());
            is_there.then(|| (*display, about.intersect(&display.all)))
        })?;
        // Otherwise the note would be pushed away from what it is about.
        let area = match display.area.contains(&about.center()) {
            true => display.area,
            false => display.all,
        };
        let needs = |side: Pixels| (side + GAP) * display.scale;
        let sides = [
            (Side::Left, about.left() - area.left(), needs(note.width)),
            (Side::Right, area.right() - about.right(), needs(note.width)),
        ];
        // The side with more room, because the note covers less there.
        let beside = sides
            .into_iter()
            .filter(|(_, room, needed)| room >= needed)
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let side = match beside {
            Some((side, ..)) => side,
            None if area.bottom() - about.bottom() >= needs(note.height) => Side::Below,
            None if about.top() - area.top() >= needs(note.height) => Side::Above,
            None => return None,
        };
        Some(Spot {
            display,
            about,
            area,
            side,
        })
    }

    /// Of a note with this size in points.
    pub fn note(&self, size: Size<Pixels>) -> Bounds<Pixels> {
        let (about, scale) = (self.about, self.display.scale);
        let (size, gap) = (in_units(size, scale), GAP * scale);
        let corner = match self.side {
            Side::Left => point(
                about.left() - gap - size.width,
                self.height() - TITLE * scale,
            ),
            Side::Right => point(about.right() + gap, self.height() - TITLE * scale),
            Side::Below => point(about.left(), about.bottom() + gap),
            Side::Above => point(about.left(), about.top() - gap - size.height),
        };
        Bounds::new(inside(self.area, corner, size), size)
    }

    /// Where the line meets what the note is about, if they stand side by side.
    fn height(&self) -> Pixels {
        self.about.top() + (self.about.size.height / 2.0).min(TITLE * self.display.scale)
    }

    pub fn mark(&self, note: Bounds<Pixels>) -> Mark {
        let scale = self.display.scale;
        let frame = self.about.dilate(AROUND * scale);
        let thick = LINE * scale;
        let across = |from: Pixels, to: Pixels| {
            let corner = point(from, self.height() - thick / 2.0);
            Bounds::new(corner, size(to - from, thick))
        };
        let down = |from: Pixels, to: Pixels| {
            let left = frame.left() + (frame.size.width / 2.0).min(GAP * scale);
            Bounds::new(point(left, from), size(thick, to - from))
        };
        let line = match self.side {
            Side::Left => across(note.right(), frame.left()),
            Side::Right => across(frame.right(), note.left()),
            Side::Below => down(frame.bottom(), note.top()),
            Side::Above => down(note.bottom(), frame.top()),
        };
        let window = frame.union(&line);
        let in_window = |it: Bounds<Pixels>| {
            let corner = (it.origin - window.origin).map(|side| side / scale);
            Bounds::new(corner, it.size.map(|side| side / scale))
        };
        Mark {
            window,
            frame: in_window(frame),
            line: in_window(line),
        }
    }
}

/// All marks on one display, in a window that covers just them. In it, they count in points from its top left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Marks {
    pub window: Bounds<Pixels>,
    /// The number, and the corner where it stands.
    pub numbers: Vec<(usize, Point<Pixels>)>,
}

type OnDisplay<'a> = (&'a Display, Vec<(usize, Bounds<Pixels>)>);

/// Room for a number with three digits.
pub const NUMBER: Size<Pixels> = size(px(30.0), px(18.0));

/// At the top left corner of each thing, half over its edge, so that most of what it says can still be read.
pub fn marks(displays: &[Display], places: &[Place]) -> Vec<Marks> {
    let displays = displays.iter().map(|display| (display, Vec::new()));
    let mut found: Vec<OnDisplay> = displays.collect();
    for (at, place) in places.iter().enumerate() {
        let here = found
            .iter_mut()
            .find(|(display, _)| display.all.contains(&on(display, *place).center()));
        let Some((display, marks)) = here else {
            continue;
        };
        let size = in_units(NUMBER, display.scale);
        let corner = on(display, *place).origin - point(size.width / 4.0, size.height / 2.0);
        let mark = Bounds::new(inside(display.all, corner, size), size);
        marks.push((touch::number(at), mark));
    }
    let of_display = |(display, marks): OnDisplay| {
        let all = marks.iter().map(|(_, mark)| *mark);
        let window = all.reduce(|all, mark| all.union(&mark))?;
        let in_window = |(number, mark): &(usize, Bounds<Pixels>)| {
            let corner = (mark.origin - window.origin).map(|side| side / display.scale);
            (*number, corner)
        };
        let numbers = marks.iter().map(in_window).collect();
        Some(Marks { window, numbers })
    };
    found.into_iter().filter_map(of_display).collect()
}

/// From points, as the core counts them, to units of the system.
pub fn on(display: &Display, place: Place) -> Bounds<Pixels> {
    let first = display.all.origin;
    let corner = first + (point(px(place.x), px(place.y)) - first).map(|side| side * display.scale);
    Bounds::new(
        corner,
        in_units(size(px(place.width), px(place.height)), display.scale),
    )
}

/// The window with `corner` as its top left, moved only as far as needed to show all of it.
pub fn fit(displays: &[Display], corner: Point<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    let Some(display) = display_of(displays, corner) else {
        return Bounds::new(corner, size);
    };
    let size = in_units(size, display.scale);
    Bounds::new(inside(display.area, corner, size), size)
}

/// Whether the pointer is over the window of this size whose top left is at `corner`.
pub fn is_over(
    displays: &[Display],
    corner: Point<Pixels>,
    size: Size<Pixels>,
    pointer: Point<Pixels>,
) -> bool {
    let scale = display_of(displays, corner).map_or(1.0, |display| display.scale);
    Bounds::new(corner, in_units(size, scale)).contains(&pointer)
}

/// How a window sets out for `wanted`, on a display with the scale `there`. `now` is the scale that it still counts with.
///
/// When it comes to a display with a larger scale, Windows makes it larger, and its top left corner stays. If it were as large as
/// `wanted` by then, most of it could lie on the last display again, which makes it smaller, and so on without an end. So it
/// arrives as small as it was, and Windows makes it as large as it has to be.
#[cfg(any(target_os = "windows", test))]
pub fn arriving(wanted: Bounds<Pixels>, now: f32, there: f32) -> Bounds<Pixels> {
    Bounds::new(wanted.origin, in_units(wanted.size, (now / there).min(1.0)))
}

/// Puts a window at `wanted` once more if it is not there `now`.
///
/// When a window comes to a display with another scale, Windows makes it larger or smaller by itself. But `wanted` counts that
/// in already, so the window would be cut off or too large. The second time it is on that display, and nothing more happens.
#[cfg(any(target_os = "windows", test))]
pub fn put_right(
    wanted: Bounds<Pixels>,
    now: Option<Bounds<Pixels>>,
    put: impl FnOnce(Bounds<Pixels>),
) {
    let whole = wanted.map(|side| side.round()); // as Windows counts
    if now.is_some_and(|now| now != whole) {
        put(wanted);
    }
}

/// What to remember after the person dragged the window to `corner`.
pub fn moved(displays: &[Display], corner: Point<Pixels>) -> Moved {
    let display = display_of(displays, corner)?;
    Some((corner - display.area.origin).map(|side| side / display.scale))
}

/// The display that shows the middle of the bar, or else the nearest one.
///
/// At the border to one with a much larger scale, both show it, each in its own size. Then it is the one that the bar begins on.
fn display_of(displays: &[Display], corner: Point<Pixels>) -> Option<Display> {
    let away = |display: &Display| {
        let middle = Bounds::new(corner, in_units(SMALLEST, display.scale)).center();
        let nearest = middle
            .max(&display.area.origin)
            .min(&display.area.bottom_right());
        f32::from((middle.x - nearest.x).abs() + (middle.y - nearest.y).abs())
    };
    let begins_elsewhere = |display: &Display| !display.area.contains(&corner);
    let nearest = |a: &&Display, b: &&Display| {
        let first = away(a).total_cmp(&away(b));
        first.then(begins_elsewhere(a).cmp(&begins_elsewhere(b)))
    };
    displays.iter().min_by(nearest).copied()
}

fn in_units(size: Size<Pixels>, scale: f32) -> Size<Pixels> {
    size.map(|side| side * scale)
}

/// If there is not enough room, the top left corner is what a person has to see.
fn inside(area: Bounds<Pixels>, corner: Point<Pixels>, size: Size<Pixels>) -> Point<Pixels> {
    let last = area.bottom_right() - point(size.width, size.height);
    corner.min(&last).max(&area.origin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn area(x: f32, y: f32, width: f32, height: f32) -> Display {
        Display {
            area: Bounds::new(point(px(x), px(y)), size(px(width), px(height))),
            all: Bounds::new(point(px(x), px(y)), size(px(width), px(height))),
            scale: 1.0,
        }
    }

    /// With a menu bar at the top and a task bar at the bottom.
    fn with_bars() -> [Display; 2] {
        let mut displays = displays();
        for display in &mut displays {
            display.all.origin.y -= px(30.0);
            display.all.size.height += px(80.0);
        }
        displays
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    /// The second display has two pixels for a point, and begins at its first pixel.
    #[test]
    fn a_picture_belongs_to_the_display_that_it_was_taken_from() {
        let display = |x: f32, width: f32, scale: f32| Display {
            area: Bounds::new(at(x, 0.0), size(px(width), px(1000.0))),
            all: Bounds::new(at(x, 0.0), size(px(width), px(1000.0))),
            scale,
        };
        let all = [
            (7, display(0.0, 1600.0, 1.0)),
            (9, display(1600.0, 2000.0, 2.0)),
        ];
        let of = |x, width| {
            let picture = Place {
                x,
                y: 100.0,
                width,
                height: 200.0,
            };
            display_of_picture(&all, &picture)
        };
        assert_eq!(of(100.0, 300.0), Some(7));
        assert_eq!(of(1700.0, 300.0), Some(9));
        assert_eq!(of(1500.0, 300.0), Some(9), "most of it");
        assert_eq!(of(0.0, 2600.0), Some(7), "all displays in one picture");
        assert_eq!(of(2600.0, 100.0), None, "it ends at 2600 points");
        assert_eq!(display_of_picture(&[], &Place::default()), None);
        assert_eq!(display_at(&all, at(3000.0, 10.0)), Some(9));
        assert_eq!(display_at(&all, at(3000.0, 2000.0)), None);
    }

    /// The second display is to the right of the first and higher up.
    fn displays() -> [Display; 2] {
        [
            area(0.0, 30.0, 1500.0, 900.0),
            area(1500.0, -300.0, 2000.0, 1200.0),
        ]
    }

    #[test]
    fn opens_in_the_middle_of_the_display_with_the_pointer() {
        // The bar itself is in the middle, not the window with its room for finished steps.
        let first = at(1500.0 / 2.0 - 210.0 - 13.0, 30.0 + 300.0 - 13.0);
        let second = at(2500.0 - 210.0 - 13.0, -300.0 + 400.0 - 13.0);
        assert_eq!(open_at(&displays(), at(10.0, 40.0), None), first);
        assert_eq!(open_at(&displays(), at(1600.0, -200.0), None), second);
        // Between two displays, or while one is being unplugged.
        assert_eq!(open_at(&displays(), at(-50.0, 5000.0), None), first);
    }

    /// They have clicked there and left the pointer where it was.
    #[test]
    fn a_pointer_on_a_task_bar_is_on_that_display() {
        let displays = with_bars();
        let pointer = at(2000.0, 940.0);
        assert!(!displays[1].area.contains(&pointer));
        let second = open_at(&displays, at(1600.0, -200.0), None);
        assert_eq!(open_at(&displays, pointer, None), second);
        let bubble = at_bottom(&displays, pointer, size(px(360.0), px(60.0)));
        assert!(displays[1].area.contains(&bubble.center()));
    }

    /// Whoever works by voice does not move the pointer to where they look.
    #[test]
    fn the_bar_goes_to_another_display_and_stays_there() {
        let all = displays();
        let (first, second) = (at(10.0, 40.0), at(1600.0, -200.0));
        let on = |pointer| open_at(&all, pointer, None);
        for (from, to, there) in [
            (first, Over::Next, second),
            (second, Over::Next, first),
            (first, Over::Right, second),
            (second, Over::Right, second),
            (second, Over::Left, first),
            (first, Over::Left, first),
        ] {
            let sent = SentOver::to(&all, on(from), to, first).unwrap();
            assert_eq!(on(sent.pointer(&all, first)), on(there), "{from:?} {to:?}");
            // The pointer moves a little on its display, and then to the other one.
            assert_eq!(on(sent.pointer(&all, at(900.0, 700.0))), on(there));
            assert_eq!(on(sent.pointer(&all, second)), on(second));
            assert!(sent.holds(at(900.0, 700.0)) && !sent.holds(second));
            // That display was unplugged.
            let left = &all[..1];
            assert_eq!(open_at(left, sent.pointer(left, first), None), on(first));
        }
        assert!(SentOver::to(&all[..1], on(first), Over::Next, first).is_none());
        assert!(SentOver::to(&[], on(first), Over::Left, first).is_none());
        // With three, the next one comes after the one that the bar is on.
        let mut three = all.to_vec();
        three.push(area(-1000.0, 0.0, 1000.0, 800.0));
        let sent = SentOver::to(&three, on(second), Over::Next, first).unwrap();
        assert!(three[2].area.contains(&sent.pointer(&three, first)));
        // Without it, the bar comes to the pointer, and not to whatever display is named first.
        let sent = SentOver::to(&three, on(second), Over::Next, second).unwrap();
        assert_eq!(sent.pointer(&all, second), second);
    }

    /// Windows knows only whole pixels.
    #[test]
    fn a_rounded_place_was_not_chosen_by_anybody() {
        for scale in [1.0, 1.25, 1.5] {
            let display = Display {
                scale,
                ..area(0.0, 0.0, 1366.0, 728.0)
            };
            let placed = open_at(&[display], at(5.0, 5.0), None);
            let rounded = placed.map(|side| px(f32::from(side).round()));
            assert!(!is_elsewhere(rounded, placed), "{scale}");
            for (x, y) in [(1.0, 0.0), (0.0, -1.0), (-200.0, 90.0)] {
                assert!(is_elsewhere(placed + at(x, y), placed), "{scale} {x} {y}");
            }
        }
    }

    #[test]
    fn opens_again_where_the_person_put_it_on_every_display() {
        let put = moved(&displays(), at(100.0, 700.0));
        assert_eq!(open_at(&displays(), at(10.0, 40.0), put), at(100.0, 700.0));
        assert_eq!(
            open_at(&displays(), at(1600.0, 0.0), put),
            at(1600.0, 370.0)
        );
        // From the far corner of a large display it still opens inside a small one.
        let put = moved(&displays(), at(3000.0, 800.0));
        let small = [area(0.0, 30.0, 1000.0, 600.0)];
        assert_eq!(
            open_at(&small, at(10.0, 40.0), put),
            at(1000.0 - 433.0, 630.0 - 63.0)
        );
    }

    #[test]
    fn a_pulled_bar_stays_where_the_person_holds_it() {
        let mut displays = displays();
        displays[1].scale = 1.5;
        let grip = at(20.0, 30.0);
        let pulled = |displays: &[Display], pointer| {
            under_pointer(displays, pointer, grip, SMALLEST).map(|(window, _)| window.origin)
        };
        assert_eq!(pulled(&displays, at(700.0, 400.0)), Some(at(680.0, 370.0)));
        // There everything is larger, also the part of the bar between its corner and the pointer.
        assert_eq!(
            pulled(&displays, at(2500.0, 400.0)),
            Some(at(2470.0, 355.0))
        );
        // On a task bar, and for a moment on no display at all.
        let with_bars = with_bars();
        let low = pulled(&with_bars, at(700.0, 940.0));
        assert_eq!(low, Some(at(680.0, 930.0 - 63.0)));
        assert_eq!(pulled(&[], at(5.0, 5.0)), None);
    }

    /// Between two displays, Windows would make the window larger and smaller again with every step of the mouse.
    #[test]
    fn a_pulled_bar_is_always_whole_on_the_display_with_the_pointer() {
        let card = size(px(433.0), px(300.0));
        for scales in [[1.0, 1.0], [1.0, 1.5], [1.5, 1.0], [2.0, 1.25]] {
            let mut displays = [
                area(0.0, 0.0, 2000.0, 1200.0),
                area(2000.0, 0.0, 2000.0, 1200.0),
            ];
            displays[0].scale = scales[0];
            displays[1].scale = scales[1];
            for grip in [at(15.0, 20.0), at(216.0, 30.0), at(425.0, 290.0)] {
                for step in 0..400 {
                    let pointer = at(step as f32 * 10.0, 600.0);
                    let (shown, scale) = under_pointer(&displays, pointer, grip, card).unwrap();
                    let here = displays[usize::from(step >= 200)];
                    assert_eq!(scale, here.scale);
                    let size = in_units(card, scale).map(|side| side.round());
                    assert_eq!(shown.size, size, "{scales:?} {step}");
                    let last = shown.bottom_right().min(&here.area.bottom_right());
                    let first = shown.origin.max(&here.area.origin);
                    let whole = (first, last) == (shown.origin, shown.bottom_right());
                    assert!(whole, "{scales:?} {step}: {shown:?}");
                }
            }
        }
    }

    /// The system names its first display first, wherever it lies. At its border, the middle of the bar is on both displays: on
    /// this one with its small scale, and on the large one with the large scale.
    #[test]
    fn a_bar_at_the_border_stays_on_its_display_if_the_next_one_is_much_larger() {
        let card = size(px(433.0), px(300.0));
        for scale in [2.0, 2.25, 2.5, 3.0] {
            for [first, second] in [
                [
                    area(0.0, 0.0, 2000.0, 1200.0),
                    area(-2000.0, 0.0, 2000.0, 1200.0),
                ],
                [
                    area(0.0, 0.0, 2000.0, 1200.0),
                    area(0.0, -1200.0, 2000.0, 1200.0),
                ],
            ] {
                let displays = [Display { scale, ..first }, second];
                let last = second.area.bottom_right();
                for grip in [at(15.0, 20.0), at(216.0, 30.0), at(425.0, 290.0)] {
                    for before in 1..300 {
                        let before = px(before as f32);
                        let pointer = point(last.x - before, last.y - before);
                        let (pulled, _) = under_pointer(&displays, pointer, grip, card).unwrap();
                        // The overlay leaves it where it was pulled to.
                        let shown = fit(&displays, pulled.origin, card);
                        assert_eq!(shown, pulled, "{scale} {before:?}");
                        assert_eq!(shown.size, card, "{scale} {before:?}");
                        assert!(
                            shown.right() <= last.x && shown.bottom() <= last.y,
                            "{shown:?}"
                        );
                    }
                }
                let there = second.area.center();
                let (corner, _) = sent(&displays, there, &[Edge::Bottom, Edge::Right]);
                assert_eq!(fit(&displays, corner, card).size, card, "{scale}, by voice");
            }
        }
    }

    #[test]
    fn out_of_the_way_is_the_edge_further_away() {
        let displays = displays();
        let first = open_at(&displays, at(10.0, 40.0), None);
        assert_eq!(away(&displays, first), Edge::Bottom);
        let low = sent(&displays, first, &[Edge::Bottom]).0;
        assert_eq!(away(&displays, low), Edge::Top);
        let high = sent(&displays, low, &[Edge::Top]).0;
        assert_eq!(away(&displays, high), Edge::Bottom);
        assert_eq!(away(&[], first), Edge::Bottom);
    }

    #[test]
    fn the_bar_goes_to_an_edge_and_opens_there_again() {
        use Edge::{Bottom, Left, Right, Top};
        let all = displays();
        let first = open_at(&all, at(10.0, 40.0), None);
        for (edges, to) in [
            (vec![Top], at(f32::from(first.x), 54.0)),
            (vec![Bottom], at(f32::from(first.x), 930.0 - 72.0 - 63.0)),
            (vec![Left], at(24.0, f32::from(first.y))),
            (
                vec![Bottom, Right],
                at(1500.0 - 24.0 - 433.0, 930.0 - 135.0),
            ),
        ] {
            let (corner, moved) = sent(&all, first, &edges);
            assert_eq!(corner, to, "{edges:?}");
            assert_eq!(open_at(&all, at(10.0, 40.0), moved), to, "{edges:?}");
        }
        // It stays on its display, whatever the pointer does.
        let second = open_at(&all, at(1600.0, -200.0), None);
        let (corner, moved) = sent(&all, second, &[Left]);
        assert_eq!(corner, at(1524.0, f32::from(second.y)));
        assert_eq!(sent(&all, corner, &[]), (second, None));
        assert!(moved.is_some());
        let double = Display {
            scale: 2.0,
            ..area(0.0, 0.0, 2000.0, 1000.0)
        };
        let (corner, _) = sent(&[double], at(500.0, 300.0), &[Top, Right]);
        assert_eq!(corner, at(2000.0 - 48.0 - 866.0, 48.0));
        assert_eq!(sent(&[], first, &[Top]), (first, None));
    }

    fn thing(x: f32, y: f32) -> Place {
        Place {
            x,
            y,
            width: 80.0,
            height: 30.0,
        }
    }

    #[test]
    fn every_display_has_its_own_numbers() {
        let places = [
            thing(100.0, 200.0),
            thing(1600.0, 0.0),
            thing(300.0, 400.0),
            thing(9000.0, 0.0),
        ];
        let marks = marks(&displays(), &places);
        let [first, second] = &marks[..] else {
            panic!("{marks:?}")
        };
        // The window covers just the numbers, from the first to the last one.
        assert_eq!(first.window.origin, at(100.0 - 7.5, 200.0 - 9.0));
        assert_eq!(first.window.size, size(px(230.0), px(218.0)));
        assert_eq!(first.numbers, [(1, at(0.0, 0.0)), (3, at(200.0, 200.0))]);
        assert_eq!(second.numbers, [(2, at(0.0, 0.0))]);
    }

    #[test]
    fn the_numbers_on_the_screen_are_those_that_can_be_said() {
        let all = marks(&displays(), &[thing(100.0, 200.0); 32]);
        let numbers: Vec<_> = all[0].numbers.iter().map(|it| it.0).collect();
        assert_eq!(numbers[28..], [29, 31, 32, 33]);
    }

    /// In full screen, the buttons of a player are where the task bar was.
    #[test]
    fn what_can_be_seen_has_a_number_and_a_note_also_beside_the_area_for_windows() {
        let displays = with_bars();
        let play = thing(700.0, 940.0);
        assert!(!displays[0].area.contains(&at(740.0, 955.0)));
        let marks = marks(&displays, &[play]);
        assert_eq!(marks[0].window.origin, at(700.0 - 7.5, 940.0 - 9.0));
        let spot = Spot::next_to(&displays, play, NOTE).expect("room for it");
        let all_of_it = Bounds::new(at(700.0, 940.0), size(px(80.0), px(30.0)));
        assert_eq!(spot.about, all_of_it);
        let note = spot.note(NOTE);
        assert!(displays[0].all.intersect(&note) == note, "{note:?}");
        assert!(!note.intersects(&Bounds::new(at(700.0, 940.0), size(px(80.0), px(30.0)))));
        let mark = spot.mark(note);
        let line = Bounds::new(mark.window.origin + mark.line.origin, mark.line.size);
        assert!(
            line.dilate(px(1.0)).intersects(&note),
            "{line:?} misses {note:?}"
        );
        // Everything else stays off the bars.
        let spot = Spot::next_to(&displays, thing(700.0, 880.0), NOTE).unwrap();
        let note = spot.note(NOTE);
        assert!(displays[0].area.intersect(&note) == note, "{note:?}");
    }

    #[test]
    fn a_number_at_the_edge_is_moved_inside_and_grows_with_the_display() {
        let mut one = [area(0.0, 30.0, 1500.0, 900.0)];
        let corner = marks(&one, &[thing(0.0, 20.0)]);
        assert_eq!(corner[0].window.origin, at(0.0, 30.0));
        one[0].scale = 2.0;
        let large = marks(&one, &[thing(100.0, 200.0), thing(200.0, 200.0)]);
        assert_eq!(large[0].window.size, size(px(260.0), px(36.0)));
        // In the window everything counts in points again.
        assert_eq!(large[0].numbers[1], (2, at(100.0, 0.0)));
    }

    #[test]
    fn a_bubble_stands_above_the_bottom_and_grows_upwards() {
        let mut displays = displays();
        let wide = |height| size(px(360.0), px(height));
        let low = at_bottom(&displays, at(10.0, 40.0), wide(60.0));
        assert_eq!(low.origin, at(570.0, 930.0 - 60.0 - 72.0));
        let high = at_bottom(&displays, at(10.0, 40.0), wide(160.0));
        assert_eq!(high.bottom(), low.bottom());
        displays[1].scale = 2.0;
        let large = at_bottom(&displays, at(1600.0, 0.0), wide(60.0));
        assert_eq!(large.size, size(px(720.0), px(120.0)));
        assert_eq!(large.origin, at(2500.0 - 360.0, 900.0 - 120.0 - 144.0));
    }

    const NOTE: Size<Pixels> = size(px(280.0), px(120.0));

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_note_never_covers_what_it_is_about() {
        let displays = displays();
        for (x, y, width, height) in [
            (900.0, 400.0, 80.0, 30.0),
            (100.0, 400.0, 80.0, 30.0),
            (1400.0, 880.0, 90.0, 40.0),
            (5.0, 40.0, 20.0, 20.0),
            // As wide as the display.
            (0.0, 100.0, 1500.0, 40.0),
            (0.0, 860.0, 1500.0, 40.0),
            // On the second one.
            (1600.0, -200.0, 1700.0, 60.0),
            (3400.0, 700.0, 60.0, 60.0),
        ] {
            let about = place(x, y, width, height);
            let spot = Spot::next_to(&displays, about, NOTE).expect("room for it");
            let note = spot.note(NOTE);
            let around = Bounds::new(at(x, y), size(px(width), px(height)));
            assert!(!note.intersects(&around), "{about:?} under {note:?}");
            let shown = |d: &Display| d.area.intersect(&note) == note;
            assert!(displays.iter().any(shown), "{note:?} is cut off");
            let mark = spot.mark(note);
            let line = Bounds::new(mark.window.origin + mark.line.origin, mark.line.size);
            assert!(
                line.dilate(px(1.0)).intersects(&note),
                "{line:?} misses {note:?}"
            );
            assert!(mark.line.dilate(px(1.0)).intersects(&mark.frame));
            assert!(mark.line.size.width >= LINE && mark.line.size.height >= LINE);
        }
    }

    #[test]
    fn without_room_or_out_of_sight_there_is_no_note() {
        let displays = displays();
        for about in [
            place(0.0, 30.0, 1500.0, 900.0),
            place(100.0, 5000.0, 80.0, 30.0),
            place(-900.0, 400.0, 80.0, 30.0),
        ] {
            assert_eq!(Spot::next_to(&displays, about, NOTE), None, "{about:?}");
        }
        assert_eq!(Spot::next_to(&[], place(1.0, 40.0, 5.0, 5.0), NOTE), None);
    }

    /// Windows counts pixels, and a task bar can be at the left.
    #[test]
    fn on_a_large_scale_everything_grows_from_the_corner_of_the_display() {
        let display = Display {
            area: Bounds::new(at(1100.0, 0.0), size(px(1800.0), px(2000.0))),
            all: Bounds::new(at(1000.0, 0.0), size(px(1900.0), px(2000.0))),
            scale: 2.0,
        };
        let about = place(1500.0, 300.0, 50.0, 40.0);
        let spot = Spot::next_to(&[display], about, NOTE).unwrap();
        let note = spot.note(NOTE);
        assert_eq!(note.size, size(px(560.0), px(240.0)));
        assert_eq!(note.right(), px(2000.0 - 48.0));
        let mark = spot.mark(note);
        assert_eq!(mark.frame.size, size(px(56.0), px(46.0)));
        assert_eq!(
            mark.window.bottom_right(),
            at(2000.0 + 100.0 + 6.0, 600.0 + 80.0 + 6.0)
        );
        assert_eq!(mark.line.size, size(px(21.0), LINE));
    }

    #[test]
    fn a_card_that_does_not_fit_below_grows_upwards() {
        let displays = displays();
        let tall = size(px(433.0), px(300.0));
        let fits = fit(&displays, at(100.0, 200.0), tall);
        assert_eq!(fits.origin, at(100.0, 200.0));
        let low = fit(&displays, at(100.0, 800.0), tall);
        assert_eq!(low.origin, at(100.0, 930.0 - 300.0));
        assert_eq!(low.size, tall);
        // Half over the edge to the right, and there is no other display there.
        let beside = fit(&displays[..1], at(1400.0, 200.0), tall);
        assert_eq!(beside.origin, at(1500.0 - 433.0, 200.0));
    }

    #[test]
    fn a_card_higher_than_the_display_shows_its_top() {
        let high = size(px(433.0), px(2000.0));
        let window = fit(&displays(), at(100.0, 200.0), high);
        assert_eq!(window.origin, at(100.0, 30.0));
    }

    #[test]
    fn the_pointer_is_over_all_of_the_bar_and_not_only_over_the_part_that_counts_in_points() {
        let mut displays = displays();
        displays[1].scale = 1.5;
        let card = size(px(433.0), px(200.0));
        let over = |corner, pointer| is_over(&displays, corner, card, pointer);
        let (first, second) = (at(100.0, 100.0), at(2000.0, 100.0));
        assert!(over(first, at(530.0, 290.0)) && !over(first, at(540.0, 290.0)));
        assert!(over(second, at(2640.0, 110.0)), "at its right edge");
        assert!(over(second, at(2010.0, 390.0)), "at its lower edge");
        assert!(!over(second, at(2660.0, 110.0)) && !over(second, at(1990.0, 110.0)));
        // On a Mac, a person can leave it half beside the display.
        let beside = at(-200.0, 100.0);
        assert!(over(beside, at(220.0, 110.0)) && !over(beside, at(300.0, 110.0)));
    }

    /// Like one on Windows.
    struct Shown {
        displays: [Display; 2],
        window: Cell<Bounds<Pixels>>,
        scale: Cell<f32>,
        placed: Cell<usize>,
    }

    impl Shown {
        /// It is on the first display.
        fn new(scales: [f32; 2]) -> Shown {
            let mut displays = displays();
            displays[0].scale = scales[0];
            displays[1].scale = scales[1];
            Shown {
                displays,
                window: Cell::default(),
                scale: Cell::new(scales[0]),
                placed: Cell::new(0),
            }
        }

        /// In whole pixels.
        fn put(&self, at: Bounds<Pixels>) {
            self.window.set(at.map(|side| side.round()));
            self.placed.set(self.placed.get() + 1);
        }

        /// What Windows does to a window that is on another display than before.
        fn hear_of_the_scale(&self) {
            let at = self.window.get();
            let here = |display: &&Display| display.area.contains(&at.center());
            let new = self.displays.iter().find(here).expect("a display").scale;
            let size = in_units(at.size, new / self.scale.replace(new));
            self.window
                .set(Bounds::new(at.origin, size.map(|side| side.round())));
        }

        fn put_right(&self, wanted: Bounds<Pixels>) {
            put_right(wanted, Some(self.window.get()), |at| self.put(at));
        }
    }

    #[test]
    fn a_window_is_whole_on_a_display_with_another_scale() {
        for scales in [[1.5, 1.0], [1.0, 1.5], [1.25, 1.75], [1.0, 1.0]] {
            let shown = Shown::new(scales);
            let corner = open_at(&shown.displays, at(1600.0, 0.0), None);
            let wanted = fit(&shown.displays, corner, SMALLEST);
            let whole = wanted.map(|side| side.round());
            shown.put(wanted);
            shown.hear_of_the_scale();
            assert_eq!(shown.window.get() != whole, scales[0] != scales[1]);
            shown.put_right(wanted);
            shown.hear_of_the_scale();
            assert_eq!(shown.window.get(), whole, "{scales:?}");
            let placed = shown.placed.get();
            shown.put_right(wanted);
            assert_eq!(shown.placed.get(), placed, "it is there already");
        }
        put_right(Bounds::default(), None, |_| panic!("the window is gone"));
    }

    /// The other way round it is easy: there the corner is at the edge between them, and the bar grows away from it.
    #[test]
    fn a_window_that_comes_to_much_larger_text_from_the_right_does_not_go_back_and_forth() {
        for larger in [1.25, 1.5, 2.0, 2.25, 2.5, 3.0] {
            let shown = Shown::new([larger, 1.0]);
            shown.scale.set(1.0);
            let (pointer, grip) = (at(1499.0, 400.0), at(216.0, 30.0));
            let (wanted, _) = under_pointer(&shown.displays, pointer, grip, SMALLEST).unwrap();
            assert_eq!(wanted.right(), px(1500.0), "at the edge between them");
            shown.put(arriving(wanted, shown.scale.get(), larger));
            shown.hear_of_the_scale();
            assert_eq!(shown.scale.get(), larger);
            let here = shown.displays[0].area;
            assert!(here.contains(&shown.window.get().center()), "{larger}");
            shown.put_right(wanted);
            shown.hear_of_the_scale();
            assert_eq!(shown.window.get(), wanted.map(|side| side.round()));
            assert_eq!(shown.scale.get(), larger);
        }
        // Where nothing gets larger, it goes there at once.
        let wanted = Bounds::new(at(5.0, 5.0), SMALLEST);
        assert_eq!(arriving(wanted, 1.0, 1.0), wanted);
        assert_eq!(arriving(wanted, 2.5, 1.0), wanted);
    }

    #[test]
    fn a_display_with_larger_text_gets_a_larger_window_at_the_same_place() {
        let mut displays = displays();
        displays[1].scale = 1.5;
        let on_second = open_at(&displays, at(1600.0, 0.0), None);
        let middle = 1500.0 + 1000.0 - (210.0 + 13.0) * 1.5;
        assert_eq!(on_second, at(middle, -300.0 + 400.0 - 13.0 * 1.5));
        let window = fit(&displays, on_second, SMALLEST);
        assert_eq!(window.size, size(px(433.0 * 1.5), px(63.0 * 1.5)));

        // Dragged there, it is at the same place in points on the other one.
        let put = moved(&displays, at(1500.0 + 150.0, -300.0 + 300.0));
        assert_eq!(open_at(&displays, at(10.0, 40.0), put), at(100.0, 230.0));
    }
}
