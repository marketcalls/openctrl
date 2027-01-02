//! The app's side of the helper: starts it, sends the sound, passes on the words, and ends it.

use crate::engine::LOUDEST;
use crate::helper::HELPER;
use crate::language::Language;
use crate::store::Installed;
use crate::wire::{Answer, MOST_SAMPLES, Request, send};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SendError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{env, fmt, io, thread};

/// What the app hears back about one recording.
#[derive(PartialEq)]
pub enum Heard {
    /// The model is loaded. What was said before is not lost.
    Ready,
    /// Nobody speaks, and the voice sounds as if the sentence is over, or as if the person goes on. Only a small model says this,
    /// and not for every pause. It counts until somebody speaks again.
    Pause { finished: bool },
    /// All words so far. The next time, the last ones may be others.
    SoFar(String),
    /// What the whole text means in English, directly before it. Only a service says this, and only of another language.
    English(String),
    /// Directly before the text as well: it is only a translation into English, because the words themselves got lost. With the
    /// language that was spoken, as in "Hindi" or "another language".
    Translated(String),
    /// The whole text in one line, and the last message. Empty if nobody spoke.
    Final(String),
    /// The last message too. The words so far are all there is.
    Lost(Lost),
}

/// Why a recording ended without its text. The next one starts with a new helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// The files are damaged, there is too little memory, or the model does not know the language.
    CannotLoad,
    Crashed,
    /// It was too slow, so it was ended.
    NoAnswer,
    /// Only with a service, as all that follow: it does not take the key.
    KeyRefused,
    /// The person has to pay the service first.
    NoCredit,
    /// It gets more from this account at the moment than it takes.
    TooMany,
    /// It can be reached, but has a fault, or says something that makes no sense.
    Broken,
    /// It cannot be reached.
    Offline,
    /// openctrl has no key for it, so nobody has asked it.
    NoKey,
    /// The same, because the system does not give the key away.
    KeyLocked,
}

/// Never shows what was said, so it cannot get into a log this way.
impl fmt::Debug for Heard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Heard::Ready => write!(f, "Ready"),
            Heard::Pause { finished } => write!(f, "Pause(finished: {finished})"),
            Heard::SoFar(text) => write!(f, "SoFar({} bytes)", text.len()),
            Heard::English(text) => write!(f, "English({} bytes)", text.len()),
            Heard::Translated(language) => write!(f, "Translated({language})"),
            Heard::Final(text) => write!(f, "Final({} bytes)", text.len()),
            Heard::Lost(why) => write!(f, "Lost({why:?})"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// After the last recording. Then the memory of the model comes back.
    pub idle: Duration,
    pub loading: Duration,
    /// For the next step of its work, not for all of it.
    pub answer: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            idle: Duration::from_secs(60),
            // A slow disk that has not seen the model since the start of the computer.
            loading: Duration::from_secs(60),
            answer: Duration::from_secs(15),
        }
    }
}

/// Listens with one model at a time. Never waits, so it can be used from the thread of the UI.
pub struct Speech {
    program: PathBuf,
    limits: Limits,
    current: Arc<Mutex<Option<Current>>>,
    count: AtomicU32,
}

/// The helper that gets the next recording.
struct Current {
    id: u32,
    folder: PathBuf,
    events: Sender<Event>,
}

/// What a helper's thread waits for.
enum Event {
    Start {
        number: u32,
        language: &'static Language,
        names: Vec<String>,
        tell: Tell,
    },
    Sound {
        number: u32,
        samples: Vec<i16>,
    },
    Finish(u32),
    Forget(u32),
    /// Another model is used from now on, or none.
    Retire,
    Answer(Answer),
    Gone,
}

type Tell = Box<dyn FnMut(Heard) + Send>;

impl Speech {
    /// The app is its own helper, see [`HELPER`].
    pub fn new() -> io::Result<Speech> {
        Ok(Speech::with(env::current_exe()?, Limits::default()))
    }

