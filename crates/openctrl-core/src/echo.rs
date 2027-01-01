//! Tells the voice of the person from what openctrl's own player says. The microphone hears both, and a voice in a video must neither
//! give orders nor make the player silent, as the voice of the person does.
//!
//! It knows what the player has given to the loudspeaker, but not how much of that gets to the microphone, or how late. So it learns
//! both while the video plays, for low and high tones apart. Whatever is clearly louder than that was somebody else. Of a loud video
//! next to a quiet voice nothing is left over, so then the person has to speak up, or to use a headset.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::time::Duration;

/// So many tones are compared, from low to high.
const BANDS: usize = 6;
/// The middle of each. A voice has something in all of them.
const TONES: [f32; BANDS] = [300.0, 550.0, 950.0, 1_600.0, 2_600.0, 4_200.0];
/// How narrow each is.
const NARROW: f32 = 1.6;
const FRAMES_A_SECOND: usize = 50;
pub const FRAME: Duration = Duration::from_millis(20);

/// How loud 20 ms were, for each tone. This is power, so twice as loud is four times as much.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loud([f32; BANDS]);

/// Below this nobody hears anything.
const NOTHING: f32 = 1e-7;

impl Loud {
    pub fn is_audible(&self) -> bool {
        self.all() > NOTHING
    }

    /// Of two that are heard at the same time.
    pub fn with(self, other: Loud) -> Loud {
        Loud(std::array::from_fn(|band| self.0[band].max(other.0[band])))
    }

    fn all(&self) -> f32 {
        self.0.iter().sum()
    }
}

/// Splits sound into tones.
pub struct Tones {
    filters: [[Filter; 2]; BANDS],
    sums: [f32; BANDS],
    /// Samples that are in the sums, and how many make a frame.
    count: usize,
    frame: usize,
}

impl Tones {
    pub fn new(samples_a_second: u32) -> Tones {
        let filter = |tone| Filter::new(tone, samples_a_second as f32);
        Tones {
            filters: TONES.map(|tone| [filter(tone), filter(tone)]),
            sums: [0.0; BANDS],
            count: 0,
            frame: samples_a_second as usize / FRAMES_A_SECOND,
        }
    }

    /// Every frame that is whole now.
    pub fn hear(&mut self, samples: impl IntoIterator<Item = f32>) -> Vec<Loud> {
        let mut frames = Vec::new();
        for sample in samples {
            let sample = if sample.is_finite() { sample } else { 0.0 };
            for (filters, sum) in self.filters.iter_mut().zip(&mut self.sums) {
                let [first, second] = filters;
                *sum += second.passes(first.passes(sample)).powi(2);
            }
            self.count += 1;
            if self.count == self.frame {
                let sums = std::mem::take(&mut self.sums);
                frames.push(Loud(sums.map(|sum| sum / self.frame as f32)));
                self.count = 0;
            }
        }
        frames
    }

    /// Samples after the last whole frame.
    pub fn rest(&self) -> usize {
        self.count
    }
}

/// Lets one tone pass, and less of the others.
struct Filter {
    now: f32,
    /// What of the last two results goes into the next.
    back: [f32; 2],
    heard: [f32; 2],
    gave: [f32; 2],
}

impl Filter {
    fn new(tone: f32, samples_a_second: f32) -> Filter {
        let turn = 2.0 * PI * tone / samples_a_second;
        let width = turn.sin() / (2.0 * NARROW);
        Filter {
            now: width / (1.0 + width),
            back: [
                2.0 * turn.cos() / (1.0 + width),
                -(1.0 - width) / (1.0 + width),
            ],
            heard: [0.0; 2],
            gave: [0.0; 2],
        }
    }

    fn passes(&mut self, sample: f32) -> f32 {
        let gives = self.now * (sample - self.heard[1])
            + self.back[0] * self.gave[0]
            + self.back[1] * self.gave[1];
        self.heard = [sample, self.heard[0]];
        self.gave = [gives, self.gave[0]];
        gives
    }
}

