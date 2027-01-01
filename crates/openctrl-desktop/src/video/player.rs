//! What is heard and seen at which moment. It knows neither a system nor a file, and the time comes from outside, so an hour of a
//! video can be tested in a moment.
//!
//! The clock is the sound that really plays. The loudspeaker takes it at its own speed, which is never exactly the one of the
//! computer, and the pictures follow. If sound comes too late, the picture waits for it.

use super::Cuts;
use openctrl_core::film::{frames, time};
use std::collections::VecDeque;
use std::ops::Range;
use std::time::Duration;

/// Sound goes through here in pieces of this length.
pub(super) const BLOCK: u64 = 480;
/// So much sound is ready. Enough for a file that has to be opened again behind a cut, and little enough to follow a jump at once.
const AHEAD: u64 = frames(Duration::from_millis(300));
/// A track gets louder and quieter over this time, because a jump is heard as a click.
const TURNING: f32 = 480.0;

pub struct Player {
    length: Duration,
    cuts: Cuts,
    tracks: Vec<Loudness>,
    plays: bool,
    /// Counts jumps. Sound that was made ready for an older one is worth nothing.
    jump: u64,
    /// Where the last jump led to.
    start: u64,
    line: VecDeque<Block>,
    /// Of the first block that waits.
    taken: usize,
    /// What the loudspeaker gets next.
    place: u64,
    heard: Heard,
}

struct Loudness {
    wanted: f32,
    now: f32,
}

/// The last sound that the loudspeaker got, and when its first sample is heard.
struct Heard {
    from: u64,
    to: u64,
    at: Duration,
}

/// The sound of a short time, each track by itself and with two channels. An empty one is silent.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Block {
    pub length: u64,
    pub tracks: Vec<Vec<f32>>,
}

/// Which sound is needed next. `from` counts samples of what one sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wanted {
    pub jump: u64,
    pub from: u64,
}

impl Player {
    /// For a video of this length with so many tracks of sound. It stands at the beginning.
    pub fn new(length: Duration, tracks: usize) -> Player {
        let loud = || Loudness {
            wanted: 1.0,
            now: 1.0,
        };
        Player {
            length,
            cuts: Cuts::new(length, &[]),
            tracks: std::iter::repeat_with(loud).take(tracks).collect(),
            plays: false,
            jump: 0,
            start: 0,
            line: VecDeque::new(),
            taken: 0,
            place: 0,
            heard: Heard {
                from: 0,
                to: 0,
                at: Duration::ZERO,
            },
        }
    }

    /// From the beginning again, if it was at the end.
    pub fn play(&mut self) {
        if self.place >= self.cuts.frames() {
            self.jump_to(0);
        }
        self.plays = self.cuts.frames() > 0;
    }

    pub fn pause(&mut self) {
        self.plays = false;
    }

    /// It stops by itself at the end.
    pub fn plays(&self) -> bool {
        self.plays
    }

    /// To a time of what one sees. After the end it is the end.
    pub fn go_to(&mut self, seen: Duration) {
        self.jump_to(frames(seen));
    }

    fn jump_to(&mut self, place: u64) {
        let place = place.min(self.cuts.frames());
        self.jump += 1;
        self.line.clear();
        self.taken = 0;
        (self.start, self.place) = (place, place);
        self.heard = Heard {
            from: place,
            to: place,
            at: Duration::ZERO,
        };
    }

    /// Leaves out exactly these parts of the file from now on. It stays at the same picture, if that one is still there.
    pub fn cut_out(&mut self, parts: &[Range<Duration>], now: Duration) {
        let in_file = self.time_in_file(now);
        self.cuts = Cuts::new(self.length, parts);
        self.go_to(self.cuts.seen_at(in_file));
    }

    pub fn cuts(&self) -> &Cuts {
        &self.cuts
    }

    /// From 0, which is off, over 1, which is as it was recorded, to 4.
    pub fn set_loudness(&mut self, track: usize, loudness: f32) {
        if let Some(track) = self.tracks.get_mut(track)
            && loudness.is_finite()
        {
            track.wanted = loudness.clamp(0.0, 4.0);
        }
    }

    pub fn loudness(&self, track: usize) -> f32 {
        self.tracks.get(track).map_or(0.0, |it| it.wanted)
    }

    /// How long it is without the parts that are cut out.
    pub fn length(&self) -> Duration {
        self.cuts.length()
    }

    /// What is heard at this moment, as a time of what one sees. `now` is counted from any fixed moment, as for the loudspeaker.
    pub fn time(&self, now: Duration) -> Duration {
        let Heard { from, to, at } = self.heard;
        let place = match now.checked_sub(at) {
            Some(since) => (from + frames(since)).min(to),
            // The sound before it is still on its way out. What is left of an older jump does not count.
            None => from.saturating_sub(frames(at - now)).max(self.start),
        };
        time(place)
    }

