//! Gives every piece of a sound the time when it was heard, by the clock of the recording, and the number of samples that a video has.
//! My voice goes through this on both systems, and the sound of the computer on Windows. A Mac gives that one with exact times and with
//! the right number of samples already.
//!
//! A system writes a time on each piece, but it notes that time in the middle of other work, so the times tremble, and sometimes one is
//! missing or makes no sense. The samples themselves come in a steady beat. So many times together say where that beat is, and it
//! follows a device whose clock runs wrong. What such a device gives too much or too little in an hour is taken out where the file is
//! written, in `video/track.rs`, because only there it is known what the file has already.
//!
//! While nothing plays, a system may give nothing at all. Then the next piece says where it goes on.

use crate::microphone::Converter;
use crate::video::{RATE, Sound};
use std::time::Duration;

/// A piece as it came from the system.
pub(super) struct Heard<'a> {
    /// When the first sample was heard, if the system says so.
    pub at: Option<Duration>,
    /// When the piece was here.
    pub arrived: Duration,
    /// The system says that something is missing before it.
    pub is_new: bool,
    /// With all channels of a moment beside each other.
    pub samples: &'a [f32],
}

/// So far a time may be off and still belong to the same beat, in seconds. More than that is a gap, and a person would notice it.
const TREMBLES: f64 = 0.04;
/// The same if only the arrival is known, because this computer can be busy when something arrives.
const LATE: f64 = 0.3;
/// So much sound together says where the beat is. In a second the clocks of two devices get less than a thousandth of a second apart,
/// because no crystal is off by more than some hundred parts in a million.
const TOGETHER: f64 = 1.0;
/// Nothing waits longer in a system. A time that lies further back makes no sense.
const OLD: f64 = 5.0;

/// For one device. All pieces have to go through the same one.
pub(super) struct Steady {
    rate: u32,
    channels: usize,
    /// One for each channel, or none if the device has the right number of samples already.
    converters: Vec<Converter>,
    run: Option<Run>,
}

/// Sound without a gap.
struct Run {
    /// When the next sample is heard, in seconds.
    next: f64,
    /// So many samples of each channel came, and so many were given on.
    came: u64,
    given: u64,
    /// The system wrote no time on it, so only the arrival is known.
    is_guessed: bool,
}

impl Steady {
    /// `rate` is how many samples the device gives in a second.
    pub fn new(rate: u32, channels: usize) -> Steady {
        Steady {
            rate: rate.max(1),
            channels: channels.max(1),
            converters: Vec::new(),
            run: None,
        }
    }

    /// Gives it back with its time. At a gap there are two, because a little of the sound before it was still held back.
    pub fn take(&mut self, heard: &Heard) -> Vec<Sound> {
        let frames = heard.samples.len() / self.channels;
        if frames == 0 {
            return Vec::new();
        }
        let length = frames as f64 / f64::from(self.rate);
        let at = self.goes_on(heard, length);
        let before = match at {
            Some(_) => None,
            None => self.finish(),
        };
        let run = self.run.get_or_insert_with(|| Run {
            next: guessed(heard, length),
            came: 0,
            given: 0,
            is_guessed: known(heard).is_none(),
        });
        let start = at.unwrap_or(run.next);
        // The converter holds a little back, so what it gives began before this piece.
        let time = run.time_of_given(start, self.rate);
        (run.next, run.came) = (start + length, run.came + frames as u64);
        let samples = self.converted(&heard.samples[..frames * self.channels]);
        let sound = self.given(time, samples);
        before.into_iter().chain(sound).collect()
    }

    /// What was still held back. The next piece begins anew.
    pub fn finish(&mut self) -> Option<Sound> {
        let run = self.run.as_ref()?;
        let time = run.time_of_given(run.next, self.rate);
        let all = std::mem::take(&mut self.converters).into_iter();
        let all = all.map(|converter| {
            let mut rest = Vec::new();
            converter.finish(&mut rest);
            rest
        });
        let rest = beside_each_other(&all.collect::<Vec<_>>());
        let sound = self.given(time, rest);
        self.run = None;
        sound
    }