/// From so many of the last frames it learns.
const LEARNS: usize = 3 * FRAMES_A_SECOND;
/// It needs so many with sound, and knows nothing before that. Of the first syllables each has tones that were not there before.
const TO_KNOW: usize = FRAMES_A_SECOND * 4 / 5;
/// So often it looks anew.
const AGAIN: usize = 10;
/// The sound of the player gets to the microphone at most so many frames after the system says that it is heard. A wireless
/// loudspeaker may be that late.
const LATEST: usize = 22;
/// And at most so many before that, because the times of two devices never fit exactly.
const EARLIEST: usize = 2;
/// A room throws the sound back for so many frames, each time weaker by this.
const ECHOES: usize = 12;
const FADES: f32 = 0.6;
/// How well both have to fit to each other, from 0 to 1, for the delay to be known.
const FITS: f32 = 0.5;
/// How much louder than expected a voice is.
const CLEARLY: f32 = 4.0;
/// In so many tones, and in so many of the last frames. A door that slams is over sooner.
const IN_TONES: usize = 2;
pub const LAST_FRAMES: u32 = 10;
const IN_FRAMES: u32 = 5;

/// What is known about the way from the loudspeaker to the microphone.
struct Way {
    /// In frames, counted from [`EARLIEST`]. Nothing if the two do not fit, and then any delay is possible.
    delay: Option<usize>,
    /// How much of each tone arrives.
    arrives: [f32; BANDS],
    /// How loud it is without the player.
    room: [f32; BANDS],
}

/// Hears both for as long as the player can be heard.
#[derive(Default)]
pub struct Echo {
    /// Both at the same time, the latest at the end. The player is ahead by [`EARLIEST`] frames.
    heard: VecDeque<Loud>,
    played: VecDeque<Loud>,
    way: Option<Way>,
    since_look: usize,
    /// Whether the last frames were louder than the player explains, one bit for each.
    louder: u32,
}

impl Echo {
    /// So much later than the microphone it wants to hear the player.
    pub const AHEAD: Duration = Duration::from_millis(20 * EARLIEST as u64);

    /// What the microphone has heard in the next frame, and what the loudspeaker said [`Echo::AHEAD`] after that. If somebody else
    /// speaks, this gives how many frames ago they have begun. 1 is this one.
    pub fn hear(&mut self, heard: Loud, played: Loud) -> Option<usize> {
        self.heard.push_back(heard);
        self.played.push_back(played);
        while self.heard.len() > LEARNS + LATEST + ECHOES {
            self.heard.pop_front();
            self.played.pop_front();
        }
        self.since_look += 1;
        if self.way.is_none() || self.since_look >= AGAIN {
            self.since_look = 0;
            self.way = self.looks().or(self.way.take());
        }
        let is_louder = self.way.as_ref().is_some_and(|way| {
            let expected = self.expected(self.heard.len() - 1, way.delay);
            let is_louder = |band: &usize| {
                let explained = way.arrives[*band] * expected.0[*band] + way.room[*band];
                heard.0[*band] > CLEARLY * explained + NOTHING / BANDS as f32
            };
            (0..BANDS).filter(is_louder).count() >= IN_TONES
        });
        self.louder = (self.louder << 1 | u32::from(is_louder)) & ((1 << LAST_FRAMES) - 1);
        let speaks = self.louder.count_ones() >= IN_FRAMES;
        speaks.then(|| self.louder.ilog2() as usize + 1)
    }

    /// The player is silent now, and begins anew some time. Everything that was learned stays, or the person would not be heard each
    /// time in the first second.
    pub fn is_silent(&mut self) {
        self.louder = 0;
    }

    /// What could arrive in this frame if nothing got lost on the way.
    fn expected(&self, frame: usize, delay: Option<usize>) -> Loud {
        let at = |ago: usize| {
            let played = frame.checked_sub(ago).map(|at| self.played[at]);
            played.unwrap_or_default()
        };
        let Some(delay) = delay else {
            return (0..=LATEST + EARLIEST)
                .map(at)
                .fold(Loud::default(), Loud::with);
        };
        // One frame more at the beginning, because a delay is not a whole number of them.
        let mut fades = 1.0;
        let first = at(delay.saturating_sub(1)).with(at(delay));
        (1..=ECHOES).fold(first, |all, echo| {
            fades *= FADES;
            let late = at(delay + echo);
            all.with(Loud(late.0.map(|loud| loud * fades)))
        })
    }

