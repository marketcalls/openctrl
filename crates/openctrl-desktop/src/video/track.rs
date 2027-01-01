//! One track of sound on its way into a file. In a file every sample follows the one before it, so a gap has to be filled, or all
//! that comes later would be heard too early. Windows gives no sound at all while nothing plays.

use super::RATE;
use std::collections::VecDeque;
use std::time::Duration;

/// Further off than this, and a person notices that sound and picture do not belong together.
const NOTICED: u64 = frames(Duration::from_millis(40));
/// The clock of a microphone and the clock of the computer always differ by this much. Nobody hears it.
const USUAL: u64 = frames(Duration::from_millis(5));
/// Each piece may get longer or shorter by one part out of so many. That changes no tone that anybody could tell.
const STRETCH: u64 = 200;
/// Silence goes to the encoder in pieces of this length, or an hour of it would need a gigabyte.
const SILENCE: u64 = frames(Duration::from_millis(100));

/// How many samples of one channel lie before this moment.
pub(super) const fn frames(time: Duration) -> u64 {
    let nanoseconds = time.subsec_nanos() as u64 * RATE as u64;
    // Cannot overflow before 12 million years, and a longer time is refused before.
    (time.as_secs().saturating_mul(RATE as u64))
        .saturating_add((nanoseconds + 500_000_000) / 1_000_000_000)
}

pub(super) const fn time(frames: u64) -> Duration {
    let rate = RATE as u64;
    Duration::new(
        frames / rate,
        ((frames % rate) * 1_000_000_000 / rate) as u32,
    )
}

enum Piece {
    Sound(Vec<f32>),
    Silence(u64),
}

/// What waits for the encoder. It always follows without a gap on what the encoder has.
pub(super) struct Track {
    pub channels: usize,
    waiting: VecDeque<Piece>,
    /// Where the first piece that waits begins, and where the last one ends.
    start: u64,
    end: u64,
}

impl Track {
    pub fn new(channels: u16) -> Track {
        Track {
            channels: usize::from(channels.max(1)),
            waiting: VecDeque::new(),
            start: 0,
            end: 0,
        }
    }

    /// Where the sound that came ends.
    pub fn end(&self) -> Duration {
        time(self.end)
    }

    /// When the next piece for the encoder is heard. Nothing if none waits.
    pub fn next(&self) -> Option<Duration> {
        (!self.waiting.is_empty()).then(|| time(self.start))
    }

    /// How much sound waits that takes memory.
    pub fn waits(&self) -> Duration {
        let length = |piece: &Piece| match piece {
            Piece::Sound(samples) => (samples.len() / self.channels) as u64,
            Piece::Silence(_) => 0,
        };
        time(self.waiting.iter().map(length).sum())
    }

    /// Puts it where its time says. Gives back how much of it was lost, because something else is there already.
    pub fn add(&mut self, at: Duration, samples: &[f32]) -> Duration {
        let samples = &samples[..samples.len() / self.channels * self.channels];
        let length = (samples.len() / self.channels) as u64;
        if length == 0 {
            return Duration::ZERO;
        }
        let at = frames(at);
        if at > self.end + NOTICED {
            self.fill(at);
        }
        let late = self.end.saturating_sub(at);
        if late > NOTICED {
            let lost = late.min(length);
            let rest = &samples[lost as usize * self.channels..];
            self.push(rest.iter().map(|it| clean(*it)).collect());
            return time(lost);
        }
        let most = (length / STRETCH).max(1);
        let wanted = match (at.saturating_sub(self.end), late) {
            (early, _) if early > USUAL => length + early.min(most),
            (_, late) if late > USUAL => length - late.min(most).min(length - 1),
            _ => length,
        };
        self.push(stretched(samples, self.channels, wanted as usize));
        Duration::ZERO
    }

    /// Silence up to here, if nothing is there yet.
    pub fn fill_up_to(&mut self, moment: Duration) {
        self.fill(frames(moment));
    }

    fn fill(&mut self, end: u64) {
        if end > self.end {
            self.waiting.push_back(Piece::Silence(end - self.end));
            self.end = end;
        }
    }

    fn push(&mut self, samples: Vec<f32>) {
        if !samples.is_empty() {
            self.end += (samples.len() / self.channels) as u64;
            self.waiting.push_back(Piece::Sound(samples));
        }
    }

    /// The next piece for the encoder, and its place in samples of one channel.
    pub fn take(&mut self) -> Option<(u64, Vec<f32>)> {
        let samples = match self.waiting.pop_front()? {
            Piece::Sound(samples) => samples,
            Piece::Silence(length) => {
                let now = length.min(SILENCE);
                if length > now {
                    self.waiting.push_front(Piece::Silence(length - now));
                }
                vec![0.0; now as usize * self.channels]
            }
        };
        let start = self.start;
        self.start += (samples.len() / self.channels) as u64;
        Some((start, samples))
    }
}

/// A broken driver can send numbers that are none, and an encoder would stop at them.
fn clean(sample: f32) -> f32 {
    match sample.is_finite() {
        true => sample.clamp(-1.0, 1.0),
        false => 0.0,
    }
}

