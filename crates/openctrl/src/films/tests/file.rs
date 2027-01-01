//! The file of a video that is made for another app, as far as a test says.

use openctrl_core::album::Id;
use openctrl_ui::{Made, Saving};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Making {
    /// From 0 to 1.
    pub progress: Mutex<f32>,
    made: Mutex<Option<Made>>,
    pub file: PathBuf,
    /// Nothing is begun, and this is why.
    pub refused: Option<&'static str>,
    pub is_stopped: AtomicBool,
    /// The person has changed the video since.
    pub is_outdated: AtomicBool,
    /// Of which video, as soon as somebody wanted it.
    pub of: Mutex<Option<Id>>,
}

impl Making {
    pub fn begun() -> Making {
        Making {
            progress: Mutex::default(),
            made: Mutex::default(),
            file: std::env::temp_dir().join("How to book.mp4"),
            refused: None,
            is_stopped: AtomicBool::default(),
            is_outdated: AtomicBool::default(),
            of: Mutex::default(),
        }
    }

    /// It was there already.
    pub fn done() -> Making {
        let making = Making::begun();
        making.ends();
        making
    }

    pub fn failed(why: &str) -> Making {
        Making {
            made: Mutex::new(Some(Made::Done(Err(why.into())))),
            ..Making::begun()
        }
    }

    pub fn refused(why: &'static str) -> Making {
        Making {
            refused: Some(why),
            ..Making::begun()
        }
    }

    pub fn ends(&self) {
        *self.made.lock().unwrap() = Some(Made::Done(Ok(String::new())));
    }
}

impl Saving for Making {
    fn progress(&self) -> f32 {
        *self.progress.lock().unwrap()
    }

    fn stop(&self) {
        self.is_stopped.store(true, Ordering::SeqCst);
        *self.made.lock().unwrap() = Some(Made::Stopped);
    }

    fn result(&self) -> Option<Made> {
        self.made.lock().unwrap().clone()
    }

    fn is_outdated(&self) -> bool {
        self.is_outdated.load(Ordering::SeqCst)
    }

    fn file(&self) -> Option<PathBuf> {
        matches!(self.result(), Some(Made::Done(Ok(_)))).then(|| self.file.clone())
    }
}
