//! Reads the sound ahead and keeps the loudspeaker, on a thread of its own.

use super::{DEAF, Shared, State};
use crate::video::aloud::Listens;
use crate::video::feed::{Feed, File};
use crate::video::player::Wanted;
use crate::video::speaker::Speaker;
use crate::video::{Cuts, Reader, Trouble};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the thread for the sound has to do.
pub(super) enum Task {
    Play,
    /// The loudspeaker is gone or does not ask any more.
    Replace,
    StandStill,
    Read(Wanted, Cuts),
}

/// The loudspeaker, if it is needed.
#[derive(Default)]
pub(super) struct Sounding {
    speaker: Option<Speaker>,
    pub plays: bool,
    /// How many of them did not ask for sound since it plays.
    deaf: u32,
}

impl Sounding {
    pub fn task(&self, state: &State, now: Duration) -> Option<Task> {
        let plays = state.player.plays();
        if plays != self.plays {
            // What is on its way is still heard.
            return match plays {
                true => Some(Task::Play),
                false => state.player.is_heard(now).then_some(Task::StandStill),
            };
        }
        let is_lost = self.speaker.as_ref().is_some_and(Speaker::is_lost);
        if plays && (is_lost || now.saturating_sub(state.asked) > DEAF) {
            return Some(Task::Replace);
        }
        let wanted = state.player.wants()?;
        Some(Task::Read(wanted, state.player.cuts().clone()))
    }

    fn open(&mut self, shared: &Arc<Shared>) {
        // A device that only one program may use would be busy before the old one is closed.
        drop(self.speaker.take());
        let has_speaker = shared.has_speaker && self.deaf < 2;
        self.speaker = Some(open_speaker(shared, has_speaker));
        let mut state = shared.lock();
        state.asked = shared.now();
    }
}

pub(super) fn play_sound(shared: &Arc<Shared>) -> Result<(), Trouble> {
    let path = shared.lock().views[0].path.clone();
    let file = File {
        reader: Reader::open(&path)?,
        at_most: None,
    };
    let mut sounding = Sounding::default();
    let mut feed: Option<(u64, Feed<File>)> = None;
    while let Some(task) = shared.wait_for(|state| sounding.task(state, shared.now())) {
        match task {
            Task::Play => {
                shared.lock().asked = shared.now();
                match &sounding.speaker {
                    Some(speaker) if !speaker.is_lost() => speaker.stand_still(false),
                    _ => sounding.open(shared),
                }
                sounding.plays = true;
            }
            Task::Replace => {
                sounding.deaf += 1;
                sounding.open(shared);
            }
            Task::StandStill => {
                // The next time there may be a real one.
                let speaker = sounding.speaker.take();
                sounding.speaker = speaker.filter(Speaker::is_real);
                if let Some(speaker) = &sounding.speaker {
                    speaker.stand_still(true);
                }
                (sounding.plays, sounding.deaf) = (false, 0);
            }
            Task::Read(wanted, cuts) => {
                let (_, feed) = match feed.take().filter(|it| it.0 == wanted.jump) {
                    Some(known) => feed.insert(known),
                    None => feed.insert((wanted.jump, Feed::new(&file, cuts, wanted.from)?)),
                };
                let block = feed.next(&file)?;
                shared.lock().player.take(wanted, block);
            }
        }
    }
    Ok(())
}

fn open_speaker(shared: &Arc<Shared>, has_speaker: bool) -> Speaker {
    let fill = |shared: &Arc<Shared>| {
        let shared = shared.clone();
        move |out: &mut [f32], delay: Duration| {
            let now = shared.now();
            let mut state = shared.lock();
            state.asked = now;
            state.player.fill(out, now + delay);
            drop(state);
            shared.changed.notify_all();
        }
    };
    let lost = {
        let shared = shared.clone();
        move || shared.changed.notify_all()
    };
    let real = match has_speaker {
        true => {
            let (fill, mut listens) = (fill(shared), Listens::new());
            let fill = move |out: &mut [f32], delay: Duration| {
                fill(out, delay);
                listens.hears(out, Instant::now() + delay);
            };
            Speaker::open(fill, lost).ok()
        }
        false => None,
    };
    real.unwrap_or_else(|| Speaker::nobody(fill(shared)))
}
