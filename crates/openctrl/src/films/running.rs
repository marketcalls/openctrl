//! A recording that runs, from its countdown until it is in the library. One thread goes along with it, so it gets there also if nobody
//! holds it any more, and whoever ended it: the person, the time, the disk, or a computer that goes to sleep.

use super::{Kit, in_words, locked, making, sentence};
use openctrl_core::album::Id;
use openctrl_core::film::{Asker, During, End, Millis, Over, Record, State};
use openctrl_core::safety::Rules;
use openctrl_core::screen::Signal;
use openctrl_desktop::film::{self, Recorder};
use openctrl_ui::{Became, Pictures, RunningFilm};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const NO_THREAD: &str = "The computer is too busy to record now. Close something and say it again.";
const LATER: &str =
    "It is not lost: openctrl puts it among your videos when it starts the next time.";
const FAULT: &str = "Something went wrong at the end of the recording. What was recorded is not lost: openctrl puts it among your videos \
                     when it starts the next time.";

pub struct Film {
    kit: Arc<Kit>,
    record: Record,
    recorder: Recorder,
    /// The system lets openctrl see the keys.
    sees_keys: AtomicBool,
    became: Mutex<Option<Became>>,
    is_known: Condvar,
    /// See [`RunningFilm::unnoticed`].
    unnoticed: Mutex<Option<Instant>>,
}

impl Film {
    /// The countdown begins.
    pub fn begin(
        kit: &Arc<Kit>,
        asker: Asker,
        record: &Record,
        rules: &Rules,
    ) -> Result<Arc<Film>, String> {
        // First the thread. A recording without one would never get into the library.
        let (begun, follows) = channel::<(Arc<Film>, Signal)>();
        let own = kit.clone();
        let follow = move || {
            if let Ok((film, signal)) = follows.recv() {
                film.follow(&own, &signal);
            }
        };
        let thread = thread::Builder::new().name("recording".into());
        thread.spawn(follow).map_err(|_| NO_THREAD)?;

        let signal = Signal::default();
        // The mouse is in the video. Whoever takes it does not want the recording to wait.
        signal.only_watches(true);
        let among = kit.store.recordings().all();
        let recorder = kit.desk.record(asker, record, rules, among, &signal);
        let film = Arc::new(Film {
            kit: kit.clone(),
            record: record.clone(),
            recorder: recorder.map_err(|why| in_words(&why))?,
            sees_keys: AtomicBool::default(),
            became: Mutex::default(),
            is_known: Condvar::new(),
            unnoticed: Mutex::default(),
        });
        let _ = begun.send((film.clone(), signal)); // it waits for this
        Ok(film)
    }

    fn follow(&self, kit: &Kit, signal: &Signal) {
        let ends = Ends(self);
        let keys = kit.desk.stop_keys(signal);
        self.sees_keys.store(keys.is_some(), Ordering::Relaxed);
        let over = self.recorder.wait();
        drop(keys);
        let became = comes_of(kit, over);
        ends.0.becomes(became.clone());
        if let Became::Kept { id, .. } = became {
            // Those that came while it was put into the library. Without room on the disk they stay in the video.
            let _ = making::cuts_out_late(kit, &id, &self.recorder.own_commands());
            // Somebody will look at it now.
            kit.store.small(&id);
        }
    }

    fn becomes(&self, became: Became) {
        let mut known = locked(&self.became);
        if known.is_none() {
            let ends_by_them = matches!(
                became,
                Became::Kept {
                    end: End::Stopped,
                    ..
                } | Became::ThrownAway(_)
                    | Became::Nothing(None)
            );
            let mut unnoticed = locked(&self.unnoticed);
            if !ends_by_them || unnoticed.is_some() {
                *unnoticed = Some(Instant::now());
            }
            *known = Some(became);
        }
        drop(known);
        self.is_known.notify_all();
    }

    /// Until it is in the library, but no longer than this.
    pub fn wait(&self, at_most: Duration) {
        let goes_on = |became: &mut Option<Became>| became.is_none();
        let became = locked(&self.became);
        drop(self.is_known.wait_timeout_while(became, at_most, goes_on));
    }
}

/// If a mistake in the code ends the thread, the sign goes all the same, and the next recording can begin.
struct Ends<'a>(&'a Film);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        self.0.becomes(Became::Nothing(Some(FAULT.into())));
    }
}

/// Into the library, or into the trash.
fn comes_of(kit: &Kit, over: Over) -> Became {
    let (folder, end) = match over {
        Over::Kept(folder, end) => (folder, Some(end)),
        Over::ThrownAway(folder) => (folder, None),
        Over::Nothing(why) => return Became::Nothing(why.map(|why| sentence(&why))),
    };
    let (id, length) = match keep(kit, &folder) {
        Ok(kept) => kept,
        Err(why) => return Became::Nothing(Some(format!("{why}\n{LATER}"))),
    };
    let thrown_away = || kit.store.delete(std::slice::from_ref(&id)).ok();
    match end {
        Some(end) => Became::Kept { id, length, end },
        // If it cannot go, it is among the videos, and so that is what the person hears.
        None => thrown_away().map_or_else(
            || Became::Kept {
                id: id.clone(),
                length,
                end: End::Stopped,
            },
            Became::ThrownAway,
        ),
    }
}

fn keep(kit: &Kit, folder: &Path) -> Result<(Id, Millis), String> {
    let recording = film::open(folder).map_err(|why| in_words(&why))?;
    let changes = recording.changes().map_err(|why| in_words(&why.into()))?;
    let id = kit.store.add_recording(&recording, &changes)?;
    Ok((id, changes.cuts(&recording.recorded).length().into()))
}

impl RunningFilm for Film {
    fn record(&self) -> &Record {
        &self.record
    }

    fn state(&self) -> State {
        self.recorder.state()
    }

    fn said(&self, what: During, from: Instant, to: Instant) -> bool {
        self.recorder.said(what, from, to)
    }

    fn own_command(&self, from: Instant, to: Instant) {
        let was_recorded = self.recorder.own_command(from, to);
        if let Some(Became::Kept { id, .. }) = self.became()
            && was_recorded
        {
            let (kit, commands) = (self.kit.clone(), self.recorder.own_commands());
            // The ears wait for nothing. What does not work stays in the video, and the person can still cut it.
            let cuts = move || {
                let _ = making::cuts_out_late(&kit, &id, &commands);
            };
            let _ = thread::Builder::new().spawn(cuts);
        }
    }

    fn pause(&self) {
        self.recorder.pause();
    }

    fn go_on(&self) {
        self.recorder.go_on();
    }

    fn stop(&self) {
        self.recorder.stop();
    }

    fn stops_with_escape(&self) -> bool {
        self.sees_keys.load(Ordering::Relaxed)
    }

    fn throw_away(&self) {
        self.recorder.throw_away();
    }

    fn mark(&self) {
        self.recorder.mark();
    }

    fn set_rules(&self, rules: &Rules) {
        self.recorder.set_rules(rules);
    }

    fn became(&self) -> Option<Became> {
        locked(&self.became).clone()
    }

    fn unnoticed(&self) -> Option<Instant> {
        self.became()?;
        *locked(&self.unnoticed)
    }

    fn set_unnoticed(&self, since: Option<Instant>) {
        *locked(&self.unnoticed) = since;
    }
}
