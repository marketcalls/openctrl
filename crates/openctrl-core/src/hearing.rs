//! What an app plays, on its way to words: where the sound is cut into pieces, when there is nothing more to hear, and how the
//! texts become one again. Which system plays it and who recognizes it is of no concern here.

use crate::screen::{Running, Signal, Trouble};
use std::time::Duration;

/// Listens to the sound of an app, and never to a microphone.
pub trait Hears {
    /// Blocks until it is over. `goes_on` is asked several times a second, and once it says no, what was heard until then comes
    /// back soon. After a stop nothing has to come back.
    fn listen(
        &self,
        app: &Running,
        most: Duration,
        signal: &Signal,
        goes_on: &mut dyn FnMut() -> bool,
    ) -> Result<Heard, Trouble>;

    /// Who gets the sound. Nothing if it stays on this computer.
    fn service(&self) -> Option<String>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub parts: Vec<Part>,
    pub time: Duration,
    pub end: End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Words(String),
    /// Something was to be heard there, and nobody recognized it.
    Lost(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// It may go on.
    Time,
    /// There was sound, and then none for a while.
    Quiet,
    /// There was none at all.
    Silence,
    /// Somebody wanted it to end.
    Told,
    /// The app uses a microphone itself, so other people may be talking there.
    Call,
}

impl Heard {
    pub fn has_words(&self) -> bool {
        let is_text = |part: &Part| matches!(part, Part::Words(text) if !text.trim().is_empty());
        self.parts.iter().any(is_text)
    }

    /// One piece after the other, each on a line of its own. What was lost is told, or the AI would take two sentences for one.
    pub fn text(&self) -> String {
        let mut lines = Vec::new();
        let mut lost = Duration::ZERO;
        for part in &self.parts {
            match part {
                Part::Lost(time) => lost += *time,
                Part::Words(text) if text.trim().is_empty() => {}
                Part::Words(text) => {
                    lines.extend(gap(std::mem::take(&mut lost)));
                    lines.push(text.trim().to_owned());
                }
            }
        }
        lines.extend(gap(lost));
        lines.join("\n")
    }
}

fn gap(lost: Duration) -> Option<String> {
    let seconds = lost.as_secs_f32().ceil();
    (!lost.is_zero()).then(|| format!("[About {seconds} seconds are missing here.]"))
}

pub const SAMPLES_A_SECOND: usize = 16_000;
/// 20 ms.
const FRAME: usize = SAMPLES_A_SECOND / 50;
const FRAMES_A_SECOND: usize = SAMPLES_A_SECOND / FRAME;

/// A piece has at least this much, so that the recognizer has whole sentences to go by.
const SHORTEST: usize = 15 * FRAMES_A_SECOND;
/// And never more. Every recognizer takes this much.
const LONGEST: usize = 28 * FRAMES_A_SECOND;
/// So long somebody who talks is quiet between two sentences.
const PAUSE: usize = FRAMES_A_SECOND / 2;
/// In a pause it is so much quieter than where the piece is loudest: 26 decibels. There can be music behind the voice.
const QUIETER: f32 = 1.0 / 400.0;
/// Between two words, if there is no pause at all.
const BETWEEN_WORDS: usize = FRAMES_A_SECOND / 5;
/// What stays of the silence around a piece, because the first letters are quiet.
const AROUND: usize = FRAMES_A_SECOND * 3 / 10;

/// Power of a sound that somebody can hear, at 60 decibels below the loudest one. An app that plays nothing is far below it.
const AUDIBLE: f32 = 1e-6;
/// The click of a button is no clip that has begun.
const BEGUN: usize = FRAMES_A_SECOND / 2;
/// The clip is over. A pause for thought is shorter.
const OVER: usize = 8 * FRAMES_A_SECOND;
/// A page needs some seconds until its clip begins.
const NOTHING: usize = 15 * FRAMES_A_SECOND;

/// Goes by the sound alone, so silence has to be in it as well.
pub struct Listening {
    /// In frames, like all of these.
    most: usize,
    heard: usize,
    audible: usize,
    /// Since the last sound.
    quiet: usize,
    /// Less than one frame.
    rest: Vec<f32>,
    piece: Vec<f32>,
    /// The power of every frame in it.
    power: Vec<f32>,
}

impl Listening {
    pub fn new(most: Duration) -> Listening {
        Listening {
            most: (most.as_secs_f64() * FRAMES_A_SECOND as f64) as usize,
            heard: 0,
            audible: 0,
            quiet: 0,
            rest: Vec::new(),
            piece: Vec::new(),
            power: Vec::new(),
        }
    }

