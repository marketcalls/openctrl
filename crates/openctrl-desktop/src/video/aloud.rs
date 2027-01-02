//! What openctrl's own player says through the loudspeaker. The microphone hears it as well, and whoever listens there has to tell it
//! from the voice of the person, see [`openctrl_core::echo`]. This knows only how loud it was, and for a few seconds.

use super::RATE;
use openctrl_core::echo::{FRAME, Loud, Tones};
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// For so long somebody may ask what was said.
const KEPT: usize = 250;

/// The sound of 20 ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aloud {
    /// When it is heard. That may be in a moment, because the system asks for sound ahead of time.
    pub since: Instant,
    pub loud: Loud,
}

static SAID: Mutex<VecDeque<Aloud>> = Mutex::new(VecDeque::new());

/// Everything after this time, in order.
pub fn aloud(after: Instant) -> Vec<Aloud> {
    let said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    let old = said.partition_point(|it| it.since <= after);
    said.range(old..).copied().collect()
}

/// Writes down what one loudspeaker says.
pub(super) struct Listens(Tones);

impl Listens {
    pub fn new() -> Listens {
        Listens(Tones::new(RATE))
    }

    /// Two channels, and when the first sample is heard.
    pub fn hears(&mut self, sound: &[f32], from: Instant) {
        let found = self.frames(sound, from);
        let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
        for aloud in found {
            // Another loudspeaker has just begun, or this one has lost a moment.
            let at = said.partition_point(|it| it.since <= aloud.since);
            said.insert(at, aloud);
        }
        let old = said.len().saturating_sub(KEPT);
        said.drain(..old);
    }

    fn frames(&mut self, sound: &[f32], from: Instant) -> Vec<Aloud> {
        let length = |samples: usize| Duration::from_secs_f64(samples as f64 / f64::from(RATE));
        let (both, _) = sound.as_chunks::<2>();
        let found = self
            .0
            .hear(both.iter().map(|[left, right]| (left + right) / 2.0));
        let end = from + length(both.len()).saturating_sub(length(self.0.rest()));
        let count = found.len() as u32;
        let since = |number: usize| {
            end.checked_sub(FRAME * (count - number as u32))
                .unwrap_or(from)
        };
        let aloud = |(number, loud)| Aloud {
            since: since(number),
            loud,
        };
        found.into_iter().enumerate().map(aloud).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_knows_when_something_is_heard() {
        let mut listens = Listens::new();
        let from = Instant::now();
        let tone = |at: usize| (at as f32 / 48.0 * std::f32::consts::TAU).sin() * 0.3;
        let silence = vec![0.0; 2 * 4_800];
        let sound: Vec<f32> = (0..4_800).flat_map(|at| [tone(at), tone(at)]).collect();
        // In pieces that fit no frame, as a system may ask for them.
        let all = [silence, sound].concat();
        let mut found = Vec::new();
        for (number, piece) in all.chunks(2 * 441).enumerate() {
            let at = Duration::from_secs_f64(number as f64 * 441.0 / 48_000.0);
            found.extend(listens.frames(piece, from + at));
        }
        assert_eq!(found.len(), 10);
        for (number, aloud) in found.iter().enumerate() {
            let at = (aloud.since - from).as_secs_f32() - 0.02 * number as f32;
            assert!(at.abs() < 0.001, "{number}: {at}");
            assert_eq!(aloud.loud.is_audible(), number >= 5, "{number}");
        }
    }

    #[test]
    fn whoever_asks_gets_what_came_later() {
        let (mut listens, from) = (Listens::new(), Instant::now());
        listens.hears(&[0.0; 2 * 4_800], from);
        let after = from + Duration::from_millis(50);
        let found = aloud(after);
        assert!(found.iter().all(|it| it.since > after));
        // Another test may write into it as well.
        assert!(found.len() >= 2 && found.is_sorted_by_key(|it| it.since));
        listens.hears(&[0.0; 2 * 48_000 * 6], from);
        assert!(aloud(from).len() <= KEPT);
    }
}
