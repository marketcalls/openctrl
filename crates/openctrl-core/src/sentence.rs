//! Where a sentence begins and ends when a person talks without holding a key. It knows only how loud it is, so in silence next
//! to nothing is computed, and no word is recognized.

use std::collections::VecDeque;
use std::time::Duration;

/// One channel, as the speech model wants it.
const SAMPLES_A_SECOND: usize = 16_000;
/// 20 ms.
const FRAME: usize = SAMPLES_A_SECOND / 50;
const FRAMES_A_SECOND: usize = SAMPLES_A_SECOND / FRAME;

/// How much louder than the room a voice is, in decibels.
const ABOVE_THE_ROOM: f32 = 10.0;
/// Where a voice begins at least, and at most. A room that is louder than that is taken for a voice, and then the model decides.
const LOWEST: f32 = -50.0;
const HIGHEST: f32 = -30.0;
/// The room is as loud as the quietest moment within this time. Even someone who talks without a break is quiet between words.
const ROOM: usize = 3 * FRAMES_A_SECOND;
/// Of the last few frames, so that a click of a key begins nothing and a gap between two words ends nothing.
const LATEST: usize = 6;
const TO_BEGIN: usize = 4;
const TO_GO_ON: usize = 3;
/// The model gets this much from before the voice, because the first letters are quiet.
const BEFORE: usize = SAMPLES_A_SECOND * 4 / 10;

/// `ago` counts the samples back from the last one that [`Sentences::hear`] has got, so whoever knows when that one was heard knows
/// exactly when somebody spoke.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// With the sound from just before. The voice began so long ago.
    Begins {
        sound: Vec<f32>,
        ago: usize,
    },
    GoesOn(Vec<f32>),
    /// Nothing was said for the pause. The voice was heard last so long ago.
    Ends {
        ago: usize,
    },
}

/// Cuts the sound of a microphone into sentences.
#[derive(Default)]
pub struct Sentences {
    /// Less than one frame.
    rest: Vec<f32>,
    before: VecDeque<f32>,
    /// How loud the last frames were.
    room: VecDeque<f32>,
    /// Whether they were louder than the room, one bit for each.
    latest: u8,
    speaks: bool,
    /// Frames since the voice was heard last.
    quiet: usize,
    /// Frames since the last one that was loud, without any patience for gaps.
    since_loud: usize,
}

impl Sentences {
    /// `pause` is how long it has to be quiet for the end of a sentence. It may change from call to call.
    pub fn hear(&mut self, samples: &[f32], pause: Duration) -> Vec<Part> {
        let number = |sample: &f32| if sample.is_finite() { *sample } else { 0.0 };
        self.rest.extend(samples.iter().map(number));
        let mut frames = std::mem::take(&mut self.rest);
        self.rest = frames.split_off(frames.len() / FRAME * FRAME);
        let pause = (pause.as_secs_f32() * FRAMES_A_SECOND as f32) as usize;
        let (mut parts, mut goes_on) = (Vec::new(), Vec::new());
        let all = frames.as_chunks::<FRAME>().0;
        for (number, frame) in all.iter().enumerate() {
            let loud = self.loud_ones(frame);
            // From the end of this frame to the last sample.
            let later = (all.len() - 1 - number) * FRAME + self.rest.len();
            if !self.speaks {
                self.before.extend(frame);
                let too_many = self.before.len().saturating_sub(BEFORE + TO_BEGIN * FRAME);
                self.before.drain(..too_many);
                if loud >= TO_BEGIN {
                    (self.speaks, self.quiet) = (true, 0);
                    parts.push(Part::Begins {
                        sound: self.before.drain(..).collect(),
                        ago: later + (self.latest.ilog2() as usize + 1) * FRAME,
                    });
                }
                continue;
            }
            goes_on.extend_from_slice(frame);
            self.quiet = if loud >= TO_GO_ON { 0 } else { self.quiet + 1 };
            if self.quiet >= pause {
                parts.push(Part::GoesOn(std::mem::take(&mut goes_on)));
                parts.push(Part::Ends {
                    ago: later + self.since_loud * FRAME,
                });
                self.speaks = false;
            }
        }
        if !goes_on.is_empty() {
            parts.push(Part::GoesOn(goes_on));
        }
        parts
    }

    /// How many of the last few frames, with this one, are louder than the room.
    fn loud_ones(&mut self, frame: &[f32]) -> usize {
        let power = frame.iter().map(|sample| sample * sample).sum::<f32>() / FRAME as f32;
        let loud = 10.0 * power.max(1e-12).log10();
        if self.room.len() == ROOM {
            self.room.pop_front();
        }
        self.room.push_back(loud);
        let room = self.room.iter().copied().fold(f32::INFINITY, f32::min);
        let is_loud = loud > (room + ABOVE_THE_ROOM).clamp(LOWEST, HIGHEST);
        self.since_loud = if is_loud { 0 } else { self.since_loud + 1 };
        self.latest = (self.latest << 1 | u8::from(is_loud)) & ((1 << LATEST) - 1);
        self.latest.count_ones() as usize
    }