    /// The pieces that are complete now. Whatever comes after the end does not count.
    pub fn hear(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        let number = |sample: &f32| if sample.is_finite() { *sample } else { 0.0 };
        self.rest.extend(samples.iter().map(number));
        let mut frames = std::mem::take(&mut self.rest);
        self.rest = frames.split_off(frames.len() / FRAME * FRAME);
        let mut pieces = Vec::new();
        for frame in frames.as_chunks::<FRAME>().0 {
            if self.end().is_some() {
                break;
            }
            pieces.extend(self.take(frame));
        }
        pieces
    }

    fn take(&mut self, frame: &[f32; FRAME]) -> Option<Vec<f32>> {
        let power = frame.iter().map(|sample| sample * sample).sum::<f32>() / FRAME as f32;
        self.heard += 1;
        match power > AUDIBLE {
            true => (self.audible, self.quiet) = (self.audible + 1, 0),
            false => self.quiet += 1,
        }
        self.piece.extend_from_slice(frame);
        self.power.push(power);
        self.forget_silence();
        let at = self.cut()?;
        let rest = self.piece.split_off(at * FRAME);
        self.power.drain(..at);
        Some(std::mem::replace(&mut self.piece, rest))
    }

    /// Nobody has to recognize what is before the first sound.
    fn forget_silence(&mut self) {
        let is_silent = self.power.iter().all(|power| *power <= AUDIBLE);
        let too_many = self.power.len().saturating_sub(AROUND);
        if is_silent && too_many > 0 {
            self.power.drain(..too_many);
            self.piece.drain(..too_many * FRAME);
        }
    }

    /// How many frames of it are a piece, if it is time for one.
    fn cut(&self) -> Option<usize> {
        let length = self.power.len();
        if length < SHORTEST {
            return None;
        }
        let loudest = self.power.iter().copied().fold(0.0, f32::max);
        let quiet = (loudest * QUIETER).max(AUDIBLE);
        let is_pause = self.power[length - PAUSE..].iter().all(|it| *it <= quiet);
        if is_pause {
            return Some(length - PAUSE / 2);
        }
        if length < LONGEST {
            return None;
        }
        let power = |from: usize| -> f32 { self.power[from..from + BETWEEN_WORDS].iter().sum() };
        let places = SHORTEST - BETWEEN_WORDS..=length - BETWEEN_WORDS;
        let quietest = places.min_by(|one, other| power(*one).total_cmp(&power(*other)));
        quietest.map(|from| from + BETWEEN_WORDS / 2)
    }

    pub fn end(&self) -> Option<End> {
        let is_over = self.heard >= self.most;
        match self.has_begun() {
            true if self.quiet >= OVER => Some(End::Quiet),
            true => is_over.then_some(End::Time),
            false => (is_over || self.quiet >= NOTHING).then_some(End::Silence),
        }
    }

    /// Whether something was to be heard until now.
    pub fn has_begun(&self) -> bool {
        self.audible >= BEGUN
    }

    pub fn time(&self) -> Duration {
        Duration::from_secs_f64(self.heard as f64 / FRAMES_A_SECOND as f64)
    }

