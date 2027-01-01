//! Puts the sounds of all tracks together, each as loud as the person wants it. Playing and saving use the same, so the file sounds as
//! it was heard while it was cut.
//!
//! Two sounds together can be louder than a file or a loudspeaker can be. If their tops were cut off, they would crackle. So
//! everything gets quieter for such a moment, begins with it shortly before, and comes back slowly.

use super::player::Block;

/// Nothing gets louder than this. A little room is left, because an encoder makes some tops higher than they were.
const LOUDEST: f32 = 0.95;
/// A track gets louder and quieter over so many samples, because a jump is heard as a click.
const TURNING: f32 = 480.0;
/// So much of the whole loudness comes back in each block after something was too loud. That is half a second for all of it.
const BACK: f32 = 0.02;
const MOST: f32 = 4.0;

pub(crate) struct Mixer {
    tracks: Vec<Loudness>,
    /// How much of everything is left where the last block ended: 1, unless it was too loud there.
    left: f32,
}

#[derive(Clone)]
struct Loudness {
    wanted: f32,
    now: f32,
}

impl Mixer {
    /// All tracks as loud as they were recorded.
    pub fn new(tracks: usize) -> Mixer {
        let loud = Loudness {
            wanted: 1.0,
            now: 1.0,
        };
        Mixer {
            tracks: vec![loud; tracks],
            left: 1.0,
        }
    }

    /// From 0, which is off, over 1, which is as it was recorded, to 4.
    pub fn set_loudness(&mut self, track: usize, loudness: f32) {
        if let Some(track) = self.tracks.get_mut(track)
            && loudness.is_finite()
        {
            track.wanted = loudness.clamp(0.0, MOST);
        }
    }

    pub fn loudness(&self, track: usize) -> f32 {
        self.tracks.get(track).map_or(0.0, |it| it.wanted)
    }

    /// What comes next has nothing to do with what was before.
    pub fn jump(&mut self) {
        self.left = 1.0;
        for track in &mut self.tracks {
            track.now = track.wanted;
        }
    }

    /// Two channels. `next` is the block after this one, if there is one and if it is known already. So it is quiet enough when
    /// something loud begins.
    pub fn mix(&mut self, block: &Block, next: Option<&Block>) -> Vec<f32> {
        let mut all = added(&mut self.tracks, block);
        let fits = fitting(&all);
        let next = next.map_or(1.0, |it| fitting(&added(&mut self.tracks.clone(), it)));
        // Both ends are low enough for the whole block, so everything between them is, too.
        let from = self.left.min(fits);
        let to = fits.min(next).min(from + BACK);
        self.left = to;
        if from < 1.0 || to < 1.0 {
            let step = (to - from) / block.length.max(1) as f32;
            for (index, both) in all.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let left = from + step * index as f32;
                *both = both.map(|it| (it * left).clamp(-1.0, 1.0));
            }
        }
        all
    }
}

fn added(tracks: &mut [Loudness], block: &Block) -> Vec<f32> {
    let mut all = vec![0.0; block.length as usize * 2];
    for (track, samples) in tracks.iter_mut().zip(&block.tracks) {
        track.add(samples, &mut all);
    }
    all
}

/// How much of this may be left so that it is not too loud.
fn fitting(samples: &[f32]) -> f32 {
    let loudest = samples.iter().fold(0.0_f32, |most, it| most.max(it.abs()));
    match loudest > LOUDEST {
        true => LOUDEST / loudest,
        false => 1.0,
    }
}