    /// With another program as the helper, or other limits. For tests and measurements.
    pub fn with(program: impl Into<PathBuf>, limits: Limits) -> Speech {
        Speech {
            program: program.into(),
            limits,
            current: Arc::default(),
            count: AtomicU32::new(0),
        }
    }

    /// Begins a recording. Starts the helper if none runs, and the sound is kept until its model is loaded.
    ///
    /// `names` are what the person may well say, such as the apps that they have. A small model understands them better then.
    ///
    /// `tell` is called on another thread, and nothing more comes after [`Heard::Final`] or [`Heard::Lost`]. The words belong
    /// into no log.
    pub fn listen(
        &self,
        model: &Installed,
        language: &'static Language,
        names: &[String],
        mut tell: impl FnMut(Heard) + Send + 'static,
    ) -> Recording {
        let number = self.count.fetch_add(1, Ordering::Relaxed);
        // Before a helper loads hundreds of megabytes for nothing.
        if !model.model().knows(language) {
            tell(Heard::Lost(Lost::CannotLoad));
            return Recording::new(number, channel().0);
        }
        let mut start = Event::Start {
            number,
            language,
            names: names.to_vec(),
            tell: Box::new(tell),
        };
        let mut current = lock(&self.current);
        // A second try, in case the thread of the helper is gone without a word.
        for _ in 0..2 {
            let events = match &*current {
                Some(now) if now.folder == model.folder() => now.events.clone(),
                _ => self.begin(&mut current, number, model),
            };
            match events.send(start) {
                Ok(()) => return Recording::new(number, events),
                Err(SendError(back)) => start = back,
            }
            *current = None;
        }
        drop(current);
        if let Event::Start { mut tell, .. } = start {
            tell(Heard::Lost(Lost::CannotLoad));
        }
        Recording::new(number, channel().0)
    }

    fn begin(&self, current: &mut Option<Current>, id: u32, model: &Installed) -> Sender<Event> {
        let (events, receiver) = channel();
        let folder = model.folder().to_path_buf();
        let files = model.files();
        let next = Current {
            id,
            folder: folder.clone(),
            events: events.clone(),
        };
        if let Some(before) = current.replace(next) {
            let _ = before.events.send(Event::Retire);
        }
        let (program, limits) = (self.program.clone(), self.limits);
        let (current, myself) = (self.current.clone(), events.clone());
        let run = move || {
            let mut runner = Runner {
                id,
                limits,
                current,
                events: receiver,
                waiting: None,
                helper: None,
                ready: false,
                retired: false,
                owed: 0,
                since: Instant::now(),
                open: Vec::new(),
            };
            let files = files.iter().flatten();
            match Process::start(&program, &folder, files, myself) {
                Ok(helper) => {
                    runner.helper = Some(helper);
                    runner.run();
                }
                Err(_) => runner.end(Lost::CannotLoad),
            }
        };
        // Without a thread nobody has the receiver, and the caller sees that.
        let _ = thread::Builder::new().name("speech".into()).spawn(run);
        events
    }
}

impl Drop for Speech {
    fn drop(&mut self) {
        if let Some(now) = lock(&self.current).take() {
            let _ = now.events.send(Event::Retire);
        }
    }
}

/// One recording. Dropping it before [`Recording::finish`] cancels it, and nothing more is told.
pub struct Recording {
    number: u32,
    events: Sender<Event>,
    finished: AtomicBool,
}

impl Recording {
    fn new(number: u32, events: Sender<Event>) -> Recording {
        Recording {
            number,
            events,
            finished: AtomicBool::new(false),
        }
    }

    /// Takes one channel with [`SAMPLES_A_SECOND`](crate::SAMPLES_A_SECOND), between -1 and 1. Quiet around it is not needed.
    pub fn hear(&self, samples: &[f32]) {
        if self.finished.load(Ordering::Relaxed) {
            return;
        }
        for samples in samples.chunks(MOST_SAMPLES) {
            // The conversion keeps to the limits by itself, and takes what is no number for silence.
            let samples = samples.iter().map(|one| (one * LOUDEST).round() as i16);
            let _ = self.events.send(Event::Sound {
                number: self.number,
                samples: samples.collect(),
            });
        }
    }

