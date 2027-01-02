//! A microphone that does not hear openctrl's own player, for listening without a key. What a video says is no command, and the player
//! goes silent as soon as the person speaks, so it may not take its own voice for theirs.
//!
//! While the player can be heard, everything is as quiet as the room, and comes a little later. As soon as somebody else speaks, all of
//! it comes, from a moment before their first letter on.

use super::Microphone;
use openctrl_core::echo::{Echo, FRAME, LAST_FRAMES, Loud, Tones};
use openctrl_desktop::microphone::Event;
use openctrl_desktop::video::{Aloud, aloud};
use openctrl_speech::SAMPLES_A_SECOND;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Samples of one frame.
const PIECE: usize = SAMPLES_A_SECOND / 50;
/// Frames before the first one that is loud, because the first letters of a word are quiet.
const FIRST_LETTERS: usize = 5;
/// Samples that wait until it is clear whose they are.
const WAITS: usize = (LAST_FRAMES as usize + FIRST_LETTERS) * PIECE;
/// The loudspeaker and the room need a moment until they are quiet.
const FADES: Duration = Duration::from_millis(600);
/// So long they may pause between two words while the player goes on.
const STAYS: Duration = Duration::from_millis(800);
/// What the player says, after a time.
type Player = Box<dyn FnMut(Instant) -> Vec<Aloud>>;

/// For a real microphone.
pub fn without_own_sound(microphone: impl Microphone + 'static) -> Box<dyn Microphone> {
    Box::new(WithoutOwnSound::new(Box::new(microphone), Box::new(aloud)))
}

struct WithoutOwnSound {
    microphone: Box<dyn Microphone>,
    player: Player,
    /// Of the last second, and of the moment that comes.
    played: VecDeque<Aloud>,
    tones: Tones,
    echo: Echo,
    /// Nobody knows yet whose it is.
    waiting: Vec<f32>,
    room: Room,
    /// When the person was heard last.
    speaks: Option<Instant>,
    is_open: bool,
}

impl WithoutOwnSound {
    fn new(microphone: Box<dyn Microphone>, player: Player) -> WithoutOwnSound {
        WithoutOwnSound {
            microphone,
            player,
            played: VecDeque::new(),
            tones: Tones::new(SAMPLES_A_SECOND as u32),
            echo: Echo::default(),
            waiting: Vec::new(),
            room: Room::default(),
            speaks: None,
            is_open: true,
        }
    }

    /// What of it the others may hear. The last sample was heard at `until`.
    fn hears(&mut self, samples: &[f32], level: f32, until: Instant) -> Event {
        let plays = self.plays(until);
        self.room.hears(samples, plays);
        let began = self.somebody_speaks(samples, until).filter(|_| plays);
        let is_open = !plays || self.speaks.is_some_and(|last| last + STAYS > until);
        let was_open = std::mem::replace(&mut self.is_open, is_open);
        self.waiting.extend(samples);
        let waiting = self.waiting.len();
        let (gives, quiet) = match (is_open, began) {
            (true, Some(spoken)) if !was_open => (waiting, waiting.saturating_sub(spoken)),
            (true, _) => (waiting, 0),
            (false, _) => {
                let gives = waiting.saturating_sub(WAITS);
                (gives, gives)
            }
        };
        let mut samples: Vec<_> = self.waiting.drain(..gives).collect();
        self.room.quiets(&mut samples[..quiet]);
        Event::Sound {
            samples,
            level: if is_open { level } else { 0.0 },
            until: earlier(until, length(self.waiting.len())),
        }
    }

    /// How many samples ago, with a moment before the first letter.
    fn somebody_speaks(&mut self, samples: &[f32], until: Instant) -> Option<usize> {
        let frames = self.tones.hear(samples.iter().copied());
        let rest = self.tones.rest();
        let mut began = None;
        for (number, heard) in frames.iter().enumerate() {
            let ago = frames.len() - number;
            let since = earlier(until, length(rest + ago * PIECE));
            let played = self.played_at(since + Echo::AHEAD);
            if let Some(before) = self.echo.hear(*heard, played) {
                self.speaks = Some(since);
                let frames = ago - 1 + before + FIRST_LETTERS;
                began = began.or(Some(rest + frames * PIECE));
            }
        }
        began
    }

    /// Whether the player can be heard at this time.
    fn plays(&mut self, until: Instant) -> bool {
        let before = earlier(until, Duration::from_secs(1));
        let after = self.played.back().map_or(before, |last| last.since);
        self.played.extend((self.player)(after));
        while self.played.front().is_some_and(|it| it.since < before) {
            self.played.pop_front();
        }
        let mut latest = self.played.iter().rev();
        let last = latest.find(|it| it.loud.is_audible());
        let plays = last.is_some_and(|last| last.since + FADES > until);
        if !plays {
            self.echo.is_silent();
            self.speaks = None;
        }
        plays
    }

