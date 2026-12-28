//! Whether a part of the screen still looks as it did in the picture.

/// Four bytes for each point: blue, green, red and one that is not used.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    /// From one line to the next, in bytes. Can be more than the width needs.
    pub line: usize,
    pub bytes: Vec<u8>,
}

/// Whether the area around this pixel is the same in both, except for small things such as a blinking caret.
pub fn same_around(before: &Pixels, now: &Pixels, x: usize, y: usize, reach: usize) -> bool {
    let (width, height) = (before.width, before.height);
    if (width, height) != (now.width, now.height) || x >= width || y >= height {
        return false;
    }
    let (mut all, mut changed) = (0, 0);
    for row in y.saturating_sub(reach)..(y + reach + 1).min(height) {
        for column in x.saturating_sub(reach)..(x + reach + 1).min(width) {
            let (Some(a), Some(b)) = (before.at(column, row), now.at(column, row)) else {
                return false;
            };
            all += 1;
            changed += usize::from(a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 24));
        }
    }
    changed * 50 <= all
}

impl Pixels {
    fn at(&self, x: usize, y: usize) -> Option<&[u8]> {
        let start = y * self.line + x * 4;
        self.bytes.get(start..start + 3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(width: usize, height: usize) -> Pixels {
        Pixels {
            width,
            height,
            line: width * 4 + 16,
            bytes: vec![128; (width * 4 + 16) * height],
        }
    }

    fn paint(pixels: &mut Pixels, x: usize, y: usize, width: usize, height: usize) {
        for row in y..y + height {
            let start = row * pixels.line + x * 4;
            pixels.bytes[start..start + width * 4].fill(0);
        }
    }

    #[test]
    fn a_new_button_under_the_point_is_noticed() {
        let before = grey(200, 200);
        let mut now = before.clone();
        assert!(same_around(&before, &now, 100, 100, 30));
        paint(&mut now, 90, 95, 40, 20);
        assert!(!same_around(&before, &now, 100, 100, 30));
        // The same change far away does not matter.
        assert!(same_around(&before, &now, 20, 20, 15));
    }

    #[test]
    fn a_blinking_caret_changes_nothing() {
        let before = grey(200, 200);
        let mut now = before.clone();
        paint(&mut now, 100, 92, 2, 16);
        assert!(same_around(&before, &now, 100, 100, 30));
    }

    #[test]
    fn a_window_of_another_size_or_a_point_outside_is_not_the_same() {
        let before = grey(200, 200);
        assert!(!same_around(&before, &grey(210, 200), 100, 100, 30));
        assert!(!same_around(&before, &before, 200, 100, 30));
        // At the edge there is less to compare, but it works.
        assert!(same_around(&before, &before, 199, 0, 30));
    }
}