    /// The same as a time of the file.
    pub fn time_in_file(&self, now: Duration) -> Duration {
        self.cuts.in_file(self.time(now))
    }

    /// Whether nothing is on its way to the loudspeaker any more.
    pub(super) fn is_heard(&self, now: Duration) -> bool {
        now >= self.heard.at + time(self.heard.to - self.heard.from)
    }

    pub(super) fn jumps(&self) -> u64 {
        self.jump
    }

    /// Nothing if enough is ready, or if it was the last one.
    pub(super) fn wants(&self) -> Option<Wanted> {
        let ready: u64 = self.line.iter().map(|it| it.length).sum();
        let ready = ready - self.taken as u64;
        let from = self.place + ready;
        (ready < AHEAD && from < self.cuts.frames()).then_some(Wanted {
            jump: self.jump,
            from,
        })
    }

    /// What was wanted. Nobody needs it if there was another jump meanwhile.
    pub(super) fn take(&mut self, wanted: Wanted, block: Block) {
        if block.length > 0 && self.wants() == Some(wanted) {
            self.line.push_back(block);
        }
    }

    /// Fills up what the loudspeaker plays next: two channels. `at` is when the first sample is heard.
    pub(super) fn fill(&mut self, out: &mut [f32], at: Duration) {
        out.fill(0.0);
        let from = self.place;
        let mut out = out.as_chunks_mut::<2>().0;
        while self.plays && !out.is_empty() {
            let Some(block) = self.line.front() else {
                break;
            };
            let length = (block.length as usize - self.taken).min(out.len());
            let (now, rest) = std::mem::take(&mut out).split_at_mut(length);
            out = rest;
            for (track, samples) in self.tracks.iter_mut().zip(&block.tracks) {
                let samples = samples.as_chunks::<2>().0;
                track.add(samples.get(self.taken..).unwrap_or_default(), now);
            }
            self.taken += length;
            self.place += length as u64;
            if self.taken as u64 >= block.length {
                self.line.pop_front();
                self.taken = 0;
            }
        }
        if self.place > from {
            self.heard = Heard {
                from,
                to: self.place,
                at,
            };
        }
        if self.place >= self.cuts.frames() {
            self.plays = false;
        }
    }
}

