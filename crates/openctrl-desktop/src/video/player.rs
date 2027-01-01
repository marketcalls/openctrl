//! What is heard and seen at which moment. It knows neither a system nor a file, and the time comes from outside, so an hour of a
//! video can be tested in a moment.
//!
//! The clock is the sound that really plays. The loudspeaker takes it at its own speed, which is never exactly the one of the
//! computer, and the pictures follow. If sound comes too late, the picture waits for it. At another speed the sound is stretched or
//! pressed together first, and everything else still follows it.

use super::Cuts;
use super::mix::Mixer;
use super::stretch::Stretch;
use openctrl_core::film::{frames, time};
use std::collections::VecDeque;
use std::ops::Range;
use std::time::Duration;

/// Sound goes through here in pieces of this length.
pub(super) const BLOCK: u64 = 480;
/// So much sound is ready. Enough for a file that has to be opened again behind a cut, and little enough to follow a jump at once.
const AHEAD: u64 = frames(Duration::from_millis(300));
/// Nobody understands anything beyond these.
const SPEEDS: std::ops::RangeInclusive<f32> = 0.25..=4.0;

pub struct Player {
    length: Duration,
    cuts: Cuts,
    mixer: Mixer,
    plays: bool,
    /// Counts jumps. Sound that was made ready for an older one is worth nothing.
    jump: u64,
    /// Where the last jump led to.
    start: u64,
    line: VecDeque<Block>,
    /// Where that begins.
    line_from: u64,
    /// 1 is as usual, and then the sound stays as it is.
    speed: f32,
    stretch: Option<Stretch>,
    now: Now,
    /// What the loudspeaker gets next.
    place: u64,
    heard: Heard,
}

/// What the loudspeaker gets now: all tracks together, and as fast as it is to be.
#[derive(Default)]
struct Now {
    samples: Vec<f32>,
    /// So much of it the loudspeaker has already.
    taken: usize,
    /// In samples of what one sees: where it begins, and how many there are in it.
    from: u64,
    worth: u64,
}

impl Now {
    fn length(&self) -> usize {
        self.samples.len() / 2
    }

    fn place(&self) -> u64 {
        self.from + self.worth * self.taken as u64 / self.length().max(1) as u64
    }
}

/// The last sound that the loudspeaker got, and when its first sample is heard. Every jump and every change of the speed makes a new one.
struct Heard {
    from: u64,
    to: u64,
    at: Duration,
}

