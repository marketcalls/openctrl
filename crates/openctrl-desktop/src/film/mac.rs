//! The sources of a Mac. None of them is there yet, so nothing can be recorded, and the person is told so.

use super::pieces::Pieces;
use super::source::{Eye, Lookout, Opened, Screen, Sources, Subject};
use super::{Camera, May, Trouble, voice};
use crate::permissions::{Permission, granted};
use openctrl_core::film::{Source, What};
use std::time::Duration;

/// The clock by which the Mac writes times on its pictures and sounds. Since the computer was started, without the time in which it
/// slept. Its manual says (`man clock_gettime`) that this is `mach_absolute_time` in nanoseconds, and that is what `CMClock` calls the
/// host time.
pub(super) fn stamp() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the system writes the two numbers into a place that is ours. This clock always exists.
    unsafe { libc::clock_gettime(libc::CLOCK_UPTIME_RAW, &mut time) };
    Duration::new(time.tv_sec.unsigned_abs(), time.tv_nsec as u32) // always less than a second
}

pub(super) struct System;

impl System {
    /// For one recording.
    pub fn new() -> System {
        System
    }
}

const NOT_YET: &str = "openctrl cannot record videos on a Mac yet";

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

pub(super) fn may_record_the_screen() -> May {
    match granted(Permission::RecordScreen) {
        true => May::Yes,
        false => May::No(Trouble::NotAllowed(Source::Screen).to_string()),
    }
}

/// It comes from the same part of the system as the pictures of the screen.
pub(super) fn may_record_the_computer() -> May {
    may_record_the_screen()
}

pub(super) fn may_use_the_camera() -> May {
    May::No(NOT_YET.into())
}

pub(super) fn cameras() -> Vec<Camera> {
    Vec::new()
}
