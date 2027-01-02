//! Lets coding agents work through openctrl. Their helper calls here, once for every tool that the agent uses. The agent thinks,
//! openctrl judges and acts, and the person sees it in the bar.

mod rest;

use super::{AGENT_THINKS, LastCall, Now, Task, Unseen, Visits, Worker, lock};
use crate::ending::Problem;
use crate::face::{Face, face};
use crate::job::can_be_undone;
use crate::pictures::idle::Idle;
use crate::services::LastAgent;
use crate::slides::{Deed, presenter};
use openctrl_core::Scene;
use openctrl_core::agent::{Call, Reply, SHOW, SPEAKS, Wants};
use openctrl_core::ai::Step;
use openctrl_core::safety::{ForAgent, Rules};
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_core::steps::{read_step, why_not};
use openctrl_core::task::{Done, Hands, Heard, Limit, Person, Visit};
use openctrl_core::touch::Typed;
use openctrl_desktop::link::{Line, Listener};
use openctrl_ui::Show;
use rest::Rest;
use serde_json::Value;
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How long a question waits for the person. Many agents give up on a tool after a minute.
const PATIENCE: Duration = Duration::from_secs(45);
/// How long one call may take, with a question at its end.
const LONGEST: Duration = Duration::from_secs(52);
/// After so long without a call, an agent is a new one. The person is asked about it again, if they want to be asked.
const FORGOTTEN: Duration = Duration::from_secs(60 * 60);
/// How often openctrl looks whether the agent has given up.
const LOOK_AGAIN: Duration = Duration::from_millis(50);
const LONGEST_NAME: usize = 40;
/// Of the steps in one call, and of the choices in a question.
const MOST: usize = 50;

const OLD: &str =
    "openctrl was updated and no longer understands this helper. Restart your coding agent.";
const SWITCHED_OFF: &str = "The person has not allowed coding agents to use openctrl. They can switch on “MCP server for \
                            coding agents” in the settings of openctrl, under “MCP”.";
const NO_PROCESS: &str = "openctrl cannot tell which program is calling, so it does nothing.";
const BUSY: &str =
    "openctrl is doing something else for the person right now. Try again a little later.";
const STARTS: &str = "openctrl is still starting. Try again a little later.";
const NOT_WANTED: &str = "The person does not want you to use openctrl. Do not try again unless they ask you to. If they \
                          changed their mind, they turn “MCP server for coding agents” off and on in the settings of openctrl.";
/// For a person who wants no questions, and so may have no hand for that switch.
const NOT_NOW: &str = "The person does not want you to go on. Do not try again unless they ask you to. At your next call, openctrl \
                       asks them once more.";
const NO_ANSWER: &str =
    "The person did not say whether you may use openctrl. Ask them to look at the openctrl bar.";

/// Shares the bar, the mouse and the keyboard with the person's own tasks.
pub struct Agents {
    task: Arc<Mutex<Task>>,
    worker: Worker,
    visits: Visits,
    /// Whether nobody can see the visits yet, because openctrl has just been started.
    unseen: Unseen,
    /// By the process of the helper. The name is nothing to rely on, because every program can use any.
    guests: Mutex<HashMap<u32, Arc<Mutex<Guest>>>>,
    /// The names of those that the person stopped and has not let go on since. An agent that was started again calls from another
    /// process, and would otherwise simply begin anew.
    stopped: Mutex<HashSet<String>>,
    /// By all of them together, for the same reason.
    done: Mutex<Done>,
    last: LastAgent,
    /// Notes what the hands of the person do between two calls. Whoever clicks somewhere while the agent thinks would otherwise get its
    /// next text there.
    between: Idle<Box<dyn Any + Send>>,
    show: Box<dyn Fn() + Send + Sync>,
    longest: Duration,
    forgotten: Duration,
    /// So long openctrl waits for more slides of an agent that has announced them.
    thinks: Duration,
}

struct Guest {
    name: String,
    may: May,
    visit: Visit,
    last: Instant,
    /// How often the person had switched off agents when they refused this one.
    times_off: u64,
}

impl Guest {
    /// Whether the person stopped the agents between two calls, after this one had worked.
    fn was_stopped(&self, at: Option<Instant>) -> bool {
        self.may.works() && at.is_some_and(|at| self.last < at)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum May {
    /// The person was not asked yet, or did not answer.
    Unknown,
    /// Nobody asks them, because they want no questions. That agents may work at all is a switch of its own.
    Unasked,
    Work,
    /// They pressed Stop or said no twice.
    Stopped,
    Never,
}

impl May {
    fn works(self) -> bool {
        matches!(self, May::Unasked | May::Work)
    }
}

/// What the agent wants, after all of it was understood.
enum Work {
    Steps(Vec<Step>),
    Ask(String, Vec<String>),
}

impl Work {
    /// Then "undo that" goes on being about what the agent did before.
    fn only_looks(&self) -> bool {
        match self {
            Work::Steps(steps) => steps.iter().all(Step::only_looks),
            Work::Ask(..) => true,
        }
    }
}

impl Agents {
    pub(super) fn new(
        task: Arc<Mutex<Task>>,
        worker: Worker,
        (visits, unseen): (Visits, Unseen),
        last: LastAgent,
        show: Box<dyn Fn() + Send + Sync>,
    ) -> Agents {
        Agents {
            task,
            worker,
            visits,
            unseen,
            guests: Mutex::default(),
            stopped: Mutex::default(),
            done: Mutex::default(),
            last,
            between: Idle::new(AGENT_THINKS),
            show,
            longest: LONGEST,
            forgotten: FORGOTTEN,
            thinks: AGENT_THINKS,
        }
    }

    /// Answers every helper that calls, until the app ends.
    pub fn serve(self: &Arc<Agents>, listener: &Listener) {
        while let Ok(mut line) = listener.accept() {
            let agents = self.clone();
            thread::spawn(move || {
                let Ok(Some(call)) = line.receive() else {
                    return;
                };
                if call == SHOW {
                    (agents.show)();
                    let _ = line.send(&crate::running::shown());
                    return;
                }
                let reply = agents.answer(&call, &line);
                let is_sent = serde_json::to_string(&reply).is_ok_and(|it| line.send(&it).is_ok());
                if !is_sent {
                    agents.was_not_heard(&line);
                }
            });
        }
    }

    /// The agent left after the last look at the line, so it does not know what was done.
    fn was_not_heard(&self, line: &Line) {
        let process = line.process();
        let guest = process.and_then(|process| lock(&self.guests).get(&process).cloned());
        if let Some(guest) = guest {
            lock(&guest).visit.was_cut_off();
        }
    }

    fn answer(&self, call: &str, line: &Line) -> Reply {
        self.try_to_answer(call, line).unwrap_or_else(|why| Reply {
            text: why,
            picture: None,
            failed: true,
        })
    }

    fn try_to_answer(&self, call: &str, line: &Line) -> Result<Reply, String> {
        let call = read(call).ok_or(OLD)?;
        let times_off = self.last.times_off(); // first, or nobody would notice a change in between
        if !self.worker.tools.agents() {
            self.between.let_go();
            return Err(SWITCHED_OFF.into());
        }
        if lock(&self.unseen).is_some() {
            return Err(STARTS.into());
        }
        let process = line.process().ok_or(NO_PROCESS)?;
        let work = understand(call.wants)?;
        let only_looks = work.only_looks();
        let _turn = match self.worker.turn.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(turn)) => turn.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(BUSY.into()),
        };
        let guest = self.guest(process, name(&call.agent));
        let mut guest = lock(&guest);
        let asks = self.worker.tools.asks();
        guest.may = self.may(&guest, asks);
        if guest.may == May::Never {
            return Err(NOT_WANTED.into());
        }
        if self.is_dictating() {
            return Err(BUSY.into());
        }
        let signal = Signal::default();
        let (number, mut face) = self.begin(&signal, &mut guest)?;
        face.asks(asks);
        guest.last = Instant::now();
        guest.visit.goes_on_after(lock(&self.done).clone());
        guest.visit.limit = Some(Limit {
            end: Instant::now() + self.longest,
            question: PATIENCE,
        });
        let app = self.worker.tools.app_of(process);
        let is_off = || self.last.times_off() != times_off;
        let (result, gone) = while_it_is_wanted(line, &signal, &is_off, || {
            self.work(&mut guest, work, app, &mut face, &signal)
        });
        *lock(&self.done) = guest.visit.done();
        if guest.may.works() {
            self.last.is(&guest.name);
        }
        let is_off = gone == Some(Gone::SwitchedOff);
        if line.is_gone() || is_off {
            guest.visit.was_cut_off();
        }
        let is_stopped = signal.check() == Err(Trouble::Stopped);
        let is_over = matches!(&result, Ok(came) if came.heard.over);
        if guest.may.works() && gone.is_none() && (is_stopped || is_over) {
            self.stops(&mut guest);
        }
        let (scene, slides, reply) = match result {
            Ok(came) => {
                let reply = Reply {
                    text: came.heard.text.as_str().into(),
                    picture: None, // None is offered yet: the ones of a visit are not covered.
                    failed: came.heard.failed,
                };
                (came.scene, came.slides, Ok(reply))
            }
            Err(Refused { scene, why }) => (*scene, None, Err(why)),
        };
        let scene = match is_stopped {
            true => done(&face, "Stopped".into()),
            false => scene,
        };
        let did = (face.progress().finished() > 0 && !only_looks).then_some(slides);
        self.end(number, scene, process, &guest, did);
        if is_off {
            self.between.let_go();
            return Err(SWITCHED_OFF.into());
        }
        reply
    }

