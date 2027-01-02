//! How pixels of the screen get into a picture of the video. All pictures of a video have the same size, also if a window gets larger
//! or smaller meanwhile, and a display can have more pixels than a video.
//!
//! Most pictures have just the size of what they show. Then rows are copied, and nothing else happens to them.

use crate::video::fitting;
use crate::windows::points::{Area, Scale};
use openctrl_core::screen::Place;
use std::{num::NonZero, thread};

/// Rows of pixels as the system gives them: blue, green, red and a byte that is not used. There can be a gap after each row.
#[derive(Clone, Copy)]
pub struct Surface<'a> {
    pub bytes: &'a [u8],
    /// Bytes from one row to the next.
    pub line: usize,
    pub width: usize,
    pub height: usize,
}

/// A piece of the screen in the picture, and where its top left corner is in what the picture shows.
#[derive(Clone, Copy)]
pub struct Piece<'a> {
    pub surface: Surface<'a>,
    pub at: (i32, i32),
}

/// How large the pictures are, and what they show in the beginning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub size: (u32, u32),
    /// In pixels of the screen. Without a fraction, and mostly the same as the size.
    shows: (f64, f64),
}

impl Measure {
    /// Of something that has so many pixels on the screen.
    pub fn of(width: u32, height: u32) -> Measure {
        let size = fitting(width, height);
        let is_whole = size.0 >= width && size.1 >= height;
        // A picture that is a pixel larger, because a video has only even numbers, shows a pixel beside it.
        let (wide, high) = if is_whole { size } else { (width, height) };
        Measure {
            size,
            shows: (f64::from(wide), f64::from(high)),
        }
    }

    /// What a picture shows now, in pixels of the screen from the top left corner of the window. A window that became larger is
    /// shown smaller, and beside one that became smaller there is nothing. So its shape stays as it is.
    pub fn shows(&self, width: u32, height: u32) -> (f64, f64) {
        let (wide, high) = self.shows;
        let larger = (f64::from(width) / wide).max(f64::from(height) / high);
        // One pixel more or less is the one that makes the number even.
        let larger = if larger * wide < wide + 1.5 {
            1.0
        } else {
            larger
        };
        (wide * larger, high * larger)
    }
}

/// A part of a display that is in the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    /// Its number in the list.
    pub display: usize,
    /// In pixels from the corner of the display.
    pub from: Area,
    /// In pixels from the corner of what the picture shows.
    pub at: (i32, i32),
}

/// Where a picture is that shows so many pixels from this corner on.
pub fn place_of(corner: (i32, i32), shows: (f64, f64), scale: Scale) -> Place {
    let (x, y) = scale.point(corner);
    let points = |pixels: f64| (pixels / f64::from(scale.factor)) as f32;
    Place {
        x,
        y,
        width: points(shows.0),
        height: points(shows.1),
    }
}

/// Which displays this part of the screen is on. An area over two displays has a part of each.
pub fn tiles(area: Area, displays: &[Area]) -> Vec<Tile> {
    let tile = |(display, own): (usize, &Area)| {
        let both = own.overlap(area)?;
        Some(Tile {
            display,
            from: Area {
                left: both.left - own.left,
                top: both.top - own.top,
                right: both.right - own.left,
                bottom: both.bottom - own.top,
            },
            at: (both.left - area.left, both.top - area.top),
        })
    };
    displays.iter().enumerate().filter_map(tile).collect()
}

/// With an even number of pixels to each side, as a video has it. It grows by one pixel where the screen goes on.
pub fn evened(area: Area, screen: Area) -> Area {
    let side = |first: i32, last: i32, most: i32| match (last - first) % 2 {
        0 => (first, last),
        _ if last < most => (first, last + 1),
        _ => (first - 1, last),
    };
    let (left, right) = side(area.left, area.right, screen.right);
    let (top, bottom) = side(area.top, area.bottom, screen.bottom);
    Area {
        left,
        top,
        right,
        bottom,
    }
}

/// A picture of this size that shows so many pixels of the screen. Where no piece is, it is black.
pub fn draw(pieces: &[Piece], shows: (f64, f64), size: (u32, u32)) -> Vec<u8> {
    let (width, height) = (size.0 as usize, size.1 as usize);
    let mut picture = vec![0; width * height * 4];
    if shows == (f64::from(size.0), f64::from(size.1)) {
        for piece in pieces {
            copy(piece, &mut picture, width);
        }
        if let [only] = pieces {
            repeat_the_edge(only, &mut picture, (width, height));
        }
    } else if shows.0 > 0.0 && shows.1 > 0.0 {
        shrink(pieces, shows, &mut picture, (width, height));
    }
    picture
}

