//! What the recordings need of the computer around them. A test has one of its own, so that it never records, plays or copies anything of
//! whoever runs it.

use crate::home;
use openctrl_core::film::{Asker, Changes, Record, Recording};
use openctrl_core::folder::Folder;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{self, Signal};
use openctrl_desktop::film::{Devices, Preview, Recorder, Trouble};
use openctrl_desktop::keep::{self, Where};
use openctrl_desktop::stop::StopWatch;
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

    /// Stops the signal when the person presses Esc twice, until this is dropped. Nothing if the system does not let openctrl see the keys.
    fn stop_keys(&self, signal: &Signal) -> Option<Box<dyn Any>>;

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
        let watch = StopWatch::for_task(signal.clone()).ok()?;
        Some(Box::new(watch))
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
