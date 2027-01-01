//! Whether something can be seen now that was hidden before. Whoever works for the person without seeing the picture, such as an
//! AI, reads the words in it, and these may want to trick it. So nothing that hides something may cover less after their work, by no
//! way at all: not by deleting, moving, turning or changing it, not by pulling out what lies below it, and not by taking back a step.
//!
//! [`Editor::watch_covers`] comes before their orders and [`Editor::covers_less`] after them. If that says yes,
//! [`Editor::as_it_was_watched`] makes all of it undone.

use super::history::{History, Moment};
use super::own::OwnStyles;
use super::shape::{Ruler, box_of, corners, turned};
use super::{Editor, Hand};
use crate::draw::washed;
use crate::mark::{Kind, Mark, Style};
use crate::sheet::{Sheet, Thing};
use openctrl_core::editor::{Area, Cover, Point, Tool};
use std::sync::Arc;

/// So much smaller comes from counting, in pixels. Not more, or a cover could become a little smaller again and again.
pub(super) const ROUNDING: f32 = 0.02;
/// Parts of less than so many pixels come from counting, and nobody can see anything in them.
const NOTHING: f32 = 0.01;

/// How the picture was when somebody else began to work on it.
pub(super) struct Watched {
    /// The marks as they would be now if nobody had touched them. What changes the form of the picture changes them as well.
    marks: Vec<Arc<Mark>>,
    /// Each form of the picture has its own, so they tell whether the places still mean the same. Undo brings back older ones.
    things: Arc<[Thing]>,
    before: Before,
}

/// Everything that orders can change, so that it can be as if there had been none.
struct Before {
    now: Moment,
    history: History,
    tool: Tool,
    keeps_tool: bool,
    styles: [Style; Tool::ALL.len()],
    own: OwnStyles,
    grid: bool,
    snap: bool,
    warned_of_blur: bool,
}

impl Editor {
    /// From now on, `covers_less` compares with how it is at this moment.
    pub fn watch_covers(&mut self) {
        self.release();
        self.give_up_question();
        self.end_series();
        let sheet = &self.now.sheet;
        self.watched = Some(Box::new(Watched {
            marks: sheet.marks.clone(),
            things: sheet.things.clone(),
            before: Before {
                now: self.now.clone(),
                history: self.history.clone(),
                tool: self.tool,
                keeps_tool: self.keeps_tool,
                styles: self.styles.clone(),
                own: self.own.clone(),
                grid: self.grid,
                snap: self.snap,
                warned_of_blur: self.warned_of_blur,
            },
        }));
    }

    pub fn watch_no_more(&mut self) {
        self.watched = None;
    }

    /// Whether anything can be seen better than when `watch_covers` was called. If that cannot be told, it can.
    pub fn covers_less(&self) -> bool {
        let Some(watched) = &self.watched else {
            return false;
        };
        let sheet = &self.now.sheet;
        if !Arc::ptr_eq(&watched.things, &sheet.things) {
            // A step back over a crop. It can bring back what was cut off together with its cover.
            let hides = |sheet: &Sheet| sheet.marks.iter().any(|mark| hides_something(mark));
            return hides(&watched.before.now.sheet) || watched.before.history.knows(hides);
        }
        shows_more(&watched.marks, &sheet.marks, &self.ruler(), &self.picture())
    }

    /// As if nothing had been done since `watch_covers`. It cannot be done again either.
    pub fn as_it_was_watched(&mut self) {
        let Some(watched) = self.watched.take() else {
            return;
        };
        (self.hand, self.series, self.question) = (Hand::Free, None, None);
        self.answers.clear();
        self.corners_so_far.clear();
        let before = watched.before;
        (self.now, self.history) = (before.now, before.history);
        (self.tool, self.keeps_tool) = (before.tool, before.keeps_tool);
        (self.styles, self.own) = (before.styles, before.own);
        (self.grid, self.snap) = (before.grid, before.snap);
        self.warned_of_blur = before.warned_of_blur;
    }

    /// The picture gets another form, and everything in it gets another place.
    pub(super) fn watch_through(
        &mut self,
        things: &Arc<[Thing]>,
        new: impl Fn(&[Arc<Mark>]) -> Vec<Arc<Mark>>,
    ) {
        let now = &self.now.sheet.things;
        if let Some(watched) = &mut self.watched
            && Arc::ptr_eq(&watched.things, now)
        {
            watched.marks = new(&watched.marks);
            watched.things = things.clone();
        }
    }
}

