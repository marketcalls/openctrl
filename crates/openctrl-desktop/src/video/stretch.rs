//! Plays sound faster or slower without making a voice higher or lower.
//!
//! The sound is taken apart into pieces that overlap. They are laid beside each other closer together or further apart than they were,
//! and each of them is moved a little so that its waves fit to those of the one before. Otherwise one would hear a buzz.

use openctrl_core::film::RATE;
use std::cmp::Reverse;

/// So many samples of one channel come at once: a hundredth of a second. Every piece is twice as long and overlaps the next by this.
const HOP: usize = RATE as usize / 100;
/// A piece is moved by no more than this in each direction, which is enough for the slowest waves of a voice.
const SEARCH: u64 = RATE as u64 / 100;
/// First only every so manieth place is tried, and only so many samples of it.
const COARSE: usize = 4;

/// Two channels. All places count from where it began.
pub(super) struct Stretch {
    speed: f64,
    /// What came and is still needed.
    sound: Vec<[f32; 2]>,
    /// Where that begins.
    begins: u64,
    /// Nothing comes after this place.
    end: Option<u64>,
    count: u32,
    /// Where the next sample would be if the last piece simply went on.
    goes_on: u64,
    /// The second half of the last piece, which gets quieter.
    fading: Vec<[f32; 2]>,
}

/// A piece that is ready.
pub(super) struct Stretched {
    pub samples: Vec<f32>,
    /// So many samples of the sound as it was are over with it.
    pub worth: u64,
}

impl Stretch {
    /// 2 is twice as fast.
    pub fn new(speed: f32) -> Stretch {
        Stretch {
            speed: f64::from(speed),
            sound: Vec::new(),
            begins: 0,
            end: None,
            count: 0,
            goes_on: 0,
            fading: Vec::new(),
        }
    }

    pub fn add(&mut self, samples: &[f32]) {
        self.sound.extend_from_slice(samples.as_chunks().0);
    }

    /// Everything that there is has come.
    pub fn end(&mut self) {
        let end = self.begins + self.sound.len() as u64;
        self.end.get_or_insert(end);
    }

    pub fn is_over(&self) -> bool {
        self.end.is_some()
    }

    /// Nothing if more has to come before, or after the end.
    pub fn next(&mut self) -> Option<Stretched> {
        let (place, after) = (self.place(self.count), self.place(self.count + 1));
        if self.end.is_some_and(|end| place >= end) {
            return None;
        }
        // The middle of a piece comes at the right time. So the ends of it are off by as little as possible.
        let begins = self.begin(self.count);
        let needed = (begins + SEARCH + HOP as u64).max(self.goes_on) + HOP as u64;
        let needed = (needed - self.begins) as usize;
        if self.sound.len() < needed {
            self.end?;
            self.sound.resize(needed, [0.0; 2]); // silence after the end
        }
        if self.count == 0 {
            // As if there had been a piece before the first one.
            let first = self.sound[..HOP].iter().zip(rising());
            let fading = first.map(|(it, part)| it.map(|it| it * (1.0 - part)));
            self.fading = fading.collect();
        }
        let from = self.best(begins);
        let samples = self.lay(from);
        self.count += 1;
        self.goes_on = from + HOP as u64;
        let old = self.begin(self.count).saturating_sub(SEARCH);
        let old = old.min(self.goes_on) - self.begins;
        self.sound.drain(..(old as usize).min(self.sound.len()));
        self.begins += old;
        let after = self.end.map_or(after, |end| after.min(end));
        Some(Stretched {
            samples,
            worth: after - place,
        })
    }

    /// Where a piece begins if nobody moves it.
    fn begin(&self, count: u32) -> u64 {
        self.place(count + 1).saturating_sub(HOP as u64)
    }

    /// What is to be heard when so many pieces are over.
    fn place(&self, count: u32) -> u64 {
        (f64::from(count) * HOP as f64 * self.speed).round() as u64
    }

    /// Lays the piece from this place over the end of the one before.
    fn lay(&mut self, from: u64) -> Vec<f32> {
        let from = (from - self.begins) as usize;
        let (now, later) = self.sound[from..from + 2 * HOP].split_at(HOP);
        let mut out = Vec::with_capacity(2 * HOP);
        let all = self.fading.iter_mut().zip(now.iter().zip(later));
        for ((fading, (now, later)), part) in all.zip(rising()) {
            for channel in 0..2 {
                out.push(fading[channel] + now[channel] * part);
                fading[channel] = later[channel] * (1.0 - part);
            }
        }
        out
    }