    fn guest(&self, process: u32, name: String) -> Arc<Mutex<Guest>> {
        let stopped_at = lock(&self.task).agents_stopped;
        let mut guests = lock(&self.guests);
        guests.retain(|_, guest| {
            // One that is locked is just being answered.
            let Ok(mut guest) = guest.try_lock() else {
                return true;
            };
            // Now, because it may never call again itself, but only the same agent after a new start.
            if guest.was_stopped(stopped_at) {
                self.stops(&mut guest);
            }
            guest.last.elapsed() < self.forgotten
        });
        if let Some(guest) = guests.get(&process) {
            let known = lock(guest);
            if known.name == name {
                return guest.clone();
            }
            // Another name is no way around a stop.
            if matches!(known.may, May::Stopped | May::Never) {
                lock(&self.stopped).insert(name.clone());
            }
        }
        let guest = Arc::new(Mutex::new(Guest {
            visit: Visit::new(&name),
            name,
            may: May::Unknown,
            last: Instant::now(),
            times_off: 0,
        }));
        guests.insert(process, guest.clone());
        guest
    }

    /// What it may do from now on, also if the person has switched something in the settings since the last call.
    fn may(&self, guest: &Guest, asks: bool) -> May {
        let changed_their_mind = guest.times_off != self.last.times_off();
        match guest.may {
            May::Unknown | May::Unasked if asks => May::Unknown,
            // Only one that nobody knows yet can be the one that was stopped before. Two of them may have the same name.
            May::Unknown if lock(&self.stopped).contains(&guest.name) => May::Stopped,
            May::Unknown => May::Unasked,
            // Without questions, a switch in the settings must not be the only way back: it takes a hand.
            May::Never if !asks => May::Stopped,
            May::Never if changed_their_mind => {
                lock(&self.stopped).remove(&guest.name);
                May::Unknown
            }
            may => may,
        }
    }

    /// Until the person lets it go on, whatever process it calls from.
    fn stops(&self, guest: &mut Guest) {
        guest.may = May::Stopped;
        lock(&self.stopped).insert(guest.name.clone());
    }

    /// Somebody who dictates takes a breath between two sentences. It is over once the text is gone from there, because they sent
    /// it, perhaps to this very agent.
    fn is_dictating(&self) -> bool {
        let typed = lock(&self.task).typed.clone();
        let Some(typed) = typed.filter(Typed::is_recent) else {
            return false;
        };
        let look = (self.worker.tools.desktop().ok())
            .and_then(|mut desktop| desktop.look_at_front(false).ok());
        look.is_none_or(|look| typed.field(&look).is_some())
    }

    /// Takes the bar, unless the person is in the middle of something there.
    fn begin(&self, signal: &Signal, guest: &mut Guest) -> Result<(u64, Face), String> {
        let mut task = lock(&self.task);
        let is_free = matches!(task.now, Now::Finished | Now::Unfinished(_));
        if task.is_used || !is_free {
            return Err(BUSY.into());
        }
        if guest.was_stopped(task.agents_stopped) {
            self.stops(guest);
        }
        let (show, scenes) = Show::new();
        let _ = self.visits.unbounded_send(scenes);
        let (face, buttons) = face(show.clone(), signal, PATIENCE);
        let tools = self.worker.tools.clone();
        let face = face.only_from_a_person(move || tools.last_press());
        if let Now::Unfinished(job) = std::mem::take(&mut task.now) {
            task.left = Some((task.number, job)); // the person can still say "go on"
        }
        task.number += 1;
        task.show = Some(show);
        task.now = Now::Working(buttons);
        Ok((task.number, face))
    }

    /// `did` is nothing if nothing has changed on the computer.
    fn end(
        &self,
        number: u64,
        scene: Scene,
        process: u32,
        guest: &Guest,
        did: Option<Option<Deed>>,
    ) {
        let mut task = lock(&self.task);
        let call = LastCall {
            name: guest.name.clone(),
            since: SystemTime::now(),
        };
        if let Some(slides) = did {
            task.agent_did = Some(call.clone());
            if let Some(slides) = slides {
                task.agent_has_presented(&guest.name, slides);
                self.waits_for_the_rest(&task, &guest.name);
            }
        }
        // Only this one. Another one may be thinking right now, and "stop" has to reach it.
        task.agents.retain(|_, call| call.is_within(self.forgotten));
        if guest.may.works() {
            task.agents.insert(process, call);
        } else {
            task.agents.remove(&process);
            if task.agents.is_empty() {
                self.between.let_go();
            }
        }
        if task.number == number {
            task.now = Now::Finished;
            task.show(scene);
        }
    }

    fn work(
        &self,
        guest: &mut Guest,
        work: Work,
        app: Option<Running>,
        face: &mut Face,
        signal: &Signal,
    ) -> Result<Came, Refused> {
        let tools = &self.worker.tools;
        // Before the question, because it also tells who answers it.
        let watch = tools.watch(signal)?;
        self.ask_whether(guest, app.as_ref(), face, signal)?;
        let mut desktop = tools.desktop()?;
        let rules = Rules {
            agent: Some(ForAgent {
                // Otherwise it could press Allow for itself in its own window.
                runs_in: app.map(|app| app.id),
                messengers: tools.agents_may_use(),
            }),
            ..tools.rules()?
        };
        let slides = tools.slides().map(|it| it.begins(self.growing(guest)));
        let mut hands = Hands {
            desktop: &mut *desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            presenter: presenter(slides.as_ref()),
            did: false,
            entered: false,
        };
        let looks = matches!(&work, Work::Steps(steps) if steps.is_empty());
        let heard = match work {
            Work::Steps(steps) => hands.work(&mut guest.visit, steps),
            Work::Ask(question, choices) => hands.ask(&mut guest.visit, question, choices),
        };
        self.between.keep(watch);
        let name = &guest.name;
        let text = match face.progress().finished() {
            0 if looks && !heard.failed => format!("{name} looked at your screen"),
            0 => format!("{name} has changed nothing"),
            1 => format!("{name} did 1 step"),
            many => format!("{name} did {many} steps"),
        };
        let slides = slides.and_then(|it| it.did());
        let scene = done(face, text);
        let scene = match slides {
            Some(_) => can_be_undone(scene),
            None => scene,
        };
        Ok(Came {
            heard,
            scene,
            slides,
        })
    }

    /// An agent sends a long presentation in several calls, and "undo that" takes all of it back. Between two of them it can do something
    /// else.
    fn growing(&self, guest: &Guest) -> Option<Deed> {
        let (deed, _) = lock(&self.task).lately.growing(&guest.name)?;
        Some(deed)
    }

    fn waits_for_the_rest(&self, task: &Task, agent: &str) {
        if let Some((deed, since)) = task.lately.growing(agent)
            && let Some(slides) = self.worker.tools.slides()
        {
            let agent = agent.into();
            let rest = Rest { agent, deed, since };
            rest.wait(self.thinks, slides, self.task.clone(), self.visits.clone());
        }
    }

    /// The first time, if the person wants to be asked, and whenever they have stopped it. The second question stays for everybody:
    /// it only comes after their own stop, and the agent would otherwise send the same list again.
    fn ask_whether(
        &self,
        guest: &mut Guest,
        app: Option<&Running>,
        face: &mut Face,
        signal: &Signal,
    ) -> Result<(), Refused> {
        let name = &guest.name;
        let (title, about, yes, no) = match guest.may {
            May::Work | May::Unasked => return Ok(()),
            May::Unknown | May::Never => {
                let place = app.map(|app| format!("It runs in {}. ", app.name));
                let about = format!(
                    "{}It can look at your windows, press and type. I ask you before anything is sent, paid or deleted.",
                    place.unwrap_or_default()
                );
                let title = format!("Let “{name}” use openctrl?");
                (title, about, "Allow", "Don’t allow")
            }
            May::Stopped => {
                let title = format!("Let “{name}” go on?");
                (
                    title,
                    "You stopped it before.".into(),
                    "Go on",
                    "Don’t go on",
                )
            }
        };
        match face.confirms(title, about, yes, no, signal) {
            Some(true) => {
                guest.may = May::Work;
                lock(&self.stopped).remove(&guest.name);
                guest.visit.begins_anew();
                Ok(())
            }
            Some(false) => {
                self.stops(guest);
                guest.may = May::Never;
                guest.times_off = self.last.times_off();
                let why = match face.wants_no_questions() {
                    true => NOT_NOW,
                    false => NOT_WANTED,
                };
                Err(Refused {
                    scene: Box::new(done(face, "Not allowed".into())),
                    why: why.into(),
                })
            }
            None => Err(Refused {
                scene: Box::new(done(face, "Not allowed yet".into())),
                why: NO_ANSWER.into(),
            }),
        }
    }
}

/// What came of a call.
struct Came {
    heard: Heard,
    scene: Scene,
    /// What it has done with presentations.
    slides: Option<Deed>,
}

/// Nothing of it was done.
struct Refused {
    scene: Box<Scene>,
    /// For the agent.
    why: String,
}

impl From<Problem> for Refused {
    fn from(problem: Problem) -> Refused {
        Refused {
            why: problem.words(),
            scene: Box::new(problem.into()),
        }
    }
}

fn done(face: &Face, text: String) -> Scene {
    Scene::Done {
        progress: face.progress().clone(),
        text,
        undo: None,
    }
}

/// Why the work for an agent ended early, if the person has not stopped it.
#[derive(Clone, Copy, PartialEq)]
enum Gone {
    /// The agent has let go of the line.
    GaveUp,
    /// The person does not want any agent here any more.
    SwitchedOff,
}

