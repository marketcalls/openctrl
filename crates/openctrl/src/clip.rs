//! Listens to what an app plays and has it recognized, one piece after the other, while the recording goes on. Nothing of it is
//! kept, and no log gets it.

use crate::models::{Models, language};
use crate::services::{Keys, Store};
use crate::speech_service;
use crate::voice::Recognizer;
use openctrl_cloud_speech::{Before, Service};
use openctrl_core::hearing::{End, Heard, Hears, Listening, Part, SAMPLES_A_SECOND};
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_core::settings::{self, Settings, SpeechBy};
use openctrl_desktop::playing;
use openctrl_speech::{Heard as Said, Lost, Speech};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// So often it asks whether to go on.
const STEP: Duration = Duration::from_millis(100);
/// So often it looks whether the app uses a microphone by now. What came since the last look is not recognized before that.
const LOOK_AGAIN: Duration = Duration::from_secs(1);
/// The sound may be so late without anything missing in it.
const LATE: Duration = Duration::from_millis(500);

/// The apps of this computer. Tests bring their own, with a clock of their own.
pub trait Player {
    type Playing: Playing;
    /// Can take some seconds.
    fn open(&self, app: &Running) -> Result<Self::Playing, Trouble>;
    fn is_in_a_call(&self, app: &Running) -> bool;
}

/// The sound of one app, until it is dropped.
pub trait Playing {
    /// What came within this time. Nothing if nothing plays.
    fn next(&self, time: Duration) -> Result<Vec<f32>, Trouble>;
    /// Since it began.
    fn time(&self) -> Duration;
}

pub type Tell = Box<dyn FnMut(Said) + Send>;
/// Begins with the next piece, and never waits. Whatever it needs for that is freed with it.
pub type Words = Box<dyn Fn(Tell) -> Box<dyn Recognizer>>;

#[derive(Clone, Copy)]
pub struct Limits {
    /// For one piece. The recognizers have limits of their own, so this is only for the day when one says nothing at all.
    pub piece: Duration,
    /// For everything that is not recognized yet when the clip is over, on a slow computer.
    pub rest: Duration,
    /// The same when the person wants something else.
    pub hurry: Duration,
}

const LIMITS: Limits = Limits {
    piece: Duration::from_secs(90),
    rest: Duration::from_secs(120),
    hurry: Duration::from_secs(4),
};

pub struct Clips<P> {
    pub player: P,
    /// Who recognizes it, or why nobody can.
    pub words: Box<dyn Fn() -> Result<Words, Trouble>>,
    pub service: Option<String>,
    pub limits: Limits,
}

impl<P: Player> Hears for Clips<P> {
    fn listen(
        &self,
        app: &Running,
        most: Duration,
        signal: &Signal,
        goes_on: &mut dyn FnMut() -> bool,
    ) -> Result<Heard, Trouble> {
        if self.player.is_in_a_call(app) {
            return Ok(Heard {
                parts: vec![],
                time: Duration::ZERO,
                end: End::Call,
            });
        }
        let mut queue = Queue::new((self.words)()?, self.limits.piece);
        let playing = self.player.open(app)?;
        let mut listening = Listening::new(most);
        let mut unchecked = Vec::new();
        let (mut length, mut looked) = (0, Duration::ZERO);
        let end = loop {
            let (sound, broken) = match playing.next(STEP) {
                Ok(sound) => (sound, None),
                Err(trouble) => (vec![], Some(trouble)),
            };
            unchecked.extend(sound);
            unless_stopped(signal)?;
            let is_told = !goes_on();
            let now = playing.time();
            if is_told || broken.is_some() || now.saturating_sub(looked) >= LOOK_AGAIN {
                looked = now;
                if self.player.is_in_a_call(app) {
                    break End::Call;
                }
                let mut sound = std::mem::take(&mut unchecked);
                fill(&mut sound, length, now);
                length += sound.len();
                queue.waiting.extend(listening.hear(&sound));
            }
            match broken {
                Some(trouble) if !listening.has_begun() => return Err(trouble),
                Some(_) => break End::Quiet,
                None => {}
            }
            if let Some(end) = listening.end() {
                break end;
            }
            if is_told {
                break End::Told;
            }
            queue.go_on(Duration::ZERO);
            if let Some(why) = queue.hopeless {
                if queue.has_words() {
                    break End::Time; // the next time it says why
                }
                return Err(Trouble::Failed(why_hopeless(why).into()));
            }
        };
        drop(playing);
        queue.waiting.extend(listening.finish());
        let end = self.finish(&mut queue, end, signal, goes_on)?;
        if let Some(why) = queue.hopeless.filter(|_| !queue.has_words()) {
            return Err(Trouble::Failed(why_hopeless(why).into()));
        }
        Ok(Heard {
            parts: queue.parts,
            time: listening.time(),
            end,
        })
    }

