//! How far a page has moved between two pictures of the same window.

use super::{Frame, pixels};
use std::ops::Range;

/// So many cells lie beside each other, or fewer in a narrow picture.
const ACROSS: usize = 96;
/// Two cells with about the same light are the same. They go from 0 to 255.
const ALIKE: u8 = 3;
/// The same for one color of a pixel. Letters are not always drawn the same in another place.
const ALIKE_COLOR: u8 = 24;
/// At least so many rows have to be in both pictures.
const FEWEST_ROWS: usize = 12;
/// So many edges have to fit. What is the same everywhere fits anywhere.
const FEWEST_EDGES: usize = 8;
/// If the pictures share only a little, the edges have to be in so many rows. One line under a heading fits under every other one.
const FEWEST_TELLING: usize = 6;
/// The part of the edges that may differ. Up to the first one it is certain without anything else.
const CERTAIN: f32 = 0.2;
const LIKELY: f32 = 0.45;
/// To find out quickly which distances are worth a closer look.
const SAMPLES: usize = 160;
const CLOSER: usize = 40;
const CLOSEST: usize = 8;
/// So often the color changes from the top of a bar for scrolling to its bottom.
const MOST_COLORS: usize = 10;

/// The light of a picture in small cells, one pixel high. Letters differ in them, and a large picture is compared quickly.
pub struct Grid {
    across: usize,
    rows: usize,
    light: Vec<u8>,
    /// Whether a cell differs from the one above it. Only that says something.
    edges: Vec<bool>,
    /// In pixels.
    cell: usize,
}

/// How many cells fit, and how many do not.
#[derive(Clone, Copy, Default)]
struct Score {
    good: usize,
    bad: usize,
}

impl Score {
    /// The part that does not fit, among those that say something.
    fn rate(self) -> f32 {
        self.bad as f32 / (self.good + self.bad).max(1) as f32
    }
}

/// What both pictures have in common.
pub struct Fit {
    /// The page went on by so many rows.
    pub rows: usize,
    /// The row of the later picture from which on it takes over.
    pub seam: usize,
    /// Columns in pixels, and rows, that stay where they are.
    pub left: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Grid {
    pub fn new(frame: &Frame) -> Grid {
        let cell = frame.width.div_ceil(ACROSS).max(4).min(frame.width);
        let across = frame.width.div_ceil(cell);
        let mut light = Vec::with_capacity(across * frame.height);
        for row in 0..frame.height {
            light.extend(pixels(frame.row(row)).chunks(cell).map(|cell| {
                let count = cell.len() * 8;
                let sum: usize = cell
                    .iter()
                    .map(|it| 2 * usize::from(it[0]) + 5 * usize::from(it[1]) + usize::from(it[2]))
                    .sum();
                (sum / count) as u8
            }));
        }
        let edges =
            (0..light.len()).map(|at| at >= across && differs(light[at], light[at - across]));
        Grid {
            across,
            rows: frame.height,
            edges: edges.collect(),
            light,
            cell,
        }
    }

    fn line(&self, row: usize) -> &[u8] {
        &self.light[row * self.across..(row + 1) * self.across]
    }

    /// Of one row that did not move.
    fn stays(&self, later: &Grid, row: usize) -> Score {
        let edges = &self.edges[row * self.across..(row + 1) * self.across];
        let mut score = Score::default();
        for ((a, b), edge) in self.line(row).iter().zip(later.line(row)).zip(edges) {
            if differs(*a, *b) {
                score.bad += 1;
            } else if *edge {
                score.good += 1;
            }
        }
        score
    }

    /// A row that is the same in both, apart from something as small as a clock in a bar.
    fn is_fixed(&self, later: &Grid, row: usize) -> bool {
        let score = self.stays(later, row);
        score.bad == 0 || score.bad <= 2 && score.good >= 6
    }

    pub fn is_still(&self, later: &Grid) -> bool {
        (0..self.rows).all(|row| self.line(row) == later.line(row))
    }

    /// Nothing but a caret or a small sign has changed.
    pub fn is_nearly(&self, later: &Grid) -> bool {
        let cells = self.light.iter().zip(&later.light);
        cells.filter(|(a, b)| differs(**a, **b)).count() * 300 <= self.light.len()
    }

    /// Something changes, but only in a small part of it: a film plays, or a caret blinks.
    pub fn mostly_stays(&self, later: &Grid) -> bool {
        let changes = |at: usize| differs(self.light[at], later.light[at]);
        let in_row = |row: &usize| (0..self.across).any(|it| changes(row * self.across + it));
        let in_column = |it: &usize| (0..self.rows).any(|row| changes(row * self.across + it));
        let rows = (0..self.rows).filter(in_row).count();
        let columns = (0..self.across).filter(in_column).count();
        rows * columns * 4 <= self.light.len() || self.is_nearly(later)
    }
}

fn differs(a: u8, b: u8) -> bool {
    a.abs_diff(b) > ALIKE
}

pub fn is_same_color(a: &[u8], b: &[u8]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= ALIKE_COLOR)
}