impl Loudness {
    /// A track that is silent has no samples.
    fn add(&mut self, samples: &[f32], all: &mut [f32]) {
        let pairs = samples.as_chunks::<2>().0.iter();
        for (all, both) in all.as_chunks_mut::<2>().0.iter_mut().zip(pairs) {
            if self.now != self.wanted {
                let step = (self.wanted - self.now).clamp(-1.0 / TURNING, 1.0 / TURNING);
                self.now += step;
            }
            for (all, sample) in all.iter_mut().zip(both) {
                *all += sample * self.now;
            }
        }
        if samples.is_empty() {
            self.now = self.wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::player::BLOCK;
    use crate::video::tests::{strength, tone};
    use openctrl_core::film::time;

    /// How loud a tone is in each block.
    type Loud = fn(u64) -> f32;

    /// A tone of this many blocks for each track, and the same on both sides.
    fn blocks(tones: &[(f64, Loud)], count: u64) -> Vec<Block> {
        let block = |index: u64| Block {
            length: BLOCK,
            tracks: tones
                .iter()
                .map(|(hertz, loud)| {
                    let tone = tone(*hertz, 2, time(index * BLOCK), time(BLOCK));
                    tone.samples
                        .iter()
                        .map(|it| it * 2.0 * loud(index))
                        .collect()
                })
                .collect(),
        };
        (0..count).map(block).collect()
    }

    fn mixed(mixer: &mut Mixer, blocks: &[Block]) -> Vec<f32> {
        let all = blocks.iter().enumerate();
        all.flat_map(|(index, block)| mixer.mix(block, blocks.get(index + 1)))
            .collect()
    }

    fn loudest(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |most, it| most.max(it.abs()))
    }

    /// A click is a step that no tone here has: 1,000 Hz as loud as possible changes by 0.13 from one sample to the next.
    fn largest_step(samples: &[f32]) -> f32 {
        let pairs = samples.as_chunks::<2>().0.windows(2);
        pairs
            .map(|it| (it[0][0] - it[1][0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn what_is_not_too_loud_stays_as_it_is() {
        let all = blocks(&[(440.0, |_| 0.5), (1_000.0, |_| 0.4)], 20);
        let mut mixer = Mixer::new(2);
        let out = mixed(&mut mixer, &all);
        for (block, out) in all.iter().zip(out.chunks(BLOCK as usize * 2)) {
            let sum = block.tracks[0].iter().zip(&block.tracks[1]);
            assert!(sum.zip(out).all(|((one, other), out)| one + other == *out));
        }
    }

    /// Both are at their loudest, and one of them comes and goes.
    #[test]
    fn two_loud_sounds_neither_crackle_nor_click() {
        let comes_and_goes = |index: u64| if index % 100 < 30 { 1.0 } else { 0.0 };
        let all = blocks(&[(440.0, |_| 0.9), (1_000.0, comes_and_goes)], 300);
        let mut mixer = Mixer::new(2);
        mixer.set_loudness(1, 2.0);
        mixer.jump();
        let out = mixed(&mut mixer, &all);
        assert!(loudest(&out) <= LOUDEST + 1e-4, "{}", loudest(&out));
        // The second sound begins without a click of its own, because its tone begins at nothing.
        assert!(largest_step(&out) < 0.2, "{}", largest_step(&out));
        let part = |from: usize, to: usize| &out[from * 960..to * 960];
        // Both are still heard as they were: a top that is cut off would make a third tone.
        let together = part(105, 125);
        let (low, high) = (strength(together, 2, 440.0), strength(together, 2, 1_000.0));
        assert!((high / low - 2.0 / 0.9).abs() < 0.1, "{low} {high}");
        let odd = strength(together, 2, 3_000.0).max(strength(together, 2, 1_320.0));
        assert!(odd < 0.01, "{odd}");
        // And after it everything is as loud as before.
        let after = strength(part(185, 195), 2, 440.0);
        assert!((after - 0.9).abs() < 0.02, "{after}");
    }

    #[test]
    fn a_change_is_heard_soon_and_makes_no_click() {
        let all = blocks(&[(440.0, |_| 0.9)], 8);
        let mut mixer = Mixer::new(1);
        mixed(&mut mixer, &all);
        mixer.set_loudness(0, 0.0);
        let out = mixed(&mut mixer, &all);
        assert!(largest_step(&out) < 0.1);
        assert_eq!(loudest(&out[960..]), 0.0);
        mixer.set_loudness(0, f32::NAN);
        mixer.set_loudness(3, 1.0);
        assert_eq!((mixer.loudness(0), mixer.loudness(3)), (0.0, 0.0));
        mixer.set_loudness(0, 100.0);
        assert_eq!(mixer.loudness(0), MOST);
        let loud = mixed(&mut mixer, &all);
        assert!(loudest(&loud) <= 1.0);
        // A track that is silent has no samples, and that is no reason to become loud suddenly.
        let silent = Block {
            length: 7,
            tracks: vec![Vec::new()],
        };
        assert_eq!(mixer.mix(&silent, None), [0.0; 14]);
    }
}