    fn service(&self) -> Option<String> {
        self.service.clone()
    }
}

impl<P> Clips<P> {
    /// Waits for the words of what was heard, and says again why it ended.
    fn finish(
        &self,
        queue: &mut Queue,
        mut end: End,
        signal: &Signal,
        goes_on: &mut dyn FnMut() -> bool,
    ) -> Result<End, Trouble> {
        let mut since = Instant::now();
        while !queue.is_done() {
            unless_stopped(signal)?;
            if end != End::Told && !goes_on() {
                (end, since) = (End::Told, Instant::now());
            }
            let limit = match end {
                End::Told => self.limits.hurry,
                _ => self.limits.rest,
            };
            if since.elapsed() >= limit || queue.hopeless.is_some() {
                queue.give_up();
                break;
            }
            queue.go_on(STEP);
        }
        Ok(end)
    }
}

/// A pause ends nothing here, because the clip goes on.
fn unless_stopped(signal: &Signal) -> Result<(), Trouble> {
    match signal.check() {
        Err(Trouble::Stopped) => Err(Trouble::Stopped),
        _ => Ok(()),
    }
}

/// Not every system sends silence. `length` came before this sound, and by `now` there should be more.
fn fill(sound: &mut Vec<f32>, length: usize, now: Duration) {
    let expected = now.saturating_sub(LATE).as_secs_f64() * SAMPLES_A_SECOND as f64;
    let missing = (expected as usize).saturating_sub(length + sound.len());
    sound.resize(sound.len() + missing, 0.0);
}

/// The pieces and what became of them.
struct Queue {
    words: Words,
    limit: Duration,
    waiting: VecDeque<Vec<f32>>,
    now: Option<Going>,
    parts: Vec<Part>,
    /// The next piece would be lost for the same reason.
    hopeless: Option<Lost>,
}

struct Going {
    said: Receiver<Said>,
    /// Dropping it would end it.
    _recording: Box<dyn Recognizer>,
    length: Duration,
    since: Instant,
    translated_from: Option<String>,
}

fn length(piece: &[f32]) -> Duration {
    Duration::from_secs_f64(piece.len() as f64 / SAMPLES_A_SECOND as f64)
}

impl Queue {
    fn new(words: Words, limit: Duration) -> Queue {
        Queue {
            words,
            limit,
            waiting: VecDeque::new(),
            now: None,
            parts: Vec::new(),
            hopeless: None,
        }
    }

    fn is_done(&self) -> bool {
        self.now.is_none() && self.waiting.is_empty()
    }

    fn has_words(&self) -> bool {
        self.parts.iter().any(|it| matches!(it, Part::Words(_)))
    }

    /// Takes what was recognized and begins with the next piece. Waits so long for news.
    fn go_on(&mut self, patience: Duration) {
        while let Some(going) = self.going() {
            match going.said.recv_timeout(patience) {
                Ok(Said::Final(text)) => {
                    let text = match going.translated_from.take() {
                        Some(language) => format!("[Translated from {language}:] {text}"),
                        None => text,
                    };
                    self.now = None;
                    // Nobody spoke, as in music.
                    if !text.trim().is_empty() {
                        self.parts.push(Part::Words(text));
                    }
                }
                Ok(Said::Translated(language)) => going.translated_from = Some(language),
                Ok(Said::Lost(why)) => self.lost(why),
                Ok(Said::Ready | Said::Pause { .. } | Said::SoFar(_) | Said::English(_)) => {}
                Err(RecvTimeoutError::Timeout) if going.since.elapsed() < self.limit => return,
                Err(_) => self.lost(Lost::NoAnswer),
            }
        }
    }

    /// The piece that is being recognized.
    fn going(&mut self) -> Option<&mut Going> {
        if self.now.is_none() && self.hopeless.is_none() {
            let piece = self.waiting.pop_front()?;
            let (tell, said) = channel();
            let recording = (self.words)(Box::new(move |it| {
                let _ = tell.send(it); // nobody waits for it after a stop
            }));
            recording.hear(&piece);
            recording.finish();
            self.now = Some(Going {
                said,
                _recording: recording,
                length: length(&piece),
                since: Instant::now(),
                translated_from: None,
            });
        }
        self.now.as_mut()
    }