/// Ends the work when nobody waits for it any more, or when the person has switched agents off. Gives back which one it was.
fn while_it_is_wanted<T>(
    line: &Line,
    signal: &Signal,
    is_off: &(impl Fn() -> bool + Sync),
    work: impl FnOnce() -> T,
) -> (T, Option<Gone>) {
    let (end, ended) = channel::<()>();
    thread::scope(|scope| {
        let watches = scope.spawn(move || {
            while ended.recv_timeout(LOOK_AGAIN) == Err(RecvTimeoutError::Timeout) {
                // An agent that leaves after Stop was stopped all the same.
                if signal.check() == Err(Trouble::Stopped) {
                    return None;
                }
                let gone = match is_off() {
                    true => Gone::SwitchedOff,
                    false if line.is_gone() => Gone::GaveUp,
                    false => continue,
                };
                signal.stop();
                return Some(gone);
            }
            None
        });
        let result = work();
        drop(end);
        (result, watches.join().ok().flatten())
    })
}

/// Nothing if the helper speaks another version.
fn read(call: &str) -> Option<Call> {
    let call: Value = serde_json::from_str(call).ok()?;
    if call["speaks"] != SPEAKS {
        return None;
    }
    serde_json::from_value(call).ok()
}

/// All of it or nothing, so that no list ends in the middle because of a typing mistake.
fn understand(wants: Wants) -> Result<Work, String> {
    match wants {
        Wants::See { .. } => Ok(Work::Steps(Vec::new())),
        Wants::DoSteps { steps } if steps.len() > MOST => Err(format!(
            "Nothing was done. These are too many steps at once. At most {MOST} are possible."
        )),
        Wants::DoSteps { steps } => {
            let read = |(place, step): (usize, &Value)| {
                read_step(step).ok_or_else(|| {
                    let place = place + 1;
                    let why = why_not(step).map(|why| format!(" {why}"));
                    format!(
                        "Nothing was done. Step {place} does not fit the description of this tool.{}",
                        why.unwrap_or_default()
                    )
                })
            };
            let steps: Result<_, _> = steps.iter().enumerate().map(read).collect();
            Ok(Work::Steps(steps?))
        }
        Wants::AskUser {
            question: _,
            choices,
        } if choices.len() > MOST => Err(format!(
            "Nobody was asked. These are too many choices. At most {MOST} are possible."
        )),
        Wants::AskUser { question, choices } => Ok(Work::Ask(question, choices)),
    }
}

