//! The colors of a moving GIF. Each of its pictures may only have 256, so they have to be chosen well: a screen is mostly large even
//! areas and letters with soft edges, and both look bad if their colors are only nearly right.

/// So many. The last place in a table is for pixels that stay as they are.
pub(super) const MOST: usize = 255;
/// Colors that are this close together become one. Nobody sees the difference, and a video makes such differences by itself.
/// All of these are squares of a distance, where 1 is the smallest step from one gray to the next.
const SAME: f32 = 5.0;
/// A table that was made for another picture is still good if it is off by no more than this on average, ...
const GOOD: f32 = 8.0;
/// ... and if no more than some pixels are so far off that a letter looks wrong.
const OTHER: f32 = 8.0 * 8.0;
const FEW: u32 = 12;

/// A color that is further from its nearest one than this is mixed out of two or more. Letters and even areas never are.
const MIXED: f32 = 4.0 * 4.0;
/// How much lighter or darker each pixel of a small square gets before its nearest color is taken. Every step is there once, and steps
/// that are close to each other lie far apart.
const MIX: [[i8; 4]; 4] = [
    [-8, 0, -6, 2],
    [4, -4, 6, -2],
    [-5, 3, -7, 1],
    [7, -1, 5, -3],
];

/// Six bits of each color.
const BINS: usize = 1 << 18;
/// The bin of everything that is black.
pub(super) const BLACK: usize = 0;

/// Blue, green and red as they come from a video.
pub(super) fn bin([blue, green, red, _]: [u8; 4]) -> usize {
    let part = |it: u8| usize::from(it >> 2);
    part(red) << 12 | part(green) << 6 | part(blue)
}

type Color = [f32; 3];

/// The eye sees a difference in green best and one in blue worst.
fn distance(one: Color, other: Color) -> f32 {
    let [red, green, blue] = [0, 1, 2].map(|it| (one[it] - other[it]) * (one[it] - other[it]));
    0.3 * red + 0.5 * green + 0.2 * blue
}

/// How often each color is there, where colors that are nearly the same count as one.
pub(super) struct Counted {
    bins: Vec<Bin>,
    used: Vec<u32>,
}

#[derive(Clone, Copy, Default)]
struct Bin {
    count: u32,
    /// Of red, green and blue.
    sum: [u32; 3],
}

impl Counted {
    pub fn new() -> Counted {
        Counted {
            bins: vec![Bin::default(); BINS],
            used: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        for bin in self.used.drain(..) {
            self.bins[bin as usize] = Bin::default();
        }
    }

    pub fn add(&mut self, pixel: [u8; 4]) {
        let at = bin(pixel);
        let bin = &mut self.bins[at];
        if bin.count == 0 {
            self.used.push(at as u32);
        }
        bin.count += 1;
        for (sum, part) in bin.sum.iter_mut().zip([pixel[2], pixel[1], pixel[0]]) {
            *sum += u32::from(part);
        }
    }

    fn all(&self) -> impl Iterator<Item = (usize, Point)> {
        self.used.iter().map(|at| {
            let bin = self.bins[*at as usize];
            let point = Point {
                color: bin.sum.map(|it| it as f32 / bin.count as f32),
                count: bin.count as f32,
            };
            (*at as usize, point)
        })
    }
}

#[derive(Clone, Copy)]
struct Point {
    color: Color,
    count: f32,
}

/// The colors of one or more pictures.
pub(super) struct Table {
    colors: Vec<Color>,
    /// The nearest color for each bin as far as somebody asked, and whether it is [`MIXED`].
    nearest: Vec<(u8, State)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Unknown,
    Good,
    Mixed,
}

impl Table {
    /// As few colors as these need, and black. It is the same black in every table, because what is hidden is black: if it was a
    /// little different from one table to the next, one could still find what was there before in the numbers.
    pub fn of(counted: &Counted) -> Table {
        let others = counted.all().filter(|it| it.0 != BLACK);
        let mut points: Vec<Point> = others.map(|it| it.1).collect();
        let mut groups = Vec::new();
        if !points.is_empty() {
            groups.push(Group::of(&points, 0));
        }
        while groups.len() + 1 < MOST {
            // The one in which the most is wrong, if a person could see it.
            let worst = groups.iter().enumerate().filter(|it| it.1.spread > SAME);
            let worst = worst.max_by(|one, other| one.1.wrong().total_cmp(&other.1.wrong()));
            let Some((index, group)) = worst else {
                break;
            };
            let (from, axis, middle) = (group.from, group.axis, group.color[group.axis]);
            let inside = &mut points[from..from + group.length];
            inside.sort_unstable_by(|one, other| one.color[axis].total_cmp(&other.color[axis]));
            let border = inside.partition_point(|it| it.color[axis] <= middle);
            // Rounding can put everything on one side.
            let border = border.clamp(1, inside.len() - 1);
            let (low, high) = inside.split_at(border);
            groups[index] = Group::of(low, from);
            groups.push(Group::of(high, from + border));
        }
        let colors = groups.iter().map(|it| it.color);
        Table {
            colors: [[0.0; 3]].into_iter().chain(colors).collect(),
            nearest: vec![(0, State::Unknown); BINS],
        }
    }

