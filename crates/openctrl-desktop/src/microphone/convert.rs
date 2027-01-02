//! From whatever a microphone delivers to what the speech model wants: one channel with 16,000 samples a second. A video uses the same
//! way to another number of samples.

use cpal::{FromSample, Sample};
use std::f64::consts::PI;

/// Samples a second.
pub const RATE: u32 = 16_000;

/// One channel out of all of them. A broken driver can send numbers that are none, and those would spoil everything after them.
pub fn one_channel<T: Sample>(samples: &[T], channels: usize) -> Vec<f32>
where
    f32: FromSample<T>,
{
    let frames = samples.chunks(channels.max(1));
    let average = |frame: &[T]| {
        let sum: f32 = frame.iter().map(|sample| f32::from_sample(*sample)).sum();
        sum / frame.len() as f32
    };
    frames.map(average).map(clean).collect()
}

fn clean(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// How many samples of the result the filter looks ahead and back. That is 3 thousandths of a second.
const REACH: f64 = 48.0;

/// Up to here a tone stays, as a part of the highest one that fits. The filter needs the rest to get from all to nothing.
const KEPT: f64 = 7_500.0 / 8_000.0;

/// Changes how many samples a second has. Takes the sound in pieces of any size.
///
/// Every sample of the result is a weighted sum of the ones around it. It lies between two of them, and there are only `up`
/// different places for that, so the weights for each are known in advance.
pub struct Converter {
    up: usize,
    down: usize,
    /// Around the next sample of the result there have to be twice as many.
    half: usize,
    weights: Vec<f32>,
    /// What is still needed.
    sound: Vec<f32>,
    /// Where the next sample of the result lies between two others, in parts of `up`.
    place: usize,
}

impl Converter {
    pub fn new(from: u32) -> Converter {
        Converter::between(from, RATE)
    }

    pub fn between(from: u32, to: u32) -> Converter {
        let (from, to) = (from.max(1), to.max(1));
        let common = common_divisor(from, to);
        let (up, down) = ((to / common) as usize, (from / common) as usize);
        let narrower = (up as f64 / down as f64).min(1.0);
        let half = (REACH / narrower).ceil() as usize;
        let weights =
            (0..up).flat_map(|place| weights(place as f64 / up as f64, half, narrower * KEPT));
        Converter {
            up,
            down,
            half,
            weights: weights.collect(),
            sound: vec![0.0; half - 1],
            place: 0,
        }
    }

    pub fn convert(&mut self, sound: &[f32], into: &mut Vec<f32>) {
        self.sound.extend_from_slice(sound);
        let width = 2 * self.half;
        let mut start = 0;
        while let Some(around) = self.sound.get(start..start + width) {
            let weights = &self.weights[self.place * width..][..width];
            into.push(
                around
                    .iter()
                    .zip(weights)
                    .map(|(sample, weight)| sample * weight)
                    .sum(),
            );
            self.place += self.down;
            start += self.place / self.up;
            self.place %= self.up;
        }
        self.sound.drain(..start.min(self.sound.len()));
    }

    /// What was still held back, because the filter looks a little ahead.
    pub fn finish(mut self, into: &mut Vec<f32>) {
        self.convert(&vec![0.0; self.half], into);
    }
}

/// `place` is where the wanted sample lies after the middle one, from 0 to 1. `width` is the highest tone that stays, as a part
/// of the highest one in the sound.
fn weights(place: f64, half: usize, width: f64) -> Vec<f32> {
    let weight = |index: usize| {
        let distance = index as f64 - (half - 1) as f64 - place;
        let angle = PI * distance * width;
        let wave = if angle.abs() < 1e-9 {
            1.0
        } else {
            angle.sin() / angle
        };
        // Lets the wave fade out, a Blackman window.
        let edge = PI * distance / half as f64;
        wave * (0.42 + 0.5 * edge.cos() + 0.08 * (2.0 * edge).cos())
    };
    let weights: Vec<f64> = (0..2 * half).map(weight).collect();
    let sum: f64 = weights.iter().sum();
    weights.iter().map(|weight| (weight / sum) as f32).collect()
}

fn common_divisor(one: u32, other: u32) -> u32 {
    if other == 0 {
        one
    } else {
        common_divisor(other, one % other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATES: [u32; 8] = [
        8_000, 11_025, 16_000, 24_000, 44_100, 47_999, 48_000, 96_000,
    ];

    fn tone(hertz: f32, rate: u32, samples: usize) -> Vec<f32> {
        let step = f64::from(hertz) / f64::from(rate);
        let angle = |index: usize| ((index as f64 * step).fract() as f32) * TAU;
        (0..samples).map(|index| angle(index).sin() * 0.5).collect()
    }

    fn convert(sound: &[f32], rate: u32, pieces: usize) -> Vec<f32> {
        let mut converter = Converter::new(rate);
        let mut converted = Vec::new();
        for piece in sound.chunks(pieces) {
            converter.convert(piece, &mut converted);
        }
        converter.finish(&mut converted);
        converted
    }

    fn loudest(sound: &[f32]) -> f32 {
        sound
            .iter()
            .fold(0.0, |loudest, sample| sample.abs().max(loudest))
    }

    #[test]
    fn a_voice_keeps_its_height_its_loudness_and_its_time() {
        for rate in RATES {
            for hertz in [100.0, 1_000.0, 3_000.0] {
                let sound = tone(hertz, rate, rate as usize / 2);
                let converted = convert(&sound, rate, 480);
                let wanted = tone(hertz, RATE, converted.len());
                // The edges are cut off sharply here, which a voice is not.
                let middle = 200..converted.len() - 200;
                for index in middle {
                    let difference = (converted[index] - wanted[index]).abs();
                    assert!(
                        difference < 0.003,
                        "{rate} {hertz} Hz at {index}: {difference}"
                    );
                }
            }
        }
    }

    /// What a loudspeaker needs that does not take 48,000 samples a second.
    #[test]
    fn a_tone_stays_the_same_for_every_loudspeaker() {
        for rate in [44_100, 48_000, 88_200, 96_000, 192_000] {
            let mut converter = Converter::between(48_000, rate);
            let mut converted = Vec::new();
            converter.convert(&tone(1_000.0, 48_000, 24_000), &mut converted);
            converter.finish(&mut converted);
            assert_eq!(converted.len(), rate as usize / 2);
            let wanted = tone(1_000.0, rate, converted.len());
            let middle = 2_000..converted.len() - 2_000;
            let off = middle.map(|index| (converted[index] - wanted[index]).abs());
            assert!(off.fold(0.0, f32::max) < 0.003, "{rate}");
        }
    }

    /// Without a filter a whistle above 8,000 Hz comes back as a lower tone that nobody made.
    #[test]
    fn sound_that_does_not_fit_vanishes_instead_of_turning_into_another_one() {
        for rate in [24_000, 44_100, 48_000, 96_000] {
            for hertz in [8_300.0, 9_000.0, 11_000.0] {
                let sound = tone(hertz, rate, rate as usize / 2);
                let converted = convert(&sound, rate, 480);
                let left = loudest(&converted[200..converted.len() - 200]);
                assert!(left < 0.002, "{rate} {hertz} Hz: {left}");
            }
        }
    }

    #[test]
    fn a_recording_does_not_get_longer_or_shorter() {
        for rate in RATES {
            let seconds = 5;
            let converted = convert(&vec![0.1; (rate * seconds) as usize], rate, 4_096);
            assert_eq!(converted.len(), (RATE * seconds) as usize, "{rate}");
        }
    }

    #[test]
    fn the_size_of_the_pieces_does_not_matter() {
        for rate in RATES {
            let sound = tone(440.0, rate, rate as usize / 10);
            let whole = convert(&sound, rate, sound.len());
            for pieces in [1, 7, 512, 1_000] {
                assert_eq!(convert(&sound, rate, pieces), whole, "{rate} {pieces}");
            }
        }
    }

    #[test]
    fn nothing_in_gives_nothing_out() {
        for rate in RATES {
            assert!(convert(&[], rate, 1).is_empty());
            assert_eq!(loudest(&convert(&[0.0; 5_000], rate, 100)), 0.0);
        }
    }

    #[test]
    fn all_channels_are_heard() {
        assert_eq!(one_channel(&[0.5_f32, 0.25, -0.5, 0.0], 2), [0.375, -0.25]);
        assert_eq!(one_channel(&[0.5_f32, 0.25], 1), [0.5, 0.25]);
        // Half of a frame at the end, or a device that says it has no channels
        assert_eq!(one_channel(&[0.5_f32, 0.5, 0.25], 2), [0.5, 0.25]);
        assert_eq!(one_channel(&[0.5_f32], 0), [0.5]);
    }

    #[test]
    fn every_kind_of_number_has_the_same_loudness() {
        assert_eq!(one_channel(&[i16::MIN, 0, 16_384], 1), [-1.0, 0.0, 0.5]);
        assert_eq!(one_channel(&[i32::MIN, 0, 1 << 30], 1), [-1.0, 0.0, 0.5]);
        assert_eq!(one_channel(&[0_u8, 128, 192], 1), [-1.0, 0.0, 0.5]);
        let small = [-8_388_608, 0, 4_194_304].map(|number| cpal::I24::new(number).unwrap());
        assert_eq!(one_channel(&small, 1), [-1.0, 0.0, 0.5]);
    }

    #[test]
    fn numbers_that_are_none_become_silence() {
        let broken = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 3.0, -3.0];
        assert_eq!(one_channel(&broken, 1), [0.0, 0.0, 0.0, 1.0, -1.0]);
    }
}