    /// When this piece begins if it belongs to what came before, and nothing if it begins anew.
    fn goes_on(&self, heard: &Heard, length: f64) -> Option<f64> {
        let run = self.run.as_ref().filter(|_| !heard.is_new)?;
        let off = guessed(heard, length) - run.next;
        let is_known = known(heard).is_some();
        let most = if is_known { TREMBLES } else { LATE };
        if off.abs() > most {
            return None;
        }
        // An arrival is always late, so it says nothing about a beat that is known better.
        let counts = is_known || run.is_guessed;
        let since = run.came as f64 / f64::from(self.rate) + length;
        let share = length / since.min(TOGETHER).max(length);
        Some(run.next + if counts { off * share } else { 0.0 })
    }

    fn converted(&mut self, samples: &[f32]) -> Vec<f32> {
        if self.rate == RATE {
            return samples.to_vec();
        }
        if self.converters.is_empty() {
            let new = || Converter::between(self.rate, RATE);
            self.converters = (0..self.channels).map(|_| new()).collect();
        }
        let channels = self.channels;
        let one = |(number, converter): (usize, &mut Converter)| {
            let own = samples.iter().skip(number).step_by(channels);
            let mut converted = Vec::new();
            converter.convert(&own.copied().collect::<Vec<_>>(), &mut converted);
            converted
        };
        let all: Vec<_> = self.converters.iter_mut().enumerate().map(one).collect();
        beside_each_other(&all)
    }

    fn given(&mut self, time: f64, samples: Vec<f32>) -> Option<Sound> {
        let run = self.run.as_mut().filter(|_| !samples.is_empty())?;
        run.given += (samples.len() / self.channels) as u64;
        // Evening out can lead a hair before the beginning.
        let time = Duration::try_from_secs_f64(time).unwrap_or_default();
        Some(Sound { time, samples })
    }
}

impl Run {
    /// When the next sample is heard that is given on, if the next one that comes is heard at `start`.
    fn time_of_given(&self, start: f64, rate: u32) -> f64 {
        let came = self.came as f64 / f64::from(rate);
        start - came + self.given as f64 / f64::from(RATE)
    }
}

/// What the system says, if it can be true: no sound arrives before it was heard, or long after it.
fn known(heard: &Heard) -> Option<f64> {
    let arrived = heard.arrived.as_secs_f64();
    let at = heard.at?.as_secs_f64();
    (arrived - OLD..arrived + TREMBLES)
        .contains(&at)
        .then_some(at)
}

fn guessed(heard: &Heard, length: f64) -> f64 {
    let just_before = (heard.arrived.as_secs_f64() - length).max(0.0);
    known(heard).unwrap_or(just_before)
}

