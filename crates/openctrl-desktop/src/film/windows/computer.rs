//! What the computer plays, for a video. The person may plug in headphones in the middle, and a computer may have no loudspeaker at
//! all. None of that ends the recording: where nothing can be heard, it is silent.
//!
//! openctrl itself is left out where Windows can do that, which is from Windows 11 on. But Windows counts an app that openctrl has
//! opened to openctrl. While such an app plays, everything is recorded, also openctrl's own voice, because the sound of the app
//! matters more. On Windows 10 it is always like that.

use super::between::{Bell, Running};
use super::mix::plays_for;
use super::sound::{Packet, Stream, speaker};
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::Opened;
use crate::film::steady::{Heard, Steady};
use crate::microphone::{players, prepare};
use crate::video::Sound;
use crate::windows::apps::parents;
use crate::windows::system::value;
use openctrl_core::film::Source;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use std::{process, thread};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::core::Error;

/// So long Windows may take for the first stream. If it takes longer, the recording begins without waiting for it.
const PATIENCE: Duration = Duration::from_secs(5);
/// While nothing plays, it looks this often whether it is still wanted.
const TURN: Duration = Duration::from_millis(100);
/// So often it looks whether another speaker is used now.
const CHECKS: Duration = Duration::from_millis(500);
/// So long until the next try if it did not work.
const AGAIN: Duration = Duration::from_millis(500);
/// After so many tries the person is told. It may still work later, such as when another app gives the speaker back.
const TRIES: u32 = 10;
/// From this number on Windows can leave a program out:
/// <https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ne-audioclientactivationparams-process_loopback_mode>
const CAN_LEAVE_OUT: u32 = 20_348;

const SILENT: &str = "Windows gives openctrl no sound of the computer, so it is silent in the video until that works again";

pub fn open(pieces: &Pieces) -> Result<Opened, Trouble> {
    let bell = Arc::new(Bell::default());
    let running = Running(bell.clone());
    let (pieces, (began, has_begun)) = (pieces.clone(), channel());
    let work = move || {
        prepare();
        let ear = Ear {
            pieces,
            bell,
            can_leave_out: build() >= CAN_LEAVE_OUT,
            failures: 0,
        };
        ear.run(&began);
    };
    let thread = thread::Builder::new().name("recording computer".into());
    thread
        .spawn(work)
        .map_err(|why| Trouble::Failed(why.to_string()))?;
    let _ = has_begun.recv_timeout(PATIENCE); // a speaker that is slow to begin is no reason to record nothing
    Ok(Box::new(running))
}

/// The number that Windows gives itself. Nothing is known about a Windows without one, so it can do nothing that is new.
fn build() -> u32 {
    let key = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build = value(HKEY_LOCAL_MACHINE, key, "CurrentBuildNumber");
    build.and_then(|it| it.trim().parse().ok()).unwrap_or(0)
}

/// What is listened to.
#[derive(Clone, Debug, PartialEq)]
enum Way {
    AllButOpenctrl,
    Speaker(String),
}

struct Ear {
    pieces: Pieces,
    bell: Arc<Bell>,
    /// Not any more as soon as an app plays that openctrl has opened, or if it did not work.
    can_leave_out: bool,
    failures: u32,
}

/// That there is no speaker is no failure.
fn is_missing(why: &Error) -> bool {
    why.code() == ERROR_NOT_FOUND.to_hresult()
}

impl Ear {
    /// Says it when it has tried once.
    fn run(mut self, began: &Sender<()>) {
        while !self.bell.is_over() {
            let opened = self.stream();
            let _ = began.send(()); // whoever waited may have gone on
            let went = opened.and_then(|(way, stream)| {
                self.failures = 0;
                self.listen(&way, &stream)
            });
            if went.as_ref().is_err_and(|why| !is_missing(why)) {
                self.failures += 1;
                if self.failures == TRIES {
                    self.pieces
                        .give(Piece::Note(Source::Computer, SILENT.into()));
                }
            }
            if went.is_err() {
                self.bell.wait(AGAIN);
            }
        }
    }

    /// What is right at this moment, opened.
    fn stream(&mut self) -> Result<(Way, Stream), Error> {
        if self.leaves_out() {
            if let Ok(stream) = Stream::without_openctrl() {
                return Ok((Way::AllButOpenctrl, stream));
            }
            self.can_leave_out = false;
        }
        let (device, name) = speaker()?;
        Ok((Way::Speaker(name), Stream::of_speaker(&device)?))
    }

    fn leaves_out(&mut self) -> bool {
        self.can_leave_out &= !plays_for(process::id(), &players(), &parents());
        self.can_leave_out
    }

    /// Whether this is still what has to be listened to.
    fn is_right(&mut self, way: &Way) -> bool {
        match way {
            Way::AllButOpenctrl => self.leaves_out(),
            // While there is none for a moment, the old one says so itself.
            Way::Speaker(name) => speaker().map_or(true, |it| it.1 == *name),
        }
    }

    /// Until something else has to be listened to, nobody wants it any more, or it breaks.
    fn listen(&mut self, way: &Way, stream: &Stream) -> Result<(), Error> {
        let mut steady = Steady::new(stream.rate(), 2);
        let mut next_check = Instant::now() + CHECKS;
        let went = loop {
            if self.bell.is_over() {
                break Ok(());
            }
            stream.wait(TURN);
            if let Err(why) = self.give_all(stream, &mut steady) {
                break Err(why);
            }
            if Instant::now() >= next_check {
                next_check = Instant::now() + CHECKS;
                if !self.is_right(way) {
                    break Ok(());
                }
            }
        };
        self.give(steady.finish());
        went
    }

    /// Everything that is there.
    fn give_all(&self, stream: &Stream, steady: &mut Steady) -> Result<(), Error> {
        let clock = self.pieces.clock();
        while let Some(Packet {
            at,
            is_new,
            samples,
        }) = stream.next()?
        {
            self.give(steady.take(&Heard {
                at: at.and_then(|it| clock.of_system(it)),
                arrived: clock.now(),
                is_new,
                samples: &samples,
            }));
        }
        Ok(())
    }

    fn give(&self, sounds: impl IntoIterator<Item = Sound>) {
        for sound in sounds {
            self.pieces.give(Piece::Computer(sound));
        }
    }
}
