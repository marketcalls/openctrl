//! What the computer plays, for a video. The person may plug in headphones in the middle, and a computer may have no loudspeaker at
//! all. None of that ends the recording: where nothing can be heard, it is silent.
//!
//! From Windows 11 on, one app can be left out, with everything that it started. That is an app that nobody may hear, if one plays,
//! and otherwise openctrl itself. Until such an app is left out there is no sound (`unheard.rs`). If a second one plays meanwhile, and
//! on Windows 10 in any case, it is heard, and the person is told.
//!
//! Windows counts an app that openctrl has opened to openctrl. While such an app plays, everything is recorded, also openctrl's own
//! voice, because the sound of the app matters more.

use super::between::{Bell, Running};
use super::mix::{left_out, plays_for};
use super::sound::{Packet, Stream, speaker};
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::{Opened, RulesNow};
use crate::film::steady::{Heard, Steady};
use crate::film::unheard::{Held, Players, Told};
use crate::microphone::{players, prepare};
use crate::playing::windows::root;
use crate::windows::apps::parents;
use crate::windows::system::{started, value};
use openctrl_core::film::{Source, must_be_silent};
use openctrl_core::screen;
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
/// So often it looks who plays, and whether another speaker is used now. Every sound waits for the next look.
const CHECKS: Duration = Duration::from_millis(200);
/// So long until the next try if it did not work.
const AGAIN: Duration = Duration::from_millis(500);
/// After so many tries the person is told. It may still work later, such as when another app gives the speaker back.
const TRIES: u32 = 10;
/// From this number on Windows can leave a program out:
/// <https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ne-audioclientactivationparams-process_loopback_mode>
const CAN_LEAVE_OUT: u32 = 20_348;

const SILENT: &str = "Windows gives openctrl no sound of the computer, so it is silent in the video until that works again";

pub fn open(pieces: &Pieces, rules: RulesNow) -> Result<Opened, Trouble> {
    let bell = Arc::new(Bell::default());
    let running = Running(bell.clone());
    let (pieces, (began, has_begun)) = (pieces.clone(), channel());
    let work = move || {
        prepare();
        let ear = Ear {
            pieces,
            bell,
            rules,
            can_leave_out: build() >= CAN_LEAVE_OUT,
            own_is_heard: false,
            players: Players::default(),
            left: None,
            told: Told::default(),
            held: Held::default(),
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
    /// Everything but this process and what it started.
    AllBut(u32),
    Speaker(String),
}

struct Ear {
    pieces: Pieces,
    bell: Arc<Bell>,
    rules: RulesNow,
    /// Not any more if it did not work.
    can_leave_out: bool,
    /// An app has played that openctrl has opened.
    own_is_heard: bool,
    players: Players,
    /// The app that is left out because nobody may hear it: its first process, when that was started, and who it is.
    left: Option<(u32, Option<u64>, screen::Running)>,
    told: Told,
    held: Held,
    failures: u32,
}

/// What a look has found.
struct Look {
    /// Whom Windows is to leave out from now on.
    whom: Option<u32>,
    /// The first processes of all apps that play and that nobody may hear.
    hidden: Vec<u32>,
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
        if let Some(whom) = self.look().whom {
            match Stream::without(whom) {
                Ok(stream) => return Ok((Way::AllBut(whom), stream)),
                // It has just ended, and the next try finds another one.
                Err(why) if started(whom).is_none() => return Err(why),
                Err(_) => self.can_leave_out = false,
            }
            self.look(); // now the person hears that somebody is not left out
        }
        let (device, name) = speaker()?;
        Ok((Way::Speaker(name), Stream::of_speaker(&device)?))
    }

    /// Who plays now and may not be heard, and whom to leave out. Tells the person about all others of them.
    fn look(&mut self) -> Look {
        let (rules, players) = ((self.rules)(), players());
        let hidden = self.players.hidden(&rules, &players).into_iter();
        let hidden: Vec<_> = hidden.map(|it| (root(it.app.pid), it.app)).collect();
        let firsts: Vec<u32> = hidden.iter().map(|it| it.0).collect();
        self.own_is_heard = self.own_is_heard
            || !players.is_empty() && plays_for(process::id(), &players, &parents());
        let whom = if self.can_leave_out {
            let still = |it: &&(u32, Option<u64>, screen::Running)| {
                started(it.0) == it.1 && must_be_silent(&rules, &it.2)
            };
            let before = self.left.as_ref().filter(still).map(|it| it.0);
            let own = (!self.own_is_heard).then(process::id);
            left_out(&firsts, before, own)
        } else {
            None
        };
        for (first, app) in hidden {
            if whom != Some(first) {
                let note = self.told.tell(first, &app);
                note.into_iter().for_each(|it| self.pieces.give(it));
            } else if self.left.as_ref().is_none_or(|it| it.0 != first) {
                self.left = Some((first, started(first), app));
            }
        }
        Look {
            whom,
            hidden: firsts,
        }
    }

    /// Whether nothing could be heard just now that nobody may hear, except for what the person knows about.
    fn is_fine(&self, look: &Look, way: &Way) -> bool {
        let is_out = |it: &u32| *way == Way::AllBut(*it) || self.told.has(*it);
        look.hidden.iter().all(is_out)
    }

    /// Until something else has to be listened to, nobody wants it any more, or it breaks.
    fn listen(&mut self, way: &Way, stream: &Stream) -> Result<(), Error> {
        let mut steady = Steady::new(stream.rate(), 2);
        let mut next_check = Instant::now() + CHECKS;
        self.held.again_from(Duration::ZERO);
        let went = loop {
            if self.bell.is_over() {
                break Ok(());
            }
            stream.wait(TURN);
            if let Err(why) = self.hold_all(stream, &mut steady) {
                break Err(why);
            }
            if Instant::now() >= next_check {
                next_check = Instant::now() + CHECKS;
                let (at, look) = (self.pieces.clock().now(), self.look());
                match self.is_fine(&look, way) {
                    true => self.give(at),
                    // Until this stream ends, also if it is silent again when somebody looks the next time.
                    false => self.held.refuse(),
                }
                let is_right = match (way, look.whom) {
                    (Way::AllBut(now), whom) => Some(*now) == whom,
                    (Way::Speaker(_), Some(_)) => false,
                    // While there is none for a moment, the old one says so itself.
                    (Way::Speaker(name), None) => speaker().map_or(true, |it| it.1 == *name),
                };
                if !is_right {
                    break Ok(());
                }
            }
        };
        steady.finish().into_iter().for_each(|it| self.held.add(it));
        let look = self.look();
        if self.is_fine(&look, way) {
            self.give(Duration::MAX);
        }
        went
    }

    /// Everything that is there.
    fn hold_all(&mut self, stream: &Stream, steady: &mut Steady) -> Result<(), Error> {
        while let Some(Packet {
            at,
            is_new,
            samples,
        }) = stream.next()?
        {
            let clock = self.pieces.clock();
            let sounds = steady.take(&Heard {
                at: at.and_then(|it| clock.of_system(it)),
                arrived: clock.now(),
                is_new,
                samples: &samples,
            });
            sounds.into_iter().for_each(|it| self.held.add(it));
        }
        Ok(())
    }

    /// What was over at this moment.
    fn give(&mut self, at: Duration) {
        for sound in self.held.fine(at) {
            self.pieces.give(Piece::Computer(sound));
        }
    }
}
