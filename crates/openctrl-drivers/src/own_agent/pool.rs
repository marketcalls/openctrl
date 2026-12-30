//! The programs of an agent that run. One answers one request, and the next one is started before it is needed.

use super::words::Part;
use super::{AgentKind, acp, claude_code, codex, home, tool::Tool};
use openctrl_core::ai::{Thought, Usage};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long one waits for a request. It needs about 130 MB.
const KEEP: Duration = Duration::from_secs(120);
const SWEEP: Duration = Duration::from_secs(10);
/// For different ways to think. More would only fill the memory.
const MOST: usize = 2;
/// How long one may take to end by itself.
const TO_END: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 2000 });

/// What has to be known before one is started.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct How {
    pub(super) model: String,
    pub(super) thought: Thought,
    pub(super) rules: String,
    /// What the tool of openctrl takes, for an agent that gets one.
    pub(super) steps: Value,
}

type Start = dyn Fn(&How) -> Result<Running, String> + Send + Sync;

pub(super) struct Pool {
    start: Box<Start>,
    ready: Mutex<Ready>,
    keep: Duration,
}

#[derive(Default)]
struct Ready {
    waiting: Vec<(How, Instant, Running)>,
    last: Option<How>,
    is_swept: bool,
}

impl Pool {
    /// Tasks come and go, and the one that waits is for all of them.
    pub(super) fn of(kind: AgentKind, program: &Path, folder: &Path) -> Arc<Pool> {
        type All = Mutex<HashMap<(AgentKind, PathBuf, PathBuf), Arc<Pool>>>;
        static ALL: LazyLock<All> = LazyLock::new(Mutex::default);
        let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
        let whose = (kind, program.to_path_buf(), folder.to_path_buf());
        let new = || {
            let (program, folder) = (program.to_path_buf(), folder.to_path_buf());
            Pool::new(
                move |how| {
                    let command = home::command(&program, &folder)?;
                    match kind {
                        AgentKind::ClaudeCode => claude_code::start(command, how, &folder),
                        AgentKind::Codex => codex::start(command, how, &folder),
                        _ => acp::start(kind, command, how, &folder),
                    }
                },
                KEEP,
            )
        };
        all.entry(whose).or_insert_with(new).clone()
    }

    pub(super) fn new(
        start: impl Fn(&How) -> Result<Running, String> + Send + Sync + 'static,
        keep: Duration,
    ) -> Arc<Pool> {
        Arc::new(Pool {
            start: Box::new(start),
            ready: Mutex::default(),
            keep,
        })
    }

    fn ready(&self) -> MutexGuard<'_, Ready> {
        self.ready.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The one that waits, or a new one.
    pub(super) fn take(&self, how: &How) -> Result<Running, String> {
        loop {
            let waiting = {
                let mut ready = self.ready();
                let place = ready.waiting.iter().position(|(its, ..)| its == how);
                place.map(|place| ready.waiting.remove(place).2)
            };
            let Some(mut running) = waiting else {
                return (self.start)(how);
            };
            if running.is_alive() {
                return Ok(running);
            }
        }
    }

    /// One more for the next request. Returns at once.
    pub(super) fn prepare(self: &Arc<Self>, how: How) {
        self.remember(how.clone());
        let pool = self.clone();
        // If there is no thread for it, the next request is a little slower.
        let _ = thread::Builder::new().spawn(move || pool.start_one(how));
    }

    /// What the next one probably needs.
    pub(super) fn remember(&self, how: How) {
        self.ready().last = Some(how);
    }

    /// The same as the last time, if it was for this model.
    pub(super) fn prepare_again(self: &Arc<Self>, model: &str) {
        let last = self.ready().last.clone();
        if let Some(how) = last.filter(|how| how.model == model) {
            self.prepare(how);
        }
    }

    fn has(&self, how: &How) -> bool {
        let ready = self.ready();
        ready.waiting.iter().any(|(its, ..)| its == how)
    }

