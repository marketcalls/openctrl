//! What the app holds while it records. Everything is done on threads of their own, so all of this returns at once.

use super::clock::Clock;
use super::source::Sources;
use super::{Trouble, system, worker};
use openctrl_core::film::{
    Asker, Course, During, End, Note, Over, Part, Phase, Record, Source, State, Track, What, With,
};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{self, Signal};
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
    /// **Only for the word or the click of the person.** For everybody else and with the rules of a coding agent it refuses. `among` is the folder with all recordings. A stopped signal ends the recording as
    /// [`stop`](Recorder::stop) does, and a paused one does not, because then the person only uses their mouse.
    pub fn start(
        asker: Asker,
        record: &Record,
        devices: &Devices,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble> {
        Recorder::with(
            Arc::new(system::System::new()),
            asker,
            record,
            devices,
            rules,
            among,
            signal,
        )
    }

    pub(super) fn with(
        sources: Arc<dyn Sources>,
        asker: Asker,
        record: &Record,
        devices: &Devices,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble> {
        if asker != Asker::Person || rules.agent.is_some() {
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
                let over = worker::record(&shared, &sources, &job);
                shared.is_over(over);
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

    /// What the person said to openctrl from `from` to `to`. It is carried out, and the sentence is not in the video, because it is cut
    /// out when that is opened. One word brings it back. False if it changes nothing: then they said it in their video.
    pub fn said(&self, what: During, from: Instant, to: Instant) -> bool {
        let [from, to] = [from, to].map(|it| self.shared.clock.at(it).unwrap_or_default());
        self.shared
            .change(|course, now| course.said(what, from, to, now))
    }

    /// From this moment on nothing is recorded, until [`go_on`](Recorder::go_on).
    pub fn pause(&self) {
        self.shared.change(Course::pause);
    }

    pub fn go_on(&self) {
        self.shared.change(Course::go_on);
    }

    /// Ends it and keeps what was recorded. During the countdown nothing is left of it.
    pub fn stop(&self) {
        self.shared.end(End::Stopped);
    }

    /// Ends it, and the person wants nothing of it. The app gives the folder to [`to_trash`](super::to_trash) afterwards.
    pub fn throw_away(&self) {
        self.shared.change(Course::throw_away);
    }

    /// Notes this place, for "cut out everything up to the second mark".
    pub fn mark(&self) {
        self.shared.change(Course::mark);
    }

    /// The person said something to openctrl that is no [`During`], such as "hide this app". See [`Course::own_command`].
    pub fn own_command(&self, from: Instant, to: Instant) -> bool {
        let at = |moment| self.shared.clock.at(moment).unwrap_or_default();
        self.shared.lock().course.own_command(at(from), at(to))
    }

    /// All of them. Those that were understood only after the end are not in the files.
    pub fn own_commands(&self) -> Vec<Part> {
        self.shared.lock().course.own_commands().to_vec()
    }

    /// The person has hidden another app, or shows one again. It counts from the next look at the windows on.
    pub fn set_rules(&self, rules: &Rules) {
        self.shared.lock().rules = rules.clone();
    }

    /// Until it is over, and its files are complete. Others can go on using it meanwhile.
    pub fn wait(&self) -> Over {
        let goes_on = |now: &mut Now| now.state.is_running();
        let now = self.shared.changes.wait_while(self.shared.lock(), goes_on);
        let now = now.unwrap_or_else(PoisonError::into_inner);
        match &now.state.phase {
            Phase::Over(over) => over.clone(),
            _ => Over::Nothing(None), // nobody gets here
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
    /// Somebody gave an order, or everything is over.
    changes: Condvar,
}

pub(super) struct Now {
    /// Its phase is the one of the course, until the thread says that everything is over.
    pub state: State,
    pub course: Course,
    pub rules: Rules,
    /// As soon as there is one.
    pub folder: Option<PathBuf>,
    /// When something was heard the last time.
    heard: [Duration; 2],
}

/// A sound that comes no more has no loudness either.
const QUIET_AFTER: Duration = Duration::from_millis(300);

impl Shared {
    pub fn new(with: With, rules: &Rules, wait: Duration, signal: &Signal) -> Shared {
        let clock = Clock::start();
        // What it is gets known when the window was found.
        let state = State::new(Default::default(), with, 0);
        Shared {
            clock,
            signal: signal.clone(),
            now: Mutex::new(Now {
                state,
                course: Course::new(clock.now() + wait),
                rules: rules.clone(),
                folder: None,
                heard: [Duration::ZERO; 2],
            }),
            changes: Condvar::new(),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self) -> State {
        let at = self.clock.now();
        let now = self.lock();
        let mut state = now.state.clone();
        if state.is_running() {
            state.phase = now.course.phase(at);
        }
        state.length = now.course.length(at).into();
        state.paused = now.course.rests(at).into();
        state.marks = now.course.marks().len();
        let is_heard = |at_last: Duration| {
            state.phase != Phase::Paused && at.saturating_sub(at_last) < QUIET_AFTER
        };
        let [voice, computer] = now.heard.map(is_heard);
        state.voice *= f32::from(u8::from(voice));
        state.computer *= f32::from(u8::from(computer));
        state
    }

    /// Whether something is different now. Everybody who waits hears about an end.
    fn change(&self, change: impl FnOnce(&mut Course, Duration) -> bool) -> bool {
        let at = self.clock.now();
        let is_new = change(&mut self.lock().course, at);
        self.changes.notify_all();
        is_new
    }

    /// Nothing more comes, and nobody writes any more.
    fn is_over(&self, over: Over) {
        self.lock().state.phase = Phase::Over(over);
        self.changes.notify_all();
    }

    /// Begins if the countdown is over. False if it is not, or if it has begun before.
    pub fn begin(&self) -> bool {
        self.change(Course::begin)
    }

    /// Nothing that happens from now on is in the recording. Only the first reason counts.
    pub fn end(&self, why: End) -> bool {
        self.change(|course, now| course.end(why, now))
    }

    /// Only "stop" ends it. A pause means that the person uses their mouse, and that belongs in the video.
    pub fn heed_the_signal(&self) {
        if self.signal.check() == Err(screen::Trouble::Stopped) {
            self.end(End::Stopped);
        }
    }

    /// Ends it if its time is up, or the room on the disk.
    pub fn end_in_time(&self, room: Option<u64>) {
        self.change(|course, now| course.end_in_time(now, room));
    }

    pub fn ended(&self) -> Option<(End, Duration)> {
        self.lock().course.ended()
    }

    /// Returns early if the recording ends.
    pub fn sleep(&self, limit: Duration) {
        let goes_on = |now: &mut Now| now.course.ended().is_none();
        let _ = self.changes.wait_timeout_while(self.lock(), limit, goes_on);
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
        let is_new = self.set_there(source, false);
        if is_new {
            self.note(source, why);
        }
    }

    /// It gives something again, and the person is told if they thought that it was lost.
    pub fn find(&self, source: Source, words: String) {
        let is_new = self.set_there(source, true);
        if is_new {
            self.note(source, words);
        }
    }

    /// Whether the sign said something else before. Without the screen nothing is recorded, so nobody says that it is there.
    fn set_there(&self, source: Source, is_there: bool) -> bool {
        let with = &mut self.lock().state.with;
        let was_there = match source {
            Source::Screen => return false,
            Source::Voice => &mut with.my_voice,
            Source::Computer => &mut with.computer,
            Source::Camera => &mut with.camera,
            Source::Pointer => &mut with.pointer,
        };
        std::mem::replace(was_there, is_there) != is_there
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
        let folder = self.0.lock().folder.clone();
        self.0.is_over(match folder {
            Some(folder) => Over::Kept(folder, End::Broken),
            None => Over::Nothing(Some(End::Broken.in_words().into())),
        });
    }
}
