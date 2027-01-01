//! Lets coding agents work through openctrl. Their helper calls here, once for every tool that the agent uses. The agent thinks,
//! openctrl judges and acts, and the person sees it in the bar.

use super::{LastCall, Now, Task, Visits, Worker, lock};
use crate::ending::Problem;
use crate::face::{Face, face};
use crate::services::LastAgent;
use openctrl_core::Scene;
use openctrl_core::agent::{Call, Reply, SHOW, SPEAKS, Wants};
use openctrl_core::ai::Step;
use openctrl_core::safety::{ForAgent, Rules};
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_core::steps::read_step;
use openctrl_core::task::{Hands, Heard, Limit, Visit};
use openctrl_core::touch::Typed;
use openctrl_desktop::link::{Line, Listener};
use openctrl_ui::Show;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How long a question waits for the person. Many agents give up on a tool after a minute.
const PATIENCE: Duration = Duration::from_secs(45);
/// How long one call may take, with a question at its end.
const LONGEST: Duration = Duration::from_secs(52);
/// After so long without a call, the person is asked again before an agent goes on.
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
const NOT_WANTED: &str = "The person does not want you to use openctrl. Do not try again unless they ask you to. If they \
                          changed their mind, they turn “MCP server for coding agents” off and on in the settings of openctrl.";
const NO_ANSWER: &str =
    "The person did not say whether you may use openctrl. Ask them to look at the openctrl bar.";

/// Shares the bar, the mouse and the keyboard with the person's own tasks.
pub struct Agents {
    task: Arc<Mutex<Task>>,
    worker: Worker,
    visits: Visits,
    /// By the process of the helper. The name is nothing to rely on, because every program can use any.
    guests: Mutex<HashMap<u32, Arc<Mutex<Guest>>>>,
    last: LastAgent,
    show: Box<dyn Fn() + Send + Sync>,
    longest: Duration,
}

struct Guest {
    name: String,
    may: May,
    visit: Visit,
    last: Instant,
    /// How often the person had switched off agents when they refused this one.
    times_off: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum May {
    /// The person was not asked yet, or did not answer.
    Unknown,
    Work,
    /// They pressed Stop or said no twice.
    Stopped,
    Never,
}

/// What the agent wants, after all of it was understood.
enum Work {
    Steps(Vec<Step>),
    Ask(String, Vec<String>),
}

impl Agents {
    pub(super) fn new(
        task: Arc<Mutex<Task>>,
        worker: Worker,
        visits: Visits,
        last: LastAgent,
        show: Box<dyn Fn() + Send + Sync>,
    ) -> Agents {
        Agents {
            task,
            worker,
            visits,
            guests: Mutex::default(),
            last,
            show,
            longest: LONGEST,
        }
    }