    /// The color for a pixel at this place.
    pub fn color_for(&mut self, pixel: [u8; 4], x: usize, y: usize) -> u8 {
        let (nearest, state) = self.find(bin(pixel));
        if state != State::Mixed {
            return nearest;
        }
        let by = MIX[y % 4][x % 4];
        self.find(bin(pixel.map(|it| it.saturating_add_signed(by))))
            .0
    }

    fn find(&mut self, bin: usize) -> (u8, State) {
        if self.nearest[bin].1 == State::Unknown {
            // The middle of the bin, but black is black and white is white.
            let part = |shift: usize| (bin >> shift & 63) as f32 * 255.0 / 63.0;
            let color = [part(12), part(6), part(0)];
            let all = self.colors.iter().map(|it| distance(*it, color));
            let nearest = all
                .enumerate()
                .min_by(|one, other| one.1.total_cmp(&other.1));
            let (nearest, away) = nearest.unwrap_or_default();
            let state = match away > MIXED {
                true => State::Mixed,
                false => State::Good,
            };
            self.nearest[bin] = (nearest as u8, state);
        }
        self.nearest[bin]
    }

    /// Whether these pixels look right with it.
    pub fn fits(&mut self, counted: &Counted) -> bool {
        let (mut wrong, mut count, mut others) = (0.0, 0.0, 0.0);
        for (bin, point) in counted.all() {
            let (nearest, _) = self.find(bin);
            let color = self.colors[usize::from(nearest)];
            let away = distance(color, point.color);
            wrong += away * point.count;
            count += point.count;
            if away > OTHER {
                others += point.count;
            }
        }
        wrong <= GOOD * count && others <= FEW as f32
    }

    /// As a file has it, with one place more at the end for pixels that stay as they are.
    pub fn bytes(&self) -> Vec<u8> {
        let colors = self.colors.iter();
        let colors = colors.flat_map(|it| it.map(|part| part.round() as u8));
        colors.chain([0; 3]).collect()
    }

    /// The place at the end.
    pub fn open(&self) -> u8 {
        self.colors.len() as u8
    }
}

/// Points that get one color together.
struct Group {
    from: usize,
    length: usize,
    color: Color,
    count: f32,
    /// How far they are from their color on average.
    spread: f32,
    /// In which direction they differ most.
    axis: usize,
}

impl Group {
    fn of(points: &[Point], from: usize) -> Group {
        let count: f32 = points.iter().map(|it| it.count).sum();
        let middle = |axis: usize| {
            let sum: f32 = points.iter().map(|it| it.color[axis] * it.count).sum();
            sum / count.max(1.0)
        };
        let color = [middle(0), middle(1), middle(2)];
        let spread = [0, 1, 2].map(|axis| {
            let mut one = color;
            let all = points.iter().map(|it| {
                one[axis] = it.color[axis];
                distance(one, color) * it.count
            });
            all.sum::<f32>() / count.max(1.0)
        });
        let axis = (0..3).max_by(|one, other| spread[*one].total_cmp(&spread[*other]));
        Group {
            from,
            length: points.len(),
            color,
            count,
            spread: match points.len() {
                1 => 0.0, // rounding must not make somebody part it
                _ => spread.iter().sum(),
            },
            axis: axis.unwrap_or_default(),
        }
    }

    fn wrong(&self) -> f32 {
        self.spread * self.count
    }
}