    fn lost(&mut self, why: Lost) {
        let lost = self.now.take().map(|it| Part::Lost(it.length));
        self.parts.extend(lost);
        self.hopeless = match why {
            Lost::CannotLoad
            | Lost::KeyRefused
            | Lost::NoCredit
            | Lost::NoKey
            | Lost::KeyLocked => Some(why),
            Lost::Crashed | Lost::NoAnswer | Lost::TooMany | Lost::Broken | Lost::Offline => None,
        };
    }

    fn give_up(&mut self) {
        let now = self.now.take().map(|it| it.length);
        let waiting = self.waiting.drain(..).map(|piece| length(&piece));
        self.parts
            .extend(now.into_iter().chain(waiting).map(Part::Lost));
    }
}

fn why_hopeless(why: Lost) -> &'static str {
    match why {
        Lost::KeyRefused | Lost::NoKey | Lost::KeyLocked => {
            "The speech service does not take the person's key."
        }
        Lost::NoCredit => "The person's credit at the speech service is used up.",
        _ => "What understands speech on this computer cannot be loaded.",
    }
}

/// The apps on this computer, for whoever recognizes the person's voice now as well. Nothing if openctrl could not listen here.
/// That is asked for every task, so nothing is loaded yet.
pub fn here(settings: &Settings, models: &Models) -> Option<Box<dyn Hears>> {
    let speech = settings.speech.clone();
    let is_service = speech.by == SpeechBy::Sarvam;
    let understands = match is_service {
        true => speech_service::is_ready(&speech, &Store),
        false => language(&speech).is_some_and(|it| models.ready_for(it).is_some()),
    };
    if !understands || !playing::is_possible() {
        return None;
    }
    let models = models.clone();
    let words = move || match is_service {
        true => by_service(&speech, &Store),
        false => {
            let language = language(&speech);
            let model = language.and_then(|it| models.ready_for(it));
            // The person's own voice has another one, so both are understood at the same time. It ends with this clip.
            let own = Speech::new().ok();
            let all = language.zip(model).zip(own);
            let ((language, model), own) = all.ok_or_else(|| failed(Lost::CannotLoad))?;
            Ok(Box::new(move |tell: Tell| {
                Box::new(own.listen(&model, language, &[], tell)) as Box<dyn Recognizer>
            }) as Words)
        }
    };
    Some(Box::new(Clips {
        player: Apps,
        words: Box::new(words),
        service: is_service.then(|| speech_service::NAME.into()),
        limits: LIMITS,
    }))
}

fn failed(why: Lost) -> Trouble {
    Trouble::Failed(why_hopeless(why).into())
}

fn by_service(speech: &settings::Speech, keys: &dyn Keys) -> Result<Words, Trouble> {
    let chosen = speech_service::chosen(speech, keys).map_err(Trouble::Failed)?;
    let service = for_a_clip(chosen.ok_or_else(|| failed(Lost::KeyRefused))?);
    Ok(Box::new(move |tell| {
        // Each piece finds out its language by itself and goes out only once.
        let service = Service {
            before: Before::default(),
            ..service.clone()
        };
        Box::new(service.listen(tell))
    }))
}

/// A clip can be in another language than the one that the person speaks, and its own words are wanted. A piece arrives there all
/// at once and not while somebody speaks, so the answer may take longer.
fn for_a_clip(service: Service) -> Service {
    Service {
        language: None,
        translates: false,
        limits: openctrl_cloud_speech::Limits {
            answer: Duration::from_secs(20),
            ..service.limits
        },
        ..service
    }
}

struct Apps;

struct Open {
    playing: playing::Playing,
    since: Instant,
}

impl Player for Apps {
    type Playing = Open;

    fn open(&self, app: &Running) -> Result<Open, Trouble> {
        let playing = playing::Playing::of(app)?;
        let since = Instant::now();
        Ok(Open { playing, since })
    }

    fn is_in_a_call(&self, app: &Running) -> bool {
        playing::is_in_a_call(app)
    }
}

impl Playing for Open {
    fn next(&self, time: Duration) -> Result<Vec<f32>, Trouble> {
        self.playing.next(time)
    }

    fn time(&self) -> Duration {
        self.since.elapsed()
    }
}

/// For the time while the person still speaks. The AI may plan to listen then, and nothing is recorded.
pub struct NotYet;

impl Hears for NotYet {
    fn listen(
        &self,
        _: &Running,
        _: Duration,
        _: &Signal,
        _: &mut dyn FnMut() -> bool,
    ) -> Result<Heard, Trouble> {
        Err(Trouble::Stopped)
    }

    fn service(&self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests;
