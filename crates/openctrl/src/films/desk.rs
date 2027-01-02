//! What the recordings need of the computer around them. A test has one of its own, so that it never records, plays or copies anything of
//! whoever runs it.

use super::asking;
use crate::home;
use crate::tools::PROOF;
use openctrl_core::film::{Asker, Changes, Record, Recording, Source};
use openctrl_core::folder::Folder;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{self, Signal};
use openctrl_desktop::film::{self, Devices, Preview, Recorder, There, Trouble};
use openctrl_desktop::keep::{self, Where};
use openctrl_desktop::stop::{StopProof, StopWatch};
use std::any::Any;
use std::path::{Path, PathBuf};

pub trait Desk: Send + Sync {
    /// See [`Recorder::start`]. `among` is the folder that gets one for the new recording.
    fn record(
        &self,
        asker: Asker,
        record: &Record,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble>;

    /// Stops the signal when the person presses Esc twice, until this is dropped. Nothing if the system does not let openctrl see the keys,
    /// or if none arrive.
    fn stop_keys(&self, signal: &Signal) -> Option<Box<dyn Any>>;

    /// What could be recorded on this computer.
    fn there(&self) -> There;

    /// Lets the system ask for it, or opens its settings. Returns at once.
    fn ask_for(&self, source: Source, answered: Box<dyn Fn() + Send>);

    fn player(&self, recording: &Recording, changes: &Changes) -> Result<Preview, Trouble>;

    /// Where a finished video goes, and where else if the first one does not take it.
    fn places(&self) -> Vec<Where>;

    fn copy_file(&self, file: &Path) -> Result<(), screen::Trouble>;
}

/// The real one.
pub struct System {
    /// The folder with the settings.
    pub settings: PathBuf,
}

impl Desk for System {
    fn record(
        &self,
        asker: Asker,
        record: &Record,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble> {
        let settings = home::look(&self.settings).unwrap_or_default();
        let devices = Devices {
            microphone: settings.speech.microphone,
            camera: None, // the one that the system offers
        };
        Recorder::start(asker, record, &devices, rules, among, signal)
    }

    fn stop_keys(&self, signal: &Signal) -> Option<Box<dyn Any>> {
        let watch = StopWatch::for_recording(signal.clone()).ok()?;
        arrive(watch.prove(PROOF)).then(|| Box::new(watch) as Box<dyn Any>)
    }

    fn there(&self) -> There {
        film::what_is_there()
    }

    fn ask_for(&self, source: Source, answered: Box<dyn Fn() + Send>) {
        asking::ask_for(source, answered);
    }

    fn player(&self, recording: &Recording, changes: &Changes) -> Result<Preview, Trouble> {
        Preview::open(recording, changes)
    }

    fn places(&self) -> Vec<Where> {
        vec![Where::Folder(Folder::Videos), Where::Screenshots]
    }

    fn copy_file(&self, file: &Path) -> Result<(), screen::Trouble> {
        keep::copy_file(file)
    }
}

/// The sign promises that Esc ends the recording, so the keys have to arrive. While the system hides them, nobody can know, but the sign
/// does not promise it then either, see [`Signal::waits_for_keys`].
fn arrive(proof: StopProof) -> bool {
    match proof {
        StopProof::Works | StopProof::SecureInput => true,
        StopProof::NoEvents => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A permission can look fine although not a single key arrives.
    #[test]
    fn nobody_is_promised_keys_that_do_not_arrive() {
        assert!(arrive(StopProof::Works));
        assert!(!arrive(StopProof::NoEvents));
        assert!(arrive(StopProof::SecureInput), "they arrive later");
    }
}