/// The part of both pictures in which something moves. What stays at the edges is left out, or it would speak against any distance.
struct Zone {
    rows: Range<usize>,
    /// Of the cells.
    columns: Vec<usize>,
    before: Cells,
    after: Cells,
}

/// The cells of the zone alone, beside each other.
struct Cells {
    light: Vec<u8>,
    edges: Vec<bool>,
    /// The rows in which there is an edge, a few of them from everywhere.
    samples: Vec<usize>,
}

impl Cells {
    fn new(grid: &Grid, rows: &Range<usize>, columns: &[usize]) -> Cells {
        let all = || {
            rows.clone()
                .flat_map(|row| columns.iter().map(move |it| row * grid.across + it))
        };
        let light: Vec<_> = all().map(|at| grid.light[at]).collect();
        let edges: Vec<_> = all().map(|at| grid.edges[at]).collect();
        let lines = edges.chunks(columns.len().max(1)).enumerate();
        let telling = lines.filter(|(_, line)| line.contains(&true));
        let telling: Vec<_> = telling.map(|(row, _)| row).collect();
        let step = telling.len().div_ceil(SAMPLES).max(1);
        Cells {
            light,
            edges,
            samples: telling.into_iter().step_by(step).collect(),
        }
    }
}

impl Zone {
    fn new(before: &Grid, after: &Grid) -> Option<Zone> {
        let is_fixed = |row: &usize| before.is_fixed(after, *row);
        let top = (0..before.rows).take_while(is_fixed).count();
        let bottom = (top..before.rows).rev().take_while(is_fixed).count();
        let rows = top..before.rows - bottom;
        let changes = |column: &usize| {
            let at = |row: usize| row * before.across + column;
            rows.clone()
                .any(|row| differs(before.light[at(row)], after.light[at(row)]))
        };
        let columns: Vec<_> = (0..before.across).filter(changes).collect();
        (rows.len() > FEWEST_ROWS && !columns.is_empty()).then(|| Zone {
            before: Cells::new(before, &rows, &columns),
            after: Cells::new(after, &rows, &columns),
            rows,
            columns,
        })
    }

    fn least(&self) -> usize {
        (self.rows.len() / 12).max(FEWEST_ROWS)
    }

    /// Of these rows of the later picture, if the page went on by `moved` rows. Counted from the top of the zone.
    fn score(&self, moved: usize, rows: impl Iterator<Item = usize>) -> Score {
        let across = self.columns.len();
        let mut score = Score::default();
        for row in rows {
            let (from, to) = ((row + moved) * across, row * across);
            let (a, b) = (
                &self.before.light[from..from + across],
                &self.after.light[to..to + across],
            );
            let (edge_a, edge_b) = (
                &self.before.edges[from..from + across],
                &self.after.edges[to..to + across],
            );
            for it in 0..across {
                // A bar that lies over the page changes all of its ground, but has no more edges than the rest.
                let tells = edge_a[it] || edge_b[it];
                let differs = differs(a[it], b[it]);
                score.bad += usize::from(tells && differs);
                score.good += usize::from(tells && !differs);
            }
        }
        score
    }

    fn quick(&self, moved: usize) -> Score {
        let shared = self.rows.len() - moved;
        let later = self.after.samples.iter().copied();
        let earlier = self.before.samples.iter();
        let earlier = earlier.filter_map(|row| row.checked_sub(moved));
        self.score(moved, later.chain(earlier).filter(|row| *row < shared))
    }

    fn all(&self, moved: usize) -> Score {
        self.score(moved, 0..self.rows.len() - moved)
    }

