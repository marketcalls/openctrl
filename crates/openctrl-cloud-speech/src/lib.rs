//! Turns speech into text with a service, for languages that no model here knows. The sound leaves the computer, so this is
//! only for people who chose it. No log gets the sound, the words or the key.

mod connection;
mod live;
mod messages;

pub use live::Before;
use live::{Both, ENGLISH, Now, Own};
pub use messages::LANGUAGES;
use openctrl_speech::{Heard, Lost};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use tokio::sync::Semaphore;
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
    pub before: Before,
    /// Also says what the words mean in English, for commands. A text that is typed for the person does not need that.
    pub translates: bool,
    pub limits: Limits,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub connecting: Duration,
    /// After the last sound.
    pub answer: Duration,
    /// For the second connection, after the first one has told everything. The sentence is not lost without it.
    pub own: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            connecting: Duration::from_secs(8),
            answer: Duration::from_secs(8),
            own: Duration::from_millis(1500),
        }
    }
}

/// How one connection listens.
struct Way {
    /// Without it the service notices by itself which one it is.
    language: Option<String>,
    /// Its last text is in English, whatever was spoken.
    translates: bool,
    /// Only for the second connection.
    enough: Option<Enough>,
}

/// Gets one permit when the recording is finished, and one when the first connection has told everything. Only after both, nobody
/// waits long for the second one any more. Giving it up earlier would make nothing faster.
type Enough = Arc<Semaphore>;
const BOTH: u32 = 2;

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
    first: UnboundedSender<Said>,
    /// Hears the same, for the person's own words.
    own: Option<UnboundedSender<Said>>,
    enough: Enough,
}

impl Recording {
    /// Never waits. Until the connection is there the sound is kept.
    pub fn hear(&self, sound: &[f32]) {
        for piece in sound.chunks(PIECE) {
            let piece = piece
                .iter()
                .map(|one| (one.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16);
            let piece: Vec<_> = piece.collect();
            if let Some(own) = &self.own {
                let _ = own.send(Said::Sound(piece.clone())); // the other one goes on without it
            }
            let _ = self.first.send(Said::Sound(piece)); // it has ended, and said why
        }
    }

    pub fn finish(&self) {
        for one in self.own.iter().chain([&self.first]) {
            let _ = one.send(Said::Finish);
        }
        self.enough.add_permits(1);
    }
}

impl Service {
    pub fn new(key: String, language: Option<String>) -> Service {
        Service {
            address: ADDRESS.into(),
            key,
            language,
            before: Before::default(),
            translates: false,
            limits: Limits::default(),
        }
    }

    /// `tell` is called on another thread, and nothing more comes after [`Heard::Final`] or [`Heard::Lost`].
    pub fn listen(&self, tell: impl FnMut(Heard) + Send + 'static) -> Recording {
        let chosen = self.language.clone();
        let chosen = chosen.filter(|language| messages::knows(language));
        let before = chosen.is_none().then(|| self.before.clone());
        let language = match &before {
            Some(before) => before.language(),
            None => chosen.clone(),
        };
        let twice = match &before {
            Some(before) if self.translates => !before.only_english(),
            Some(_) => language.is_some(),
            None => self.translates && language.as_deref() != Some(ENGLISH),
        };
        let own = twice.then_some(Own {
            language,
            translated: self.translates,
        });
        let first = Way {
            language: chosen,
            translates: twice && self.translates,
            enough: None,
        };
        let enough = Arc::new(Semaphore::new(0));
        let second = own.as_ref().map(|own| Way {
            language: own.language.clone(),
            translates: false,
            enough: Some(enough.clone()),
        });
        let both = Arc::new(Mutex::new(Both::new(tell, before, own)));
        let own = second.map(|way| {
            let both = both.clone();
            self.connect(way, move |now| lock(&both).own_says(now))
        });
        let has_told = enough.clone();
        let first = self.connect(first, move |now| {
            if matches!(now, Now::Over(_)) {
                has_told.add_permits(1);
            }
            lock(&both).first_says(now);
        });
        Recording { first, own, enough }
    }

    fn connect(
        &self,
        way: Way,
        mut tell: impl FnMut(Now) + Send + 'static,
    ) -> UnboundedSender<Said> {
        let (say, said) = unbounded_channel();
        let service = self.clone();
        let work = move || {
            if let Some(end) = connection::run(&service, &way, said, &mut tell) {
                tell(end);
            }
        };
        let thread = thread::Builder::new().name("speech service".into());
        // Without a thread `said` is dropped, and whoever waits hears that nobody is there.
        let _ = thread.spawn(work);
        say
    }
}

fn lock(both: &Mutex<Both>) -> std::sync::MutexGuard<'_, Both> {
    both.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the service takes this key, without sending any sound.
pub fn check(service: &Service) -> Result<(), Lost> {
    connection::check(service)
}

#[cfg(test)]
mod tests;