    /// Nothing as long as too little has been played.
    fn looks(&self) -> Option<Way> {
        let frames = self.heard.len().saturating_sub(LEARNS)..self.heard.len();
        let played = frames.clone().filter(|at| self.played[*at].is_audible());
        if played.count() < TO_KNOW {
            return None;
        }
        let delays = (0..=LATEST + EARLIEST).map(|delay| (self.fits(&frames, delay), delay));
        let best = delays.max_by(|one, other| one.0.total_cmp(&other.0))?;
        let delay = (best.0 >= FITS).then_some(best.1);
        let expected: Vec<_> = frames
            .clone()
            .map(|at| (self.heard[at], self.expected(at, delay)))
            .collect();
        Some(Way {
            delay,
            arrives: std::array::from_fn(|band| {
                let loud = expected.iter().filter(|(_, it)| it.0[band] > NOTHING);
                let parts = loud.map(|(heard, it)| heard.0[band] / it.0[band]);
                part(parts.collect(), 0.8)
            }),
            room: std::array::from_fn(|band| {
                part(expected.iter().map(|(it, _)| it.0[band]).collect(), 0.1)
            }),
        })
    }

    /// How alike both go up and down with this delay. 1 is exactly the same. Each tone for itself, because the syllables of somebody
    /// follow each other evenly, and only their tones tell them apart.
    fn fits(&self, frames: &std::ops::Range<usize>, delay: usize) -> f32 {
        let both = frames
            .clone()
            .filter_map(|at| Some((self.heard[at], self.played[at.checked_sub(delay)?])));
        let both: Vec<_> = both.collect();
        let (mut fits, mut all) = (0.0, 0.0);
        for band in 0..BANDS {
            let pairs = both
                .iter()
                .map(|(heard, played)| (heard.0[band].sqrt(), played.0[band].sqrt()));
            let (alike, much) = alike(pairs);
            fits += alike * much;
            all += much;
        }
        fits / all.max(f32::MIN_POSITIVE)
    }
}

/// From -1 to 1, and how much the second one goes up and down.
fn alike(pairs: impl Iterator<Item = (f32, f32)> + Clone) -> (f32, f32) {
    let count = pairs.clone().count().max(1) as f32;
    let sum = pairs
        .clone()
        .fold((0.0, 0.0), |sum, it| (sum.0 + it.0, sum.1 + it.1));
    let (first, second) = (sum.0 / count, sum.1 / count);
    let (mut both, mut one, mut other) = (0.0, 0.0, 0.0);
    for pair in pairs {
        let (first, second) = (pair.0 - first, pair.1 - second);
        both += first * second;
        one += first * first;
        other += second * second;
    }
    (
        both / (one * other).sqrt().max(f32::MIN_POSITIVE),
        other.sqrt(),
    )
}