    /// The person is done. The final text comes to `tell`.
    pub fn finish(&self) {
        if !self.finished.swap(true, Ordering::Relaxed) {
            let _ = self.events.send(Event::Finish(self.number));
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if !*self.finished.get_mut() {
            let _ = self.events.send(Event::Forget(self.number));
        }
    }
}

fn lock(current: &Mutex<Option<Current>>) -> MutexGuard<'_, Option<Current>> {
    current.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Works with one helper from its start to its end, on a thread of its own.
struct Runner {
    id: u32,
    limits: Limits,
    current: Arc<Mutex<Option<Current>>>,
    events: Receiver<Event>,
    /// Came just when the helper was about to end.
    waiting: Option<Event>,
    helper: Option<Process>,
    ready: bool,
    retired: bool,
    /// How many answers have to come.
    owed: usize,
    /// The last answer, or the first question after a time without any.
    since: Instant,
    open: Vec<Open>,
}

struct Open {
    number: u32,
    tell: Tell,
    finished: bool,
    words: String,
}

/// What a wait was for.
enum Wait {
    Answer(Duration),
    Work(Duration),
    /// The person speaks.
    Sound,
}

impl Runner {
    fn run(mut self) {
        loop {
            let wait = self.wait();
            let left = |limit: Duration| limit.saturating_sub(self.since.elapsed());
            let event = match (self.waiting.take(), &wait) {
                (Some(event), _) => Some(event),
                (None, Wait::Answer(limit) | Wait::Work(limit)) => {
                    self.events.recv_timeout(left(*limit)).ok()
                }
                (None, Wait::Sound) => self.events.recv().ok(),
            };
            let result = match (event, wait) {
                (Some(event), _) => self.on(event),
                (None, Wait::Answer(_)) => Err(Lost::NoAnswer),
                (None, _) if self.nobody_came() => return,
                (None, _) => Ok(()),
            };
            if let Err(why) = result {
                return self.end(why);
            }
        }
    }

    fn wait(&self) -> Wait {
        if self.open.is_empty() && self.retired {
            Wait::Work(Duration::ZERO)
        } else if !self.ready {
            Wait::Answer(self.limits.loading)
        } else if self.owed > 0 {
            Wait::Answer(self.limits.answer)
        } else if self.open.is_empty() {
            Wait::Work(self.limits.idle)
        } else {
            Wait::Sound
        }
    }

    fn on(&mut self, event: Event) -> Result<(), Lost> {
        if self.owed == 0 && self.ready {
            self.since = Instant::now();
        }
        match event {
            Event::Start {
                number,
                language,
                names,
                mut tell,
            } => {
                if self.ready {
                    tell(Heard::Ready);
                }
                self.open.push(Open {
                    number,
                    tell,
                    finished: false,
                    words: String::new(),
                });
                self.ask(&Request::Start {
                    number,
                    language: language.code.into(),
                    names,
                });
            }
            Event::Sound { number, samples } => {
                if self.listening(number).is_some() {
                    self.owed += 1;
                    self.ask(&Request::Sound { number, samples });
                }
            }
            Event::Finish(number) => {
                if let Some(open) = self.listening(number) {
                    open.finished = true;
                    self.owed += 1;
                    self.ask(&Request::Finish { number });
                }
            }
            Event::Forget(number) => {
                if self.close(number).is_some() {
                    self.ask(&Request::Forget { number });
                }
            }
            Event::Retire => self.retired = true,
            Event::Answer(answer) => return self.answered(answer),
            Event::Gone if self.ready => return Err(Lost::Crashed),
            Event::Gone => return Err(Lost::CannotLoad),
        }
        Ok(())
    }

