//! Pictures as encoders and decoders have them: how bright each pixel is, and one color for four pixels together. Windows gives and
//! takes them in this form, which is called NV12, and changing it here works the same on every computer.

use std::ops::Range;

/// Which bright is white and how much each color counts for it. Videos do not agree on that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Colors {
    /// How much red and blue count for the brightness. Green is the rest.
    pub red: f32,
    pub blue: f32,
    /// From 0 to 255. Otherwise black is 16 and white is 235.
    pub is_full: bool,
}

impl Colors {
    /// Of videos of today, and of everything that openctrl writes.
    pub const USUAL: Colors = Colors {
        red: 0.2126,
        blue: 0.0722,
        is_full: false,
    };
    /// Of old and small videos.
    pub const OLD: Colors = Colors {
        red: 0.299,
        blue: 0.114,
        is_full: false,
    };
    /// Of videos with more colors than most screens can show.
    pub const WIDE: Colors = Colors {
        red: 0.2627,
        blue: 0.0593,
        is_full: false,
    };

    /// Of a camera that does not say it. Photos always have the old ones, and so have pictures with fewer rows than today's videos:
    /// <https://learn.microsoft.com/en-us/windows/win32/medfound/recommended-8-bit-yuv-formats-for-video-rendering>.
    #[cfg(any(test, target_os = "windows"))]
    pub fn of_camera(sends_photos: bool, rows: usize) -> Colors {
        match sends_photos || rows < 720 {
            true => Colors::OLD,
            false => Colors::USUAL,
        }
    }
}

/// Numbers with a point are slow, so everything is multiplied with this.
const ONE: f32 = 65_536.0;
const HALF: i32 = 1 << 15;

/// Blue, green, red and a byte that is not used, out of rows without gaps. Both sides are even. All the brightness comes first.
pub(super) fn from_bgra(pixels: &[u8], width: usize) -> Vec<u8> {
    const fn part(of: f32) -> i32 {
        (of * ONE + if of < 0.0 { -0.5 } else { 0.5 }) as i32
    }
    const LIGHT: f32 = 219.0 / 255.0;
    const TINT: f32 = 224.0 / 255.0;
    const GREEN: f32 = 1.0 - Colors::USUAL.red - Colors::USUAL.blue;
    const BLUER: f32 = TINT / (2.0 - 2.0 * Colors::USUAL.blue);
    const REDDER: f32 = TINT / (2.0 - 2.0 * Colors::USUAL.red);
    const TO_LIGHT: [i32; 3] = [
        part(Colors::USUAL.blue * LIGHT),
        part(GREEN * LIGHT),
        part(Colors::USUAL.red * LIGHT),
    ];
    // The parts of a tint add up to nothing, so that gray has none.
    const TO_BLUE: [i32; 3] = {
        let (green, red) = (part(-GREEN * BLUER), part(-Colors::USUAL.red * BLUER));
        [-green - red, green, red]
    };
    const TO_RED: [i32; 3] = {
        let (blue, green) = (part(-Colors::USUAL.blue * REDDER), part(-GREEN * REDDER));
        [blue, green, -blue - green]
    };
    let weigh = |color: [i32; 3], parts: [i32; 3]| {
        color[0] * parts[0] + color[1] * parts[1] + color[2] * parts[2]
    };
    let pixels = pixels.as_chunks::<4>().0;
    let mut all = Vec::with_capacity(pixels.len() * 3 / 2);
    all.extend(pixels.iter().map(|it| {
        let color = [it[0], it[1], it[2]].map(i32::from);
        ((weigh(color, TO_LIGHT) + (16 << 16) + HALF) >> 16) as u8
    }));
    for rows in pixels.chunks_exact(width.max(1) * 2) {
        let (upper, lower) = rows.split_at(width);
        let blocks = upper
            .as_chunks::<2>()
            .0
            .iter()
            .zip(lower.as_chunks::<2>().0);
        all.extend(blocks.flat_map(|(upper, lower)| {
            let sum = |at: usize| {
                let four = [upper[0][at], upper[1][at], lower[0][at], lower[1][at]];
                four.map(i32::from).iter().sum::<i32>()
            };
            let color = [sum(0), sum(1), sum(2)];
            let tint = |parts| ((weigh(color, parts) + (128 << 18) + (HALF << 2)) >> 18) as u8;
            [tint(TO_BLUE), tint(TO_RED)]
        }));
    }
    all
}