    fn played_at(&self, time: Instant) -> Loud {
        // The times of two frames that follow each other never fit exactly.
        let apart = |it: &Aloud| it.since.max(time) - it.since.min(time);
        let close = self.played.iter().filter(|it| apart(it) < FRAME * 3 / 4);
        close.fold(Loud::default(), |all, it| all.with(it.loud))
    }
}

/// How loud it is while nobody speaks: as loud as the quietest of the last frames.
#[derive(Default)]
struct Room {
    frames: VecDeque<f32>,
    /// Of the frame that is not whole yet.
    sum: f32,
    count: usize,
}

impl Room {
    const LASTS: usize = 150;

    /// While the player can be heard, only what is quieter tells anything about the room.
    fn hears(&mut self, samples: &[f32], plays: bool) {
        for sample in samples.iter().filter(|it| it.is_finite()) {
            self.sum += sample * sample;
            self.count += 1;
            if self.count == PIECE {
                let power = self.sum / PIECE as f32;
                if !plays || self.level().is_none_or(|room| power < room) {
                    self.frames.push_back(power);
                }
                (self.sum, self.count) = (0.0, 0);
            }
        }
        let old = self.frames.len().saturating_sub(Room::LASTS);
        self.frames.drain(..old);
    }

    fn level(&self) -> Option<f32> {
        self.frames.iter().copied().reduce(f32::min)
    }

    /// Plain silence would make the room sound loud after it, like a voice that begins.
    fn quiets(&self, samples: &mut [f32]) {
        let room = self.level().unwrap_or(0.0);
        for piece in samples.chunks_mut(PIECE) {
            let power = piece.iter().map(|it| it * it).sum::<f32>() / piece.len() as f32;
            if power > room {
                let quieter = (room / power).sqrt();
                piece.iter_mut().for_each(|sample| *sample *= quieter);
            }
        }
    }
}

fn earlier(time: Instant, by: Duration) -> Instant {
    time.checked_sub(by).unwrap_or(time)
}

fn length(samples: usize) -> Duration {
    Duration::from_secs_f64(samples as f64 / SAMPLES_A_SECOND as f64)
}

impl Microphone for WithoutOwnSound {
    fn next(&mut self, limit: Duration) -> Option<Event> {
        Some(match self.microphone.next(limit)? {
            Event::Sound {
                samples,
                level,
                until,
            } => self.hears(&samples, level, until),
            other => other,
        })
    }

    fn hears(&self) -> bool {
        self.microphone.hears()
    }

    fn begins_with_name(&self) -> bool {
        self.microphone.begins_with_name()
    }

    fn begins_beside_player(&self) -> bool {
        self.microphone.begins_beside_player()
    }