/// Whether the marks `after` let see more than those `before`, in a picture that has kept its form.
fn shows_more(before: &[Arc<Mark>], after: &[Arc<Mark>], ruler: &Ruler, picture: &Area) -> bool {
    let covers = before.iter().enumerate();
    let mut covers = covers.filter(|(_, mark)| hides_something(mark));
    covers.any(|(at, cover)| {
        let below = before[..at].iter().filter(|mark| {
            let bounds = ruler.bounds(mark).grown(width(mark, ruler));
            has_something_in_it(mark) && ruler.bounds(cover).shared_with(&bounds).is_some()
        });
        let below: Vec<_> = below.collect();
        if below.iter().any(|mark| comes_out(mark, before, after)) {
            return true;
        }
        // Only what still lies above all of that can hide it.
        let is_below = |mark: &Arc<Mark>| below.iter().any(|below| below.id == mark.id);
        let from = after.iter().rposition(is_below).map_or(0, |last| last + 1);
        let above = after[from..].iter().filter(|it| is_as_good(it, cover));
        let above: Vec<_> = above.collect();
        if above.iter().any(|it| covers_the_same(it, cover)) {
            return false;
        }
        let now = above.iter().flat_map(|it| outlines(it, ruler, ROUNDING));
        let now: Vec<Outline> = now.collect();
        let whole = corners(picture, 0.0);
        let places = outlines(cover, ruler, 0.0).into_iter();
        let mut places = places.map(|place| match below.is_empty() {
            true => within(place, &whole),
            // What lies outside of the picture now can be moved into it the next time.
            false => place,
        });
        places.any(|place| !is_covered(place, &now))
    })
}

/// What a mark hides, as it lies in the picture. So much `more` on every side.
pub(super) fn outlines(mark: &Mark, ruler: &Ruler, more: f32) -> Vec<Outline> {
    let center = ruler.area(mark).center();
    let areas = hidden_by(mark).into_iter().map(|area| area.grown(more));
    areas
        .map(|area| around(&area, center, mark.turned).to_vec())
        .collect()
}

/// The corners of an area that is turned together with everything around it.
pub(super) fn around(area: &Area, center: Point, degrees: f32) -> [Point; 4] {
    corners(area, 0.0).map(|corner| turned(corner, center, degrees))
}

/// The places where nobody can see what lies below this mark.
fn hidden_by(mark: &Mark) -> Vec<Area> {
    match &mark.kind {
        Kind::Simplify { words, .. } if !mark.style.pictures_too => words.clone(),
        _ => mark.hides(),
    }
}

fn hides_something(mark: &Mark) -> bool {
    !hidden_by(mark).is_empty()
}

/// Whether it hides everything at least as well. Bars still tell how long the words are, and blurred words can sometimes be read.
fn is_as_good(now: &Mark, before: &Mark) -> bool {
    let rank = |mark: &Mark| match (&mark.kind, mark.style.cover) {
        (Kind::Hide(_), Cover::BlackOut) => 2,
        (Kind::Hide(_), Cover::Blur | Cover::Squares) => 0,
        _ => 1,
    };
    let (new, old) = (rank(now), rank(before));
    new > old || new == old && (old > 0 || washed(&now.style) >= washed(&before.style))
}

/// Without looking at each place, because nearly always nobody has touched it.
fn covers_the_same(now: &Mark, before: &Mark) -> bool {
    now.turned == before.turned && hidden_by(now) == hidden_by(before) && {
        // Turned around the middle of all its areas, which are more if the boxes for pictures count.
        now.turned == 0.0 || now.kind == before.kind
    }
}

/// What may have been hidden because of what it says or shows. An arrow tells nothing.
pub(super) fn has_something_in_it(mark: &Mark) -> bool {
    matches!(
        mark.kind,
        Kind::Text { .. } | Kind::Bubble { .. } | Kind::Pen(_) | Kind::Piece { .. }
    )
}

/// How far the line of a mark reaches out of its box.
fn width(mark: &Mark, ruler: &Ruler) -> f32 {
    (mark.style.width.max(mark.style.edge_width) * ruler.scale).max(1.0)
}