/// What the agent calls itself, as far as it is only a name.
fn name(said: &str) -> String {
    let plain = |c: &char| c.is_alphanumeric() || " .-_+()".contains(*c);
    let words: String = said
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(plain)
        .take(LONGEST_NAME)
        .collect();
    match words.split_whitespace().collect::<Vec<_>>().join(" ") {
        name if name.is_empty() => "A coding agent".into(),
        name => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::fake::{Decisions, Says};
    use crate::engine::LocalEngine;
    use crate::engine::tests::FakeSystem;
    use crate::job::tests::FakeTools;
    use crate::running;
    use crate::slides::fake::{Computer, studio};
    use futures::StreamExt;
    use futures::channel::mpsc::UnboundedReceiver;
    use futures::executor::block_on;
    use openctrl_core::answer::ByVoice;
    use openctrl_core::decisions::Deciding;
    use openctrl_core::{Action, Scene, Weight, Wish};
    use openctrl_desktop::link::Place;
    use openctrl_ui::Engine;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread::JoinHandle;

    mod played;

    struct Desk {
        engine: LocalEngine<FakeSystem>,
        tools: FakeTools,
        place: Place,
        visits: UnboundedReceiver<UnboundedReceiver<Scene>>,
        /// Those of the visit that is shown.
        scenes: UnboundedReceiver<Scene>,
        last: LastAgent,
        shown: Arc<AtomicU32>,
        agents: Arc<Agents>,
    }

    impl Desk {
        fn new() -> Desk {
            Desk::with(LONGEST)
        }

        /// So long one call may take.
        fn with(longest: Duration) -> Desk {
            Desk::made(|agents| agents.longest = longest)
        }

        /// For a person who wants no questions, which is how openctrl comes.
        fn without_questions() -> Desk {
            let desk = Desk::new();
            *desk.tools.0.no_questions.lock().unwrap() = true;
            desk
        }

        fn made(change: impl FnOnce(&mut Agents)) -> Desk {
            static NUMBER: AtomicU32 = AtomicU32::new(0);
            let number = NUMBER.fetch_add(1, Ordering::Relaxed);
            let place = Place::for_test(&format!("agents-{number}")).unwrap();
            let listener = Listener::open(&place).unwrap();
            let tools = FakeTools::default();
            let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
            let visits = engine.visits().unwrap();
            let last = LastAgent::default();
            let shown = Arc::new(AtomicU32::new(0));
            let count = shown.clone();
            let show = move || {
                count.fetch_add(1, Ordering::Relaxed);
            };
            let mut agents = engine.agents(last.clone(), show);
            change(&mut agents);
            let agents = Arc::new(agents);
            let serves = agents.clone();
            thread::spawn(move || serves.serve(&listener));
            Desk {
                engine,
                tools,
                place,
                visits,
                scenes: Show::new().1,
                last,
                shown,
                agents,
            }
        }

        fn call(&self, wants: Wants) -> JoinHandle<Reply> {
            self.call_as("A coding agent", wants)
        }

        fn call_as(&self, agent: &str, wants: Wants) -> JoinHandle<Reply> {
            let line = Line::call(&self.place).unwrap();
            let call = Call {
                speaks: SPEAKS,
                agent: agent.into(),
                wants,
            };
            let call = serde_json::to_string(&call).unwrap();
            thread::spawn(move || answer(line, &call))
        }

        /// A call whose line the test holds, to let go of it as an agent does that gives up.
        fn begins(&self, wants: Wants) -> Line {
            let mut line = Line::call(&self.place).unwrap();
            let call = Call {
                speaks: SPEAKS,
                agent: "A coding agent".into(),
                wants,
            };
            line.send(&serde_json::to_string(&call).unwrap()).unwrap();
            line
        }

        /// The agent was ended and started again, so its helper is another program from now on.
        fn starts_the_agent_anew(&self) {
            let mut guests = lock(&self.agents.guests);
            let all = std::mem::take(&mut *guests);
            guests.extend(all.into_iter().map(|(process, guest)| (process + 1, guest)));
        }

        /// From now on the calls come from the other one of two agents, so from another process.
        fn the_other_one_calls(&self) {
            let own = std::process::id();
            let other = |process| if process == own { own + 1 } else { own };
            let mut guests = lock(&self.agents.guests);
            let all = std::mem::take(&mut *guests);
            guests.extend(
                all.into_iter()
                    .map(|(process, guest)| (other(process), guest)),
            );
            let calls = &mut lock(&self.engine.task).agents;
            let all = std::mem::take(calls);
            calls.extend(
                all.into_iter()
                    .map(|(process, call)| (other(process), call)),
            );
        }

        /// What this call did, without a question to the person.
        fn does(&mut self, wants: Wants) -> String {
            let reply = self.call(wants).join().unwrap();
            assert!(!reply.failed, "{}", reply.text);
            match self.next() {
                Scene::Done { text, .. } => text,
                other => panic!("{other:?}"),
            }
        }

        /// The person stops it between two calls, and then it calls again. Gives back that call, with the card on the screen.
        fn stopped(&mut self) -> JoinHandle<Reply> {
            self.says("stop");
            let call = self.call(steps([press()]));
            assert_eq!(self.asks(), GO_ON);
            call
        }

        /// As a second start does.
        fn start_again(&self) -> bool {
            running::show_the_other(&self.place).is_some()
        }

        /// The next scene that is not only about the way there, of this visit or a new one.
        fn next(&mut self) -> Scene {
            block_on(async {
                loop {
                    match self.scenes.next().await {
                        Some(Scene::Working(_)) => {}
                        Some(other) => return other,
                        None => self.scenes = self.visits.next().await.expect("a visit"),
                    }
                }
            })
        }

        /// Without the question at the beginning.
        fn allowed() -> Desk {
            let mut desk = Desk::new();
            let call = desk.call(Wants::See { picture: false });
            assert!(matches!(desk.next(), Scene::Question { .. }));
            desk.engine.press(Action::Choose(0));
            assert!(!call.join().unwrap().failed);
            assert!(matches!(desk.next(), Scene::Done { .. }));
            desk
        }

        fn pressed(&self) -> usize {
            *self.tools.0.pressed.lock().unwrap()
        }

        /// What the bar answers.
        fn says(&self, words: impl Into<Wish>) -> String {
            let (show, mut scenes) = Show::new();
            self.engine.submit(&words.into(), show);
            block_on(async {
                loop {
                    match scenes.next().await {
                        Some(Scene::Working(_)) => {}
                        Some(Scene::Done { text, .. }) => return text,
                        Some(Scene::Answer { title, .. }) => return title,
                        other => panic!("{other:?}"),
                    }
                }
            })
        }

        /// One press, and what the bar shows of it is over.
        fn presses_once(&mut self) {
            assert!(!self.call(steps([press()])).join().unwrap().failed);
            assert!(matches!(self.next(), Scene::Done { .. }));
        }

        fn asks(&mut self) -> String {
            match self.next() {
                Scene::Question { title, .. } => title,
                other => panic!("{other:?}"),
            }
        }
    }

    fn answer(mut line: Line, call: &str) -> Reply {
        line.send(call).unwrap();
        serde_json::from_str(&line.receive().unwrap().unwrap()).unwrap()
    }

    const GO_ON: &str = "Let “A coding agent” go on?";

    fn see() -> Wants {
        Wants::See { picture: false }
    }

    fn delete() -> Value {
        json!({ "do": "press", "control": 4 })
    }

    fn press() -> Value {
        json!({ "do": "press", "control": 1 })
    }

    fn steps(steps: impl IntoIterator<Item = Value>) -> Wants {
        Wants::DoSteps {
            steps: steps.into_iter().collect(),
        }
    }

    /// The agent has decided already what is pressed. So its orders are the same in every way, and nobody else is asked or paid.
    #[test]
    fn how_openctrl_decides_changes_nothing_for_an_agent() {
        let runs = Deciding::ALL.map(|way| {
            let service = Decisions::saying([Says::Press("New note"), Says::Done]);
            let mut desk = Desk::without_questions();
            desk.tools.with_decisions(way, &service);
            let seen = desk.call(see()).join().unwrap();
            assert!(!seen.failed, "{}", seen.text);
            assert!(matches!(desk.next(), Scene::Done { .. }));
            let done = desk.does(steps([press()]));
            let pressed = desk.pressed();
            let asked = *desk.tools.0.asked.lock().unwrap();
            assert_eq!((pressed, asked, service.questions()), (1, 0, 0), "{way:?}");
            (seen.text, done)
        });
        for run in &runs {
            assert_eq!(run, &runs[0]);
        }
    }

    /// Also if coding agents may not use openctrl, and without a question.
    #[test]
    fn a_second_start_shows_the_bar_of_the_first() {
        let mut desk = Desk::new();
        *desk.tools.0.no_agents.lock().unwrap() = true;
        for times in 1..3 {
            assert!(desk.start_again());
            assert_eq!(desk.shown.load(Ordering::Relaxed), times);
        }
        assert!(desk.visits.try_recv().is_err(), "nobody was asked anything");
        assert!(
            desk.call(Wants::See { picture: false })
                .join()
                .unwrap()
                .failed
        );
    }

    #[test]
    fn the_person_allows_an_agent_once_and_sees_what_it_does() {
        let mut desk = Desk::new();
        let call = desk.call(Wants::See { picture: false });
        let Scene::Question {
            title,
            about,
            choices,
            write,
            ..
        } = desk.next()
        else {
            panic!("no question")
        };
        assert_eq!(title, "Let “A coding agent” use openctrl?");
        assert!(about.contains("It runs in Terminal."), "{about}");
        assert_eq!(choices[0].label, "Allow");
        assert_eq!(choices[1].weight, Weight::No);
        assert!(!write);
        desk.engine.press(Action::Choose(0));
        let reply = call.join().unwrap();
        assert!(
            !reply.failed && reply.text.contains("New note"),
            "{}",
            reply.text
        );
        let looked = "A coding agent looked at your screen";
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == looked));

        let reply = desk.call(steps([press(), press()])).join().unwrap();
        assert!(
            !reply.failed && reply.text.contains("2 notes"),
            "{}",
            reply.text
        );
        assert_eq!(desk.pressed(), 2);
        let did = "A coding agent did 2 steps";
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == did));
    }

    #[test]
    fn an_agent_cannot_allow_itself() {
        let mut desk = Desk::new();
        *desk.tools.0.a_program_presses.lock().unwrap() = true;
        let call = desk.call(Wants::See { picture: false });
        assert!(matches!(desk.next(), Scene::Question { .. }));
        // Somebody has to watch the keys already, or nobody could tell who it was.
        assert!(Arc::strong_count(&desk.tools.0.watching) > 1);
        desk.engine.press(Action::Choose(0));
        assert!(matches!(desk.next(), Scene::Question { .. }), "again");
        *desk.tools.0.a_program_presses.lock().unwrap() = false;
        desk.engine.press(Action::Choose(0));
        assert!(!call.join().unwrap().failed);
    }

    #[test]
    fn after_a_no_it_gets_nothing_and_does_not_ask_again() {
        let mut desk = Desk::new();
        let call = desk.call(Wants::See { picture: false });
        desk.next();
        desk.engine.press(Action::Choose(1));
        let reply = call.join().unwrap();
        assert!(
            reply.failed && !reply.text.contains("note"),
            "{}",
            reply.text
        );
        assert!(matches!(desk.next(), Scene::Done { .. }));
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(
            reply.failed && reply.text.contains("does not want"),
            "{}",
            reply.text
        );
        assert_eq!(desk.pressed(), 0);
        assert!(desk.scenes.try_recv().is_err() && desk.visits.try_recv().is_err());
    }

    /// Whoever clicks into the document while the agent thinks would otherwise get its next text there.
    #[test]
    fn what_the_hands_do_is_noted_until_the_next_call() {
        let watches = |desk: &Desk| Arc::strong_count(&desk.tools.0.watching) - 1;
        let mut desk = Desk::without_questions();
        desk.does(Wants::See { picture: false });
        for _ in 0..3 {
            desk.does(steps([press()]));
            assert_eq!(watches(&desk), 1, "never two for longer than a moment");
        }
        *desk.tools.0.no_agents.lock().unwrap() = true;
        assert!(desk.call(steps([press()])).join().unwrap().failed);
        assert_eq!(watches(&desk), 0);
    }

    /// An agent that only waits gives up, and then nobody knows what was in the way.
    #[test]
    fn a_password_in_the_way_is_no_stop() {
        let mut desk = Desk::with(Duration::from_millis(300));
        *desk.tools.0.no_questions.lock().unwrap() = true;
        *desk.tools.0.hides_keys.lock().unwrap() = true;
        let reply = desk.call(Wants::See { picture: false }).join().unwrap();
        assert!(reply.failed);
        assert!(reply.text.contains("typing a password"), "{}", reply.text);
        let paused = desk.next();
        assert!(matches!(&paused, Scene::Paused(it) if it.waits_for.is_some()));
        let done = desk.next();
        assert!(
            matches!(&done, Scene::Done { text, .. } if text != "Stopped"),
            "{done:?}"
        );
        *desk.tools.0.hides_keys.lock().unwrap() = false;
        desk.does(Wants::See { picture: false });
    }

    #[test]
    fn nobody_watches_an_agent_that_does_not_call_again() {
        let mut desk = Desk::made(|agents| agents.between = Idle::new(Duration::from_millis(50)));
        *desk.tools.0.no_questions.lock().unwrap() = true;
        desk.does(Wants::See { picture: false });
        let end = Instant::now() + Duration::from_secs(60);
        while Arc::strong_count(&desk.tools.0.watching) > 1 {
            assert!(Instant::now() < end);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn nothing_happens_while_agents_are_switched_off() {
        let mut desk = Desk::new();
        *desk.tools.0.no_agents.lock().unwrap() = true;
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(
            reply.failed && reply.text.contains("settings"),
            "{}",
            reply.text
        );
        assert!(desk.visits.try_recv().is_err());
    }

    #[test]
    fn a_helper_from_before_an_update_hears_what_to_do() {
        let desk = Desk::new();
        for call in [r#"{"speaks": 0, "wants": "to dance"}"#, "no JSON"] {
            let reply = answer(Line::call(&desk.place).unwrap(), call);
            assert!(
                reply.failed && reply.text.contains("Restart"),
                "{}",
                reply.text
            );
        }
    }

    #[test]
    fn a_list_with_a_mistake_does_nothing_at_all() {
        let mut desk = Desk::allowed();
        let reply = desk.call(steps([press(), json!({"do": "dance"})]));
        let reply = reply.join().unwrap();
        assert!(
            reply.failed && reply.text.contains("Step 2"),
            "{}",
            reply.text
        );
        assert_eq!(desk.pressed(), 0);
        assert!(desk.scenes.try_recv().is_err() && desk.visits.try_recv().is_err());
    }

    /// Its slides have limits, and it can only keep them if it hears which one it went over.
    #[test]
    fn an_agent_hears_what_is_wrong_with_a_presentation() {
        let why = |name: &str| {
            let step = json!({"do": "make_slides", "name": name, "slides": []});
            let wants = Wants::DoSteps { steps: vec![step] };
            understand(wants).err().unwrap()
        };
        assert!(why("Water").contains(
            "Step 1 does not fit the description of this tool. One step takes 1 to 10 slides"
        ));
        assert!(why("").contains("\"make_slides\" needs \"name\""));
    }

    #[test]
    fn the_settings_hear_of_an_agent_only_after_the_person_allowed_it() {
        let mut desk = Desk::new();
        let call = desk.call(Wants::See { picture: false });
        desk.next();
        assert_eq!(desk.last.name(), None);
        desk.engine.press(Action::Choose(1));
        call.join().unwrap();
        assert_eq!(desk.last.name(), None);
        let desk = Desk::allowed();
        assert_eq!(desk.last.name().as_deref(), Some("A coding agent"));
    }

    #[test]
    fn the_task_of_the_person_comes_first() {
        let desk = Desk::allowed();
        let thinking = desk.tools.0.thinking.lock().unwrap();
        let (show, _scenes) = Show::new();
        desk.engine.submit(&"make a new note".into(), show);
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(
            reply.failed && reply.text.contains("later"),
            "{}",
            reply.text
        );
        assert_eq!(desk.pressed(), 0);
        drop(thinking);
    }

    /// Their next letters would go into another app, and Return would say "Allow".
    #[test]
    fn whoever_types_or_speaks_into_the_bar_keeps_it() {
        let (new, allowed) = (Desk::new(), Desk::allowed());
        for mut desk in [new, allowed] {
            desk.engine.is_used(true);
            let reply = desk.call(steps([press()])).join().unwrap();
            assert!(
                reply.failed && reply.text.contains("later"),
                "{}",
                reply.text
            );
            assert_eq!(desk.pressed(), 0);
            assert!(desk.scenes.try_recv().is_err() && desk.visits.try_recv().is_err());
        }
        let desk = Desk::allowed();
        desk.engine.is_used(true);
        desk.engine.is_used(false);
        assert!(!desk.call(steps([press()])).join().unwrap().failed);
        assert_eq!(desk.pressed(), 1);
    }

    /// Between a task that broke off and the "go on" of the person.
    #[test]
    fn an_agent_does_not_throw_away_what_the_person_began() {
        let desk = Desk::allowed();
        let task = |text: &str| {
            let (show, mut scenes) = Show::new();
            desk.engine.submit(&text.into(), show);
            block_on(async {
                loop {
                    match scenes.next().await {
                        Some(Scene::Working(_)) => {}
                        other => return other,
                    }
                }
            })
        };
        // Nothing is prepared, so the AI has a problem.
        assert!(matches!(
            task("make a new note"),
            Some(Scene::Problem { .. })
        ));
        assert!(!desk.call(steps([press()])).join().unwrap().failed);
        task("go on");
        let told = desk.tools.0.told.lock().unwrap();
        let last = told.last().unwrap();
        assert!(last.starts_with("make a new note"), "{last}");
    }

    #[test]
    fn after_stop_the_person_has_to_allow_it_again() {
        let mut desk = Desk::allowed();
        *desk.tools.0.stops.lock().unwrap() = true; // as soon as it presses something
        let reply = desk.call(steps([press(), press()])).join().unwrap();
        assert!(
            reply.failed && reply.text.contains("Stop"),
            "{}",
            reply.text
        );
        assert_eq!(desk.pressed(), 1);
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));

        *desk.tools.0.stops.lock().unwrap() = false;
        let call = desk.call(steps([press()]));
        let Scene::Question { title, .. } = desk.next() else {
            panic!("no question")
        };
        assert_eq!(title, "Let “A coding agent” go on?");
        assert_eq!(desk.pressed(), 1);
        desk.engine.press(Action::Choose(0));
        assert!(!call.join().unwrap().failed);
        assert_eq!(desk.pressed(), 2);
    }

    /// Or an agent that gives up at once and sends the same again is not stopped at all.
    #[test]
    fn the_stop_of_the_person_counts_also_if_the_agent_leaves_right_after_it() {
        let mut desk = Desk::allowed();
        let line = desk.begins(steps([press(), press()]));
        let tools = desk.tools.clone();
        // So long it is in the middle of the first step.
        let step = tools.0.unclear.lock().unwrap();
        while desk.pressed() == 0 {
            thread::sleep(LOOK_AGAIN);
        }
        desk.engine.press(Action::Stop);
        drop(line);
        thread::sleep(4 * LOOK_AGAIN); // time to see that it is gone
        drop(step);
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
        let call = desk.call(steps([press()]));
        assert_eq!(desk.asks(), "Let “A coding agent” go on?");
        desk.engine.press(Action::Choose(0));
        // Nobody has told it what ran before the stop.
        let heard = call.join().unwrap().text;
        assert!(heard.contains("cut off"), "{heard}");
        assert_eq!(desk.pressed(), 1);
    }

    /// The bar says "Stopped" then, so that has to be true.
    #[test]
    fn a_stop_at_the_very_end_of_a_call_counts_as_well() {
        let mut desk = Desk::allowed();
        let tools = desk.tools.clone();
        let screen = tools.0.text.lock().unwrap();
        let before = *tools.0.looked_around.lock().unwrap();
        let call = desk.call(Wants::See { picture: false });
        // It reads the screen now, and that is all it was to do.
        while *tools.0.looked_around.lock().unwrap() == before {
            thread::sleep(LOOK_AGAIN);
        }
        desk.engine.press(Action::Stop);
        drop(screen);
        call.join().unwrap();
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
        let call = desk.call(steps([press()]));
        assert_eq!(desk.asks(), "Let “A coding agent” go on?");
        desk.engine.press(Action::Choose(0));
        assert!(!call.join().unwrap().failed);
    }

    /// The agent thinks there, and only it knows that it will go on.
    #[test]
    fn stop_between_two_calls_counts_as_well() {
        let mut desk = Desk::allowed();
        for (times, word) in ["stop", "wait"].into_iter().enumerate() {
            desk.presses_once();
            assert!(desk.engine.has_agent());
            let stopped = "Stopped. A coding agent does nothing more until you allow it";
            assert_eq!(desk.says(word), stopped);
            assert!(!desk.engine.has_agent());
            assert_eq!(desk.says("stop"), "Nothing is running", "it knows");
            let call = desk.call(steps([press()]));
            assert_eq!(desk.asks(), "Let “A coding agent” go on?");
            assert_eq!(desk.pressed(), 2 * times + 1);
            desk.engine.press(Action::Choose(0));
            assert!(!call.join().unwrap().failed);
            assert!(matches!(desk.next(), Scene::Done { .. }));
        }
        desk.presses_once();
        // It has long been at something else.
        let long_ago = SystemTime::now() - Duration::from_secs(150);
        let last_call = |desk: &Desk, since| {
            for call in lock(&desk.engine.task).agents.values_mut() {
                call.since = since;
            }
        };
        last_call(&desk, long_ago);
        assert!(!desk.engine.has_agent());
        assert_eq!(desk.says("stop"), "Nothing is running");
        desk.presses_once();
        // This is about the music, and not about the agent.
        last_call(&desk, SystemTime::now());
        let (show, _scenes) = Show::new();
        desk.engine.submit(&"pause it".into(), show);
        assert!(desk.engine.has_agent());
    }

    /// The bar showed that the agent works when they began to speak, or while their hand went to the button. Its last step ended meanwhile,
    /// and then "stop" is still for the agent, which goes on thinking.
    #[test]
    fn a_stop_right_after_the_last_step_reaches_the_agent() {
        let mut desk = Desk::allowed();
        // Nothing stands for the button.
        let ways = [None, Some("stop"), Some("रुको"), Some("நிறுத்து")];
        for (times, word) in ways.into_iter().enumerate() {
            desk.presses_once();
            match word {
                Some(word) => assert!(desk.engine.add(&Wish::spoken(word, None))),
                None => desk.engine.press(Action::Stop),
            }
            assert!(!desk.engine.has_agent(), "the agent goes on");
            let Scene::Done { text, .. } = desk.next() else {
                panic!("nobody hears that it has stopped")
            };
            let stopped = "Stopped. A coding agent does nothing more until you allow it";
            assert_eq!(text, stopped);
            let call = desk.call(steps([press()]));
            assert_eq!(desk.asks(), GO_ON);
            assert_eq!(desk.pressed(), 2 * times + 1);
            desk.engine.press(Action::Choose(0));
            assert!(!call.join().unwrap().failed);
            assert!(matches!(desk.next(), Scene::Done { .. }));
        }
    }

    /// As people speak of it, and with its name. The general AI would begin to look for an agent on the screen.
    #[test]
    fn stop_the_agent_stops_the_agent() {
        for words in [
            "stop the agent",
            "stop the coding agent",
            "Stop Gamma Two, please.",
            "please stop gamma",
            "एजेंट को रोको",
            "Gamma को रोको",
            "सब कुछ रोको",
            "ஏஜென்ட்டை நிறுத்து",
            "எல்லாத்தையும் நிறுத்து",
        ] {
            let mut desk = Desk::without_questions();
            assert!(!desk.call_as("gamma-two", see()).join().unwrap().failed);
            desk.next();
            let stopped = "Stopped. gamma-two does nothing more until you allow it";
            assert_eq!(desk.says(Wish::spoken(words, None)), stopped, "{words}");
        }
        // It has nothing to do with the agent.
        let mut desk = Desk::without_questions();
        assert!(!desk.call_as("gamma-two", see()).join().unwrap().failed);
        desk.next();
        let (show, _scenes) = Show::new();
        desk.engine.submit(&"stop the music in Gamma".into(), show);
        assert!(desk.engine.has_agent());
    }

    /// Whoever says no to that has said the last word.
    #[test]
    fn after_stop_and_a_no_the_agent_does_not_ask_again() {
        let mut desk = Desk::allowed();
        desk.presses_once();
        desk.says("stop");
        let call = desk.call(steps([press()]));
        assert_eq!(desk.asks(), "Let “A coding agent” go on?");
        desk.engine.press(Action::Choose(1));
        assert!(call.join().unwrap().failed);
        desk.next();
        assert_eq!(desk.says("stop"), "Nothing is running");
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(reply.text.contains("off and on"), "{}", reply.text);
        assert_eq!(desk.pressed(), 1);
    }

    /// Whoever was never allowed has nothing to go on with.
    #[test]
    fn stopping_one_agent_changes_no_question_about_another() {
        let mut desk = Desk::new();
        for _ in 0..2 {
            let call = desk.call(Wants::See { picture: false });
            assert_eq!(desk.asks(), "Let “A coding agent” use openctrl?");
            desk.engine.press(Action::Stop); // no answer
            assert!(call.join().unwrap().failed);
            desk.next();
            lock(&desk.engine.task).agents_stopped = Some(Instant::now());
        }
    }

    /// "Go on" is a new beginning. A single no is then only about that step.
    #[test]
    fn whoever_lets_an_agent_go_on_can_say_no_once_more() {
        let mut desk = Desk::allowed();
        let delete = || steps([json!({ "do": "press", "control": 4 })]);
        assert!(
            !desk
                .call(Wants::See { picture: false })
                .join()
                .unwrap()
                .failed
        );
        desk.next();
        for _ in 0..2 {
            let call = desk.call(delete());
            assert!(desk.asks().contains("Delete"));
            desk.engine.press(Action::Choose(1));
            assert!(call.join().unwrap().failed);
            desk.next();
        }
        let call = desk.call(delete());
        assert_eq!(desk.asks(), "Let “A coding agent” go on?");
        desk.engine.press(Action::Choose(0));
        assert!(desk.asks().contains("Delete"));
        desk.engine.press(Action::Choose(1));
        assert!(call.join().unwrap().failed);
        desk.next();
        desk.presses_once();
        assert_eq!(desk.pressed(), 1);
    }

    /// Or the next sentence of a letter goes to the agent, and to its company.
    #[test]
    fn between_two_dictated_sentences_no_agent_gets_the_bar() {
        let desk = Desk::allowed();
        *desk.tools.0.text.lock().unwrap() = Some(String::new());
        assert_eq!(desk.says("type hello"), "Typed it");
        for _ in 0..2 {
            let reply = desk.call(steps([press()])).join().unwrap();
            assert!(
                reply.failed && reply.text.contains("later"),
                "{}",
                reply.text
            );
            assert_eq!(desk.pressed(), 0);
            // The text is still there, and can go on.
            desk.says("press down");
        }
        // Or nobody knows.
        *desk.tools.0.cannot_look.lock().unwrap() = true;
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(reply.text.contains("later"), "{}", reply.text);
        *desk.tools.0.cannot_look.lock().unwrap() = false;
        // Now it was sent, perhaps to this very agent.
        *desk.tools.0.text.lock().unwrap() = Some(String::new());
        let see = desk.call(Wants::See { picture: false }).join().unwrap();
        assert!(!see.failed, "{}", see.text);
    }

    #[test]
    fn whoever_changes_their_mind_can_allow_it_after_a_no() {
        let mut desk = Desk::new();
        let refuse = |desk: &mut Desk| {
            let call = desk.call(Wants::See { picture: false });
            desk.asks();
            desk.engine.press(Action::Choose(1));
            assert!(call.join().unwrap().failed);
            desk.next();
        };
        refuse(&mut desk);
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(reply.failed);
        assert!(reply.text.contains("off and on"), "{}", reply.text);
        // Which the agent may never have noticed.
        desk.last.is_switched_off();
        let call = desk.call(Wants::See { picture: false });
        assert_eq!(desk.asks(), "Let “A coding agent” use openctrl?");
        desk.engine.press(Action::Choose(1));
        assert!(call.join().unwrap().failed);
        desk.next();
        // One change of mind is one question.
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(reply.text.contains("off and on"), "{}", reply.text);
        desk.last.is_switched_off();
        let call = desk.call(Wants::See { picture: false });
        desk.asks();
        desk.engine.press(Action::Choose(0));
        assert!(!call.join().unwrap().failed);
        desk.next();
        // Whoever was allowed stays so.
        desk.last.is_switched_off();
        desk.presses_once();
        assert_eq!(desk.pressed(), 1);
    }

    /// An agent sends a long one in several calls, and the person sees one presentation.
    #[test]
    fn undo_that_takes_back_a_presentation_from_several_calls() {
        let (mut desk, computer) = (Desk::allowed(), Computer::default());
        *desk.tools.0.slides.lock().unwrap() = Some(computer.slides());
        // The app is in front already, and its window is called like the file.
        *desk.tools.0.front_id.lock().unwrap() = Some(studio().id);
        for (title, more) in [("Rivers", true), ("Lakes", false)] {
            let slides = json!([{ "title": title }]);
            let makes =
                json!({ "do": "make_slides", "name": "Notes", "slides": slides, "more": more });
            let reply = desk.call(steps([makes])).join().unwrap();
            assert!(!reply.failed, "{}", reply.text);
            assert!(matches!(desk.next(), Scene::Done { undo: Some(_), .. }));
        }
        assert_eq!(computer.opened(), ["Notes in Slide Studio"]);
        *desk.tools.0.front_id.lock().unwrap() = None;
        assert!(desk.says("undo that").starts_with("“Notes” is in the"));
        assert!(computer.files("documents").is_empty());
        assert_eq!(desk.says("do it again"), "“Notes” is back");
    }

    /// "That" is what the bar has just shown.
    #[test]
    fn undo_that_after_a_step_of_an_agent_leaves_the_older_command_alone() {
        let mut desk = Desk::allowed();
        *desk.tools.0.text.lock().unwrap() = Some(String::new());
        assert_eq!(desk.says("type hello"), "Typed it");
        lock(&desk.engine.task).typed = None;
        let looks = |desk: &mut Desk| {
            let call = desk.call(Wants::See { picture: false });
            assert!(!call.join().unwrap().failed);
            assert!(matches!(desk.next(), Scene::Done { .. }));
        };
        looks(&mut desk);
        assert!(lock(&desk.engine.task).agent_did_it().is_none());
        desk.presses_once();
        looks(&mut desk);
        let answer = vec![openctrl_core::ai::Step::Say("Ten.".into())];
        desk.tools.0.replies.lock().unwrap().push_back(Ok(answer));
        assert_eq!(desk.says("how many notes are there"), "Ten");
        let answer = "A coding agent did that. Ask it to take it back, or say “undo” for the window in front";
        for _ in 0..2 {
            assert_eq!(desk.says("undo that"), answer);
        }
        // Long after it, nobody means the agent.
        let did_it = |ago| {
            let since = SystemTime::now() - Duration::from_secs(ago);
            lock(&desk.engine.task).agent_did.as_mut().unwrap().since = since;
            let task = lock(&desk.engine.task);
            task.agent_did_it().is_some()
        };
        lock(&desk.engine.task).before.clear();
        assert_eq!([did_it(301), did_it(299)], [false, true]);
        // Until the person does something themselves.
        assert_eq!(desk.says("type more"), "Typed it");
        assert_ne!(desk.says("undo that"), answer);
    }

    /// An agent has only steps in other apps, and openctrl's own bar is out of their reach. So words for a recording are only a text
    /// for it, whatever it does with them.
    #[test]
    fn no_agent_begins_a_recording() {
        let desk = Desk::without_questions();
        for (words, step) in [
            (
                "typed",
                json!({ "do": "type", "control": 2, "text": "record the screen" }),
            ),
            (
                "as an app",
                json!({ "do": "open_app", "name": "record the screen" }),
            ),
            ("as a step", json!({ "do": "record", "what": "screen" })),
        ] {
            desk.call(steps([step])).join().unwrap();
            desk.call(steps([press()])).join().unwrap();
            let films = &desk.tools.0.films;
            assert!(films.asked.lock().unwrap().is_empty(), "{words}");
        }
        assert!(desk.pressed() > 0, "it was heard");
    }

    /// Letting go of the line is how an agent stops. That is no no from the person.
    #[test]
    fn it_ends_when_the_agent_gives_up() {
        let mut desk = Desk::new();
        let line = desk.begins(steps([press()]));
        assert!(matches!(desk.next(), Scene::Question { .. }));
        drop(line);
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
        assert_eq!(desk.pressed(), 0);
        let call = desk.call(Wants::See { picture: false });
        let Scene::Question { title, .. } = desk.next() else {
            panic!("no question")
        };
        assert!(title.contains("use openctrl"), "{title}");
        desk.engine.press(Action::Choose(0));
        assert!(!call.join().unwrap().failed);
    }

    /// Many agents give up after a minute and send the same once more.
    #[test]
    fn an_agent_that_gave_up_does_nothing_twice() {
        let mut desk = Desk::allowed();
        let delete = json!({ "do": "press", "control": 4 });
        let list = || steps([press(), delete.clone()]);
        let line = desk.begins(list());
        assert!(desk.asks().contains("Delete"));
        drop(line);
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
        assert_eq!(desk.pressed(), 1);
        let reply = desk.call(list()).join().unwrap();
        assert!(reply.failed);
        for says in ["\"Pressing New note\": done", "cut off"] {
            assert!(reply.text.contains(says), "{says}: {}", reply.text);
        }
        assert!(matches!(desk.next(), Scene::Done { .. }));
        desk.presses_once();
        assert_eq!(desk.pressed(), 2);
    }

    /// It can leave after openctrl has looked for the last time whether it is still there.
    #[test]
    fn an_answer_that_did_not_reach_the_agent_is_given_again() {
        let mut desk = Desk::without_questions();
        desk.does(see());
        desk.does(steps([press()]));
        let line = Line::call(&desk.place).unwrap();
        desk.agents.was_not_heard(&line);
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(reply.failed);
        for says in ["\"Pressing New note\": done", "cut off"] {
            assert!(reply.text.contains(says), "{says}: {}", reply.text);
        }
        assert_eq!(desk.pressed(), 1);
    }

    #[test]
    fn a_call_that_takes_too_long_ends_and_says_how_far_it_came() {
        let mut desk = Desk::with(Duration::ZERO);
        let call = desk.call(Wants::See { picture: false });
        desk.asks();
        desk.engine.press(Action::Choose(0));
        assert!(!call.join().unwrap().failed);
        let reply = desk.call(steps([press(), press()])).join().unwrap();
        assert!(reply.failed);
        assert!(reply.text.contains("not done yet"), "{}", reply.text);
        assert_eq!(desk.pressed(), 1);
        // It is not stopped, and goes on with the rest.
        assert!(!desk.call(steps([press()])).join().unwrap().failed);
        assert_eq!(desk.pressed(), 2);
        // There is time for a question at the end of a short list.
        const { assert!(LONGEST.as_secs() >= PATIENCE.as_secs() + 5 && LONGEST.as_secs() < 60) }
    }

    /// For the person they are open. A program that controls openctrl gets to see only the ones that they chose for it.
    #[test]
    fn it_sees_only_the_chat_apps_that_the_person_lets_it_use() {
        const CHAT: &str = "com.tdesktop.telegram";
        let desk = Desk::allowed();
        *desk.tools.0.front_id.lock().unwrap() = Some(CHAT.into());
        let looks = || desk.call(Wants::See { picture: false }).join().unwrap();
        assert!(!looks().text.contains("New note"));
        assert!(desk.call(steps([press()])).join().unwrap().failed);
        assert_eq!(desk.pressed(), 0);
        *desk.tools.0.agents_may_use.lock().unwrap() = vec![CHAT.into()];
        let sees = looks().text;
        assert!(sees.contains("New note"), "{sees}");
        assert!(!desk.call(steps([press()])).join().unwrap().failed);
        assert_eq!(desk.pressed(), 1);
    }

    #[test]
    fn it_can_ask_the_person() {
        let mut desk = Desk::allowed();
        let call = desk.call(Wants::AskUser {
            question: "Which folder?".into(),
            choices: vec![],
        });
        assert!(
            matches!(desk.next(), Scene::Question { write: true, title, .. } if title == "Which folder?")
        );
        desk.engine.answer(&"Invoices".into());
        let reply = call.join().unwrap();
        assert!(
            !reply.failed && reply.text.contains("Invoices"),
            "{}",
            reply.text
        );
    }

    #[test]
    fn too_many_choices_are_not_cut_off_without_a_word() {
        let ask = |count| Wants::AskUser {
            question: "Which one?".into(),
            choices: vec!["A folder".into(); count],
        };
        let Err(why) = understand(ask(MOST + 1)) else {
            panic!("asked with some of them");
        };
        assert!(why.contains("50"), "{why}");
        assert!(
            matches!(understand(ask(MOST)), Ok(Work::Ask(_, choices)) if choices.len() == MOST)
        );
    }

    /// Every program can call itself anything.
    #[test]
    fn a_name_cannot_pretend_to_be_more_than_a_name() {
        let long = format!("Nice\n\u{202e}agent” is safe. {}", "Allow it. ".repeat(20));
        let name = super::name(&long);
        assert!(name.chars().count() <= 40, "{name}");
        assert!(!name.contains(['\n', '\u{202e}', '”', '“']), "{name}");
        assert_eq!(super::name(" \n"), "A coding agent");
    }

    #[test]
    fn without_stop_it_does_nothing_either() {
        let mut desk = Desk::allowed();
        *desk.tools.0.cannot_stop.lock().unwrap() = true;
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(
            reply.failed && reply.text.contains("stop keys"),
            "{}",
            reply.text
        );
        assert_eq!(desk.pressed(), 0);
        assert!(matches!(desk.next(), Scene::Problem { .. }));
    }

    /// The switch in the settings, which is off at first, is the yes. Nobody is asked before the first step, and about none.
    #[test]
    fn without_questions_an_agent_begins_at_once_and_is_asked_about_nothing() {
        let mut desk = Desk::without_questions();
        let looked = "A coding agent looked at your screen";
        assert_eq!(desk.does(Wants::See { picture: false }), looked);
        assert_eq!(desk.last.name().as_deref(), Some("A coding agent"));
        let did = "A coding agent did 2 steps";
        assert_eq!(desk.does(steps([press(), delete()])), did);
        assert_eq!(desk.pressed(), 2);
        assert!(desk.engine.has_agent(), "so that “stop” reaches it");
        // The switch itself still counts.
        *desk.tools.0.no_agents.lock().unwrap() = true;
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(reply.failed && reply.text.contains("settings"));
        assert_eq!(desk.pressed(), 2);
    }

    /// Whoever switches it off in the middle of a call wants an end now. It is no stop, so the next yes is the switch again.
    #[test]
    fn switched_off_in_the_middle_the_rest_of_the_list_does_not_run() {
        let mut desk = Desk::allowed();
        let call = desk.call(steps([press(), delete()]));
        // It waits there, so the moment is always the same.
        assert!(desk.asks().contains("Delete"));
        *desk.tools.0.no_agents.lock().unwrap() = true;
        desk.last.is_switched_off();
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
        let reply = call.join().unwrap();
        assert!(reply.failed && reply.text.contains("settings"));
        assert_eq!(desk.pressed(), 1);
        *desk.tools.0.no_agents.lock().unwrap() = false;
        let reply = desk.call(steps([press()])).join().unwrap();
        for says in ["\"Pressing New note\": done", "cut off"] {
            assert!(reply.text.contains(says), "{says}: {}", reply.text);
        }
        desk.next();
        desk.presses_once();
    }

    /// Nobody could see what it does, and nobody has stopped it.
    #[test]
    fn a_call_before_the_bar_is_there_comes_too_early_and_is_no_stop() {
        let mut desk = Desk::without_questions();
        let visits = std::mem::replace(&mut desk.visits, futures::channel::mpsc::unbounded().1);
        *lock(&desk.agents.unseen) = Some(visits);
        let reply = desk.call(steps([press()])).join().unwrap();
        assert!(reply.failed && reply.text.contains("still starting"));
        assert_eq!(desk.pressed(), 0);
        desk.visits = desk.engine.visits().unwrap();
        desk.does(see());
        desk.does(steps([press()]));
    }

    /// Both are called the same, as two windows of one agent are.
    #[test]
    fn a_stop_during_a_call_is_only_about_the_one_that_called() {
        let mut desk = Desk::without_questions();
        desk.does(see());
        desk.the_other_one_calls();
        desk.does(see());
        *desk.tools.0.stops.lock().unwrap() = true; // as soon as it presses something
        assert!(desk.call(steps([press()])).join().unwrap().failed);
        desk.next();
        *desk.tools.0.stops.lock().unwrap() = false;
        desk.the_other_one_calls();
        desk.does(steps([press()]));
        desk.the_other_one_calls();
        desk.call(see());
        assert_eq!(desk.asks(), GO_ON);
    }

    /// "Stop" has to reach whoever works, also if another one was just refused.
    #[test]
    fn a_no_to_one_agent_does_not_hide_the_other_one() {
        let mut desk = Desk::without_questions();
        assert!(!desk.call_as("Beta", see()).join().unwrap().failed);
        desk.next();
        assert_eq!(
            desk.says("stop"),
            "Stopped. Beta does nothing more until you allow it"
        );
        desk.the_other_one_calls();
        assert!(!desk.call_as("Alpha", see()).join().unwrap().failed);
        desk.next();
        desk.the_other_one_calls();
        let call = desk.call_as("Beta", see());
        assert_eq!(desk.asks(), "Let “Beta” go on?");
        desk.engine.choose_aloud(1);
        assert!(call.join().unwrap().failed);
        desk.next();
        assert!(desk.engine.has_agent());
        assert_eq!(
            desk.says("stop"),
            "Stopped. Alpha does nothing more until you allow it"
        );
        desk.the_other_one_calls();
        desk.call_as("Alpha", see());
        assert_eq!(desk.asks(), "Let “Alpha” go on?");
    }

    /// Nobody can say which one of them they mean, so it is all of them.
    #[test]
    fn stop_between_two_calls_stops_every_agent_and_says_so() {
        let mut desk = Desk::without_questions();
        assert!(!desk.call_as("Alpha", see()).join().unwrap().failed);
        desk.next();
        desk.the_other_one_calls();
        assert!(!desk.call_as("Beta", see()).join().unwrap().failed);
        desk.next();
        let stopped = "Stopped. Your coding agents do nothing more until you allow them";
        assert_eq!(desk.says("stop"), stopped);
        for name in ["Beta", "Alpha"] {
            let call = desk.call_as(name, see());
            assert_eq!(desk.asks(), format!("Let “{name}” go on?"));
            desk.engine.choose_aloud(0);
            assert!(!call.join().unwrap().failed);
            desk.next();
            desk.the_other_one_calls();
        }
    }

    #[test]
    fn without_questions_an_agent_goes_on_after_an_hour_as_well() {
        let mut desk = Desk::made(|agents| agents.forgotten = Duration::ZERO);
        *desk.tools.0.no_questions.lock().unwrap() = true;
        for _ in 0..3 {
            desk.does(see());
        }
        // With the questions, it is asked about again.
        *desk.tools.0.no_questions.lock().unwrap() = false;
        for _ in 0..2 {
            let call = desk.call(see());
            assert_eq!(desk.asks(), "Let “A coding agent” use openctrl?");
            desk.engine.press(Action::Choose(0));
            assert!(!call.join().unwrap().failed);
            desk.next();
        }
    }

    /// One that was never allowed by a hand does not stay allowed.
    #[test]
    fn whoever_switches_the_questions_on_is_asked_from_the_next_call_on() {
        let mut desk = Desk::without_questions();
        desk.does(see());
        desk.does(steps([press()]));
        *desk.tools.0.no_questions.lock().unwrap() = false;
        let call = desk.call(steps([press(), delete()]));
        assert_eq!(desk.asks(), "Let “A coding agent” use openctrl?");
        desk.engine.press(Action::Choose(0));
        assert!(desk.asks().contains("Delete"));
        desk.engine.press(Action::Choose(0));
        assert!(!call.join().unwrap().failed);
        desk.next();
        assert_eq!(desk.pressed(), 3);
        // And one that was, stays so without them.
        *desk.tools.0.no_questions.lock().unwrap() = true;
        desk.does(steps([delete()]));
    }

    #[test]
    fn without_questions_stop_is_still_a_stop_until_they_say_go_on() {
        let mut desk = Desk::without_questions();
        desk.does(see());
        *desk.tools.0.stops.lock().unwrap() = true; // as soon as it presses something
        let reply = desk.call(steps([press(), press()])).join().unwrap();
        assert!(reply.failed && reply.text.contains("Stop"));
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
        *desk.tools.0.stops.lock().unwrap() = false;
        let call = desk.call(steps([press()]));
        let Scene::Question {
            title, by_voice, ..
        } = desk.next()
        else {
            panic!("no question")
        };
        assert_eq!((title.as_str(), by_voice), (GO_ON, ByVoice::Plainly));
        assert_eq!(desk.pressed(), 1);
        desk.engine.choose_aloud(0);
        assert!(!call.join().unwrap().failed);
        desk.next();
        // Once is enough.
        desk.does(steps([press(), delete()]));
        assert_eq!(desk.pressed(), 4);
        // Between two calls it counts as well, and what came before is forgiven only once.
        let call = desk.stopped();
        desk.engine.choose_aloud(0);
        assert!(!call.join().unwrap().failed);
    }

    /// It can press the button, but not say a yes.
    #[test]
    fn without_questions_a_stopped_agent_cannot_let_itself_go_on() {
        let mut desk = Desk::without_questions();
        *desk.tools.0.a_program_presses.lock().unwrap() = true;
        desk.does(see());
        desk.does(steps([press()]));
        let call = desk.stopped();
        desk.engine.press(Action::Choose(0));
        assert_eq!(desk.asks(), GO_ON, "again");
        assert_eq!(desk.pressed(), 1);
        desk.engine.choose_aloud(0);
        assert!(!call.join().unwrap().failed);
        assert_eq!(desk.pressed(), 2);
    }

    /// Otherwise a stop would last only until somebody starts the agent again, or for an hour, or until it has another name.
    #[test]
    fn a_stopped_agent_does_not_simply_begin_anew() {
        let goes_on = |desk: &mut Desk, call: JoinHandle<Reply>| {
            desk.engine.choose_aloud(0);
            assert!(!call.join().unwrap().failed);
            desk.next();
            desk.does(see());
        };
        let mut desk = Desk::without_questions();
        desk.does(see());
        desk.does(steps([press()]));
        desk.says("stop");
        desk.starts_the_agent_anew();
        let call = desk.call(see());
        assert_eq!(desk.asks(), GO_ON);
        goes_on(&mut desk, call);
        // After that, a new one may begin, although the old one was never heard of again.
        desk.starts_the_agent_anew();
        desk.does(see());

        let mut desk = Desk::made(|agents| agents.forgotten = Duration::ZERO);
        *desk.tools.0.no_questions.lock().unwrap() = true;
        desk.does(see());
        desk.says("stop");
        let call = desk.call(see());
        assert_eq!(desk.asks(), GO_ON);
        goes_on(&mut desk, call);

        let mut desk = Desk::without_questions();
        desk.does(see());
        desk.does(steps([press()]));
        let call = desk.stopped();
        desk.engine.press(Action::Stop); // no answer
        assert!(call.join().unwrap().failed);
        desk.next();
        let call = desk.call_as("Somebody else", see());
        assert_eq!(desk.asks(), "Let “Somebody else” go on?");
        desk.engine.choose_aloud(1);
        assert!(call.join().unwrap().failed);
        assert_eq!(desk.pressed(), 1);
    }

    /// Stop is about those who worked. Another one that begins later was never stopped.
    #[test]
    fn a_stop_says_nothing_about_an_agent_that_comes_later() {
        let mut desk = Desk::without_questions();
        desk.does(see());
        desk.does(steps([press()]));
        desk.says("stop");
        desk.starts_the_agent_anew();
        let reply = desk.call_as("Another one", see()).join().unwrap();
        assert!(!reply.failed, "{}", reply.text);
    }

    /// The switch in the settings takes a hand, so it must not be the only way back. The agent hears that it calls again only if
    /// they ask it to, and then the card is there once more.
    #[test]
    fn without_questions_a_no_to_going_on_can_be_taken_back_aloud() {
        let mut desk = Desk::without_questions();
        desk.does(see());
        desk.does(steps([press()]));
        let changes: [fn(&Desk); 3] = [
            |_| {},
            Desk::starts_the_agent_anew,
            |desk| desk.last.is_switched_off(),
        ];
        desk.says("stop");
        for change in changes {
            let call = desk.call(steps([press()]));
            assert_eq!(desk.asks(), GO_ON);
            desk.engine.choose_aloud(1);
            let reply = call.join().unwrap();
            assert!(reply.failed && !reply.text.contains("off and on"));
            assert!(reply.text.contains("unless they ask you to"));
            desk.next();
            change(&desk);
        }
        assert_eq!(desk.pressed(), 1);
        let call = desk.call(see());
        assert_eq!(desk.asks(), GO_ON);
        desk.engine.choose_aloud(0);
        assert!(!call.join().unwrap().failed);
        desk.next();
        desk.does(steps([press()]));
        assert_eq!(desk.pressed(), 2);
    }

    /// The questions are off for everything else. That does not turn an earlier no into a yes.
    #[test]
    fn a_no_to_an_agent_outlasts_the_questions() {
        let mut desk = Desk::new();
        let call = desk.call(see());
        assert_eq!(desk.asks(), "Let “A coding agent” use openctrl?");
        desk.engine.press(Action::Choose(1));
        assert!(call.join().unwrap().failed);
        desk.next();
        let reply = desk.call(see()).join().unwrap();
        assert!(reply.text.contains("off and on"), "{}", reply.text);
        *desk.tools.0.no_questions.lock().unwrap() = true;
        let call = desk.call(see());
        assert_eq!(desk.asks(), GO_ON);
        desk.engine.choose_aloud(0);
        assert!(!call.join().unwrap().failed);
    }

    /// An agent that was started anew knows nothing of what it did before.
    #[test]
    fn without_questions_the_same_is_not_paid_again_after_a_new_start() {
        let mut desk = Desk::without_questions();
        *desk.tools.0.has_a_bill.lock().unwrap() = true;
        desk.does(see());
        desk.does(steps([delete()]));
        for _ in 0..2 {
            desk.starts_the_agent_anew();
            desk.does(see());
            let reply = desk.call(steps([delete()])).join().unwrap();
            assert!(reply.failed);
            assert!(reply.text.contains("paid already"), "{}", reply.text);
            desk.next();
        }
        assert_eq!(desk.pressed(), 1);
    }

    /// It decides for itself what only needs a yes, and asks for what nobody else knows.
    #[test]
    fn without_questions_an_agent_can_still_ask_what_it_has_to_know() {
        let mut desk = Desk::without_questions();
        let ask = |question: &str| Wants::AskUser {
            question: question.into(),
            choices: vec![],
        };
        let reply = desk.call(ask("Shall I delete it?")).join().unwrap();
        assert!(reply.text.contains("Nobody was asked"), "{}", reply.text);
        assert!(matches!(desk.next(), Scene::Done { .. }));
        let call = desk.call(ask("Which folder?"));
        assert_eq!(desk.asks(), "Which folder?");
        desk.engine.answer(&"Invoices".into());
        assert!(call.join().unwrap().text.contains("Invoices"));
    }

    /// Somebody who works without their hands says the next thing, and does not wait until the card has gone.
    #[test]
    fn a_new_command_ends_the_card_and_the_agent_stays_stopped() {
        let mut desk = Desk::without_questions();
        *desk.tools.0.text.lock().unwrap() = Some(String::new());
        desk.does(see());
        desk.does(steps([press()]));
        let call = desk.stopped();
        let wish: openctrl_core::Wish = "type hello".into();
        assert!(!desk.engine.add(&wish), "it is a command of its own");
        assert_eq!(desk.says("type hello"), "Typed it");
        assert!(call.join().unwrap().failed);
        lock(&desk.engine.task).typed = None;
        let call = desk.call(steps([press()]));
        while !matches!(desk.next(), Scene::Question { title, .. } if title == GO_ON) {}
        desk.engine.choose_aloud(0);
        assert!(!call.join().unwrap().failed);
    }

    /// openctrl could do these without an AI. But they are said to whoever works, and a new command would end its call.
    #[test]
    fn plain_words_during_a_call_are_for_the_agent() {
        for words in ["12 plus 30", "make the page smaller"] {
            let mut desk = Desk::without_questions();
            desk.does(see());
            let waits = json!({ "do": "wait_for", "text": "never", "seconds": 1 });
            let call = desk.call(steps([press(), waits]));
            while desk.pressed() == 0 && !call.is_finished() {
                thread::yield_now();
            }
            let wish = openctrl_core::Wish::spoken(words, None);
            assert!(desk.engine.add(&wish), "{words}");
            let heard = call.join().unwrap().text;
            let told = format!("The person said: {words}");
            assert!(heard.contains(&told), "{heard}");
            let end = desk.next();
            assert!(
                matches!(&end, Scene::Done { text, .. } if text == "A coding agent did 1 step"),
                "{end:?}"
            );
        }
    }
}
