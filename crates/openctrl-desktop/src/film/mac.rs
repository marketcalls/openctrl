//! The sources of a Mac.
//!
//! - `screen.rs` has the pictures, with the filter that keeps hidden windows out of them (`filters.rs`), the same picture again while
//!   nothing changes (`still.rs`), and what is recorded (`subject.rs`).
//! - `lookout.rs` looks at the windows, and `hidden.rs` asks the core about them.
//! - `computer.rs` has the sound of the computer, `camera.rs` the camera, and `pointer.rs` the pointer. My voice is the same on both
//!   systems, so it is in `voice.rs` beside this folder.
//! - `watch.rs` ends all of it when the computer goes to sleep or somebody locks it.
//! - `stream.rs` and `sample.rs` hold the calls of the system for what comes, so that nobody else needs them.
//!
//! Most of it only computes and is tested with made-up pictures, sounds and clocks. What needs the real screen, microphone or camera is
//! in tests that run only when asked: `cargo test -p openctrl-desktop --lib film -- --ignored --test-threads=1`.

mod camera;
mod computer;
mod filters;
mod hidden;
mod lookout;
#[cfg(test)]
mod made_up;
mod pointer;
#[cfg(test)]
mod real;
mod sample;
mod screen;
mod still;
mod stream;
mod subject;
mod watch;

use self::watch::Watch;
use super::pieces::Pieces;
use super::source::{Eye, Lookout, Opened, RulesNow, Screen, Sources, Subject};
use super::there::may_use;
use super::{Camera, May, Trouble, voice};
use crate::mac::system::{front_pid, windows_with};
use crate::mac::taking::MacCamera;
use crate::permissions::{Permission, granted};
use openctrl_core::film::{Source, What};
use openctrl_core::taking::Camera as _;
use std::time::Duration;

/// The clock by which the Mac writes times on its pictures and sounds. Since the computer was started, without the time in which it
/// slept. Its manual says (`man clock_gettime`) that this is `mach_absolute_time` in nanoseconds, and that is what `CMClock` calls the
/// host time.
pub(super) fn stamp() -> Duration {
    read(libc::CLOCK_UPTIME_RAW)
}

fn read(clock: libc::clockid_t) -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the system writes the two numbers into a place that is ours. Only clocks that always exist are read.
    unsafe { libc::clock_gettime(clock, &mut time) };
    Duration::new(time.tv_sec.unsigned_abs(), time.tv_nsec as u32) // always less than a second
}

pub(super) struct System;

impl System {
    /// For one recording.
    pub fn new() -> System {
        System
    }
}

/// Without the permission the system would ask the person, and that is not for the middle of a recording.
/// The sound of the computer hangs on the same one.
fn may_see(wanted: Source) -> Result<(), Trouble> {
    match granted(Permission::RecordScreen) {
        true => Ok(()),
        false => Err(Trouble::NotAllowed(wanted)),
    }
}

impl Sources for System {
    fn subject(&self, what: &What) -> Result<Subject, Trouble> {
        may_see(Source::Screen)?;
        let shown = MacCamera.shown().map_err(|why| match why {
            openctrl_core::screen::Trouble::Failed(why) => Trouble::Failed(why),
            _ => Trouble::Missing(Source::Screen),
        })?;
        subject::subject(what, &shown, front_pid())
    }

    fn title(&self, window: u64) -> Option<String> {
        let number = u32::try_from(window).ok()?;
        let mut windows = windows_with(&[number]).into_iter();
        windows.next().map(|it| it.1)
    }

    fn screen(&self, subject: &Subject, pieces: &Pieces) -> Result<Box<dyn Screen>, Trouble> {
        screen::open(subject, pieces)
    }

    fn lookout(&self, subject: &Subject) -> Result<Box<dyn Lookout>, Trouble> {
        lookout::open(subject)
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
        pointer::open(pieces)
    }

    fn watch(&self, pieces: &Pieces) -> Result<Opened, Trouble> {
        Ok(Box::new(Watch::open(pieces, || || true)?))
    }
}

pub(super) fn may_record_the_screen() -> May {
    may(Source::Screen)
}

fn may(wanted: Source) -> May {
    may_see(wanted).map_or_else(|why| May::No(why.to_string()), |()| May::Yes)
}

/// It comes from the same part of the system as the pictures of the screen.
pub(super) fn may_record_the_computer() -> May {
    may(Source::Computer)
}

pub(super) fn may_use_the_camera() -> May {
    may_use(Source::Camera, camera::permission(), !cameras().is_empty())
}

pub(super) fn ask_for_the_camera(answer: impl Fn(May) + Send + 'static) {
    camera::ask(move |permission| {
        answer(may_use(Source::Camera, permission, !cameras().is_empty()));
    });
}

pub(super) fn cameras() -> Vec<Camera> {
    camera::list()
}