/// The sound of a short time, each track by itself and with two channels. An empty one is silent.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Block {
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
        Player {
            length,
            cuts: Cuts::new(length, &[]),
            mixer: Mixer::new(tracks),
            plays: false,
            jump: 0,
            start: 0,
            line: VecDeque::new(),
            line_from: 0,
            speed: 1.0,
            stretch: None,
            now: Now::default(),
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
        self.mixer.jump();
        self.stretch = (self.speed != 1.0).then(|| Stretch::new(self.speed));
        self.now = Now {
            from: place,
            ..Now::default()
        };
        (self.start, self.place, self.line_from) = (place, place, place);
        self.heard = Heard {
            from: place,
            to: place,
            at: Duration::ZERO,
        };
    }

    /// How fast it plays: 1 is as usual. A voice stays as high as it is. It goes on at the same place.
    pub fn set_speed(&mut self, speed: f32, now: Duration) {
        let is_usable = SPEEDS.contains(&speed);
        if is_usable && speed != self.speed {
            let time = self.time(now);
            self.speed = speed;
            self.go_to(time);
        }
    }

    pub fn speed(&self) -> f32 {
        self.speed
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
        self.mixer.set_loudness(track, loudness);
    }

    pub fn loudness(&self, track: usize) -> f32 {
        self.mixer.loudness(track)
    }

    /// How long it is without the parts that are cut out.
    pub fn length(&self) -> Duration {
        self.cuts.length()
    }

    /// What is heard at this moment, as a time of what one sees. `now` is counted from any fixed moment, as for the loudspeaker.
    pub fn time(&self, now: Duration) -> Duration {
        let Heard { from, to, at } = self.heard;
        let place = match now.checked_sub(at) {
            Some(since) => (from + self.played(since)).min(to),
            // The sound before it is still on its way out. What is left of an older jump does not count.
            None => from.saturating_sub(self.played(at - now)).max(self.start),
        };
        time(place)
    }

    /// So much of the video is over after this time.
    fn played(&self, time: Duration) -> u64 {
        match self.speed {
            1.0 => frames(time),
            speed => frames(time.mul_f32(speed)),
        }
    }

    /// The same as a time of the file.
    pub fn time_in_file(&self, now: Duration) -> Duration {
        self.cuts.in_file(self.time(now))
    }

    /// Whether nothing is on its way to the loudspeaker any more.
    pub(super) fn is_heard(&self, now: Duration) -> bool {
        let heard = time(self.heard.to - self.heard.from);
        now >= self.heard.at + heard.div_f32(self.speed)
    }

    pub(super) fn jumps(&self) -> u64 {
        self.jump
    }

    /// Nothing if enough is ready, or if it was the last one.
    pub(super) fn wants(&self) -> Option<Wanted> {
        let waiting: u64 = self.line.iter().map(|it| it.length).sum();
        let from = self.line_from + waiting;
        // What plays faster is used up faster.
        let ahead = AHEAD.max((AHEAD as f32 * self.speed) as u64);
        (from < self.place + ahead && from < self.cuts.frames()).then_some(Wanted {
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
            if self.now.taken >= self.now.length() && !self.go_on() {
                break;
            }
            let taken = self.now.taken;
            let length = (self.now.length() - taken).min(out.len());
            let (now, rest) = std::mem::take(&mut out).split_at_mut(length);
            out = rest;
            let ready = self.now.samples.as_chunks().0;
            now.copy_from_slice(&ready[taken..taken + length]);
            self.now.taken += length;
            self.place = self.now.place();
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

    /// Gets the next piece ready. `false` if there is none.
    fn go_on(&mut self) -> bool {
        let (samples, worth) = loop {
            // What is ready in the stretched sound goes first.
            if let Some(piece) = self.stretch.as_mut().and_then(Stretch::next) {
                break (piece.samples, piece.worth);
            }
            let Some(block) = self.line.pop_front() else {
                match &mut self.stretch {
                    Some(stretch) if self.line_from >= self.cuts.frames() && !stretch.is_over() => {
                        stretch.end();
                        continue;
                    }
                    _ => return false,
                }
            };
            self.line_from += block.length;
            let mixed = self.mixer.mix(&block, self.line.front());
            match &mut self.stretch {
                Some(stretch) => stretch.add(&mixed),
                None => break (mixed, block.length),
            }
        };
        self.now = Now {
            samples,
            taken: 0,
            from: self.now.from + self.now.worth,
            worth,
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;
    const SECOND: fn(u64) -> Duration = Duration::from_secs;

    /// Makes everything ready that is wanted. The left channel of the sound says which sample it is.
    fn feed(player: &mut Player, tracks: usize) {
        while let Some(wanted) = player.wants() {
            let samples = (wanted.from..wanted.from + BLOCK).flat_map(|it| [it as f32 / 1e6, 0.0]);
            let block = Block {
                length: BLOCK,
                tracks: vec![samples.collect(); tracks],
            };
            player.take(wanted, block);
        }
    }

    fn playing(seconds: u64, tracks: usize) -> Player {
        let mut player = Player::new(SECOND(seconds), tracks);
        player.play();
        feed(&mut player, tracks);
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
        feed(&mut player, 1);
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
        feed(&mut player, 1);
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
            feed(&mut player, 1);
        }
        assert!(!player.plays());
        assert_eq!(player.time(SECOND(9)), SECOND(1));
        player.play();
        assert!(player.plays());
        assert_eq!(player.time(SECOND(9)), Duration::ZERO);
    }

    /// The time goes on with the sound, whatever the loudspeaker does, and everything is heard.
    #[test]
    fn another_speed_makes_it_shorter_and_ends_at_the_same_place() {
        for (speed, rounds) in [(2.0, 50), (0.5, 200), (1.0, 100), (3.0, 34)] {
            let mut player = playing(1, 1);
            player.set_speed(speed, Duration::ZERO);
            feed(&mut player, 1);
            let mut out = [0.0; 960];
            let mut heard = 0;
            for index in 0.. {
                let before = player.time(MILLI(index * 10));
                player.fill(&mut out, MILLI(index * 10));
                if !player.plays() {
                    assert_eq!(player.time(SECOND(9)), SECOND(1));
                    break;
                }
                heard += 1;
                let went = player.time(MILLI(index * 10 + 5)) - before;
                let right = MILLI(5).mul_f32(speed);
                assert!(went.abs_diff(right) < MILLI(1), "{went:?} at {speed}");
                feed(&mut player, 1);
            }
            assert!(u32::abs_diff(heard, rounds) <= 3, "{heard} at {speed}");
        }
    }

    #[test]
    fn a_new_speed_goes_on_at_the_same_place() {
        let mut player = playing(10, 1);
        let mut out = [0.0; 960];
        for index in 0..20 {
            player.fill(&mut out, MILLI(index * 10));
            feed(&mut player, 1);
        }
        player.set_speed(1.5, MILLI(150));
        assert_eq!(player.time(MILLI(150)), MILLI(150));
        assert!(player.plays() && player.speed() == 1.5);
        let jumps = player.jumps();
        for speed in [1.5, 0.0, -1.0, f32::NAN, 90.0] {
            player.set_speed(speed, MILLI(150));
        }
        assert_eq!((player.speed(), player.jumps()), (1.5, jumps));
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
