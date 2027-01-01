//! Puts the parts of a long page together. How far it moved between two of them is seen in the pixels alone: a wheel, a page and
//! a scroll bar all say something else now and then.
//!
//! Each new part only brings its lower half. So what stays at the top or lies over the bottom of every part is in the whole once.

mod fit;
#[cfg(test)]
mod tests;

use fit::{Grid, fit};

/// So high a picture may become. Few programs open a higher one.
const MOST_ROWS: usize = 30_000;
/// A very wide one ends earlier, because it would fill the memory.
const MOST_PIXELS: usize = 100_000_000;
/// The memory for so many parts at once, because a large picture should not be copied for each.
const PARTS_AHEAD: usize = 4;

/// What one part shows. Four bytes for each pixel: red, green, blue, and how much it covers.
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    rgba: Vec<u8>,
}

impl Frame {
    /// Nothing if that is not as many bytes as it needs.
    pub fn new(width: usize, height: usize, rgba: Vec<u8>) -> Option<Frame> {
        let bytes = width.checked_mul(height)?.checked_mul(4)?;
        (bytes > 0 && bytes == rgba.len()).then_some(Frame {
            width,
            height,
            rgba,
        })
    }

    fn row(&self, row: usize) -> &[u8] {
        &self.rgba[row * self.width * 4..(row + 1) * self.width * 4]
    }

    fn pixel(&self, x: usize, y: usize) -> &[u8] {
        &self.rgba[(y * self.width + x) * 4..][..4]
    }

    /// Without the bar that lies over the right edge only while something scrolls. Everything else there is one color from left
    /// to right, and only then it is certain what is below the bar. `edge` is how wide the bar can be.
    fn without_bar(mut self, edge: usize) -> Frame {
        let Some(from) = self.width.checked_sub(edge + 1).filter(|_| edge > 0) else {
            return self;
        };
        let covered = |y: &usize| {
            let ground = self.pixel(from, *y);
            let mut beside = (from + 1..self.width).map(|x| self.pixel(x, *y));
            beside.any(|it| !fit::is_same_color(it, ground))
        };
        let rows: Vec<_> = (0..self.height).filter(covered).collect();
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return self;
        };
        let is_one_piece = last - first + 1 == rows.len();
        if !is_one_piece || rows.len() < edge || rows.len() * 10 > self.height * 9 {
            return self;
        }
        for y in rows {
            let ground = self.pixel(from, y).to_owned();
            let line = y * self.width * 4;
            let covered = &mut self.rgba[line + from * 4..line + self.width * 4];
            covered.copy_from_slice(&ground.repeat(self.width - from));
        }
        self
    }
}

fn pixels(bytes: &[u8]) -> &[[u8; 4]] {
    bytes.as_chunks().0
}

/// How what a window shows has moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    /// Not at all. Something small may have changed, such as a caret.
    Still,
    /// The page went on by so many rows.
    Down(usize),
    Up(usize),
    /// They have nothing in common that tells it.
    Apart,
}

/// From one part to a later one. `about` is how many rows it probably was. It only decides if several fit equally well.
pub fn moved(before: &Frame, after: &Frame, about: Option<usize>) -> Moved {
    if (before.width, before.height) != (after.width, after.height) {
        return Moved::Apart;
    }
    let (one, other) = (Grid::new(before), Grid::new(after));
    if one.is_still(&other) {
        return Moved::Still;
    }
    if let Some(down) = fit((before, &one), (after, &other), about, 0) {
        return Moved::Down(down.rows);
    }
    if let Some(up) = fit((after, &other), (before, &one), about, 0) {
        return Moved::Up(up.rows);
    }
    match one.mostly_stays(&other) {
        true => Moved::Still,
        false => Moved::Apart,
    }
}

/// Whether nothing moves any more, apart from something small.
pub fn is_at_rest(before: &Frame, after: &Frame) -> bool {
    (before.width, before.height) == (after.width, after.height)
        && Grid::new(before).is_nearly(&Grid::new(after))
}

/// What came of one more part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    /// So many rows of the page are new.
    New(usize),
    /// Nothing has moved.
    Still,
    /// It does not follow the last one, so it was left out.
    Apart,
    /// Nothing more fits into a picture.
    Full,
}

/// Which rows of a part the whole has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    part: usize,
    /// The first one of the part, and where it is in the whole. It goes on to the next piece.
    from: usize,
    at: usize,
}

/// What stays at the left and at the right while the rest moves, in pixels, and how many rows stay at the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sides {
    left: usize,
    right: usize,
    bottom: usize,
}

pub struct Joiner {
    first: Frame,
    last: Frame,
    grid: Grid,
    /// The number of `last`, and where its first row is in the whole.
    part: usize,
    at: usize,
    rgba: Vec<u8>,
    pieces: Vec<Piece>,
    sides: Option<Sides>,
    edge: usize,
    most_rows: usize,
    is_full: bool,
}

/// The whole page, and where each part went.
pub struct Joined {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pieces: Vec<Piece>,
    sides: Option<Sides>,
    /// How high each part was.
    part_height: usize,
}

impl Joiner {
    /// `edge` is how wide a bar for scrolling can be at the right, in pixels. 0 if there is none.
    pub fn new(first: Frame, edge: usize) -> Joiner {
        let first = first.without_bar(edge);
        Joiner {
            grid: Grid::new(&first),
            last: first.clone(),
            part: 0,
            at: 0,
            rgba: first.rgba.clone(),
            pieces: vec![Piece {
                part: 0,
                from: 0,
                at: 0,
            }],
            sides: None,
            edge,
            most_rows: MOST_ROWS.min(MOST_PIXELS / first.width).max(first.height),
            is_full: false,
            first,
        }
    }

