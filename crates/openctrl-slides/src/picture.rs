//! Pictures as the file takes them: which kind they are, how large, and which part of them is seen.

use openctrl_core::editor::Area;

/// A picture for a slide.
pub struct PictureFile {
    /// Of the kind PNG or JPEG. They go into the file as they are, so whoever gives them takes out before what a camera has noted: where
    /// it was, and that the picture has to be turned.
    pub bytes: Vec<u8>,
    /// What can be seen on it, for people who have it read to them. Without this, they hear the title of the slide.
    pub about: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
}

/// What its first bytes say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub kind: Kind,
    pub width: u32,
    pub height: u32,
}

/// How much is cut off on each side, in thousandths of a percent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cut {
    pub at_the_sides: i32,
    pub above_and_below: i32,
}

impl Kind {
    pub fn ending(self) -> &'static str {
        match self {
            Kind::Png => "png",
            Kind::Jpeg => "jpeg",
        }
    }
}

impl Shape {
    /// Nothing if it is no picture that every presentation app can show.
    pub fn of(bytes: &[u8]) -> Option<Shape> {
        let found = png(bytes).or_else(|| jpeg(bytes))?;
        (found.width > 0 && found.height > 0).then_some(found)
    }

    /// Fills this area completely and is never stretched. What is too much goes on both sides.
    pub fn cut_for(&self, area: &Area) -> Cut {
        let is = f64::from(self.width) / f64::from(self.height);
        let wanted = f64::from(area.width) / f64::from(area.height);
        let too_much = |share: f64| ((1.0 - share) / 2.0 * 100_000.0).round() as i32;
        if is > wanted {
            Cut {
                at_the_sides: too_much(wanted / is),
                above_and_below: 0,
            }
        } else {
            Cut {
                at_the_sides: 0,
                above_and_below: too_much(is / wanted),
            }
        }
    }
}

fn png(bytes: &[u8]) -> Option<Shape> {
    let about = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    // The length of the first part, its name, and then width and height.
    (about.get(4..8)? == b"IHDR").then_some(())?;
    let number = |at: usize| {
        about
            .get(at..at + 4)?
            .try_into()
            .ok()
            .map(u32::from_be_bytes)
    };
    Some(Shape {
        kind: Kind::Png,
        width: number(8)?,
        height: number(12)?,
    })
}

fn jpeg(bytes: &[u8]) -> Option<Shape> {
    let mut rest = bytes.strip_prefix(b"\xff\xd8")?;
    let short = |bytes: &[u8], at: usize| {
        let two = bytes.get(at..at + 2)?;
        Some(u16::from_be_bytes([two[0], two[1]]))
    };
    loop {
        let begin = rest.strip_prefix(b"\xff")?;
        let (&mark, after) = begin.split_first()?;
        match mark {
            // Fills up the room before a mark.
            0xFF => rest = begin,
            0x01 | 0xD0..=0xD7 => rest = after,
            // The parts that say how large it is. Three marks between them mean something else.
            0xC0..=0xCF if !matches!(mark, 0xC4 | 0xC8 | 0xCC) => {
                return Some(Shape {
                    kind: Kind::Jpeg,
                    height: short(after, 3)?.into(),
                    width: short(after, 5)?.into(),
                });
            }
            // The picture itself begins, or it ends, and nothing has said how large it is.
            0xD9 | 0xDA => return None,
            _ => rest = after.get(short(after, 0)?.into()..)?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::PICTURE;

    fn jpeg_of(width: u16, height: u16) -> Vec<u8> {
        let mut bytes =
            b"\xff\xd8\xff\xe0\x00\x04ab\xff\xff\xc4\x00\x03x\xff\xc2\x00\x0b\x08".to_vec();
        bytes.extend(height.to_be_bytes());
        bytes.extend(width.to_be_bytes());
        bytes
    }

    #[test]
    fn a_picture_says_how_large_it_is() {
        let shape = Shape::of(&jpeg_of(640, 480)).unwrap();
        assert_eq!((shape.width, shape.height), (640, 480));
        assert_eq!(shape.kind, Kind::Jpeg);
        let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        png.extend([0, 0, 1, 0, 0, 0, 0, 9]);
        let shape = Shape::of(&png).unwrap();
        assert_eq!((shape.width, shape.height), (256, 9));
        assert_eq!(shape.kind, Kind::Png);
    }

    #[test]
    fn what_is_no_picture_is_told_from_one_and_does_no_harm() {
        let whole = jpeg_of(7, 7);
        for end in 0..whole.len() {
            assert_eq!(Shape::of(&whole[..end]), None, "{end}");
        }
        assert_eq!(Shape::of(&jpeg_of(0, 7)), None);
        for other in [&b"GIF89a"[..], b"\xff\xd8\xff\xda\x00\x02", b"<svg/>"] {
            assert_eq!(Shape::of(other), None);
        }
    }

    #[test]
    fn it_is_cut_and_never_stretched() {
        for (width, height) in [(300, 360), (3000, 200), (20, 3000), (640, 480)] {
            let kind = Kind::Png;
            let shape = Shape {
                kind,
                width,
                height,
            };
            let cut = shape.cut_for(&PICTURE);
            let left = |all: u32, cut: i32| f64::from(all) * (1.0 - f64::from(2 * cut) / 1e5);
            let seen = left(width, cut.at_the_sides) / left(height, cut.above_and_below);
            assert!(
                (seen - 300.0 / 360.0).abs() < 0.01,
                "{width} {height}: {seen}"
            );
            assert!(cut.at_the_sides == 0 || cut.above_and_below == 0);
            assert!((0..50_000).contains(&cut.at_the_sides));
            assert!((0..50_000).contains(&cut.above_and_below));
        }
    }
}
