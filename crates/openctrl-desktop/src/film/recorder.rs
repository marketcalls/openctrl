//! What the app holds while it records. Everything is done on threads of their own, so all of this returns at once.

use super::clock::Clock;
use super::source::Sources;
use super::{Trouble, system, worker};
use openctrl_core::film::{
    End, Millis, Note, Over, Part, Phase, Record, Source, State, Timeline, Track, What, With,
};
use openctrl_core::safety::Rules;
use openctrl_core::screen::Signal;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Which microphone and which camera, by their ids in [`There`](super::There). Without one it is the one that the system offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Devices {
    pub microphone: Option<String>,
    pub camera: Option<String>,
}

/// A recording that runs. If it is dropped, it ends and is kept, and that waits until its files are complete. So whoever can do
/// without waiting asks for [`state`](Recorder::state) until it is over.
pub struct Recorder {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

/// What a recording is made from.
pub(super) struct Job {
    pub what: What,
    pub with: With,
    pub devices: Devices,
    /// The new folder comes into this one.
    pub among: PathBuf,
}

impl Recorder {
    /// Opens everything while it counts down. What goes wrong then stands in the [`state`](Recorder::state), and nothing was recorded.
    ///
    /// **Only for the word or the click of the person.** No step of an AI, of a saved task or of a coding agent may call this, and
    /// with the rules of a coding agent it refuses. `among` is the folder with all recordings. A stopped signal ends the recording as
    /// [`stop`](Recorder::stop) does, and a paused one does not, because then the person only uses their mouse.
    pub fn start(
        record: &Record,
        devices: &Devices,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble> {
        Recorder::with(
            Arc::new(system::System),
            record,
            devices,
            rules,
            among,
            signal,
        )
    }

    pub(super) fn with(
        sources: Arc<dyn Sources>,
        record: &Record,
        devices: &Devices,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble> {
        if rules.agent.is_some() {
            return Err(Trouble::NotThePerson);
        }
        let mut with = record.with;
        match record.what {
            What::AreaByHand => return Err(Trouble::ByHand),
            What::OnlySound if !with.my_voice && !with.computer => return Err(Trouble::Nothing),
            What::OnlySound => (with.camera, with.pointer) = (false, false),
            _ => {}
        }
        signal.only_watches(true);
        let job = Job {
            what: record.what.clone(),
            with,
            devices: devices.clone(),
            among: among.into(),
        };
        let shared = Arc::new(Shared::new(job.with, rules, record.wait, signal));
        let work = {
            let shared = shared.clone();
            move || {
                let _last = Last(shared.clone());
                let over = worker::record(&shared, &*sources, &job);
                shared.lock().state.phase = Phase::Over(over);
            }
        };
        let thread = thread::Builder::new().name("recording".into());
        let thread = thread
            .spawn(work)
            .map_err(|why| Trouble::Failed(why.to_string()))?;
        Ok(Recorder {
            shared,
            thread: Some(thread),
        })
    }

    /// For the sign on the screen.
    pub fn state(&self) -> State {
        self.shared.state()
    }

    /// From this moment on nothing is recorded, until [`go_on`](Recorder::go_on).
    pub fn pause(&self) {
        let mut now = self.shared.lock();
        if now.state.phase == Phase::Records {
            now.state.phase = Phase::Paused;
            now.timeline.pause(self.shared.clock.now());
        }
    }

    pub fn go_on(&self) {
        let mut now = self.shared.lock();
        if now.state.phase == Phase::Paused {
            now.state.phase = Phase::Records;
            now.timeline.go_on(self.shared.clock.now());
        }
    }

    /// Ends it and keeps what was recorded. During the countdown nothing is left of it.
    pub fn stop(&self) {
        self.shared.end(End::Stopped);
    }

    /// Ends it, and the person wants nothing of it. The app puts the folder into the trash of the system afterwards.
    pub fn throw_away(&self) {
        self.shared.lock().is_unwanted = true;
        self.stop();
    }

    /// Notes this place, for "cut out everything up to the second mark".
    pub fn mark(&self) {
        let mut now = self.shared.lock();
        if now.state.phase == Phase::Records {
            let mark = now.timeline.nearest(self.shared.clock.now()).into();
            now.marks.push(mark);
        }
    }

    /// The person said something to openctrl itself, and that does not belong in the video. It is cut out when it is opened, and one
    /// word brings it back. Say this before the order is carried out. For a pause and for the end `to` is now, so that the moment that
    /// openctrl needed to understand them goes as well.
    pub fn own_command(&self, from: Instant, to: Instant) {
        let at = |moment| self.shared.clock.at(moment).unwrap_or_default();
        let mut now = self.shared.lock();
        let part = now.timeline.part(at(from), at(to));
        if !part.is_empty() {
            now.own_commands.push(part);
        }
    }

    /// The person has hidden another app, or shows one again. It counts from the next look at the windows on.
    pub fn set_rules(&self, rules: &Rules) {
        self.shared.lock().rules = rules.clone();
    }

    /// Until it is over.
    pub fn wait(mut self) -> Over {
        self.join();
        match self.shared.state().phase {
            Phase::Over(over) => over,
            // Nobody gets here, because the thread says it before it ends.
            _ => Over::Nothing(None),
        }
    }

    fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join(); // what there is to say stands in the state
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop();
        self.join();
    }
}

/// What the app, the worker and the one who looks at the windows all know.
pub(super) struct Shared {
    pub clock: Clock,
    pub signal: Signal,
    now: Mutex<Now>,
    has_ended: Condvar,
}

pub(super) struct Now {
    pub state: State,
    pub timeline: Timeline,
    pub rules: Rules,
    pub own_commands: Vec<Part>,
    pub marks: Vec<Millis>,
    pub is_unwanted: bool,
    /// As soon as there is one.
    pub folder: Option<PathBuf>,
    /// The end of the countdown, by the clock.
    begins: Duration,
    /// Why and when.
    end: Option<(End, Duration)>,
    /// When something was heard the last time.
    heard: [Duration; 2],
}

/// A sound that comes no more has no loudness either.
const QUIET_AFTER: Duration = Duration::from_millis(300);

impl Shared {
    fn new(with: With, rules: &Rules, wait: Duration, signal: &Signal) -> Shared {
        let clock = Clock::start();
        // What it is gets known when the window was found.
        let state = State::new(Default::default(), with, 0);
        Shared {
            clock,
            signal: signal.clone(),
            now: Mutex::new(Now {
                state,
                timeline: Timeline::default(),
                rules: rules.clone(),
                own_commands: Vec::new(),
                marks: Vec::new(),
                is_unwanted: false,
                folder: None,
                begins: clock.now() + wait,
                end: None,
                heard: [Duration::ZERO; 2],
            }),
            has_ended: Condvar::new(),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self) -> State {
        let at = self.clock.now();
        let now = self.lock();
        let mut state = now.state.clone();
        if let Phase::GetsReady(seconds) = &mut state.phase {
            let left = now.begins.saturating_sub(at).as_millis();
            *seconds = u32::try_from(left.div_ceil(1_000)).unwrap_or(u32::MAX);
        }
        state.length = now.timeline.length(at).into();
        let is_heard = |at_last: Duration| {
            state.phase != Phase::Paused && at.saturating_sub(at_last) < QUIET_AFTER
        };
        let [voice, computer] = now.heard.map(is_heard);
        state.voice *= f32::from(u8::from(voice));
        state.computer *= f32::from(u8::from(computer));
        state
    }

    /// Begins if the countdown is over. False if it is not, or if it has begun before.
    pub fn begin(&self) -> bool {
        let at = self.clock.now();
        let mut now = self.lock();
        let begins = at >= now.begins && now.end.is_none() && !now.timeline.has_begun();
        if begins {
            now.timeline.go_on(at);
            now.state.phase = Phase::Records;
        }
        begins
    }

    /// Nothing that happens from now on is in the recording. Only the first reason counts.
    pub fn end(&self, why: End) -> bool {
        let at = self.clock.now();
        let mut now = self.lock();
        let is_new = now.end.is_none();
        if is_new {
            now.end = Some((why, at));
            now.timeline.end(at);
            now.state.phase = Phase::Ends;
        }
        drop(now);
        self.has_ended.notify_all();
        is_new
    }

    pub fn ended(&self) -> Option<(End, Duration)> {
        self.lock().end
    }

    /// Returns early if the recording ends.
    pub fn sleep(&self, limit: Duration) {
        let goes_on = |now: &mut Now| now.end.is_none();
        let _ = self
            .has_ended
            .wait_timeout_while(self.lock(), limit, goes_on);
    }

    pub fn heard(&self, track: Track, loudness: f32) {
        let at = self.clock.now();
        let mut now = self.lock();
        match track {
            Track::Voice => (now.heard[0], now.state.voice) = (at, loudness),
            Track::Computer => (now.heard[1], now.state.computer) = (at, loudness),
        }
    }

    /// It goes on without this one, and the person is told, but only once.
    pub fn lose(&self, source: Source, why: String) {
        let mut now = self.lock();
        let with = &mut now.state.with;
        let was_there = match source {
            Source::Screen => return,
            Source::Voice => &mut with.my_voice,
            Source::Computer => &mut with.computer,
            Source::Camera => &mut with.camera,
            Source::Pointer => &mut with.pointer,
        };
        let is_new = std::mem::take(was_there);
        drop(now);
        if is_new {
            self.note(source, why);
        }
    }

    pub fn note(&self, about: Source, words: String) {
        self.lock().state.notes.push(Note { about, words });
    }
}

/// If the worker ends in a way that nobody thought of, the sign must not say that it still records.
struct Last(Arc<Shared>);

impl Drop for Last {
    fn drop(&mut self) {
        if !self.0.lock().state.is_running() {
            return;
        }
        self.0.end(End::Broken);
        let mut now = self.0.lock();
        now.state.phase = Phase::Over(match now.folder.clone() {
            Some(folder) => Over::Kept(folder, End::Broken),
            None => Over::Nothing(Some(End::Broken.in_words().into())),
        });
    }
}
