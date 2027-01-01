//! The sources of Windows. None of them is there yet, so nothing can be recorded, and the person is told so.

use super::pieces::Pieces;
use super::source::{Eye, Lookout, Opened, Screen, Sources, Subject};
use super::{Camera, May, Trouble, voice};
use openctrl_core::film::What;
use std::sync::OnceLock;
use std::time::Duration;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// The clock by which Windows writes times on its pictures and sounds, since the computer was started. In units of 100 nanoseconds it
/// is what `Direct3D11CaptureFrame::SystemRelativeTime` and the last number of `IAudioCaptureClient::GetBuffer` say:
/// <https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudiocaptureclient-getbuffer>.
pub(super) fn stamp() -> Duration {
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

pub(super) struct System;

const NOT_YET: &str = "openctrl cannot record videos on Windows yet";

fn not_yet<T>() -> Result<T, Trouble> {
    Err(Trouble::Failed(NOT_YET.into()))
}

impl Sources for System {
    fn subject(&self, _: &What) -> Result<Subject, Trouble> {
        not_yet()
    }

    fn screen(&self, _: &Subject, _: &Pieces) -> Result<Box<dyn Screen>, Trouble> {
        not_yet()
    }

    fn lookout(&self, _: &Subject) -> Result<Box<dyn Lookout>, Trouble> {
        not_yet()
    }

    fn voice(&self, microphone: Option<&str>, pieces: &Pieces) -> Result<Opened, Trouble> {
        voice::open(microphone, pieces)
    }

    fn computer(&self, _: &Pieces) -> Result<Opened, Trouble> {
        not_yet()
    }

    fn camera(&self, _: Option<&str>, _: &Pieces) -> Result<Eye, Trouble> {
        not_yet()
    }

    fn pointer(&self, _: &Pieces) -> Result<Opened, Trouble> {
        not_yet()
    }
}

/// Windows asks nobody for this.
pub(super) fn may_record_the_screen() -> May {
    May::Yes
}

pub(super) fn may_record_the_computer() -> May {
    May::Yes
}

pub(super) fn may_use_the_camera() -> May {
    May::No(NOT_YET.into())
}

pub(super) fn cameras() -> Vec<Camera> {
    Vec::new()
}