impl Loudness {
    fn add(&mut self, samples: &[[f32; 2]], out: &mut [[f32; 2]]) {
        for (sample, out) in samples.iter().zip(out) {
            if self.now != self.wanted {
                let step = (self.wanted - self.now).clamp(-1.0 / TURNING, 1.0 / TURNING);
                self.now += step;
            }
            for (out, sample) in out.iter_mut().zip(sample) {
                *out = (*out + sample * self.now).clamp(-1.0, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;
    const SECOND: fn(u64) -> Duration = Duration::from_secs;

    /// Makes everything ready that is wanted. The left channel of the sound says which sample it is.
    fn feed(player: &mut Player) {
        while let Some(wanted) = player.wants() {
            let samples = (wanted.from..wanted.from + BLOCK).flat_map(|it| [it as f32 / 1e6, 0.0]);
            let block = Block {
                length: BLOCK,
                tracks: vec![samples.collect(); player.tracks.len()],
            };
            player.take(wanted, block);
        }
    }

    fn playing(seconds: u64, tracks: usize) -> Player {
        let mut player = Player::new(SECOND(seconds), tracks);
        player.play();
        feed(&mut player);
        player
    }

    #[test]
    fn the_time_is_what_is_heard_and_not_what_was_handed_over() {
        let mut player = playing(10, 1);
        let mut out = [0.0; 960];
        player.fill(&mut out, MILLI(150));
        assert_eq!(out[2 * 479], 479.0 / 1e6);
        // It takes 50 ms until the first sample comes out of the loudspeaker.
        for (now, time) in [(100, 0), (150, 0), (155, 5), (160, 10), (900, 10)] {
            assert_eq!(player.time(MILLI(now)), MILLI(time), "at {now}");
        }
        player.fill(&mut out, MILLI(160));
        assert_eq!(
            player.time(MILLI(155)),
            MILLI(5),
            "the block before is heard"
        );
        assert_eq!(player.time(MILLI(165)), MILLI(15));
    }

    #[test]
    fn the_picture_waits_if_there_is_no_sound_yet() {
        let mut player = Player::new(SECOND(10), 1);
        player.play();
        let mut out = [1.0; 960];
        player.fill(&mut out, MILLI(100));
        assert!(out.iter().all(|it| *it == 0.0));
        assert_eq!(player.time(SECOND(5)), Duration::ZERO);
        feed(&mut player);
        player.fill(&mut out, SECOND(5));
        assert_eq!(player.time(SECOND(5) + MILLI(4)), MILLI(4));
    }

    #[test]
    fn a_pause_stops_at_once_and_goes_on_where_it_was() {
        let mut player = playing(10, 1);
        let mut out = [0.0; 960];
        player.fill(&mut out, MILLI(0));
        player.pause();
        player.fill(&mut out, MILLI(10));
        assert!(out.iter().all(|it| *it == 0.0));
        assert!(!player.is_heard(MILLI(9)) && player.is_heard(MILLI(10)));
        assert_eq!(player.time(SECOND(3)), MILLI(10));
        player.play();
        player.fill(&mut out, SECOND(3));
        assert_eq!(out[0], 480.0 / 1e6);
        assert_eq!(player.time(SECOND(3) + MILLI(1)), MILLI(11));
    }

    #[test]
    fn a_jump_forgets_what_was_ready() {
        let mut player = playing(10, 1);
        let old = player.wants().unwrap_or(Wanted { jump: 0, from: 0 });
        let mut out = [0.0; 960];
        player.fill(&mut out, MILLI(50));
        player.go_to(SECOND(7));
        assert_eq!(player.time(MILLI(40)), SECOND(7));
        player.take(
            old,
            Block {
                length: BLOCK,
                tracks: vec![vec![0.9; 960]],
            },
        );
        player.fill(&mut out, MILLI(60));
        assert!(out.iter().all(|it| *it == 0.0), "the old sound is heard");
        feed(&mut player);
        player.fill(&mut out, MILLI(70));
        assert_eq!(out[0], 336_000.0 / 1e6);
        // Before the first new sample is heard, the time does not go back behind the jump.
        assert_eq!(player.time(MILLI(65)), SECOND(7));
        player.go_to(Duration::MAX);
        assert_eq!(player.time(MILLI(80)), SECOND(10));
    }

    #[test]
    fn it_ends_at_the_end_and_begins_again() {
        let mut player = playing(1, 1);
        let mut out = [0.0; 960];
        for index in 0..200 {
            player.fill(&mut out, MILLI(index * 10));
            feed(&mut player);
        }
        assert!(!player.plays());
        assert_eq!(player.time(SECOND(9)), SECOND(1));
        player.play();
        assert!(player.plays());
        assert_eq!(player.time(SECOND(9)), Duration::ZERO);
    }

    #[test]
    fn a_cut_keeps_the_picture_that_one_sees() {
        let mut player = playing(20, 1);
        player.go_to(SECOND(15));
        player.cut_out(&[SECOND(2)..SECOND(5)], Duration::ZERO);
        assert_eq!(player.length(), SECOND(17));
        assert_eq!(player.time(Duration::ZERO), SECOND(12));
        assert_eq!(player.time_in_file(Duration::ZERO), SECOND(15));
        // That one is gone now, so it is the next one that is left.
        player.cut_out(&[SECOND(14)..SECOND(16)], Duration::ZERO);
        assert_eq!(player.time_in_file(Duration::ZERO), SECOND(16));
        // Taking all back shows the same place again.
        player.cut_out(&[], Duration::ZERO);
        assert_eq!(player.time(Duration::ZERO), SECOND(16));
        player.cut_out(&[Duration::ZERO..Duration::MAX], Duration::ZERO);
        player.play();
        assert!(!player.plays(), "nothing is left");
        assert_eq!(player.wants(), None);
    }

    #[test]
    fn each_track_has_its_own_loudness() {
        let mut player = playing(10, 2);
        let constant = |loud: f32| vec![loud; 2 * BLOCK as usize];
        for block in &mut player.line {
            block.tracks = vec![constant(0.25), constant(0.5)];
        }
        let mut out = [0.0; 960];
        player.fill(&mut out, Duration::ZERO);
        assert_eq!((out[0], out[959]), (0.75, 0.75));
        player.set_loudness(1, 0.0);
        player.fill(&mut out, MILLI(10));
        // It gets quieter without a click.
        let steps = out.as_chunks::<2>().0.windows(2);
        assert!(
            steps
                .map(|it| (it[0][0] - it[1][0]).abs())
                .all(|step| step < 0.01)
        );
        player.fill(&mut out, MILLI(20));
        assert!(
            out.iter().all(|it| (it - 0.25).abs() < 1e-4),
            "{}",
            out[959]
        );
        player.set_loudness(0, f32::NAN);
        player.set_loudness(7, 1.0);
        player.set_loudness(0, 100.0);
        assert_eq!([0, 1, 7].map(|it| player.loudness(it)), [4.0, 0.0, 0.0]);
        for index in 0..9 {
            player.fill(&mut out, MILLI(30 + index * 10));
        }
        assert!(
            out.iter().all(|it| *it <= 1.0),
            "too loud for a loudspeaker"
        );
    }
}
