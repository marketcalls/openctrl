//! Words that the person copied and wants openctrl itself to use now, such as a key that they got on a page. Whoever speaks has no other
//! way to hand over a key: nobody can say it, and it would stand in a field for everybody to see.

#[cfg(any(target_os = "macos", target_os = "windows"))]
use super::{slot, system};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use openctrl_core::screen::{Signal, Trouble};
use std::fmt;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::sync::mpsc::{RecvTimeoutError, channel};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::thread;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::time::{Duration, Instant};

/// A Mac can ask the person first whether openctrl may read it. That takes them a moment.
#[cfg(any(target_os = "macos", target_os = "windows"))]
const LONGEST: Duration = Duration::from_secs(30);
/// How often the stop signal is looked at meanwhile.
#[cfg(any(target_os = "macos", target_os = "windows"))]
const LOOK: Duration = Duration::from_millis(20);

pub struct Copied {
    words: String,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    number: system::Number,
}

/// Only the size, as in every log.
impl fmt::Debug for Copied {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Copied({} bytes)", self.words.len())
    }
}

/// Why there are no words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCopied {
    /// It is empty, or something else lies there, such as a picture.
    Nothing,
    /// The system keeps it from openctrl, or the person has not answered whether it may be read, or the app that it comes from hangs.
    Closed,
    Stopped,
}

/// Blocks for as long as the system asks the person. Nobody may call this without being told to use what was copied.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn copied_words(signal: &Signal) -> Result<Copied, NotCopied> {
    // What openctrl lent to an app may still lie there. They mean what they copied themselves.
    slot().makes_room();
    let (send, words) = channel();
    let reads = move || {
        let _ = send.send(system::words_there());
    };
    let begin = Instant::now();
    thread::Builder::new()
        .spawn(reads)
        .map_err(|_| NotCopied::Closed)?;
    loop {
        if signal.check() == Err(Trouble::Stopped) {
            return Err(NotCopied::Stopped);
        }
        match words.recv_timeout(LOOK) {
            Ok(Ok((words, number))) => return Ok(Copied { words, number }),
            Ok(Err(why)) => return Err(why),
            Err(RecvTimeoutError::Timeout) if begin.elapsed() < LONGEST => {}
            Err(_) => return Err(NotCopied::Closed),
        }
    }
}

impl Copied {
    pub fn words(&self) -> &str {
        &self.words
    }

    /// Off the clipboard. `false` if the system did not do it. If something else was copied since then, these words are gone already, and
    /// that one stays. A program that keeps a history of the clipboard can still have them.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn take_away(self) -> bool {
        system::take_away(self.number)
    }
}