/// A picture as a decoder gives it. It can be larger than what is to be seen.
pub(super) struct Decoded<'a> {
    pub bytes: &'a [u8],
    /// Bytes from one row to the next.
    pub line: usize,
    /// How many rows of brightness there are before the colors.
    pub rows: usize,
    /// The part that is seen: from the left, from the top, its width and its height.
    pub seen: (usize, usize, usize, usize),
    pub colors: Colors,
}

impl Decoded<'_> {
    /// Blue, green, red and 255, in this size. Nothing if there are not as many bytes as it says.
    pub fn to_bgra(&self, size: (usize, usize)) -> Option<Vec<u8>> {
        let (left, top, width, height) = self.seen;
        let fits = left + width <= self.line && top + height <= self.rows;
        let needed = self.line * (self.rows + self.rows.div_ceil(2));
        if !fits || self.bytes.len() < needed || width * height * size.0 * size.1 == 0 {
            return None;
        }
        Some(match size == (width, height) {
            true => self.same_size(),
            false => self.other_size(size),
        })
    }

    fn same_size(&self) -> Vec<u8> {
        let (left, top, width, height) = self.seen;
        let (light, tints) = self.bytes.split_at(self.line * self.rows);
        let to_pixel = self.to_pixel();
        let mut all = Vec::with_capacity(width * height * 4);
        for y in top..top + height {
            let light = &light[y * self.line..][left..left + width];
            let tints = &tints[y / 2 * self.line..][..self.line];
            all.extend(light.iter().zip(left..).flat_map(|(light, x)| {
                let at = x & !1;
                // A picture with an odd width may end in the middle of a tint.
                let tint = [tints[at], tints.get(at + 1).copied().unwrap_or(128)];
                to_pixel(*light, tint)
            }));
        }
        all
    }

    /// Each pixel is the average of those that it stands for.
    fn other_size(&self, (width, height): (usize, usize)) -> Vec<u8> {
        let (left, top, own_width, own_height) = self.seen;
        let (light, tints) = self.bytes.split_at(self.line * self.rows);
        let to_pixel = self.to_pixel();
        let halves = |it: &Range<usize>| it.start / 2..it.end.div_ceil(2);
        // Dividing is slow, and there are only few different widths.
        let part = |it: Range<usize>| (ONE as u32 / it.len() as u32, it);
        let columns: Vec<_> = spans(left, own_width, width)
            .map(|it| (part(halves(&it)), part(it)))
            .collect();
        let (mut lights, mut both) = (vec![0; self.line], vec![0; self.line]);
        let mut all = Vec::with_capacity(width * height * 4);
        for rows in spans(top, own_height, height) {
            average_rows(light, self.line, &rows, &mut lights);
            average_rows(tints, self.line, &halves(&rows), &mut both);
            all.extend(columns.iter().flat_map(|((half, pairs), (part, columns))| {
                let light = lights[columns.clone()].iter().sum::<u32>() * part;
                let (mut blue, mut red) = (0, 0);
                for pair in pairs.clone() {
                    blue += both.get(pair * 2).copied().unwrap_or(GRAY);
                    red += both.get(pair * 2 + 1).copied().unwrap_or(GRAY);
                }
                let byte = |it: u32| ((it + (1 << 23)) >> 24) as u8;
                to_pixel(byte(light), [blue * half, red * half].map(byte))
            }));
        }
        all
    }

    fn to_pixel(&self) -> impl Fn(u8, [u8; 2]) -> [u8; 4] + use<> {
        let Colors { red, blue, is_full } = self.colors;
        let green = 1.0 - red - blue;
        let (black, light, tint) = match is_full {
            true => (0, 1.0, 1.0),
            false => (16, 255.0 / 219.0, 255.0 / 224.0),
        };
        let part = |it: f32| (it * ONE).round() as i32;
        let (to_blue, to_red) = (2.0 - 2.0 * blue, 2.0 - 2.0 * red);
        let light = part(light);
        let blue_green = part(tint * to_blue * blue / green);
        let red_green = part(tint * to_red * red / green);
        let (to_blue, to_red) = (part(tint * to_blue), part(tint * to_red));
        move |bright, tints| {
            let bright = (i32::from(bright) - black) * light + HALF;
            let [bluer, redder] = tints.map(|it| i32::from(it) - 128);
            let color = |it: i32| (it >> 16).clamp(0, 255) as u8;
            [
                color(bright + bluer * to_blue),
                color(bright - bluer * blue_green - redder * red_green),
                color(bright + redder * to_red),
                255,
            ]
        }
    }
}