    /// Whether a sentence is under way.
    pub fn speaks(&self) -> bool {
        self.speaks
    }

    /// How long nobody has said anything, in the middle of a sentence.
    pub fn quiet_for(&self) -> Duration {
        let frames = if self.speaks { self.quiet } else { 0 };
        Duration::from_secs_f32(frames as f32 / FRAMES_A_SECOND as f32)
    }

    /// The person let go of the key, or nobody wants to hear the rest.
    pub fn end(&mut self) {
        self.speaks = false;
        self.latest = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const PAUSE: Duration = Duration::from_millis(800);

    /// A room and a voice made of numbers. The same every time.
    struct Sound {
        samples: Vec<f32>,
        dice: u32,
        /// From when to when somebody spoke, as the parts say it, in seconds.
        exact: RefCell<Vec<(f32, f32)>>,
    }

    impl Sound {
        fn new() -> Sound {
            Sound {
                samples: Vec::new(),
                dice: 7,
                exact: RefCell::default(),
            }
        }

        /// Noise that is as loud as this, in decibels.
        fn noise(mut self, seconds: f32, decibels: f32) -> Sound {
            let loud = 10_f32.powf(decibels / 20.0) * 3_f32.sqrt();
            for _ in 0..(seconds * SAMPLES_A_SECOND as f32) as usize {
                self.dice = self
                    .dice
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                let number = (self.dice >> 8) as f32 / (1 << 23) as f32 - 1.0;
                self.samples.push(number * loud);
            }
            self
        }

        /// Words of a quarter of a second, with short gaps in a room of this loudness.
        fn words(mut self, count: usize, decibels: f32, room: f32) -> Sound {
            for _ in 0..count {
                self = self.noise(0.25, decibels).noise(0.1, room);
            }
            self
        }

        /// As it comes from a microphone. Where sentences begin and end, in seconds.
        fn cut(&self, pause: Duration) -> Vec<(f32, f32)> {
            let mut sentences = Sentences::default();
            let (mut found, mut begin) = (Vec::new(), None);
            for (number, samples) in self.samples.chunks(441).enumerate() {
                let now = ((number + 1) * 441) as f32 / SAMPLES_A_SECOND as f32;
                let moment = |ago| now - ago as f32 / SAMPLES_A_SECOND as f32;
                for part in sentences.hear(samples, pause) {
                    match part {
                        Part::Begins { sound, ago } => {
                            assert!(sound.len() <= BEFORE + FRAME * LATEST);
                            begin = Some(now);
                            self.exact.borrow_mut().push((moment(ago), 0.0));
                        }
                        Part::GoesOn(sound) => assert!(begin.is_some() && !sound.is_empty()),
                        Part::Ends { ago } => {
                            found.push((begin.take().expect("a beginning"), now));
                            if let Some(last) = self.exact.borrow_mut().last_mut() {
                                last.1 = moment(ago);
                            }
                        }
                    }
                }
                assert_eq!(sentences.speaks(), begin.is_some());
            }
            if let Some(begin) = begin {
                found.push((begin, f32::INFINITY));
            }
            found
        }
    }

    fn about(found: f32, expected: f32) -> bool {
        (found - expected).abs() < 0.2
    }

    #[test]
    fn a_sentence_ends_after_the_pause_and_the_next_one_begins() {
        let sound = Sound::new().noise(1.0, -60.0).words(6, -30.0, -60.0); // until 3.1
        let sound = sound
            .noise(1.5, -60.0)
            .words(3, -25.0, -60.0)
            .noise(2.0, -60.0);
        let found = sound.cut(PAUSE);
        let [first, second] = found[..] else {
            panic!("{found:?}");
        };
        assert!(
            about(first.0, 1.0) && about(first.1, 3.1 + 0.7),
            "{first:?}"
        );
        assert!(
            about(second.0, 4.6) && about(second.1, 5.65 + 0.7),
            "{second:?}"
        );
    }

    /// Whatever was said to openctrl is cut out of a recording by these times, so the words before and after it have to stay.
    #[test]
    fn it_says_exactly_from_when_to_when_somebody_spoke() {
        let sound = Sound::new().noise(1.0, -60.0).words(6, -30.0, -60.0); // the last word ends at 3.0
        let sound = sound
            .noise(1.4, -60.0)
            .words(3, -25.0, -60.0)
            .noise(2.0, -60.0);
        sound.cut(PAUSE);
        let exact = sound.exact.take();
        let close = |found: f32, expected: f32| (found - expected).abs() < 0.03;
        let [first, second] = exact[..] else {
            panic!("{exact:?}");
        };
        assert!(close(first.0, 1.0) && close(first.1, 3.0), "{first:?}");
        assert!(close(second.0, 4.5) && close(second.1, 5.45), "{second:?}");
        // The same if all of it comes at once, after somebody has waited for an answer.
        let parts = Sentences::default().hear(&sound.samples, PAUSE);
        let length = sound.samples.len();
        let at = |ago: usize| (length - ago) as f32 / SAMPLES_A_SECOND as f32;
        let times: Vec<_> = parts
            .iter()
            .filter_map(|part| match part {
                Part::Begins { ago, .. } | Part::Ends { ago } => Some(at(*ago)),
                Part::GoesOn(_) => None,
            })
            .collect();
        let expected = [1.0, 3.0, 4.5, 5.45];
        let fits = |(found, expected): (&f32, f32)| close(*found, expected);
        assert!(
            times.len() == 4 && times.iter().zip(expected).all(fits),
            "{times:?}"
        );
    }

    #[test]
    fn whoever_talks_at_once_or_quietly_is_heard() {
        for (voice, room) in [(-20.0, -70.0), (-38.0, -62.0), (-25.0, -42.0)] {
            let sound = Sound::new().words(4, voice, room).noise(1.5, room);
            let found = sound.cut(PAUSE);
            assert!(found.len() == 1, "{voice}: {found:?}");
            // Not later than the sound that is kept from before.
            let kept = BEFORE as f32 / SAMPLES_A_SECOND as f32;
            assert!(found[0].0 < kept + 0.1, "{voice}: {found:?}");
        }
    }

    #[test]
    fn a_gap_within_a_sentence_does_not_end_it_if_the_pause_is_longer() {
        let sound = Sound::new().words(3, -30.0, -60.0).noise(1.0, -60.0);
        let sound = sound.words(3, -30.0, -60.0).noise(3.0, -60.0);
        assert_eq!(sound.cut(PAUSE).len(), 2);
        assert_eq!(sound.cut(Duration::from_secs(2)).len(), 1);
    }

    #[test]
    fn silence_a_fan_and_keys_are_no_voice() {
        assert_eq!(Sound::new().noise(20.0, -120.0).cut(PAUSE), []);
        assert_eq!(Sound::new().noise(20.0, -45.0).cut(PAUSE), []);
        let mut typing = Sound::new().noise(1.0, -60.0);
        for _ in 0..40 {
            typing = typing.noise(0.02, -20.0).noise(0.11, -60.0);
        }
        assert_eq!(typing.cut(PAUSE), []);
        assert_eq!(Sound::new().cut(PAUSE), []);
    }

    /// It would be taken for one endless sentence.
    #[test]
    fn a_fan_that_goes_on_becomes_a_part_of_the_room() {
        let sound = Sound::new().noise(2.0, -65.0).noise(10.0, -38.0);
        let found = sound.words(4, -20.0, -38.0).noise(2.0, -38.0).cut(PAUSE);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].1 < 7.0, "{found:?}");
        assert!(about(found[1].0, 12.0), "{found:?}");
    }

    #[test]
    fn someone_who_talks_for_long_is_not_cut_off() {
        let sound = Sound::new().words(90, -28.0, -50.0).noise(2.0, -50.0); // half a minute
        assert_eq!(sound.cut(PAUSE).len(), 1);
    }

    #[test]
    fn no_sound_of_a_sentence_is_lost_or_given_twice() {
        let sound = Sound::new().noise(1.0, -70.0).words(5, -25.0, -70.0);
        let mut sentences = Sentences::default();
        let mut given = Vec::new();
        for samples in sound.samples.chunks(700) {
            for part in sentences.hear(samples, PAUSE) {
                if let Part::Begins { sound, .. } | Part::GoesOn(sound) = part {
                    given.extend(sound);
                }
            }
        }
        let whole = &sound.samples[..sound.samples.len() / FRAME * FRAME];
        assert!(whole.ends_with(&given));
        // From well before the first word.
        assert!(given.len() > 5 * SAMPLES_A_SECOND * 35 / 100 + SAMPLES_A_SECOND / 4);
    }

    #[test]
    fn after_the_key_goes_up_the_next_words_are_a_new_sentence() {
        let sound = Sound::new().words(2, -25.0, -60.0);
        let mut sentences = Sentences::default();
        let begins =
            |parts: Vec<Part>| parts.iter().any(|part| matches!(part, Part::Begins { .. }));
        assert!(begins(sentences.hear(&sound.samples, PAUSE)));
        sentences.end();
        assert!(!sentences.speaks());
        assert!(begins(sentences.hear(&sound.samples, PAUSE)));
    }

    #[test]
    fn broken_numbers_begin_nothing() {
        let mut sentences = Sentences::default();
        for number in [f32::NAN, f32::INFINITY] {
            assert_eq!(sentences.hear(&[number; 3 * FRAME], PAUSE), []);
        }
        let sound = Sound::new().words(2, -25.0, -60.0);
        assert!(!sentences.hear(&sound.samples, PAUSE).is_empty());
    }
}