/// Whether what lay below a cover is not where it was, or is there once more.
fn comes_out(hidden: &Mark, before: &[Arc<Mark>], after: &[Arc<Mark>]) -> bool {
    after.iter().any(|mark| {
        if mark.id == hidden.id {
            // Nearly everything about its look can make it larger, above all its shadow.
            let same_look = Style {
                color: mark.style.color,
                ..hidden.style.clone()
            };
            return !is_the_same(&mark.kind, &hidden.kind)
                || mark.turned != hidden.turned
                || mark.style != same_look;
        }
        let is_new = before.iter().all(|known| known.id != mark.id);
        is_new && has_the_same_in_it(mark, hidden)
    })
}

fn is_the_same(one: &Kind, other: &Kind) -> bool {
    match (one, other) {
        // Nearly always it is the same picture, and then nobody has to look at its pixels.
        (
            Kind::Piece { pixels, area, .. },
            Kind::Piece {
                pixels: others,
                area: place,
                ..
            },
        ) => area == place && (Arc::ptr_eq(pixels, others) || pixels == others),
        (one, other) => one == other,
    }
}

fn has_the_same_in_it(new: &Mark, hidden: &Mark) -> bool {
    match (&new.kind, &hidden.kind) {
        (Kind::Piece { pixels, .. }, Kind::Piece { pixels: others, .. }) => {
            Arc::ptr_eq(pixels, others) || pixels == others
        }
        // Moved somewhere else, all of its points are others, but there are as many.
        (Kind::Pen(points), Kind::Pen(others)) => points.len() == others.len(),
        (Kind::Text { .. } | Kind::Bubble { .. }, Kind::Text { .. } | Kind::Bubble { .. }) => {
            let words = hidden.style.words.trim();
            !words.is_empty() && new.style.words.contains(words)
        }
        _ => false,
    }
}

/// The corners of something without a dent, one after the other.
pub(super) type Outline = Vec<Point>;

fn size(outline: &[Point]) -> f32 {
    let Some(first) = outline.first() else {
        return 0.0;
    };
    // From its own corner, because far from the corner of a large picture the numbers are too coarse.
    let from = |at: &Point| (at.x - first.x, at.y - first.y);
    let sides = outline.windows(2).map(|side| {
        let ((x, y), (right, down)) = (from(&side[0]), from(&side[1]));
        x * down - right * y
    });
    sides.sum::<f32>().abs() / 2.0
}

/// The part of an outline on the same side of a line as `inner`, and the part beyond it.
fn split(outline: &[Point], (from, to): (Point, Point), inner: Point) -> (Outline, Outline) {
    let side = |at: Point| (to.x - from.x) * (at.y - from.y) - (to.y - from.y) * (at.x - from.x);
    let sign = if side(inner) < 0.0 { -1.0 } else { 1.0 };
    let (mut inside, mut outside) = (Vec::new(), Vec::new());
    let next = outline.iter().cycle().skip(1);
    for (one, next) in outline.iter().zip(next) {
        let (here, there) = (side(*one) * sign, side(*next) * sign);
        if here >= 0.0 {
            inside.push(*one);
        }
        if here <= 0.0 {
            outside.push(*one);
        }
        if here * there < 0.0 {
            let part = here / (here - there);
            let cut = Point {
                x: one.x + part * (next.x - one.x),
                y: one.y + part * (next.y - one.y),
            };
            inside.push(cut);
            outside.push(cut);
        }
    }
    (inside, outside)
}

fn lines(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let next = outline.iter().cycle().skip(1);
    outline.iter().copied().zip(next.copied())
}

/// What of it lies in the other one.
fn within(outline: Outline, other: &[Point]) -> Outline {
    let inner = box_of(other).center();
    lines(other).fold(outline, |rest, line| split(&rest, line, inner).0)
}

/// Whether nothing of a place is left once all these lie on it. They cannot hide it if they only touch each other.
pub(super) fn is_covered(place: Outline, covers: &[Outline]) -> bool {
    let mut left = vec![place];
    for cover in covers {
        let (around, inner) = (box_of(cover), box_of(cover).center());
        if size(cover) < NOTHING {
            continue;
        }
        let pieces = left.into_iter().flat_map(|piece| {
            if box_of(&piece).shared_with(&around).is_none() {
                return vec![piece];
            }
            let mut rest = piece;
            let mut outside = Vec::new();
            for line in lines(cover) {
                let (inside, beyond) = split(&rest, line, inner);
                outside.push(beyond);
                rest = inside;
            }
            outside
        });
        left = pieces.filter(|piece| size(piece) >= NOTHING).collect();
        if left.is_empty() {
            return true;
        }
    }
    left.iter().all(|piece| size(piece) < NOTHING)
}