/// Which pixels of a side each pixel of the smaller one stands for. At least one, also if it becomes larger.
fn spans(from: usize, own: usize, wanted: usize) -> impl Iterator<Item = Range<usize>> {
    (0..wanted).map(move |index| {
        let start = index * own / wanted;
        let end = ((index + 1) * own / wanted).max(start + 1);
        from + start..from + end
    })
}

const GRAY: u32 = 128 << 8;

/// What these rows are on average, column by column and times 256.
fn average_rows(bytes: &[u8], line: usize, rows: &Range<usize>, into: &mut [u32]) {
    into.fill(0);
    for row in bytes.chunks_exact(line).skip(rows.start).take(rows.len()) {
        for (sum, byte) in into.iter_mut().zip(row) {
            *sum += u32::from(*byte);
        }
    }
    let part = ONE as u32 / rows.len() as u32;
    into.iter_mut().for_each(|it| *it = (*it * part) >> 8);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Or a face looks a little green, or a little red.
    #[test]
    fn a_camera_that_says_nothing_has_the_colors_of_its_kind() {
        for (sends_photos, rows, colors) in [
            (true, 1_080, Colors::OLD),
            (true, 480, Colors::OLD),
            (false, 480, Colors::OLD),
            (false, 576, Colors::OLD),
            (false, 720, Colors::USUAL),
            (false, 1_080, Colors::USUAL),
        ] {
            let right = Colors::of_camera(sends_photos, rows);
            assert_eq!(right, colors, "{sends_photos} {rows}");
        }
    }

    fn filled(color: [u8; 3], width: usize, height: usize) -> Vec<u8> {
        [color[0], color[1], color[2], 255].repeat(width * height)
    }

    fn decoded(bytes: &[u8], line: usize, rows: usize) -> Decoded<'_> {
        Decoded {
            bytes,
            line,
            rows,
            seen: (0, 0, line, rows),
            colors: Colors::USUAL,
        }
    }

    #[test]
    fn every_color_comes_back_almost_as_it_was() {
        for blue in (0..=255).step_by(51) {
            for green in (0..=255).step_by(51) {
                for red in (0..=255).step_by(51) {
                    let color = [blue, green, red].map(|it: i32| it as u8);
                    let bytes = from_bgra(&filled(color, 4, 2), 4);
                    assert_eq!(bytes.len(), 12);
                    let back = decoded(&bytes, 4, 2).to_bgra((4, 2)).unwrap();
                    let off = color.iter().zip(&back).map(|it| it.0.abs_diff(*it.1));
                    assert!(off.max() <= Some(2), "{color:?} became {:?}", &back[..3]);
                    assert_eq!(back[3], 255);
                }
            }
        }
    }

    /// The numbers that every other program expects.
    #[test]
    fn black_white_and_red_have_the_known_numbers() {
        for (color, wanted) in [
            ([0, 0, 0], [16, 128, 128]),
            ([255, 255, 255], [235, 128, 128]),
            ([128, 128, 128], [126, 128, 128]),
            ([0, 0, 255], [63, 102, 240]),
            ([255, 0, 0], [32, 240, 118]),
        ] {
            let bytes = from_bgra(&filled(color, 2, 2), 2);
            assert_eq!([bytes[0], bytes[4], bytes[5]], wanted, "{color:?}");
        }
        // The same numbers are another color in an old video and in one with more colors.
        let green = [145, 54, 34].map(|it| [it; 4]);
        let bytes = [green[0], [54, 34, 54, 34]].concat();
        let as_kind = |colors| {
            let picture = Decoded {
                colors,
                ..decoded(&bytes[..6], 2, 2)
            };
            let all = picture.to_bgra((1, 1)).unwrap();
            [all[0], all[1], all[2]]
        };
        assert_eq!(as_kind(Colors::OLD), [1, 255, 0]);
        assert_ne!(as_kind(Colors::WIDE), as_kind(Colors::USUAL));
        let full = Decoded {
            colors: Colors {
                is_full: true,
                ..Colors::OLD
            },
            ..decoded(&[255, 255, 255, 255, 128, 128], 2, 2)
        };
        assert_eq!(full.to_bgra((2, 2)).unwrap(), [255; 16]);
    }

    /// Decoders like sizes that 16 fits into, so 1,080 rows come as 1,088, and the rest is nonsense.
    #[test]
    fn only_what_is_to_be_seen_is_taken() {
        let (line, rows) = (20, 12);
        let mut bytes = vec![99; line * rows * 3 / 2];
        for y in 2..9 {
            for x in 4..11 {
                bytes[y * line + x] = 235;
            }
        }
        bytes[line * rows..].fill(128);
        let picture = Decoded {
            seen: (4, 2, 7, 7),
            ..decoded(&bytes, line, rows)
        };
        assert_eq!(picture.to_bgra((7, 7)).unwrap(), [255; 7 * 7 * 4]);
        assert_eq!(picture.to_bgra((3, 2)).unwrap(), [255; 3 * 2 * 4]);
        assert_eq!(picture.to_bgra((14, 9)).unwrap(), [255; 14 * 9 * 4]);
    }

    #[test]
    fn a_smaller_picture_is_the_average_of_the_large_one() {
        let mut bytes = vec![16; 8 * 4];
        bytes.iter_mut().step_by(2).for_each(|it| *it = 235);
        bytes.extend([128; 16]);
        let small = decoded(&bytes, 8, 4).to_bgra((4, 2)).unwrap();
        assert!(
            small
                .as_chunks::<4>()
                .0
                .iter()
                .all(|it| it[1].abs_diff(128) < 2),
            "{small:?}"
        );
    }

    #[test]
    fn white_stays_white_however_small_it_becomes() {
        let mut bytes = vec![235; 99 * 77];
        bytes.extend(vec![128; 99 * 39]);
        let picture = decoded(&bytes, 99, 77);
        for size in [(98, 77), (70, 50), (33, 11), (7, 3), (1, 1), (200, 100)] {
            let small = picture.to_bgra(size).unwrap();
            assert_eq!(small.len(), size.0 * size.1 * 4);
            assert!(small.iter().all(|it| *it >= 254), "{size:?}");
        }
    }

    #[test]
    fn a_picture_that_is_not_as_large_as_it_says_is_none() {
        let bytes = [16; 24];
        let all = [
            decoded(&bytes, 5, 4),
            decoded(&[], 4, 4),
            Decoded {
                seen: (1, 0, 4, 4),
                ..decoded(&bytes, 4, 4)
            },
            Decoded {
                seen: (0, 0, 0, 4),
                ..decoded(&bytes, 4, 4)
            },
        ];
        assert!(all.iter().all(|it| it.to_bgra((4, 4)).is_none()));
        assert!(decoded(&bytes, 4, 4).to_bgra((0, 4)).is_none());
        assert!(from_bgra(&[], 0).is_empty());
    }
}