    /// The next part. They are counted from 1, also those that were left out. `about` is how many rows it probably moved, which
    /// only decides if several fit equally well.
    pub fn add(&mut self, next: Frame, about: Option<usize>) -> Added {
        self.part += 1;
        if self.is_full {
            return Added::Full;
        }
        if (next.width, next.height) != (self.last.width, self.last.height) {
            return Added::Apart;
        }
        let next = next.without_bar(self.edge);
        let grid = Grid::new(&next);
        if self.grid.is_still(&grid) {
            return Added::Still;
        }
        let Some(found) = fit((&self.last, &self.grid), (&next, &grid), about, self.edge) else {
            return match self.grid.mostly_stays(&grid) {
                true => Added::Still,
                false => Added::Apart,
            };
        };
        self.at += found.rows;
        let sides = Sides {
            left: found.left,
            right: found.right,
            bottom: found.bottom,
        };
        self.sides = Some(self.sides.map_or(sides, |known| Sides {
            left: known.left.min(sides.left),
            right: known.right.min(sides.right),
            bottom: known.bottom.min(sides.bottom),
        }));
        self.put(&next, found.seam);
        (self.last, self.grid) = (next, grid);
        if self.is_full {
            return Added::Full;
        }
        Added::New(found.rows)
    }

    /// The last part that was added.
    pub fn last(&self) -> &Frame {
        &self.last
    }

    /// Where its first row is in the whole.
    pub fn at(&self) -> usize {
        self.at
    }

    /// Everything from this row of the part on takes the place of what was there.
    fn put(&mut self, next: &Frame, seam: usize) {
        let line = next.width * 4;
        let at = self.at + seam;
        self.rgba.truncate(at * line);
        let new = &next.rgba[seam * line..];
        if self.rgba.capacity() < self.rgba.len() + new.len() {
            let most = self.most_rows * line;
            let more = (next.rgba.len() * PARTS_AHEAD).min(most.saturating_sub(self.rgba.len()));
            self.rgba.reserve_exact(more.max(new.len()));
        }
        self.rgba.extend_from_slice(new);
        self.pieces.retain(|it| it.at < at);
        self.pieces.push(Piece {
            part: self.part,
            from: seam,
            at,
        });
        if self.rgba.len() > self.most_rows * line {
            self.rgba.truncate(self.most_rows * line);
            self.is_full = true;
        }
    }

    pub fn finish(mut self) -> Joined {
        if let Some(sides) = self.sides {
            self.clear_the_sides(sides);
        }
        let (width, part_height) = (self.first.width, self.first.height);
        Joined {
            width,
            height: self.rgba.len() / (width * 4),
            rgba: self.rgba,
            pieces: self.pieces,
            sides: self.sides,
            part_height,
        }
    }

    /// What stays at a side is there once, as the first part shows it. Below it only its ground goes on.
    fn clear_the_sides(&mut self, sides: Sides) {
        let (width, height) = (self.first.width, self.first.height);
        let line = width * 4;
        let all = self.rgba.len() / line;
        let shown = height - sides.bottom;
        // A picture that was cut at its highest row has no end with a bar.
        let end = if self.is_full {
            all
        } else {
            all - sides.bottom
        };
        for columns in [0..sides.left, width - sides.right..width] {
            if columns.is_empty() {
                continue;
            }
            let bytes = columns.start * 4..columns.end * 4;
            let ground = ground(&self.first, columns, shown).repeat(bytes.len() / 4);
            for row in 0..end {
                let to = &mut self.rgba[row * line..][bytes.clone()];
                match row < shown {
                    true => to.copy_from_slice(&self.first.row(row)[bytes.clone()]),
                    false => to.copy_from_slice(&ground),
                }
            }
        }
    }
}

/// The color that most pixels have in these columns.
fn ground(frame: &Frame, columns: std::ops::Range<usize>, rows: usize) -> Vec<u8> {
    let mut counts = std::collections::HashMap::<&[u8], usize>::new();
    for row in 0..rows {
        for x in columns.clone() {
            *counts.entry(frame.pixel(x, row)).or_default() += 1;
        }
    }
    // Of two that are there equally often always the same one, so that the picture does not change from time to time.
    let most = counts
        .into_iter()
        .max_by_key(|(color, count)| (*count, *color));
    most.map_or(vec![255; 4], |(color, _)| color.to_owned())
}

impl Joined {
    /// Where this pixel of a part is in the whole. Nothing if the whole has it from another part.
    pub fn row_of(&self, part: usize, x: usize, row: usize) -> Option<usize> {
        if x >= self.width || row >= self.part_height {
            return None;
        }
        let at_a_side = self.sides.filter(|sides| {
            let is_beside = x < sides.left || x >= self.width - sides.right;
            is_beside && row < self.part_height - sides.bottom
        });
        if at_a_side.is_some() {
            return (part == 0).then_some(row);
        }
        let index = self.pieces.iter().position(|it| it.part == part)?;
        let piece = self.pieces[index];
        let at = piece.at + row.checked_sub(piece.from)?;
        let end = self.pieces.get(index + 1).map_or(self.height, |it| it.at);
        (at < end).then_some(at)
    }
}