/// The same sound in `wanted` steps, each between two of the old ones.
fn stretched(samples: &[f32], channels: usize, wanted: usize) -> Vec<f32> {
    let length = samples.len() / channels;
    if wanted == length {
        return samples.iter().map(|it| clean(*it)).collect();
    }
    let step = length as f64 / wanted as f64;
    let mut new = Vec::with_capacity(wanted * channels);
    for index in 0..wanted {
        let place = index as f64 * step;
        let (before, part) = (place as usize, place.fract() as f32);
        let after = (before + 1).min(length - 1);
        let sample = |frame: usize, channel: usize| clean(samples[frame * channels + channel]);
        new.extend((0..channels).map(|channel| {
            let (before, after) = (sample(before, channel), sample(after, channel));
            before + (after - before) * part
        }));
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    /// Everything that waits, and whether each piece follows the one before.
    fn all(track: &mut Track) -> Vec<f32> {
        let (mut all, mut next) = (Vec::new(), track.start);
        while let Some((start, samples)) = track.take() {
            assert_eq!(start, next, "a gap in the file");
            next += (samples.len() / track.channels) as u64;
            all.extend(samples);
        }
        assert_eq!(next, track.end);
        all
    }

    #[test]
    fn a_time_becomes_samples_and_back() {
        for count in [0, 1, 479, 48_000, 172_800_001, 48_000 * 3_600 * 24] {
            assert_eq!(frames(time(count)), count);
        }
        assert_eq!(frames(MILLI(10)), 480);
        assert!(frames(Duration::MAX) > 0);
    }

    #[test]
    fn pieces_that_follow_each_other_are_not_touched() {
        let mut track = Track::new(2);
        for index in 0..10_u64 {
            let sample = index as f32 / 10.0;
            assert_eq!(track.add(time(index * 480), &[sample; 960]), Duration::ZERO);
        }
        let sound = all(&mut track);
        assert_eq!(sound.len(), 9_600);
        assert!(
            sound
                .chunks(960)
                .enumerate()
                .all(|(index, piece)| { piece.iter().all(|it| *it == index as f32 / 10.0) })
        );
    }

    /// While nothing plays, Windows gives nothing. What comes later has to be heard at its own time.
    #[test]
    fn a_gap_becomes_silence() {
        let mut track = Track::new(1);
        track.add(MILLI(100), &[0.5; 480]);
        track.add(MILLI(1_000), &[0.25; 480]);
        let sound = all(&mut track);
        assert_eq!(sound.len(), 48_480);
        assert!(sound[..4_800].iter().all(|it| *it == 0.0));
        assert!(sound[4_800..5_280].iter().all(|it| *it == 0.5));
        assert!(sound[5_280..48_000].iter().all(|it| *it == 0.0));
        assert!(sound[48_000..].iter().all(|it| *it == 0.25));
    }

    #[test]
    fn an_hour_of_silence_needs_no_memory() {
        let mut track = Track::new(2);
        track.fill_up_to(Duration::from_secs(3_600));
        assert_eq!(track.waits(), Duration::ZERO);
        assert_eq!(track.take().map(|it| it.1.len()), Some(9_600));
        assert_eq!(track.next(), Some(MILLI(100)));
        // What is filled already is not filled again.
        track.fill_up_to(MILLI(5));
        assert_eq!(track.end(), Duration::from_secs(3_600));
    }

    #[test]
    fn what_comes_twice_is_heard_once() {
        let mut track = Track::new(1);
        track.add(Duration::ZERO, &[0.5; 9_600]);
        assert_eq!(track.add(MILLI(100), &[0.25; 9_600]), MILLI(100));
        assert_eq!(track.add(Duration::ZERO, &[0.1; 480]), MILLI(10));
        let sound = all(&mut track);
        assert_eq!(sound.len(), 14_400);
        assert!(sound[9_600..].iter().all(|it| *it == 0.25));
    }

    /// A microphone that runs one part in 2,000 too fast is a second and a half ahead after an hour, if nobody does anything.
    #[test]
    fn two_clocks_that_differ_stay_together_for_an_hour() {
        for (length, real) in [(480, 480.24), (480, 479.76)] {
            let mut track = Track::new(1);
            let mut now = 0.0;
            for _ in 0..360_000 {
                let at = Duration::from_secs_f64(now / f64::from(RATE));
                assert_eq!(track.add(at, &[0.5; 480][..length]), Duration::ZERO);
                let (start, samples) = track.take().unwrap();
                assert!(samples.iter().all(|it| *it == 0.5), "no click");
                let apart = (time(start).as_secs_f64() - at.as_secs_f64()).abs();
                assert!(apart < 0.01, "{apart} s apart at {at:?}");
                now += real;
            }
        }
    }

    #[test]
    fn times_that_tremble_a_little_change_nothing() {
        let mut track = Track::new(1);
        for index in 0..100_u64 {
            let trembling = MILLI(index * 10 + index % 4);
            track.add(trembling, &[0.5; 480]);
        }
        assert_eq!(all(&mut track).len(), 48_000);
    }

    #[test]
    fn odd_pieces_break_nothing() {
        let mut track = Track::new(2);
        track.add(Duration::ZERO, &[]);
        track.add(Duration::ZERO, &[0.5]);
        assert_eq!(track.next(), None);
        track.add(Duration::ZERO, &[f32::NAN, f32::INFINITY, -7.0, 7.0, 0.5]);
        assert_eq!(all(&mut track), [0.0, 0.0, -1.0, 1.0]);
        // One sample with a time that is a little off in each direction
        track.add(MILLI(30), &[0.5, 0.5]);
        track.add(Duration::ZERO, &[0.5, 0.5]);
        assert!(all(&mut track).iter().all(|it| *it == 0.5));
    }

    #[test]
    fn a_longer_piece_keeps_its_sound() {
        let wave = |index: usize| (index as f32 * 0.05).sin();
        let sound: Vec<f32> = (0..1_000).map(wave).collect();
        let longer = stretched(&sound, 1, 1_005);
        assert_eq!(longer.len(), 1_005);
        for (index, sample) in longer.iter().enumerate().take(990) {
            let wanted = (index as f32 * 0.05 * 1_000.0 / 1_005.0).sin();
            assert!((sample - wanted).abs() < 0.01, "{index}");
        }
    }
}