    /// Answers every helper that calls, until the app ends.
    pub fn serve(self, listener: &Listener) {
        let agents = Arc::new(self);
        while let Ok(mut line) = listener.accept() {
            let agents = agents.clone();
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
                if let Ok(reply) = serde_json::to_string(&reply) {
                    let _ = line.send(&reply);
                }
            });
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
        if !self.worker.tools.agents() {
            return Err(SWITCHED_OFF.into());
        }
        let process = line.process().ok_or(NO_PROCESS)?;
        let work = understand(call.wants)?;
        let _turn = match self.worker.turn.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(turn)) => turn.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(BUSY.into()),
        };
        let guest = self.guest(process, name(&call.agent));
        let mut guest = lock(&guest);
        if guest.may == May::Never && guest.times_off != self.last.times_off() {
            guest.may = May::Unknown;
        }
        if guest.may == May::Never {
            return Err(NOT_WANTED.into());
        }
        if self.is_dictating() {
            return Err(BUSY.into());
        }
        let signal = Signal::default();
        let (number, mut face) = self.begin(&signal, &mut guest)?;
        guest.last = Instant::now();
        guest.visit.limit = Some(Limit {
            end: Instant::now() + self.longest,
            question: PATIENCE,
        });
        let app = self.worker.tools.app_of(process);
        let (result, gave_up) = until_it_gives_up(line, &signal, || {
            self.work(&mut guest, work, app, &mut face, &signal)
        });
        if guest.may == May::Work {
            self.last.is(&guest.name);
        }
        if line.is_gone() {
            guest.visit.was_cut_off();
        }
        let is_stopped = signal.check() == Err(Trouble::Stopped);
        let is_over = matches!(&result, Ok((heard, _)) if heard.over);
        if guest.may == May::Work && !gave_up && (is_stopped || is_over) {
            guest.may = May::Stopped;
        }
        let (scene, reply) = match result {
            Ok((heard, scene)) => {
                let reply = Reply {
                    text: heard.text.as_str().into(),
                    picture: None, // None is offered yet: the ones of a visit are not covered.
                    failed: heard.failed,
                };
                (scene, Ok(reply))
            }
            Err(Refused { scene, why }) => (*scene, Err(why)),
        };
        let scene = match signal.check() {
            Ok(()) => scene,
            Err(_) => done(&face, "Stopped".into()),
        };
        let did = face.progress().finished() > 0;
        self.end(number, scene, &guest, did);
        reply
    }

    fn guest(&self, process: u32, name: String) -> Arc<Mutex<Guest>> {
        let mut guests = lock(&self.guests);
        guests.retain(|_, guest| {
            // One that is locked is just being answered.
            guest
                .try_lock()
                .map_or(true, |guest| guest.last.elapsed() < FORGOTTEN)
        });
        let known = guests
            .get(&process)
            .filter(|guest| lock(guest).name == name);
        if let Some(guest) = known {
            return guest.clone();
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
        if guest.may == May::Work && task.agents_stopped.is_some_and(|at| guest.last < at) {
            guest.may = May::Stopped;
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

    fn end(&self, number: u64, scene: Scene, guest: &Guest, did: bool) {
        let mut task = lock(&self.task);
        let call = LastCall {
            name: guest.name.clone(),
            since: SystemTime::now(),
        };
        if did {
            task.agent_did = Some(call.clone());
        }
        task.agent = (guest.may == May::Work).then_some(call);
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
    ) -> Result<(Heard, Scene), Refused> {
        let tools = &self.worker.tools;
        // Before the question, because it also tells who answers it.
        let _watch = tools.watch(signal)?;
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
        let mut hands = Hands {
            desktop: &mut *desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            did: false,
            entered: false,
        };
        let looks = matches!(&work, Work::Steps(steps) if steps.is_empty());
        let heard = match work {
            Work::Steps(steps) => hands.work(&mut guest.visit, steps),
            Work::Ask(question, choices) => hands.ask(&mut guest.visit, question, choices),
        };
        let name = &guest.name;
        let text = match face.progress().finished() {
            0 if looks && !heard.failed => format!("{name} looked at your screen"),
            0 => format!("{name} has changed nothing"),
            1 => format!("{name} did 1 step"),
            many => format!("{name} did {many} steps"),
        };
        Ok((heard, done(face, text)))
    }

    /// The first time, and again after the person stopped it.
    fn ask_whether(
        &self,
        guest: &mut Guest,
        app: Option<&Running>,
        face: &mut Face,
        signal: &Signal,
    ) -> Result<(), Refused> {
        let name = &guest.name;
        let (title, about, yes, no) = match guest.may {
            May::Work => return Ok(()),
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
                guest.visit.begins_anew();
                Ok(())
            }
            Some(false) => {
                guest.may = May::Never;
                guest.times_off = self.last.times_off();
                Err(Refused {
                    scene: Box::new(done(face, "Not allowed".into())),
                    why: NOT_WANTED.into(),
                })
            }
            None => Err(Refused {
                scene: Box::new(done(face, "Not allowed yet".into())),
                why: NO_ANSWER.into(),
            }),
        }
    }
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

/// Ends the work when the agent lets go of the line. Returns whether it did so, and not the person before it.
fn until_it_gives_up<T>(line: &Line, signal: &Signal, work: impl FnOnce() -> T) -> (T, bool) {
    let (end, ended) = channel::<()>();
    thread::scope(|scope| {
        let watches = scope.spawn(move || {
            while ended.recv_timeout(LOOK_AGAIN) == Err(RecvTimeoutError::Timeout) {
                // An agent that leaves after Stop was stopped all the same.
                if signal.check() == Err(Trouble::Stopped) {
                    return false;
                }
                if line.is_gone() {
                    signal.stop();
                    return true;
                }
            }
            false
        });
        let result = work();
        drop(end);
        (result, watches.join().unwrap_or(false))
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
                    format!(
                        "Nothing was done. Step {place} does not fit the description of this tool."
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
    use crate::engine::LocalEngine;
    use crate::engine::tests::FakeSystem;
    use crate::job::tests::FakeTools;
    use crate::running;
    use futures::StreamExt;
    use futures::channel::mpsc::UnboundedReceiver;
    use futures::executor::block_on;
    use openctrl_core::{Action, Scene, Weight};
    use openctrl_desktop::link::Place;
    use openctrl_ui::Engine;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread::JoinHandle;

    struct Desk {
        engine: LocalEngine<FakeSystem>,
        tools: FakeTools,
        place: Place,
        visits: UnboundedReceiver<UnboundedReceiver<Scene>>,
        /// Those of the visit that is shown.
        scenes: UnboundedReceiver<Scene>,
        last: LastAgent,
        shown: Arc<AtomicU32>,
    }

    impl Desk {
        fn new() -> Desk {
            Desk::with(LONGEST)
        }

        /// So long one call may take.
        fn with(longest: Duration) -> Desk {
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
            agents.longest = longest;
            thread::spawn(move || agents.serve(&listener));
            Desk {
                engine,
                tools,
                place,
                visits,
                scenes: Show::new().1,
                last,
                shown,
            }
        }

        fn call(&self, wants: Wants) -> JoinHandle<Reply> {
            let line = Line::call(&self.place).unwrap();
            let call = Call {
                speaks: SPEAKS,
                agent: "A coding agent".into(),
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
        fn says(&self, words: &str) -> String {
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

    fn press() -> Value {
        json!({ "do": "press", "control": 1 })
    }

    fn steps(steps: impl IntoIterator<Item = Value>) -> Wants {
        Wants::DoSteps {
            steps: steps.into_iter().collect(),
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
        lock(&desk.engine.task).agent.as_mut().unwrap().since = long_ago;
        assert!(!desk.engine.has_agent());
        assert_eq!(desk.says("stop"), "Nothing is running");
        desk.presses_once();
        // This is about the music, and not about the agent.
        lock(&desk.engine.task).agent.as_mut().unwrap().since = SystemTime::now();
        let (show, _scenes) = Show::new();
        desk.engine.submit(&"pause it".into(), show);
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
}
