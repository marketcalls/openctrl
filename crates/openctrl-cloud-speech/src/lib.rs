//! Turns speech into text with a service, for languages that no model here knows. The sound leaves the computer, so this is
//! only for people who chose it. No log gets the sound, the words or the key.

mod connection;
mod messages;

pub use messages::LANGUAGES;
use openctrl_speech::{Heard, Lost};
use std::fmt;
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
pub struct Recording(UnboundedSender<Said>);

impl Recording {
    /// Never waits. Until the connection is there the sound is kept.
    pub fn hear(&self, sound: &[f32]) {
        for piece in sound.chunks(PIECE) {
            let piece = piece
                .iter()
                .map(|one| (one.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16);
            let _ = self.0.send(Said::Sound(piece.collect())); // it has ended, and said why
        }
    }

    pub fn finish(&self) {
        let _ = self.0.send(Said::Finish);
    }
}

impl Service {
    pub fn new(key: String, language: Option<String>) -> Service {
        Service {
            address: ADDRESS.into(),
            key,
            language,
            limits: Limits::default(),
        }
    }

    /// `tell` is called on another thread, and nothing more comes after [`Heard::Final`] or [`Heard::Lost`].
    pub fn listen(&self, mut tell: impl FnMut(Heard) + Send + 'static) -> Recording {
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
        Recording(say)
    }
}

/// Whether the service takes this key, without sending any sound.
pub fn check(service: &Service) -> Result<(), Lost> {
    connection::check(service)
}

#[cfg(test)]
mod tests;
