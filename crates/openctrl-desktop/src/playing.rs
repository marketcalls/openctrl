//! The sound that one app plays, and never what a microphone hears. It lives only in memory, and nothing prints it.

mod family;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

#[cfg(target_os = "macos")]
use mac as system;
/// Videos ask for the same lists.
#[cfg(target_os = "macos")]
pub(crate) use mac::{content, with_all_parts};
#[cfg(target_os = "windows")]
use windows as system;

use crate::{apps, microphone};
use openctrl_core::screen::{Running, Trouble};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Sound comes until this is dropped.
pub struct Playing {
    _stream: system::Stream,
    sound: Receiver<Vec<f32>>,
}

impl Playing {
    /// Listens to all windows of this app, because the system does not tell them apart. Can take some seconds.
    pub fn of(app: &Running) -> Result<Playing, Trouble> {
        let (tell, sound) = channel();
        let stream = system::open(app, tell)?;
        Ok(Playing {
            _stream: stream,
            sound,
        })
    }

    /// What came within this time, as one channel with [`microphone::RATE`] samples a second. Nothing if nothing plays, because
    /// not every system sends silence.
    pub fn next(&self, time: Duration) -> Result<Vec<f32>, Trouble> {
        collect(&self.sound, time)
    }
}

fn collect(sound: &Receiver<Vec<f32>>, time: Duration) -> Result<Vec<f32>, Trouble> {
    let end = Instant::now() + time;
    let mut samples = Vec::new();
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match sound.recv_timeout(left) {
            Ok(more) => samples.extend(more),
            Err(RecvTimeoutError::Timeout) => return Ok(samples),
            // What came before is good. The next call says that it is over.
            Err(RecvTimeoutError::Disconnected) if !samples.is_empty() => return Ok(samples),
            Err(RecvTimeoutError::Disconnected) => {
                return Err(Trouble::Failed(NO_MORE.into()));
            }
        }
    }
}

const NO_MORE: &str = "The system does not give openctrl the sound of this app any more.";

/// Whether this system can do it, and tells who uses a microphone. Without that, nobody would notice a call.
pub fn is_possible() -> bool {
    microphone::tells_who_records()
}

/// Whether people may be talking to each other in this app, because it uses a microphone itself.
pub fn is_in_a_call(app: &Running) -> bool {
    let recorders = microphone::recorders().into_iter();
    let recorders: Vec<_> = recorders
        .map(|program| {
            let owner = apps::of_process(program.pid);
            (program, owner)
        })
        .collect();
    if recorders.is_empty() {
        return false;
    }
    let file = microphone::file(app.pid);
    family::is_in_a_call(app, file.as_deref(), &recorders)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_comes_in_order_until_it_ends() {
        let (tell, sound) = channel();
        let short = Duration::from_millis(5);
        assert_eq!(collect(&sound, short), Ok(vec![]));
        tell.send(vec![0.1, 0.2]).unwrap();
        tell.send(vec![0.3]).unwrap();
        assert_eq!(collect(&sound, short), Ok(vec![0.1, 0.2, 0.3]));
        tell.send(vec![0.4]).unwrap();
        drop(tell);
        assert_eq!(collect(&sound, short), Ok(vec![0.4]));
        assert_eq!(collect(&sound, short), Err(Trouble::Failed(NO_MORE.into())));
    }

    /// Only reads. Nothing is recorded.
    #[test]
    fn it_is_known_whether_an_app_records() {
        let nobody = Running {
            name: "Nobody".into(),
            id: "org.example.nobody".into(),
            pid: std::process::id(),
        };
        let recorders = microphone::who_records();
        assert!(!is_in_a_call(&nobody) || !recorders.is_empty());
    }
}