    /// What still waits was not clearly from the person.
    fn finish(self: Box<Self>) -> Vec<f32> {
        match self.is_open {
            true => self.microphone.finish(),
            false => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::sentence::{Part, Sentences};
    use std::sync::{Arc, Mutex};

    const TAKES: usize = 441; // as a system gives them, in no whole frames

    /// Somebody who speaks, made of numbers: every syllable has another tone.
    fn voice(tones: [f32; 4], seconds: f32, loud: f32) -> Vec<f32> {
        let sample = |at: usize| {
            let time = at as f32 / SAMPLES_A_SECOND as f32;
            let (syllable, within) = ((time / 0.2) as usize, (time / 0.2).fract());
            let tone = tones[syllable % 4] * std::f32::consts::TAU * time;
            let swells = (within * std::f32::consts::PI).sin();
            (tone.sin() + (2.0 * tone).sin() + (5.0 * tone).sin()) * swells * loud
        };
        (0..(seconds * SAMPLES_A_SECOND as f32) as usize)
            .map(sample)
            .collect()
    }

    struct Recorded {
        sound: VecDeque<f32>,
        until: Instant,
    }

    impl Microphone for Recorded {
        fn next(&mut self, _: Duration) -> Option<Event> {
            let count = TAKES.min(self.sound.len());
            self.until += length(count);
            let samples: Vec<_> = self.sound.drain(..count).collect();
            (count > 0).then_some(Event::Sound {
                samples,
                level: 0.5,
                until: self.until,
            })
        }

        fn hears(&self) -> bool {
            true
        }

        fn begins_with_name(&self) -> bool {
            true
        }

        fn begins_beside_player(&self) -> bool {
            true
        }

        fn finish(self: Box<Self>) -> Vec<f32> {
            Vec::new()
        }
    }

    /// Both have an answer if nobody passes the question on, and then the first words of a video would be a command.
    #[test]
    fn what_was_heard_before_is_still_known() {
        let recorded = Recorded {
            sound: VecDeque::new(),
            until: Instant::now(),
        };
        let microphone = without_own_sound(recorded);
        assert!(microphone.begins_with_name());
        assert!(microphone.begins_beside_player());
    }

    /// From when to when somebody is heard, in seconds, if the player says this into a microphone that hears that.
    fn sentences(played: &[f32], heard: Vec<f32>) -> Vec<(f32, f32)> {
        let begin = Instant::now();
        let mut tones = Tones::new(SAMPLES_A_SECOND as u32);
        let played = tones.hear(played.iter().copied());
        let said = Arc::new(Mutex::new(played));
        // It is asked ahead of time, as by a system.
        let player = move |after: Instant| {
            let all = said.lock().unwrap();
            let aloud = all.iter().enumerate().map(|(number, loud)| Aloud {
                since: begin + FRAME * number as u32,
                loud: *loud,
            });
            aloud.filter(|it| it.since > after).collect()
        };
        let count = heard.len();
        let microphone = Box::new(Recorded {
            sound: heard.into(),
            until: begin,
        });
        let mut microphone = WithoutOwnSound::new(microphone, Box::new(player));
        let (mut ears, mut found) = (Sentences::default(), Vec::new());
        let (mut total, mut last) = (0, begin);
        while let Some(event) = microphone.next(Duration::ZERO) {
            let Event::Sound { samples, until, .. } = event else {
                unreachable!("only sound");
            };
            total += samples.len();
            assert!(until >= last);
            last = until;
            let at = |ago: usize| (until - begin - length(ago)).as_secs_f32();
            for part in ears.hear(&samples, Duration::from_millis(600)) {
                match part {
                    Part::Begins { ago, .. } => found.push((at(ago), 0.0)),
                    Part::Ends { ago } => found.last_mut().unwrap().1 = at(ago),
                    Part::GoesOn(_) => {}
                }
            }
        }
        assert!(count - total <= WAITS + TAKES, "nothing gets lost");
        found
    }

    fn room(seconds: f32) -> Vec<f32> {
        let noise = |at: usize| ((at * 7_919) % 1_000) as f32 / 1e6 - 5e-4;
        (0..(seconds * SAMPLES_A_SECOND as f32) as usize)
            .map(noise)
            .collect()
    }

    /// Later, and a quarter as loud.
    fn with(mut heard: Vec<f32>, other: &[f32], from: f32, loud: f32) -> Vec<f32> {
        let from = (from * SAMPLES_A_SECOND as f32) as usize;
        for (sample, other) in heard[from..].iter_mut().zip(other) {
            *sample += other * loud;
        }
        heard
    }

    const VIDEO: [f32; 4] = [310.0, 520.0, 260.0, 870.0];
    const PERSON: [f32; 4] = [400.0, 660.0, 350.0, 580.0];

    #[test]
    fn a_video_that_openctrl_plays_says_nothing_to_it() {
        let played = voice(VIDEO, 6.0, 0.1);
        let heard = with(room(8.0), &played, 0.15, 0.5);
        assert!(!sentences(&[], heard.clone()).is_empty(), "it is loud");
        assert_eq!(sentences(&played, heard), []);
    }

    /// And the sentence begins where it was said, because "here" means that moment.
    #[test]
    fn whoever_speaks_during_a_video_is_heard_from_the_first_letter_on() {
        let played = voice(VIDEO, 4.5, 0.05);
        let heard = with(room(8.0), &played, 0.1, 0.25);
        let heard = with(heard, &voice(PERSON, 0.8, 0.1), 4.0, 1.0);
        let found = sentences(&played, heard);
        let [(from, to)] = found[..] else {
            panic!("{found:?}");
        };
        assert!((3.85..4.1).contains(&from), "{from}");
        assert!((4.6..5.0).contains(&to), "{to}");
    }

    #[test]
    fn without_a_video_everything_comes_as_it_is() {
        let heard = with(room(3.0), &voice(PERSON, 0.8, 0.1), 1.0, 1.0);
        let begin = Instant::now();
        let microphone = Box::new(Recorded {
            sound: heard.clone().into(),
            until: begin,
        });
        let mut microphone = WithoutOwnSound::new(microphone, Box::new(|_| Vec::new()));
        let mut all = Vec::new();
        while let Some(Event::Sound { samples, until, .. }) = microphone.next(Duration::ZERO) {
            all.extend(samples);
            assert!(until - begin >= length(all.len()) - Duration::from_millis(1));
        }
        assert_eq!(all, heard);
    }
}