impl<'a> Surface<'a> {
    fn row(&self, y: usize) -> Option<&'a [[u8; 4]]> {
        let first = y.checked_mul(self.line)?;
        let row = self.bytes.get(first..first + self.width * 4)?;
        Some(row.as_chunks().0)
    }
}

fn copy(piece: &Piece, picture: &mut [u8], width: usize) {
    let Piece { surface, at } = piece;
    // The first pixel on each side that is in the picture, and where it goes.
    let skip = |at: i32| at.min(0).unsigned_abs() as usize;
    let to = |at: i32| at.max(0).unsigned_abs() as usize;
    let room = width.saturating_sub(to(at.0));
    let wide = surface.width.saturating_sub(skip(at.0)).min(room);
    let rows = picture.chunks_exact_mut(width * 4).skip(to(at.1));
    for (y, row) in (skip(at.1)..surface.height).zip(rows) {
        let Some(from) = surface.row(y).filter(|_| wide > 0) else {
            return;
        };
        let row = &mut row.as_chunks_mut::<4>().0[to(at.0)..][..wide];
        row.copy_from_slice(&from[skip(at.0)..][..wide]);
    }
}

/// A window with an odd size has no pixels for the last column or row of its picture.
fn repeat_the_edge(window: &Piece, picture: &mut [u8], (width, height): (usize, usize)) {
    let surface = &window.surface;
    if window.at != (0, 0) {
        return;
    }
    if surface.width + 1 == width && width >= 2 {
        for row in picture.chunks_exact_mut(width * 4).take(surface.height) {
            row.copy_within((width - 2) * 4..(width - 1) * 4, (width - 1) * 4);
        }
    }
    if surface.height + 1 == height && height >= 2 {
        let line = width * 4;
        picture.copy_within(
            (height - 2) * line..(height - 1) * line,
            (height - 1) * line,
        );
    }
}

/// How much a pixel of the picture takes of each pixel of the screen. Numbers with a point are slow, so this is all of it.
const ALL: u32 = 256;

/// Which pixels of a side belong to each pixel of the picture, and how much they count.
struct Shares {
    /// The first one, and where its shares stand.
    spans: Vec<(usize, std::ops::Range<usize>)>,
    shares: Vec<u32>,
}

impl Shares {
    /// For a side with so many pixels that begins at `at` in what the picture shows. `each` is how many pixels of the screen a pixel of
    /// the picture stands for. They are counted from the corner of the picture, so at a seam two displays together give all of it.
    fn new(count: usize, each: f64, at: i32, own: usize) -> Shares {
        let mut all = Shares {
            spans: Vec::with_capacity(count),
            shares: Vec::new(),
        };
        for index in 0..count {
            let (from, to) = (index as f64 * each, (index + 1) as f64 * each);
            let part =
                |it: f64| ((it.clamp(from, to) - from) / each * f64::from(ALL)).round() as u32;
            let first = (from.floor() as i64).saturating_sub(at.into()).max(0);
            let end = (to.ceil() as i64).saturating_sub(at.into()).min(own as i64);
            let begin = all.shares.len();
            for pixel in first..end {
                let place = (pixel + i64::from(at)) as f64;
                all.shares.push(part(place + 1.0) - part(place));
            }
            all.spans.push((first as usize, begin..all.shares.len()));
        }
        all
    }

    fn of(&self, index: usize) -> impl Iterator<Item = (usize, u32)> {
        let (first, range) = self.spans[index].clone();
        (first..).zip(self.shares[range].iter().copied())
    }
}

/// Each pixel is the average of those that it stands for. Several threads share the work, because there can be 15 million pixels.
fn shrink(
    pieces: &[Piece],
    shows: (f64, f64),
    picture: &mut [u8],
    (width, height): (usize, usize),
) {
    let (across, down) = (shows.0 / width as f64, shows.1 / height as f64);
    if !across.is_finite() || !down.is_finite() {
        return;
    }
    let pieces: Vec<_> = pieces
        .iter()
        .map(|it| {
            let columns = Shares::new(width, across, it.at.0, it.surface.width);
            (
                it.surface,
                columns,
                Shares::new(height, down, it.at.1, it.surface.height),
            )
        })
        .collect();
    let threads = thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(THREADS);
    let rows = height.div_ceil(threads);
    thread::scope(|scope| {
        for (part, picture) in picture.chunks_mut(rows * width * 4).enumerate() {
            let pieces = &pieces;
            scope.spawn(move || {
                let mut sums = vec![[0_u32; 3]; width];
                for (row, to) in picture.chunks_exact_mut(width * 4).enumerate() {
                    sums.fill([0; 3]);
                    for (surface, columns, lines) in pieces {
                        add(surface, columns, lines.of(part * rows + row), &mut sums);
                    }
                    for (to, sum) in to.as_chunks_mut::<4>().0.iter_mut().zip(&sums) {
                        let [blue, green, red] = sum.map(|it| ((it + (1 << 15)) >> 16) as u8);
                        *to = [blue, green, red, 0];
                    }
                }
            });
        }
    });
}