    fn start_one(self: Arc<Self>, how: How) {
        if self.has(&how) {
            return;
        }
        let Ok(running) = (self.start)(&how) else {
            return; // The next request tries it too, and says why.
        };
        let mut too_many = vec![];
        let sweeps = {
            let mut ready = self.ready();
            ready.waiting.push((how, Instant::now(), running));
            while ready.waiting.len() > MOST {
                too_many.push(ready.waiting.remove(0));
            }
            !std::mem::replace(&mut ready.is_swept, true)
        };
        drop(too_many);
        if sweeps {
            self.sweep();
        }
    }

    /// Until nobody waits any more.
    fn sweep(&self) {
        loop {
            thread::sleep(SWEEP.min(self.keep));
            let mut ready = self.ready();
            let waiting = std::mem::take(&mut ready.waiting);
            let (old, young) = waiting
                .into_iter()
                .partition(|(_, since, _)| since.elapsed() >= self.keep);
            ready.waiting = young;
            ready.is_swept = !ready.waiting.is_empty();
            let goes_on = ready.is_swept;
            drop(ready);
            let old: Vec<_> = old;
            drop(old);
            if !goes_on {
                return;
            }
        }
    }

    #[cfg(test)]
    pub(super) fn waiting(&self) -> usize {
        self.ready().waiting.len()
    }
}

/// How one agent is talked to.
pub(super) trait Wire: Send {
    /// What it has to be sent after this line, if anything.
    fn answer(&mut self, line: &Value) -> Option<Value>;
    /// Nothing if it is not ready for a request yet.
    fn request(&mut self, parts: &[Part], thought: Thought) -> Option<Value>;
    /// Ends the reply that it is writing.
    fn enough(&self) -> Vec<Value>;
    /// What this program has used so far, if this line tells.
    fn used(&mut self, line: &Value) -> Option<Usage>;
}

/// The way to the program. Once it is closed, the program hears that nobody asks any more, and ends.
#[derive(Clone)]
struct Input(Arc<Mutex<Option<Sender<Value>>>>);

impl Input {
    fn line(&self) -> MutexGuard<'_, Option<Sender<Value>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// If it does not arrive, the program is gone, and that shows at the end of its lines.
    fn send(&self, line: Value) {
        if let Some(sender) = &*self.line() {
            let _ = sender.send(line);
        }
    }

    fn close(&self) {
        *self.line() = None;
    }
}

pub(super) struct Running {
    /// What it says. The end of it is the end of the program.
    pub(super) lines: Receiver<Value>,
    input: Input,
    wire: Arc<Mutex<Box<dyn Wire>>>,
    child: Option<Child>,
    used: Arc<Mutex<Usage>>,
    /// Ends when the program has said everything.
    over: Receiver<()>,
    pub(super) kind: Option<AgentKind>,
    /// What the agent can call. It is there for as long as the program is needed.
    pub(super) tool: Option<Tool>,
    /// What it writes down while it works, also what was on the screen. Deleted as soon as it has ended.
    pub(super) leaves: Option<PathBuf>,
}

impl Running {
    pub(super) fn start(
        command: Command,
        wire: impl Wire + 'static,
        first: Vec<Value>,
    ) -> Result<Running, String> {
        let cannot = |error: std::io::Error| format!("could not be started: {error}");
        let mut child = begin(command).map_err(cannot)?;
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let (send, to_send) = channel::<Value>();
        let mut input = input.ok_or("could not be asked")?;
        // It may not read at once, and a large picture does not fit into the line to it. Nobody may be stuck there.
        let write = move || {
            for line in to_send {
                let text = format!("{line}\n");
                if input.write_all(text.as_bytes()).is_err() || input.flush().is_err() {
                    return;
                }
            }
        };
        thread::Builder::new().spawn(write).map_err(cannot)?;
        for line in first {
            let _ = send.send(line);
        }
        let output = BufReader::new(output.ok_or("could not be heard")?);
        let lines = output.split(b'\n').map_while(Result::ok);
        let lines = lines.filter_map(|line| serde_json::from_slice(&line).ok());
        let mut running = Running::with(send, lines, Box::new(wire));
        running.child = Some(child);
        Ok(running)
    }

