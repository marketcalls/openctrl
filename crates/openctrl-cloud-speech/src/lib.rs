//! Turns speech into text with a service, for languages that no model here knows. The sound leaves the computer, so this is
//! only for people who chose it. No log gets the sound, the words or the key.

mod connection;
mod live;
mod messages;

pub use live::Before;
use live::Screen;
pub use messages::LANGUAGES;
use openctrl_speech::{Heard, Lost};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// Where the service is.
pub const ADDRESS: &str = "https://api.sarvam.ai/speech-to-text-realtime/ws";

/// The one that the person has an account with.
#[derive(Clone)]
pub struct Service {
    pub address: String,
    pub key: String,
    /// One of [`LANGUAGES`]. Without it the service notices by itself which one it is.
    pub language: Option<String>,
    /// Only for the letters that the person sees while they speak.
    pub before: Before,
    pub limits: Limits,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub connecting: Duration,
    /// After the last sound.
    pub answer: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            connecting: Duration::from_secs(8),
            answer: Duration::from_secs(8),
        }
    }
}

/// Never shows the key, so it cannot get into a log this way.
impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Service({})", self.address)
    }
}

/// What the app says about one recording.
enum Said {
    Sound(Vec<i16>),
    Finish,
}

/// A tenth of a second, as the service advises. It drops messages with more than half a second.
const PIECE: usize = openctrl_speech::SAMPLES_A_SECOND / 10;

/// One recording. Dropping it ends the connection, and nothing more is told.
pub struct Recording {
    counts: UnboundedSender<Said>,
    /// Hears the same, and only shows words.
    letters: Option<UnboundedSender<Said>>,
}

impl Recording {
    /// Never waits. Until the connection is there the sound is kept.
    pub fn hear(&self, sound: &[f32]) {
        for piece in sound.chunks(PIECE) {
            let piece = piece
                .iter()
                .map(|one| (one.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16);
            let piece: Vec<_> = piece.collect();
            if let Some(letters) = &self.letters {
                let _ = letters.send(Said::Sound(piece.clone())); // the words go on without it
            }
            let _ = self.counts.send(Said::Sound(piece)); // it has ended, and said why
        }
    }

    pub fn finish(&self) {
        for one in self.letters.iter().chain([&self.counts]) {
            let _ = one.send(Said::Finish);
        }
    }
}

impl Service {
    pub fn new(key: String, language: Option<String>) -> Service {
        Service {
            address: ADDRESS.into(),
            key,
            language,
            before: Before::default(),
            limits: Limits::default(),
        }
    }

    /// `tell` is called on another thread, and nothing more comes after [`Heard::Final`] or [`Heard::Lost`].
    pub fn listen(&self, tell: impl FnMut(Heard) + Send + 'static) -> Recording {
        let before = self.before.language().filter(|_| self.language.is_none());
        let screen = Arc::new(Mutex::new(Screen::new(tell, before.is_some())));
        let letters = before.map(|language| {
            let screen = screen.clone();
            let service = Service {
                language: Some(language),
                ..self.clone()
            };
            service.connect(move |now| lock(&screen).hear_letters(now))
        });
        Recording {
            counts: self.connect(move |now| lock(&screen).hear(now)),
            letters,
        }
    }

    fn connect(&self, mut tell: impl FnMut(Heard) + Send + 'static) -> UnboundedSender<Said> {
        let (say, said) = unbounded_channel();
        let service = self.clone();
        let work = move || {
            if let Some(end) = connection::run(&service, said, &mut tell) {
                tell(end);
            }
        };
        let thread = thread::Builder::new().name("speech service".into());
        // Without a thread `said` is dropped, and whoever waits hears that nobody is there.
        let _ = thread.spawn(work);
        say
    }
}

fn lock(screen: &Mutex<Screen>) -> std::sync::MutexGuard<'_, Screen> {
    screen.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the service takes this key, without sending any sound.
pub fn check(service: &Service) -> Result<(), Lost> {
    connection::check(service)
}

#[cfg(test)]
mod tests;