    fn answered(&mut self, answer: Answer) -> Result<(), Lost> {
        self.since = Instant::now();
        match answer {
            Answer::Ready => {
                self.ready = true;
                for open in &mut self.open {
                    (open.tell)(Heard::Ready);
                }
            }
            Answer::CannotLoad => return Err(Lost::CannotLoad),
            Answer::Pause { number, finished } => {
                let mut open = self.open.iter_mut();
                if let Some(open) = open.find(|open| open.number == number) {
                    (open.tell)(Heard::Pause { finished });
                }
            }
            Answer::SoFar { number, text } => {
                self.owed = self.owed.checked_sub(1).ok_or(Lost::Crashed)?;
                let mut open = self.open.iter_mut();
                if let Some(open) = open.find(|open| open.number == number)
                    && open.words != text
                {
                    open.words.clone_from(&text);
                    (open.tell)(Heard::SoFar(text));
                }
            }
            Answer::Final { number, text } => {
                self.owed = self.owed.checked_sub(1).ok_or(Lost::Crashed)?;
                if let Some(mut open) = self.close(number) {
                    (open.tell)(Heard::Final(text));
                }
            }
        }
        Ok(())
    }

    /// The recording, unless it is finished, cancelled or from somewhere else.
    fn listening(&mut self, number: u32) -> Option<&mut Open> {
        let mut open = self.open.iter_mut();
        open.find(|open| open.number == number && !open.finished)
    }

    fn close(&mut self, number: u32) -> Option<Open> {
        let place = self.open.iter().position(|open| open.number == number)?;
        Some(self.open.remove(place))
    }

    fn ask(&self, request: &Request) {
        if let Some(helper) = &self.helper {
            // If it is gone, that is noticed where its answers come from.
            let _ = helper.to.send(request.to_bytes());
        }
    }

    /// Whoever begins a recording holds the same lock, so none can come in between.
    fn nobody_came(&mut self) -> bool {
        let mut current = lock(&self.current);
        self.waiting = self.events.try_recv().ok();
        if self.waiting.is_none() {
            current.take_if(|now| now.id == self.id);
        }
        self.waiting.is_none()
    }

    fn end(mut self, why: Lost) {
        lock(&self.current).take_if(|now| now.id == self.id);
        self.helper = None;
        for mut open in self.open {
            (open.tell)(Heard::Lost(why));
        }
        // What was begun in the last moment.
        for event in self.events.try_iter() {
            if let Event::Start { mut tell, .. } = event {
                tell(Heard::Lost(why));
            }
        }
    }
}

/// Ends with a kill, because it has nothing to keep.
struct Process {
    child: Child,
    to: Sender<Vec<u8>>,
}

impl Process {
    /// `files` are those of a small model, and none for a large one.
    fn start<'a>(
        program: &Path,
        folder: &Path,
        files: impl Iterator<Item = &'a PathBuf>,
        events: Sender<Event>,
    ) -> io::Result<Process> {
        let mut command = Command::new(program);
        command.arg(HELPER).arg(folder).args(files);
        // The engine writes there what it likes, so nobody gets to see it.
        command.stderr(Stdio::null());
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let (to, messages) = channel::<Vec<u8>>();
        let mut helper = Process {
            child: command.spawn()?,
            to,
        };
        let (input, output) = (helper.child.stdin.take(), helper.child.stdout.take());
        let (Some(mut input), Some(output)) = (input, output) else {
            return Err(io::ErrorKind::BrokenPipe.into());
        };
        // Writing waits while the helper is busy, so it has a thread of its own. So does reading.
        thread::Builder::new().spawn(move || {
            let mut messages = messages.iter();
            while messages
                .next()
                .is_some_and(|message| send(&mut input, &message).is_ok())
            {}
        })?;
        thread::Builder::new().spawn(move || {
            let mut output = BufReader::new(output);
            while let Ok(answer) = Answer::read(&mut output) {
                if events.send(Event::Answer(answer)).is_err() {
                    return;
                }
            }
            let _ = events.send(Event::Gone);
        })?;
        Ok(helper)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