    /// Those that fit best, and of those that fit equally well the nearest to what was asked for.
    fn distances(&self, about: Option<usize>) -> Vec<usize> {
        let far = |moved: usize| about.map_or(moved, |about| about.abs_diff(moved));
        let most = self.rows.len().saturating_sub(self.least());
        let mut all: Vec<_> = (1..=most).map(|it| (self.quick(it), it)).collect();
        with_enough(&mut all, 20);
        let others = all.clone();
        keep_the_best(&mut all, 0.08);
        all.sort_by_key(|(_, it)| far(*it));
        all.truncate(CLOSER);
        for (score, moved) in &mut all {
            *score = self.all(*moved);
        }
        with_enough(&mut all, 10);
        keep_the_best(&mut all, 0.06);
        let now = self.score(0, 0..self.rows.len()).rate();
        let next_best = next_best(&all, &others);
        all.retain(|(score, moved)| {
            let rate = score.rate();
            let is_certain = rate <= CERTAIN;
            // Something lies over the page or plays on it. Then this one has to be much better than all others, and both pictures
            // have to share a good part. By chance, half of the edges of a text fit.
            let is_much_better = rate <= LIKELY && rate * 1.5 <= next_best;
            let is_large = (self.rows.len() - moved) * 3 >= self.rows.len();
            let is_proof = is_large || self.telling_rows(*moved) >= FEWEST_TELLING;
            // A page that did not move fits best where it is.
            rate * 1.6 <= now && (is_certain && is_proof || is_much_better && is_large)
        });
        all.into_iter().map(|(_, moved)| moved).collect()
    }

    /// In how many rows an edge fits.
    fn telling_rows(&self, moved: usize) -> usize {
        let rows = 0..self.rows.len() - moved;
        let fits = |row: &usize| self.score(moved, std::iter::once(*row)).good > 0;
        rows.filter(fits).count()
    }
}

/// How badly the next one fits that is not right beside the best one.
fn next_best(best: &[(Score, usize)], others: &[(Score, usize)]) -> f32 {
    let by_rate = |a: &&(Score, usize), b: &&(Score, usize)| a.0.rate().total_cmp(&b.0.rate());
    let Some((_, best)) = best.iter().min_by(by_rate) else {
        return 1.0;
    };
    let rest = others.iter().filter(|(_, it)| it.abs_diff(*best) > 3);
    rest.map(|(score, _)| score.rate()).fold(1.0, f32::min)
}

/// Only those with enough edges that fit. What fits nowhere is no proof, and a few edges fit anywhere.
fn with_enough(all: &mut Vec<(Score, usize)>, part: usize) {
    let most = all.iter().map(|(score, _)| score.good).max().unwrap_or(0);
    let fewest = FEWEST_EDGES.max(most / part);
    all.retain(|(score, _)| score.good >= fewest);
}

/// Only those that are not worse than the best by more than this.
fn keep_the_best(all: &mut Vec<(Score, usize)>, by: f32) {
    let rates = all.iter().map(|(score, _)| score.rate());
    let best = rates.min_by(f32::total_cmp).unwrap_or(0.0);
    all.retain(|(score, _)| score.rate() <= best + by);
}

/// Nothing if they do not fit together in any way, or if the page did not move. `edge` is how wide the bar for scrolling can be.
pub fn fit(
    (before, grid_before): (&Frame, &Grid),
    (after, grid_after): (&Frame, &Grid),
    about: Option<usize>,
    edge: usize,
) -> Option<Fit> {
    let zone = Zone::new(grid_before, grid_after)?;
    let mut distances = zone.distances(about);
    distances.truncate(CLOSEST);
    let rows = match distances[..] {
        [] => return None,
        [only] => only,
        _ => closest(&zone, before, after, &distances, grid_before.cell),
    };
    let shared = zone.rows.start..zone.rows.end - rows;
    let (left, right) = sides(before, after, rows, &shared, edge);
    Some(Fit {
        rows,
        seam: seam(before, after, rows, &shared, left..before.width - right),
        left,
        right,
        bottom: before.height - zone.rows.end,
    })
}