    pub(super) fn with(
        input: Sender<Value>,
        lines: impl IntoIterator<Item = Value> + Send + 'static,
        wire: Box<dyn Wire>,
    ) -> Running {
        let input = Input(Arc::new(Mutex::new(Some(input))));
        let wire = Arc::new(Mutex::new(wire));
        let used = Arc::<Mutex<Usage>>::default();
        let (say, said) = channel();
        let (goes_on, over) = channel();
        let (to_it, its, count) = (input.clone(), wire.clone(), used.clone());
        // Also while nobody asks yet, so that it is ready when somebody does. And to the end, because what was used is told there.
        let hear = move || {
            let _goes_on: Sender<()> = goes_on;
            for line in lines {
                let mut wire = its.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(used) = wire.used(&line) {
                    *count.lock().unwrap_or_else(PoisonError::into_inner) = used;
                }
                if let Some(answer) = wire.answer(&line) {
                    to_it.send(answer);
                }
                drop(wire);
                let _ = say.send(line);
            }
        };
        // Without a thread, there are no lines, and that counts as an agent that ended.
        let _ = thread::Builder::new().spawn(hear);
        Running {
            lines: said,
            input,
            wire,
            child: None,
            used,
            over,
            kind: None,
            tool: None,
            leaves: None,
        }
    }

    fn wire(&self) -> MutexGuard<'_, Box<dyn Wire>> {
        self.wire.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_alive(&mut self) -> bool {
        match &mut self.child {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => true,
        }
    }

    /// Whether the request is on its way.
    pub(super) fn ask(&self, parts: &[Part], thought: Thought) -> bool {
        let line = self.wire().request(parts, thought);
        let is_ready = line.is_some();
        if let Some(line) = line {
            self.input.send(line);
        }
        is_ready
    }

    /// Goes on counting until the program ends, also if nobody listens any more.
    pub(super) fn used(&self) -> Arc<Mutex<Usage>> {
        self.used.clone()
    }
}

/// Whoever is not needed any more ends by itself, or is ended after a moment. Nobody waits for that.
impl Drop for Running {
    fn drop(&mut self) {
        let enough = self.wire().enough();
        for line in enough {
            self.input.send(line);
        }
        self.input.close();
        let leaves = self.leaves.take();
        let Some(mut child) = self.child.take() else {
            return delete(leaves);
        };
        let (_, none) = channel();
        let over = std::mem::replace(&mut self.over, none);
        let end = move || {
            let _ = over.recv_timeout(TO_END);
            end_all(&mut child);
            delete(leaves);
        };
        let _ = thread::Builder::new().spawn(end);
    }
}

/// Some systems keep a file for a moment after its program has ended.
fn delete(folder: Option<PathBuf>) {
    let Some(folder) = folder else { return };
    for _ in 0..20 {
        if fs::remove_dir_all(&folder).is_ok() || !folder.exists() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// So that everything that it starts can be ended with it.
fn begin(mut command: Command) -> std::io::Result<Child> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command.spawn()
}

/// The program and what it started. Some of these programs are only a script that starts the real one.
fn end_all(child: &mut Child) {
    let number = child.id();
    let mut end = if cfg!(windows) {
        let mut end = Command::new("taskkill");
        end.args(["/T", "/F", "/PID", &number.to_string()]);
        end
    } else {
        let mut end = Command::new("/bin/kill");
        end.args(["-KILL", "--", &format!("-{number}")]);
        end
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        end.creation_flags(super::home::NO_WINDOW);
    }
    // Its number stays taken until somebody waits for it, so this never meets another program.
    let nothing = std::process::Stdio::null;
    let _ = end
        .stdin(nothing())
        .stdout(nothing())
        .stderr(nothing())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}
