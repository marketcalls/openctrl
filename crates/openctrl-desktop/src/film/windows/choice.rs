//! Which of the many formats of a camera fits a video best. A person is seen in a corner of it, so the picture need not be large, but
//! it has to move well.

/// How a camera sends its pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coding {
    /// Pixel by pixel.
    Plain,
    /// Each picture is small, like the file of a photo.
    Photo,
    /// As in a video, which takes the longest to read, or something that nobody here knows.
    Other,
}

/// One format.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    /// Its place in the list of the camera.
    pub number: u32,
    pub width: u32,
    pub height: u32,
    /// Pictures a second.
    pub rate: f32,
    pub coding: Coding,
}

/// In pixels. It is shown much smaller than the screen.
const WANTED: f32 = 1_280.0 * 720.0;
const WANTED_RATE: f32 = 30.0;

/// Nothing if there is none at all.
pub fn best(offers: &[Offer]) -> Option<Offer> {
    let has_size = |it: &&Offer| it.width > 0 && it.height > 0;
    let offers = offers.iter().filter(has_size);
    let best = offers.min_by(|a, b| distance(a).total_cmp(&distance(b)));
    best.copied()
}

/// How far it is from what a video wants. A picture that jerks is as bad as one of a quarter of the size.
fn distance(offer: &Offer) -> f32 {
    let pixels = offer.width as f32 * offer.height as f32;
    // How often it would have to become twice as large, or half as large.
    let size = (pixels / WANTED).log2().abs();
    let rate = if offer.rate.is_finite() {
        offer.rate
    } else {
        0.0
    };
    let too_slow = (WANTED_RATE - rate).max(0.0) / WANTED_RATE;
    let too_fast = (rate - WANTED_RATE).clamp(0.0, 60.0) / 60.0;
    let work = match offer.coding {
        Coding::Plain => 0.0,
        Coding::Photo => 0.2,
        Coding::Other => 0.6,
    };
    size + too_slow * 4.0 + too_fast * 0.5 + work
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offers(all: &[(u32, u32, f32, Coding)]) -> Vec<Offer> {
        let offer = |(number, it): (usize, &(u32, u32, f32, Coding))| Offer {
            number: number as u32,
            width: it.0,
            height: it.1,
            rate: it.2,
            coding: it.3,
        };
        all.iter().enumerate().map(offer).collect()
    }

    use Coding::{Other, Photo, Plain};

    #[test]
    fn a_usual_camera_gives_a_sharp_picture_that_moves_well() {
        let all = offers(&[
            (640, 480, 30.0, Plain),
            (1_280, 720, 10.0, Plain),
            (1_920, 1_080, 5.0, Plain),
            (640, 480, 30.0, Photo),
            (1_280, 720, 30.0, Photo),
            (1_920, 1_080, 30.0, Photo),
            (3_840, 2_160, 30.0, Photo),
        ]);
        assert_eq!(best(&all), Some(all[4]));
    }

    #[test]
    fn what_needs_less_work_is_better() {
        let all = offers(&[
            (1_280, 720, 30.0, Other),
            (1_280, 720, 30.0, Photo),
            (1_280, 720, 60.0, Plain),
            (1_280, 720, 30.0, Plain),
        ]);
        assert_eq!(best(&all), Some(all[3]));
    }

    #[test]
    fn a_camera_with_few_formats_is_used_as_it_is() {
        for all in [
            offers(&[(1_920, 1_080, 30.0, Plain)]),
            offers(&[(160, 120, 15.0, Plain)]),
            offers(&[(1_280, 720, 0.0, Plain)]),
        ] {
            assert_eq!(best(&all), Some(all[0]));
        }
        let slow_or_small = offers(&[(1_280, 720, 7.5, Plain), (640, 360, 30.0, Plain)]);
        assert_eq!(best(&slow_or_small), Some(slow_or_small[1]));
        // One that says nothing about its size is of no use.
        let all = offers(&[(0, 0, 30.0, Plain), (320, 240, 30.0, Plain)]);
        assert_eq!(best(&all), Some(all[1]));
        assert_eq!(best(&all[..1]), None);
        assert_eq!(best(&[]), None);
    }
}