/// In a table, rows often differ in nothing but one number. That is only seen in the pixels.
fn closest(zone: &Zone, before: &Frame, after: &Frame, distances: &[usize], cell: usize) -> usize {
    let wrong = |moved: usize| {
        let rows = zone.rows.start..zone.rows.end - moved;
        let count = rows.len() as f32;
        let wrong = rows.map(|row| {
            let (a, b) = (pixels(before.row(row + moved)), pixels(after.row(row)));
            let cells = zone.columns.iter().map(|it| {
                let here = it * cell..((it + 1) * cell).min(a.len());
                let both = a[here.clone()].iter().zip(&b[here]);
                both.filter(|(a, b)| !is_same_color(*a, *b)).count()
            });
            cells.sum::<usize>()
        });
        wrong.sum::<usize>() as f32 / count
    };
    let all: Vec<_> = distances.iter().map(|it| (*it, wrong(*it))).collect();
    let best = all.iter().map(|it| it.1).min_by(f32::total_cmp);
    let best = best.unwrap_or(0.0);
    // They come with the nearest one first.
    let nearest = all.iter().find(|(_, wrong)| *wrong <= best + 0.05);
    nearest.map_or(distances[0], |(moved, _)| *moved)
}

/// What one column of pixels says about the place where the page ends.
#[derive(Clone, Copy, PartialEq)]
enum Column {
    Stays,
    Moves,
    /// It has the same color from top to bottom.
    Silent,
}

/// How many columns at the left and at the right stay where they are while the page between them moves, such as a list of pages
/// or the bar for scrolling. That bar is no wider than `edge`.
fn sides(
    before: &Frame,
    after: &Frame,
    moved: usize,
    rows: &Range<usize>,
    edge: usize,
) -> (usize, usize) {
    let width = before.width;
    let differs =
        |x: usize, y: usize, by: usize| !is_same_color(before.pixel(x, y + by), after.pixel(x, y));
    // Where something lies over the page, all columns look as if they stayed.
    let is_covered = |y: &usize| (0..width).filter(|x| differs(*x, *y, moved)).count() * 2 > width;
    let rows: Vec<_> = rows.clone().filter(|y| !is_covered(y)).collect();
    let ask = |x: usize| {
        let stays = rows.iter().filter(|y| differs(x, **y, 0)).count();
        let moves = rows.iter().filter(|y| differs(x, **y, moved)).count();
        // What moves in the bar goes its own way.
        let is_bar = x + edge >= width && is_plain(before, x) && is_plain(after, x);
        if moves * 50 > rows.len() && (is_bar || stays * 2 < moves) {
            Column::Stays
        } else if stays == 0 && moves == 0 {
            Column::Silent
        } else {
            Column::Moves
        }
    };
    // More than half of a window is no side of it.
    let count = |columns: &mut dyn Iterator<Item = usize>| {
        let said = columns.take(width / 2).map(ask);
        let said = said.take_while(|it| *it != Column::Moves).enumerate();
        let last = said.filter(|(_, it)| *it == Column::Stays).last();
        last.map_or(0, |(index, _)| index + 1)
    };
    (count(&mut (0..width)), count(&mut (0..width).rev()))
}

/// Whether a column has as few colors as a bar for scrolling: its ground, what moves in it, and an arrow at each end.
fn is_plain(frame: &Frame, x: usize) -> bool {
    let changes = |y: &usize| !is_same_color(frame.pixel(x, *y - 1), frame.pixel(x, *y));
    (1..frame.height).filter(changes).count() <= MOST_COLORS
}

/// The row in the middle of what both show, or the nearest one that is the same in both. There nobody sees where they meet, and
/// what lies over the top or the bottom of a part is far away.
fn seam(
    before: &Frame,
    after: &Frame,
    moved: usize,
    rows: &Range<usize>,
    columns: Range<usize>,
) -> usize {
    let wrong = |row: usize| {
        let (a, b) = (pixels(before.row(row + moved)), pixels(after.row(row)));
        let both = a[columns.clone()].iter().zip(&b[columns.clone()]);
        both.filter(|(a, b)| a != b).count()
    };
    let middle = rows.start + rows.len() / 2;
    let mut nearest: Vec<_> = rows.clone().collect();
    nearest.sort_by_key(|row| row.abs_diff(middle));
    let mut best = (usize::MAX, middle);
    for row in nearest {
        // The row above it stays from the earlier part, so it has to fit as well.
        let above = row.checked_sub(1).filter(|it| rows.contains(it));
        let wrong = wrong(row) + above.map_or(0, wrong);
        if wrong < best.0 {
            best = (wrong, row);
        }
        if wrong == 0 {
            break;
        }
    }
    best.1
}
