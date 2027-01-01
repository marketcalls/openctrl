//! Brings what a decoder of Windows gives into the form that is promised: pictures that begin with the one of a moment, and sound
//! with 48,000 samples a second and one or two channels.

use super::{RATE, Sound, Trouble};
use crate::microphone::Converter;
use openctrl_core::film::{frames, time};
use std::time::Duration;

/// Times in a file are rounded, so a picture that begins so little later has begun.
const ROUNDED: Duration = Duration::from_micros(20);

/// Whether something begins after this moment.
pub(super) fn is_later(time: Duration, moment: Duration) -> bool {
    time > moment.saturating_add(ROUNDED)
}

/// Leaves out everything before the picture that is seen at this moment. A decoder always begins some pictures earlier.
pub(super) struct Since<I, T> {
    /// Seen at the moment, unless the next one is too. It may belong to the decoder in `all`, so it goes first.
    last: Option<(Duration, T)>,
    all: I,
    from: Duration,
    /// Nobody has to look any more.
    has_begun: bool,
}

impl<T, I: Iterator<Item = Result<(Duration, T), Trouble>>> Since<I, T> {
    pub fn new(all: I, from: Duration) -> Since<I, T> {
        Since {
            all,
            from,
            last: None,
            has_begun: false,
        }
    }
}

impl<T, I: Iterator<Item = Result<(Duration, T), Trouble>>> Iterator for Since<I, T> {
    type Item = Result<(Duration, T), Trouble>;

    fn next(&mut self) -> Option<Self::Item> {
        while !self.has_begun {
            match self.all.next() {
                Some(Ok(next)) if !is_later(next.0, self.from) => self.last = Some(next),
                Some(Ok(next)) => {
                    self.has_begun = true;
                    // This one comes after the one of the moment, if there is one.
                    return Some(Ok(match self.last.replace(next) {
                        Some(now) => now,
                        None => self.last.take()?,
                    }));
                }
                Some(Err(trouble)) => return Some(Err(trouble)),
                None => self.has_begun = true,
            }
        }
        self.last.take().map(Ok).or_else(|| self.all.next())
    }
}

/// Which part of a decoded picture is to be seen: from the left, from the top, its width and its height. Decoders like sizes that 16
/// fits into, so there can be nonsense below and beside it. `area` is what they say about that, if they say anything.
pub(super) fn seen(area: Option<[u8; 16]>, (width, rows): (usize, usize)) -> Area {
    let whole = (0, 0, width, rows);
    let Some(area) = area else {
        return whole;
    };
    // Both places have a part after the point first, which no video uses.
    let place = |at: usize| usize::try_from(i16::from_le_bytes([area[at], area[at + 1]]));
    let side = |at: usize| {
        let bytes = [area[at], area[at + 1], area[at + 2], area[at + 3]];
        usize::try_from(i32::from_le_bytes(bytes))
    };
    match (place(2), place(6), side(8), side(12)) {
        (Ok(left), Ok(top), Ok(own_width), Ok(own_height))
            if own_width > 0
                && own_height > 0
                && left + own_width <= width
                && top + own_height <= rows =>
        {
            (left, top, own_width, own_height)
        }
        _ => whole,
    }
}

type Area = (usize, usize, usize, usize);

/// What a decoder says about its sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kind {
    pub rate: u32,
    pub channels: usize,
}

/// If a piece is so much later than the end of the one before, there is a gap. Less than this is only rounded.
const GAP: u64 = RATE as u64 / 100;

/// The sound of one track, piece by piece.
pub(super) struct Evened {
    kind: Kind,
    channels: usize,
    /// For each channel, if there is another number of samples a second.
    converters: Vec<Converter>,
    /// Where the next sample belongs, in the result.
    place: Option<u64>,
}

