//! What a recording wants of Windows, and who gives it.

use super::between::Between;
use super::ending::Watch;
use super::subject::{aside, find, handle};
use super::{camera, computer, lookout, pointer, screen};
use crate::film::pieces::Pieces;
use crate::film::source::{Eye, Lookout, Opened, RulesNow, Screen, Sources, Subject};
use crate::film::{May, Trouble, voice};
use crate::windows::system::title;
use openctrl_core::film::What;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// The clock by which Windows writes times on its pictures and sounds, since the computer was started. In units of 100 nanoseconds it
/// is what `Direct3D11CaptureFrame::SystemRelativeTime` and the last number of `IAudioCaptureClient::GetBuffer` say:
/// <https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudiocaptureclient-getbuffer>.
pub(in crate::film) fn stamp() -> Duration {
    static IN_A_SECOND: OnceLock<u64> = OnceLock::new();
    let in_a_second = *IN_A_SECOND.get_or_init(|| {
        let mut count = 0;
        // SAFETY: writes one number into a place that is ours. It cannot fail since Windows XP.
        let _ = unsafe { QueryPerformanceFrequency(&mut count) };
        count.unsigned_abs().max(1)
    });
    let mut count = 0;
    // SAFETY: as above.
    let _ = unsafe { QueryPerformanceCounter(&mut count) };
    let count = count.unsigned_abs();
    let rest = u128::from(count % in_a_second) * 1_000_000_000 / u128::from(in_a_second);
    Duration::new(count / in_a_second, rest as u32) // always less than a second
}

/// A time that Windows wrote on something, in its units of 100 nanoseconds.
pub fn of_system(time: i64) -> Duration {
    Duration::from_nanos(u64::try_from(time).unwrap_or(0).saturating_mul(100))
}

/// The sources of one recording.
#[derive(Default)]
pub(in crate::film) struct System {
    pub(super) between: Arc<Between>,
}

impl System {
    pub fn new() -> System {
        System::default()
    }
}

impl Sources for System {
    fn subject(&self, what: &What) -> Result<Subject, Trouble> {
        let (what, between) = (what.clone(), self.between.clone());
        aside(move || find(&what, &between))
    }

    fn title(&self, window: u64) -> Option<String> {
        Some(title(handle(window)))
    }

    fn screen(&self, subject: &Subject, pieces: &Pieces) -> Result<Box<dyn Screen>, Trouble> {
        screen::open(subject, &self.between, pieces)
    }

    fn lookout(&self, subject: &Subject) -> Result<Box<dyn Lookout>, Trouble> {
        lookout::open(subject, &self.between)
    }

    fn voice(&self, microphone: Option<&str>, pieces: &Pieces) -> Result<Opened, Trouble> {
        voice::open(microphone, pieces)
    }

    fn computer(&self, pieces: &Pieces, rules: RulesNow) -> Result<Opened, Trouble> {
        computer::open(pieces, rules)
    }

    fn camera(&self, camera: Option<&str>, pieces: &Pieces) -> Result<Eye, Trouble> {
        camera::open(camera, pieces)
    }

    fn pointer(&self, pieces: &Pieces) -> Result<Opened, Trouble> {
        pointer::open(&self.between, pieces)
    }

    fn watch(&self, pieces: &Pieces) -> Result<Opened, Trouble> {
        Ok(Box::new(Watch::new(pieces)?))
    }
}

/// Windows asks nobody for this.
pub(in crate::film) fn may_record_the_screen() -> May {
    May::Yes
}

pub(in crate::film) fn may_record_the_computer() -> May {
    May::Yes
}