/// That one of them below which this part of all lies.
fn part(mut all: Vec<f32>, part: f32) -> f32 {
    if all.is_empty() {
        return 0.0;
    }
    let at = ((all.len() - 1) as f32 * part) as usize;
    *all.select_nth_unstable_by(at, f32::total_cmp).1
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 48_000;

    /// Somebody who speaks, made of numbers: syllables and short pauses, each with other tones. The same every time.
    fn voice(mut dice: u32, seconds: f32, decibels: f32) -> Vec<f32> {
        let mut number = move || {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 8) as f32 / (1 << 24) as f32
        };
        let loud = 10_f32.powf(decibels / 20.0) * 4.0;
        let all = (seconds * RATE as f32) as usize;
        let mut sound = Vec::new();
        while sound.len() < all {
            let length = (RATE as f32 * (0.08 + 0.15 * number())) as usize;
            let mut filters = TONES.map(|tone| (Filter::new(tone, RATE as f32), number().powi(3)));
            for at in 0..length {
                let swells = (PI * at as f32 / length as f32).sin();
                let noise = number() - 0.5;
                let tones = filters
                    .iter_mut()
                    .map(|(it, much)| it.passes(noise) * *much);
                sound.push(tones.sum::<f32>() * swells * loud);
            }
            let pause = RATE as f32 * if number() < 0.2 { 0.3 } else { 0.03 };
            sound.extend(vec![0.0; pause as usize]);
        }
        sound.truncate(all);
        sound
    }

    /// As the microphone hears the player: later, more quietly, with the echoes of a room.
    fn arrives(played: &[f32], late: Duration, decibels: f32) -> Vec<f32> {
        let gain = 10_f32.powf(decibels / 20.0);
        let late = (late.as_secs_f32() * RATE as f32) as usize;
        let at = |at: usize, ago: usize| at.checked_sub(ago).map_or(0.0, |at| played[at]);
        let echo = |place: usize, number: usize| {
            let ago = late + number * (RATE / 31);
            at(place, ago) * 0.6_f32.powi(number as i32)
        };
        (0..played.len())
            .map(|place| gain * (0..6).map(|number| echo(place, number)).sum::<f32>())
            .collect()
    }

    /// The part of each second in which somebody else is heard.
    fn hears(played: &[f32], heard: &[f32]) -> Vec<f32> {
        let ahead = (Echo::AHEAD.as_secs_f32() * RATE as f32) as usize;
        let mut ears = Tones::new(16_000);
        let mut player = Tones::new(RATE as u32);
        let heard = ears.hear(heard.iter().step_by(3).copied());
        let later = played.iter().skip(ahead).copied();
        let played = player.hear(later.chain(vec![0.0; ahead]));
        let mut echo = Echo::default();
        let both = heard.into_iter().zip(played);
        let found: Vec<_> = both
            .map(|(heard, played)| echo.hear(heard, played).is_some())
            .collect();
        let part = |second: &[bool]| second.iter().filter(|it| **it).count() as f32 / 50.0;
        found.chunks(FRAMES_A_SECOND).map(part).collect()
    }

    fn with(mut heard: Vec<f32>, other: &[f32], from: f32) -> Vec<f32> {
        let from = (from * RATE as f32) as usize;
        for (sample, other) in heard[from..].iter_mut().zip(other) {
            *sample += other;
        }
        heard
    }

    fn room(seconds: f32) -> Vec<f32> {
        let mut dice = 5_u32;
        let noise = (0..(seconds * RATE as f32) as usize).map(|_| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((dice >> 8) as f32 / (1 << 23) as f32 - 1.0) * 0.001
        });
        noise.collect()
    }

    /// With each delay that there is, also if the system does not tell it, and also if it is a little too early.
    #[test]
    fn a_voice_in_a_video_is_not_the_person() {
        for (seed, late, decibels) in [
            (1, 10, -6.0),
            (2, 47, -20.0),
            (3, 130, 0.0),
            (4, 333, -12.0),
            (5, 0, -40.0),
        ] {
            let played = voice(seed, 12.0, -20.0);
            let heard = arrives(&played, Duration::from_millis(late), decibels);
            let found = hears(&played, &with(room(12.0), &heard, 0.0));
            assert!(found.iter().all(|it| *it == 0.0), "{seed}: {found:?}");
        }
    }

    #[test]
    fn whoever_speaks_during_a_video_is_heard() {
        for (seed, late, decibels, speaks) in [
            (11, 30, -12.0, -28.0),
            (12, 180, -20.0, -34.0),
            (13, 60, -60.0, -36.0),
        ] {
            let played = voice(seed, 10.0, -20.0);
            let heard = arrives(&played, Duration::from_millis(late), decibels);
            let heard = with(room(10.0), &heard, 0.0);
            let heard = with(heard, &voice(seed + 50, 1.0, speaks), 6.0);
            let found = hears(&played, &heard);
            assert!(found[..6].iter().all(|it| *it == 0.0), "{seed}: {found:?}");
            assert!(found[6] > 0.5, "{seed}: {found:?}");
            assert!(found[9] == 0.0, "{seed}: {found:?}");
        }
    }
}