impl Evened {
    pub fn new(kind: Kind, channels: u16) -> Evened {
        let channels = usize::from(channels.clamp(1, 2));
        Evened {
            kind,
            channels,
            converters: converters(kind, channels),
            place: None,
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// A piece as it comes from the decoder, where the channels of one moment stand beside each other.
    pub fn take(&mut self, at: Duration, samples: &[f32]) -> Sound {
        let place = match self.place {
            Some(place) if place.abs_diff(frames(at)) <= GAP => place,
            _ => {
                // What is heard after a gap has nothing to do with what was before it.
                self.converters = converters(self.kind, self.channels);
                frames(at)
            }
        };
        let mixed = self.mixed(samples);
        let samples = match self.converters.as_mut_slice() {
            [] => mixed,
            converters => {
                let mut sides = Vec::new();
                for (side, converter) in converters.iter_mut().enumerate() {
                    let one: Vec<f32> = mixed
                        .iter()
                        .skip(side)
                        .step_by(self.channels)
                        .copied()
                        .collect();
                    let mut converted = Vec::new();
                    converter.convert(&one, &mut converted);
                    sides.push(converted);
                }
                let count = sides.iter().map(Vec::len).min().unwrap_or(0);
                let sides = &sides;
                (0..count)
                    .flat_map(|at| sides.iter().map(move |it| it[at]))
                    .collect()
            }
        };
        self.place = Some(place + (samples.len() / self.channels) as u64);
        Sound {
            time: time(place),
            samples,
        }
    }

    /// As many channels as are wanted. A film has up to eight, with the voices in the middle.
    fn mixed(&self, samples: &[f32]) -> Vec<f32> {
        const LESS: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let own = self.kind.channels.max(1);
        if own == self.channels {
            return samples.to_vec();
        }
        let frames = samples.chunks_exact(own);
        let wanted = self.channels;
        let two = move |frame: &[f32]| match frame {
            [one] => [*one; 2],
            [left, right, middle, _, back_left, back_right, ..] => {
                let all = 1.0 + 2.0 * LESS;
                let middle = middle * LESS;
                [
                    (left + middle + back_left * LESS) / all,
                    (right + middle + back_right * LESS) / all,
                ]
            }
            [left, right, ..] => [*left, *right],
            [] => [0.0; 2],
        };
        frames
            .map(two)
            .flat_map(|[left, right]| {
                match wanted {
                    1 => [(left + right) / 2.0, 0.0],
                    _ => [left, right],
                }
                .into_iter()
                .take(wanted)
            })
            .collect()
    }
}

/// None if the sound has as many samples as it should.
fn converters(kind: Kind, channels: usize) -> Vec<Converter> {
    let count = if kind.rate == RATE { 0 } else { channels };
    std::iter::repeat_with(|| Converter::between(kind.rate, RATE))
        .take(count)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn from(times: &[u64], from: u64) -> Vec<u64> {
        let all = times.iter().map(|it| Ok((MILLI(*it), *it)));
        Since::new(all, MILLI(from))
            .map(|it| it.unwrap().1)
            .collect()
    }

    #[test]
    fn it_begins_with_the_picture_of_the_moment() {
        let all = [0, 33, 67, 100];
        assert_eq!(from(&all, 0), all);
        assert_eq!(from(&all, 40), [33, 67, 100]);
        assert_eq!(from(&all, 67), [67, 100]);
        assert_eq!(from(&all, 100), [100]);
        assert_eq!(from(&all, 9_000), [100], "the last one stays");
        assert_eq!(from(&[50, 60], 10), [50, 60], "nothing is seen before");
        assert_eq!(from(&[], 10), [0; 0]);
        // One that begins a rounded moment later has begun.
        let all = [(0, 0), (66_666_700, 1)].map(|it| Ok((Duration::from_nanos(it.0), it.1)));
        let mut all = Since::new(all.into_iter(), Duration::from_nanos(66_666_666));
        assert_eq!(all.next().unwrap().unwrap().1, 1);
    }

    #[test]
    fn trouble_is_passed_on() {
        let all = [Ok((MILLI(0), 0)), Err(Trouble::Unreadable)];
        let mut all = Since::new(all.into_iter(), MILLI(50));
        assert_eq!(all.next(), Some(Err(Trouble::Unreadable)));
        assert_eq!(all.next(), Some(Ok((MILLI(0), 0))));
        assert_eq!(all.next(), None);
    }

    #[test]
    fn what_a_decoder_says_about_the_seen_part_is_used_if_it_can_be() {
        let area = |left: i16, top: i16, width: i32, height: i32| {
            let mut all = vec![0, 0];
            all.extend(left.to_le_bytes());
            all.extend([0, 0]);
            all.extend(top.to_le_bytes());
            all.extend(width.to_le_bytes());
            all.extend(height.to_le_bytes());
            <[u8; 16]>::try_from(all).ok()
        };
        let size = (1_920, 1_088);
        let whole = (0, 0, 1_920, 1_088);
        assert_eq!(seen(None, size), whole);
        assert_eq!(seen(area(0, 0, 1_920, 1_080), size), (0, 0, 1_920, 1_080));
        assert_eq!(seen(area(2, 4, 100, 50), size), (2, 4, 100, 50));
        for nonsense in [
            area(0, 0, 0, 0),
            area(-1, 0, 50, 50),
            area(0, 0, -5, 50),
            area(0, 9, 1_920, 1_080),
            area(0, 0, i32::MAX, i32::MAX),
        ] {
            assert_eq!(seen(nonsense, size), whole);
        }
    }

    #[test]
    fn a_gap_makes_no_sound_come_later() {
        let mut evened = Evened::new(
            Kind {
                rate: 44_100,
                channels: 1,
            },
            1,
        );
        evened.take(MILLI(0), &[1.0; 4_410]);
        let after = evened.take(MILLI(500), &[0.0; 4_410]);
        assert_eq!(after.time, MILLI(500));
        assert!(
            after.samples.iter().all(|it| *it == 0.0),
            "the old sound is over"
        );
        assert_eq!(evened.kind().rate, 44_100);
    }

    #[test]
    fn sound_of_the_usual_kind_stays_as_it_is() {
        let kind = Kind {
            rate: RATE,
            channels: 2,
        };
        let mut evened = Evened::new(kind, 2);
        let samples = [0.1, 0.2, 0.3, 0.4];
        assert_eq!(evened.take(MILLI(5), &samples).samples, samples);
        // Two samples later, and not a rounded time
        let next = evened.take(Duration::from_micros(5_042), &samples);
        assert_eq!(frames(next.time), 242);
        assert_eq!(
            evened.take(MILLI(500), &samples).time,
            MILLI(500),
            "a gap stays one"
        );
        assert_eq!(evened.take(MILLI(600), &[]).samples, [0.0; 0]);
    }

    #[test]
    fn channels_are_mixed() {
        let mixed = |channels, wanted, samples: &[f32]| {
            Evened::new(
                Kind {
                    rate: RATE,
                    channels,
                },
                wanted,
            )
            .take(MILLI(0), samples)
            .samples
        };
        assert_eq!(mixed(1, 2, &[0.5, 0.25]), [0.5, 0.5, 0.25, 0.25]);
        assert_eq!(mixed(2, 1, &[0.5, 0.25]), [0.375]);
        assert_eq!(mixed(3, 2, &[0.5, 0.25, 9.0]), [0.5, 0.25]);
        // The voices of a film are in the middle, and its lowest tones are left out.
        let voices = mixed(6, 2, &[0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
        assert!(voices[0] == voices[1] && voices[0] > 0.25 && voices[0] < 0.35);
        let loud = mixed(8, 2, &[1.0; 8]);
        assert!(loud.iter().all(|it| (it - 1.0).abs() < 1e-5), "{loud:?}");
        assert_eq!(mixed(0, 2, &[0.5]), [0.5, 0.5]);
    }

    #[test]
    fn another_number_of_samples_a_second_keeps_the_time() {
        for rate in [44_100, 32_000, 96_000] {
            let mut evened = Evened::new(Kind { rate, channels: 2 }, 2);
            let (mut count, mut last) = (0, 0);
            for piece in 0..100_u32 {
                let at = Duration::from_secs(1) * piece * 1_024 / rate;
                let sound = evened.take(at, &[0.5; 2_048]);
                assert_eq!(sound.samples.len() % 2, 0);
                assert!(
                    frames(sound.time).abs_diff(frames(at)) < 200,
                    "{rate}: {:?} for {at:?}",
                    sound.time
                );
                count += sound.samples.len() as u64 / 2;
                last = frames(sound.time) + sound.samples.len() as u64 / 2;
            }
            let wanted = 102_400 * u64::from(RATE) / u64::from(rate);
            assert!(count.abs_diff(wanted) < 200 && last.abs_diff(wanted) < 200);
        }
    }
}