/// The app that is recorded needs the computer as well.
const THREADS: usize = 4;

fn add(
    surface: &Surface,
    columns: &Shares,
    rows: impl Iterator<Item = (usize, u32)>,
    sums: &mut [[u32; 3]],
) {
    for (y, high) in rows {
        let Some(row) = surface.row(y) else { return };
        for (index, sum) in sums.iter_mut().enumerate() {
            for (x, wide) in columns.of(index) {
                let share = high * wide;
                for (sum, color) in sum.iter_mut().zip(&row[x]) {
                    *sum += share * u32::from(*color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Each pixel says where it is, and every row has a gap after it.
    struct Made {
        bytes: Vec<u8>,
        width: usize,
        height: usize,
    }

    const GAP: usize = 12;

    impl Made {
        fn new(width: usize, height: usize, color: impl Fn(usize, usize) -> [u8; 3]) -> Made {
            let mut bytes = Vec::new();
            for y in 0..height {
                for x in 0..width {
                    let [blue, green, red] = color(x, y);
                    bytes.extend([blue, green, red, 7]);
                }
                bytes.extend([99; GAP]);
            }
            // The system gives no gap after the last one.
            bytes.truncate(bytes.len() - GAP);
            Made {
                bytes,
                width,
                height,
            }
        }

        fn at(&self, x: i32, y: i32) -> Piece<'_> {
            Piece {
                surface: Surface {
                    bytes: &self.bytes,
                    line: self.width * 4 + GAP,
                    width: self.width,
                    height: self.height,
                },
                at: (x, y),
            }
        }
    }

    fn whole((width, height): (u32, u32)) -> (f64, f64) {
        (f64::from(width), f64::from(height))
    }

    fn color(picture: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
        let at = (y * width + x) as usize * 4;
        [picture[at], picture[at + 1], picture[at + 2]]
    }

    #[test]
    fn what_has_the_right_size_is_copied_as_it_is() {
        let screen = Made::new(70, 64, |x, y| [x as u8, y as u8, 200]);
        let picture = draw(&[screen.at(0, 0)], whole((70, 64)), (70, 64));
        assert_eq!(picture.len(), 70 * 64 * 4);
        for (x, y) in [(0, 0), (69, 0), (0, 63), (69, 63), (33, 21)] {
            assert_eq!(color(&picture, 70, x, y), [x as u8, y as u8, 200]);
        }
    }

    /// Each display brings its part, also if one is higher up than the other one.
    #[test]
    fn two_displays_are_put_together() {
        let displays = [area(0, 0, 100, 80), area(-60, 20, 0, 90)];
        let wanted = area(-40, 10, 40, 80);
        let tiles = tiles(wanted, &displays);
        assert_eq!(
            tiles,
            [
                Tile {
                    display: 0,
                    from: area(0, 10, 40, 80),
                    at: (40, 0)
                },
                Tile {
                    display: 1,
                    from: area(20, 0, 60, 60),
                    at: (0, 10)
                },
            ]
        );
        let first = Made::new(40, 70, |_, _| [10, 20, 30]);
        let second = Made::new(40, 60, |_, _| [40, 50, 60]);
        let pieces = [first.at(40, 0), second.at(0, 10)];
        let picture = draw(&pieces, whole((80, 70)), (80, 70));
        assert_eq!(color(&picture, 80, 40, 0), [10, 20, 30]);
        assert_eq!(color(&picture, 80, 39, 10), [40, 50, 60]);
        // Above the second one there is no display.
        assert_eq!(color(&picture, 80, 39, 9), [0, 0, 0]);
        assert!(super::tiles(area(500, 0, 600, 50), &displays).is_empty());
    }

    #[test]
    fn a_window_that_gets_smaller_leaves_black_and_a_larger_one_is_shrunk() {
        let measure = Measure::of(200, 100);
        assert_eq!(measure.size, (200, 100));
        assert_eq!(measure.shows(200, 100), (200.0, 100.0));
        assert_eq!(measure.shows(120, 90), (200.0, 100.0));
        let small = Made::new(120, 90, |_, _| [1, 2, 3]);
        let picture = draw(&[small.at(0, 0)], measure.shows(120, 90), measure.size);
        assert_eq!(color(&picture, 200, 119, 89), [1, 2, 3]);
        assert_eq!(color(&picture, 200, 120, 89), [0, 0, 0]);
        assert_eq!(color(&picture, 200, 0, 90), [0, 0, 0]);
        // Twice as wide, and only a little higher: all of it is in the picture, and its shape stays.
        let shows = measure.shows(400, 150);
        assert_eq!(shows, (400.0, 200.0));
        let large = Made::new(400, 150, |x, _| [if x % 2 == 0 { 0 } else { 100 }, 2, 3]);
        let picture = draw(&[large.at(0, 0)], shows, measure.size);
        assert_eq!(color(&picture, 200, 199, 74), [50, 2, 3]);
        assert_eq!(color(&picture, 200, 199, 75), [0, 0, 0]);
    }

    /// A video has only even numbers. What is missing then is the same as the pixel beside it, and no dark line.
    #[test]
    fn an_odd_window_gets_no_dark_line() {
        let measure = Measure::of(101, 77);
        assert_eq!(measure.size, (102, 78));
        let window = Made::new(101, 77, |x, y| [x as u8, y as u8, 9]);
        let picture = draw(&[window.at(0, 0)], measure.shows(101, 77), measure.size);
        assert_eq!(color(&picture, 102, 101, 5), [100, 5, 9]);
        assert_eq!(color(&picture, 102, 7, 77), [7, 76, 9]);
        assert_eq!(color(&picture, 102, 101, 77), [100, 76, 9]);
    }

    #[test]
    fn an_area_gets_even_within_the_screen() {
        let screen = area(-100, 0, 300, 200);
        for (wanted, even) in [
            (area(0, 0, 10, 20), area(0, 0, 10, 20)),
            (area(0, 0, 11, 21), area(0, 0, 12, 22)),
            (area(289, 189, 300, 200), area(288, 188, 300, 200)),
            (area(-100, 0, -99, 1), area(-100, 0, -98, 2)),
        ] {
            assert_eq!(evened(wanted, screen), even);
        }
    }

    /// Two large displays beside each other have more pixels than a video can have.
    #[test]
    fn what_is_too_large_is_shrunk_evenly() {
        let measure = Measure::of(5_120, 1_440);
        assert_eq!(measure.size, (4_096, 1_152));
        assert_eq!(measure.shows(5_120, 1_440), (5_120.0, 1_440.0));
        // The seam lies in the middle of a pixel of the picture.
        let left = Made::new(2_562, 1_440, |_, _| [200, 0, 40]);
        let right = Made::new(2_558, 1_440, |_, _| [0, 200, 40]);
        let pieces = [left.at(0, 0), right.at(2_562, 0)];
        let began = std::time::Instant::now();
        let picture = draw(&pieces, (5_120.0, 1_440.0), measure.size);
        println!("{:?}", began.elapsed());
        assert_eq!(color(&picture, 4_096, 0, 0), [200, 0, 40]);
        assert_eq!(color(&picture, 4_096, 2_048, 1_151), [200, 0, 40]);
        assert_eq!(color(&picture, 4_096, 2_050, 700), [0, 200, 40]);
        assert_eq!(color(&picture, 4_096, 4_095, 1_151), [0, 200, 40]);
        let seam = color(&picture, 4_096, 2_049, 700);
        assert!(seam[0].abs_diff(120) < 3 && seam[1].abs_diff(80) < 3);
        assert_eq!(seam[2], 40, "no dark line between the displays");
    }

    #[test]
    fn a_surface_that_says_something_wrong_breaks_nothing() {
        let bytes = [5; 40];
        let surface = |line, width, height| Surface {
            bytes: &bytes,
            line,
            width,
            height,
        };
        for surface in [surface(40, 100, 100), surface(0, 10, 1), surface(4, 10, 1)] {
            for at in [(0, 0), (-5, -5), (i32::MAX, 3)] {
                for shows in [(64.0, 64.0), (128.0, 128.0), (f64::NAN, 1.0), (0.0, 0.0)] {
                    let picture = draw(&[Piece { surface, at }], shows, (64, 64));
                    assert_eq!(picture.len(), 64 * 64 * 4);
                }
            }
        }
    }
}