    /// Where the sound is most like what would come now if the last piece went on. In silence that is everywhere, and then it stays
    /// where it is.
    fn best(&self, place: u64) -> u64 {
        let at = |place: u64| &self.sound[(place - self.begins) as usize..][..HOP];
        let right = at(self.goes_on);
        let (first, last) = (
            place.saturating_sub(SEARCH).max(self.begins),
            place + SEARCH,
        );
        let nearest = |all: &mut dyn Iterator<Item = u64>, step: usize| {
            let all = all.map(|it| (alike(right, at(it), step), Reverse(it.abs_diff(place)), it));
            all.max_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)))
                .map_or(place, |it| it.2)
        };
        let about = nearest(&mut (first..=last).step_by(COARSE), COARSE);
        let around = COARSE as u64 - 1;
        let (first, last) = (
            about.saturating_sub(around).max(first),
            last.min(about + around),
        );
        nearest(&mut (first..=last), 1)
    }
}

/// How loud each sample of a piece is while it begins. The one before gets quieter at the same time, and both together are always 1.
fn rising() -> impl Iterator<Item = f32> {
    (0..HOP).map(|index| {
        let along = (index as f32 + 0.5) / HOP as f32;
        0.5 - 0.5 * (along * std::f32::consts::PI).cos()
    })
}

/// How well the waves of two pieces fit to each other. 1 is the same, however loud they are.
fn alike(one: &[[f32; 2]], other: &[[f32; 2]], step: usize) -> f32 {
    let (mut both, mut loud) = (0.0, 1e-6);
    for (one, other) in one.iter().zip(other).step_by(step) {
        let (one, other) = (one[0] + one[1], other[0] + other[1]);
        both += one * other;
        loud += other * other;
    }
    both / loud.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::tests::{strength, tone};
    use openctrl_core::film::time;

    /// Everything, given in pieces as they come from a file.
    fn stretched(sound: &[f32], speed: f32) -> (Vec<f32>, u64) {
        let mut stretch = Stretch::new(speed);
        let (mut all, mut worth) = (Vec::new(), 0);
        let mut pieces = sound.chunks(960);
        loop {
            while let Some(piece) = stretch.next() {
                all.extend(piece.samples);
                worth += piece.worth;
            }
            match pieces.next() {
                Some(piece) => stretch.add(piece),
                None if !stretch.is_over() => stretch.end(),
                None => return (all, worth),
            }
        }
    }

    /// Also both ends of [`Speed::PLAYED`](openctrl_core::film::Speed::PLAYED).
    const SPEEDS: [f32; 8] = [0.25, 0.5, 0.75, 1.25, 1.5, 2.0, 3.0, 4.0];

    #[test]
    fn a_tone_stays_as_high_as_it_is_without_a_click() {
        let samples = 48_000 * 3 + 77;
        for hertz in [110.0, 440.0, 1_730.0] {
            let sound = tone(hertz, 2, time(0), time(samples)).samples;
            for speed in SPEEDS {
                let (all, worth) = stretched(&sound, speed);
                assert_eq!(worth, samples, "every sample had its turn");
                let length = all.len() as f64 / 2.0;
                let right = samples as f64 / f64::from(speed);
                assert!((length - right).abs() <= HOP as f64, "{length} {right}");
                let middle = &all[9_600..all.len() - 9_600];
                // In short parts, because the waves may move against each other over a longer time.
                let parts = middle.as_chunks::<9_600>().0.iter();
                let weakest = parts.map(|it| strength(it, 2, hertz)).fold(1.0, f64::min);
                assert!(weakest > 0.45, "{hertz} Hz at {speed}: {weakest}");
                let steps = middle.as_chunks::<2>().0.windows(2);
                let largest = steps
                    .map(|it| (it[0][0] - it[1][0]).abs())
                    .fold(0.0, f32::max);
                let usual = (hertz * std::f64::consts::TAU / f64::from(RATE)) as f32 * 0.5;
                assert!(
                    largest < usual * 1.5,
                    "{hertz} Hz at {speed}: {largest} {usual}"
                );
            }
        }
    }

    /// A short tone in each second has to come when its picture comes.
    #[test]
    fn everything_keeps_its_place() {
        let mut sound = tone(440.0, 2, time(0), time(48_000 * 5)).samples;
        for (index, sample) in sound.iter_mut().enumerate() {
            if index / 2 % 48_000 > 4_800 {
                *sample = 0.0;
            }
        }
        for speed in SPEEDS {
            let (all, _) = stretched(&sound, speed);
            for second in 1..5 {
                let right = second as f32 * 48_000.0 / speed;
                let quiet = &all.as_chunks::<2>().0[(right - 4_800.0) as usize..];
                let begins = quiet.iter().position(|it| it[0].abs() > 0.1).unwrap();
                let off = (begins as f32 - 4_800.0) / 48.0;
                // Each piece may come from a little beside its place in the recording. Slowly, that little lasts longer.
                let most = f32::max(15.0, 7.5 / speed);
                assert!(off.abs() < most, "{off} ms at {speed}");
            }
        }
    }

    #[test]
    fn very_little_sound_is_no_trouble() {
        for length in [0, 1, 500] {
            let (all, worth) = stretched(&vec![0.1; length * 2], 1.5);
            assert_eq!(worth, length as u64);
            assert!(all.iter().all(|it| it.abs() <= 0.11));
        }
    }
}