fn beside_each_other(channels: &[Vec<f32>]) -> Vec<f32> {
    let frames = channels.iter().map(Vec::len).min().unwrap_or(0);
    let frame = |at: usize| channels.iter().map(move |channel| channel[at]);
    (0..frames).flat_map(frame).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn heard(at: Duration, samples: &[f32]) -> Heard<'_> {
        Heard {
            at: Some(at),
            arrived: at + MILLI(15),
            is_new: false,
            samples,
        }
    }

    /// Up to so much, in both directions. The same every time.
    struct Tremble(u32);

    impl Tremble {
        fn next(&mut self, most: f64) -> f64 {
            self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (f64::from(self.0 >> 16) / 32_768.0 - 1.0) * most
        }
    }

    fn apart(one: Duration, other: f64) -> f64 {
        (one.as_secs_f64() - other).abs()
    }

    #[test]
    fn a_sound_that_is_right_already_is_not_touched() {
        let mut steady = Steady::new(RATE, 2);
        for index in 0..20_u16 {
            let samples = [f32::from(index) / 20.0; 960];
            let at = MILLI(70 + u64::from(index) * 10);
            let sounds = steady.take(&heard(at, &samples));
            assert_eq!(sounds.len(), 1);
            assert!(apart(sounds[0].time, at.as_secs_f64()) < 1e-6);
            assert_eq!(sounds[0].samples, samples);
        }
        assert!(steady.finish().is_none(), "nothing was held back");
    }

    /// A device that runs wrong by 200 parts in a million is off by 0.7 seconds after an hour, if nobody does anything.
    #[test]
    fn a_device_that_runs_wrong_keeps_its_time_for_an_hour() {
        for wrong in [1.0002, 0.9998] {
            let (mut steady, mut tremble) = (Steady::new(RATE, 1), Tremble(7));
            let sound = [0.5; 480];
            let mut worst = 0.0_f64;
            for index in 0..360_000_u32 {
                let real = 1.0 + f64::from(index) * 0.01 * wrong;
                let stamp = Duration::from_secs_f64(real + tremble.next(0.008));
                let sounds = steady.take(&heard(stamp, &sound));
                assert_eq!(sounds.len(), 1, "no gap");
                assert_eq!(sounds[0].samples.len(), 480);
                if index > 100 {
                    worst = worst.max(apart(sounds[0].time, real));
                }
            }
            println!("at most {:.2} ms off", worst * 1_000.0);
            assert!(worst < 0.003, "{worst}");
        }
    }

    /// My voice comes like this: with times that hardly tremble, and often with another number of samples than a video has. Those take
    /// long to convert, so they are followed for half a minute. What is wrong shows after some seconds, and then it stays the same.
    #[test]
    fn a_microphone_that_runs_wrong_stays_together_with_the_pictures() {
        for (rate, pieces) in [(48_000_u32, 360_000_u32), (44_100, 3_000), (16_000, 3_000)] {
            for wrong in [1.000_2, 0.999_8] {
                let mut steady = Steady::new(rate, 1);
                let sound = vec![0.5; rate as usize / 100];
                let (mut given, mut worst) = (0_u64, 0.0_f64);
                for index in 0..pieces {
                    let tremble = f64::from(index % 7) * 1e-4;
                    let stamp = f64::from(index) * 0.01 * wrong + tremble;
                    for sound in steady.take(&heard(Duration::from_secs_f64(stamp), &sound)) {
                        let real = given as f64 / f64::from(RATE) * wrong;
                        worst = worst.max(apart(sound.time, real));
                        given += sound.samples.len() as u64;
                    }
                }
                println!("{rate} {wrong}: at most {:.2} ms off", worst * 1_000.0);
                assert!(worst < 0.001, "{rate} {wrong}: {worst}");
            }
        }
    }

    /// One loud sample is heard at the same moment before and after.
    #[test]
    fn another_number_of_samples_keeps_every_moment() {
        for rate in [16_000, 44_100, 48_000, 96_000, 192_000] {
            let mut steady = Steady::new(rate, 2);
            let (length, loud) = (rate as usize / 2, rate as usize / 4);
            // Loud on the left in the first half, and on the right a little later.
            let later = loud + rate as usize / 10;
            let sample = |index: usize| [index == loud, index == later].map(f32::from);
            let all: Vec<f32> = (0..length).flat_map(sample).collect();
            let (mut sounds, mut at) = (Vec::new(), MILLI(2_000));
            for piece in all.chunks(2 * 441) {
                sounds.extend(steady.take(&heard(at, piece)));
                at += Duration::from_secs_f64(piece.len() as f64 / 2.0 / f64::from(rate));
            }
            sounds.extend(steady.finish());
            let (mut loudest, mut last) = ([(0.0, 0.0); 2], 2.0);
            let mut count = 0;
            for sound in &sounds {
                assert!(apart(sound.time, last) < 0.000_1, "{rate}: a gap at {last}");
                let frames = sound.samples.as_chunks::<2>().0;
                for (index, frame) in frames.iter().enumerate() {
                    let time = sound.time.as_secs_f64() + index as f64 / f64::from(RATE);
                    for (sample, loudest) in frame.iter().zip(&mut loudest) {
                        if *sample > loudest.0 {
                            *loudest = (*sample, time);
                        }
                    }
                }
                count += frames.len();
                last = sound.time.as_secs_f64() + frames.len() as f64 / f64::from(RATE);
            }
            assert!(count.abs_diff(24_000) < 3, "{rate}: {count}");
            for ((_, time), wanted) in loudest.iter().zip([2.25, 2.35]) {
                assert!((time - wanted).abs() < 0.000_1, "{rate}: {time}");
            }
        }
    }

    #[test]
    fn a_device_with_another_number_of_samples_can_run_wrong_too() {
        let (mut steady, mut tremble) = (Steady::new(44_100, 1), Tremble(3));
        let wave: Vec<f32> = (0..441).map(|it| (it as f32 * 0.1 * TAU).sin()).collect();
        let mut count = 0;
        for index in 0..1_000_u32 {
            let real = 1.0 + f64::from(index) * 0.01 * 1.0002;
            let stamp = Duration::from_secs_f64(real + tremble.next(0.004));
            for sound in steady.take(&heard(stamp, &wave)) {
                let wanted = 1.0 + f64::from(count) / 48_000.0 * 1.0002;
                if index > 100 {
                    assert!(apart(sound.time, wanted) < 0.002, "{index}");
                }
                count += sound.samples.len() as u32;
            }
        }
        assert!(count.abs_diff(480_000) < 100, "{count}");
    }

    #[test]
    fn after_a_gap_the_sound_has_its_own_time_again() {
        let mut steady = Steady::new(44_100, 1);
        let piece = [0.5; 4_410];
        let before = steady.take(&heard(MILLI(1_000), &piece));
        let after = steady.take(&heard(MILLI(3_000), &piece));
        assert_eq!(after.len(), 2);
        let frames = before[0].samples.len() + after[0].samples.len();
        assert!(frames.abs_diff(4_800) < 3, "nothing is lost, {frames}");
        assert!(apart(after[0].time, 1.1) < 0.002, "{:?}", after[0].time);
        assert!(apart(after[1].time, 3.0) < 0.000_1, "{:?}", after[1].time);
        // A short one is only noticed if the system says it.
        let mut steady = Steady::new(RATE, 1);
        steady.take(&heard(MILLI(1_000), &[0.5; 480]));
        let gap = Heard {
            is_new: true,
            ..heard(MILLI(1_030), &[0.5; 480])
        };
        let after = steady.take(&gap);
        assert!(apart(after[0].time, 1.03) < 1e-6);
    }

    #[test]
    fn a_time_that_is_missing_or_makes_no_sense_is_not_believed() {
        let mut steady = Steady::new(RATE, 1);
        for index in 0..100_u64 {
            let real = MILLI(10_000 + index * 10);
            let at = match index % 10 {
                5 => None,
                6 => Some(Duration::ZERO),
                7 => Some(MILLI(900_000)),
                _ => Some(real),
            };
            let busy = MILLI(20 + index % 7 * 20);
            let sounds = steady.take(&Heard {
                at,
                arrived: real + busy,
                is_new: false,
                samples: &[0.5; 480],
            });
            assert_eq!(sounds.len(), 1);
            assert!(apart(sounds[0].time, real.as_secs_f64()) < 1e-6);
        }
    }

    /// Then the sound is heard about when it arrives, which is a little late. It is the best that anybody can say.
    #[test]
    fn a_device_without_any_times_is_followed_by_its_arrivals() {
        let (mut steady, mut tremble) = (Steady::new(RATE, 1), Tremble(11));
        let mut last = None;
        for index in 0..30_000_u32 {
            let real = 1.0 + f64::from(index) * 0.01 * 1.0002;
            let arrived = Duration::from_secs_f64(real + 0.03 + tremble.next(0.02));
            let sounds = steady.take(&Heard {
                at: None,
                arrived,
                is_new: false,
                samples: &[0.5; 480],
            });
            let [sound] = &sounds[..] else {
                panic!("a gap at {index}");
            };
            if index > 100 {
                assert!(apart(sound.time, real + 0.02) < 0.01, "{index}");
            }
            if let Some(last) = last {
                assert!(apart(sound.time, last) < 0.02);
            }
            last = Some(sound.time.as_secs_f64() + 0.01);
        }
    }

    #[test]
    fn odd_pieces_break_nothing() {
        let mut steady = Steady::new(0, 0);
        assert!(steady.take(&heard(MILLI(5), &[])).is_empty());
        let mut steady = Steady::new(44_100, 2);
        assert!(steady.take(&heard(MILLI(5), &[0.5])).is_empty());
        steady.take(&heard(MILLI(5), &[0.5; 101]));
        let last = steady.finish().unwrap();
        assert_eq!(last.samples.len() % 2, 0);
        assert!(steady.finish().is_none());
    }
}
