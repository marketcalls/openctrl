//! Where a picture lies on a sheet of paper.

/// The part of a sheet that a printer can reach, in its own dots, which can be closer together in one direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paper {
    pub width: u32,
    pub height: u32,
    /// Dots for each inch, across and down.
    pub dots: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Laid {
    /// A quarter turn, because more of the paper is used then.
    pub turned: bool,
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// As large as it fits with its own shape, and in the middle. Nothing if there is no picture or no paper.
pub(crate) fn lay((width, height): (u32, u32), paper: Paper) -> Option<Laid> {
    let all = [
        width,
        height,
        paper.width,
        paper.height,
        paper.dots.0,
        paper.dots.1,
    ];
    if all.contains(&0) {
        return None;
    }
    let inches = |dots: u32, each: u32| f64::from(dots) / f64::from(each);
    let across = inches(paper.width, paper.dots.0);
    let down = inches(paper.height, paper.dots.1);
    // How many inches one pixel gets.
    let scale = |width: u32, height: u32| (across / f64::from(width)).min(down / f64::from(height));
    let turned = scale(height, width) > scale(width, height);
    let (width, height) = if turned {
        (height, width)
    } else {
        (width, height)
    };
    let scale = scale(width, height);
    let long = |pixels: u32, each: u32, most: u32| {
        let dots = f64::from(pixels) * scale * f64::from(each);
        (dots.round() as u32).clamp(1, most)
    };
    let (width, height) = (
        long(width, paper.dots.0, paper.width),
        long(height, paper.dots.1, paper.height),
    );
    Some(Laid {
        turned,
        left: (paper.width - width) / 2,
        top: (paper.height - height) / 2,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// About what a printer reaches on a usual sheet.
    const SHEET: Paper = Paper {
        width: 4800,
        height: 6800,
        dots: (600, 600),
    };

    fn laid(width: u32, height: u32) -> Laid {
        lay((width, height), SHEET).unwrap()
    }

    #[test]
    fn a_picture_is_as_large_as_it_fits_and_in_the_middle() {
        let tall = laid(600, 1700);
        assert_eq!((tall.turned, tall.width, tall.height), (false, 2400, 6800));
        assert_eq!((tall.left, tall.top), (1200, 0));
        let square = laid(7, 7);
        assert_eq!(
            (square.turned, square.width, square.height),
            (false, 4800, 4800)
        );
        assert_eq!((square.left, square.top), (0, 1000));
    }

    #[test]
    fn a_wide_one_is_turned() {
        let wide = laid(1700, 1200);
        assert!(wide.turned);
        assert_eq!((wide.width, wide.height), (4800, 6800));
        let across = Paper {
            width: 6800,
            height: 4800,
            ..SHEET
        };
        assert!(!lay((1700, 1200), across).unwrap().turned);
    }

    #[test]
    fn a_printer_with_closer_dots_in_one_direction_keeps_the_shape() {
        let paper = Paper {
            width: 4800,
            height: 13_600,
            dots: (600, 1200),
        };
        let square = lay((100, 100), paper).unwrap();
        assert_eq!((square.width, square.height), (4800, 9600));
    }

    #[test]
    fn nothing_leaves_the_paper() {
        for (width, height) in [
            (1, 1),
            (1, 60_000),
            (60_000, 1),
            (3, 7919),
            (u32::MAX, u32::MAX),
        ] {
            let it = laid(width, height);
            assert!(it.width > 0 && it.height > 0, "{width} {height}");
            assert!(it.left + it.width <= SHEET.width, "{width} {height}");
            assert!(it.top + it.height <= SHEET.height, "{width} {height}");
        }
        assert_eq!(lay((0, 5), SHEET), None);
        assert_eq!(
            lay(
                (5, 5),
                Paper {
                    dots: (0, 0),
                    ..SHEET
                }
            ),
            None
        );
    }
}