    /// The last piece, without the silence behind it.
    pub fn finish(&mut self) -> Option<Vec<f32>> {
        let last = self.power.iter().rposition(|power| *power > AUDIBLE)?;
        let length = (last + 1 + AROUND).min(self.power.len());
        self.power.clear();
        let mut piece = std::mem::take(&mut self.piece);
        piece.truncate(length * FRAME);
        Some(piece)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of it, like a voice as loud as this.
    fn voice(seconds: f32, loud: f32) -> Vec<f32> {
        let count = (seconds * SAMPLES_A_SECOND as f32) as usize;
        let wave = |at: usize| (at as f32 * 0.13).sin() * loud;
        (0..count).map(wave).collect()
    }

    fn silence(seconds: f32) -> Vec<f32> {
        voice(seconds, 0.0)
    }

    fn seconds(piece: &[f32]) -> f32 {
        piece.len() as f32 / SAMPLES_A_SECOND as f32
    }

    /// The length of every piece, and why it ended.
    fn cut(parts: &[Vec<f32>], most: u64) -> (Vec<f32>, Option<End>) {
        let mut listening = Listening::new(Duration::from_secs(most));
        let mut pieces = Vec::new();
        for sound in parts.concat().chunks(777) {
            pieces.extend(listening.hear(sound));
        }
        pieces.extend(listening.finish());
        (
            pieces.iter().map(|it| seconds(it)).collect(),
            listening.end(),
        )
    }

    #[track_caller]
    fn are(lengths: &[f32], expected: &[f32]) {
        let near = |(one, other): (&f32, &f32)| (one - other).abs() < 0.05;
        let is_so = lengths.len() == expected.len() && lengths.iter().zip(expected).all(near);
        assert!(is_so, "{lengths:?} instead of {expected:?}");
    }

    #[test]
    fn it_is_cut_in_the_first_pause_after_a_while() {
        let sound = [
            voice(6.0, 0.2),
            silence(1.0),
            voice(11.0, 0.2),
            silence(1.0),
            voice(4.0, 0.2),
        ];
        let (pieces, end) = cut(&sound, 600);
        are(&pieces, &[18.25, 4.3]);
        assert_eq!(end, None);
        // Behind the voice goes some music, 34 decibels below it.
        let quiet = |mut sound: Vec<f32>| {
            sound.iter_mut().for_each(|it| *it += 0.004);
            sound
        };
        let (pieces, _) = cut(&sound.map(quiet), 600);
        are(&pieces, &[18.25, 4.75]);
    }

    #[test]
    fn without_a_pause_it_is_cut_where_it_is_quietest() {
        let sound = [
            voice(5.0, 0.2),
            // Too early, although it is the quietest one.
            voice(0.2, 0.02),
            voice(12.0, 0.2),
            voice(0.2, 0.05),
            voice(3.0, 0.2),
            voice(0.2, 0.03),
            voice(12.0, 0.2),
        ];
        let (pieces, _) = cut(&sound, 600);
        are(&pieces, &[20.5, 12.1]);
        // Nothing but a loud tone. No recognizer may get more than it takes.
        let (pieces, _) = cut(&[voice(100.0, 0.5)], 600);
        assert!(
            pieces.iter().all(|it| *it <= 28.0) && pieces.len() < 8,
            "{pieces:?}"
        );
        assert!((pieces.iter().sum::<f32>() - 100.0).abs() < 0.05);
    }

    #[test]
    fn nobody_has_to_recognize_silence() {
        let sound = [silence(9.0), voice(2.0, 0.1), silence(6.0)];
        let (pieces, end) = cut(&sound, 600);
        are(&pieces, &[2.6]);
        assert_eq!(end, None);
        let (pieces, _) = cut(&[silence(10.0)], 600);
        are(&pieces, &[]);
        // Between two clips
        let sound = [voice(16.0, 0.1), silence(7.0), voice(1.0, 0.1)];
        are(&cut(&sound, 600).0, &[16.25, 1.3]);
        // What is no number is silence, and nothing else is lost by it.
        let mut listening = Listening::new(Duration::from_secs(60));
        listening.hear(&[f32::NAN; FRAME]);
        assert_eq!(listening.finish(), None);
        listening.hear(&voice(1.0, 0.1));
        listening.hear(&[f32::NAN; FRAME]);
        listening.hear(&voice(1.0, 0.1));
        let piece = listening.finish().unwrap();
        assert!(piece.iter().all(|it| it.is_finite()));
        assert!(seconds(&piece) >= 2.0);
    }

    #[test]
    fn a_clip_is_over_when_it_has_been_quiet_for_a_while() {
        let spoken = |quiet: f32| cut(&[voice(3.0, 0.1), silence(quiet)], 600);
        assert_eq!(spoken(7.9).1, None);
        assert_eq!(spoken(8.1).1, Some(End::Quiet));
        // Whatever plays next is another clip.
        let next = [voice(3.0, 0.1), silence(9.0), voice(20.0, 0.1)];
        let (pieces, end) = cut(&next, 600);
        are(&pieces, &[3.3]);
        assert_eq!(end, Some(End::Quiet));
    }

    #[test]
    fn a_clip_that_does_not_begin_is_told_after_longer() {
        assert_eq!(cut(&[silence(14.9)], 600).1, None);
        assert_eq!(cut(&[silence(15.1)], 600).1, Some(End::Silence));
        // The click of the button is no clip, and its page may still load.
        let click = |quiet: f32| cut(&[voice(0.1, 0.1), silence(quiet)], 600).1;
        assert_eq!(click(9.0), None);
        assert_eq!(click(15.1), Some(End::Silence));
        // Also if the time is over before that.
        assert_eq!(cut(&[silence(5.0)], 4).1, Some(End::Silence));
        // It begins late.
        let late = [silence(14.0), voice(5.0, 0.1), silence(5.0)];
        assert_eq!(cut(&late, 600).1, None);
    }

    #[test]
    fn it_ends_when_the_time_is_over() {
        let mut listening = Listening::new(Duration::from_secs(20));
        let mut pieces = listening.hear(&voice(19.9, 0.1));
        assert_eq!(listening.end(), None);
        pieces.extend(listening.hear(&voice(60.0, 0.1)));
        assert_eq!(listening.end(), Some(End::Time));
        assert_eq!(listening.time(), Duration::from_secs(20));
        pieces.extend(listening.finish());
        are(&[seconds(&pieces.concat())], &[20.0]);
        assert_eq!(listening.finish(), None);
    }

    #[test]
    fn it_does_not_matter_in_which_portions_the_sound_comes() {
        let sound = [voice(17.0, 0.1), silence(1.0), voice(30.0, 0.2)].concat();
        let cut = |portion: usize| {
            let mut listening = Listening::new(Duration::from_secs(600));
            let portions = sound.chunks(portion);
            let mut pieces: Vec<_> = portions.flat_map(|it| listening.hear(it)).collect();
            pieces.extend(listening.finish());
            pieces
        };
        let whole = cut(sound.len());
        assert!(whole.len() > 2);
        assert!(cut(1) == whole && cut(480) == whole && cut(4_801) == whole);
        let audible =
            |sound: Vec<f32>| -> Vec<f32> { sound.into_iter().filter(|it| *it != 0.0).collect() };
        assert!(audible(whole.concat()) == audible(sound.clone()));
    }

    #[test]
    fn the_texts_are_joined_in_order_and_a_gap_is_told() {
        let words = |it: &str| Part::Words(it.into());
        let lost = |seconds| Part::Lost(Duration::from_secs(seconds));
        let heard = |parts: &[Part]| Heard {
            parts: parts.to_vec(),
            time: Duration::from_secs(60),
            end: End::Quiet,
        };
        let text = heard(&[words(" Good evening. "), words(""), words("Rates go up.")]);
        assert_eq!(text.text(), "Good evening.\nRates go up.");
        assert!(text.has_words());
        let gaps = heard(&[
            lost(20),
            words("Rates go up."),
            lost(15),
            words(" "),
            lost(9),
        ]);
        assert_eq!(
            gaps.text(),
            "[About 20 seconds are missing here.]\nRates go up.\n[About 24 seconds are missing here.]"
        );
        assert!(!heard(&[lost(20), words(" ")]).has_words());
        assert_eq!(heard(&[]).text(), "");
    }
}
