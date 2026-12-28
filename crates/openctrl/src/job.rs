//! One task with the AI, from the person's words to the last scene.

use crate::ending::{self, Problem, problem};
use crate::face::Face;
use openctrl_core::ai::Ai;
use openctrl_core::local::Local;
use openctrl_core::safety::{Rules, Told};
use openctrl_core::screen::{Desktop, Running, Signal};
use openctrl_core::task::{Budget, Hands, Outcome, Rest, Worker};
use openctrl_core::{Part, Progress, Scene, Way};
use std::any::Any;
use std::sync::Arc;

/// What a task needs. It is asked for again for every task, so that a changed setting counts at once.
pub trait Tools: Send + Sync + 'static {
    /// Stops the task on the stop keys and pauses it when the person takes the mouse, until it is dropped. Without this proof
    /// that Stop works, no task starts.
    fn watch(&self, signal: &Signal) -> Result<Box<dyn Any>, Problem>;
    /// Nothing if the person has not chosen one.
    fn ai(&self) -> Result<Option<Arc<dyn Ai>>, Problem>;
    /// Belongs to the thread that asks for it.
    fn desktop(&self) -> Result<Box<dyn Desktop>, Problem>;
    fn rules(&self) -> Rules;
    /// Whether the person switched it on that coding agents may ask for something.
    fn agents(&self) -> bool;
    /// The app that a program belongs to, such as the terminal that a coding agent runs in.
    fn app_of(&self, process: u32) -> Option<Running>;
    /// With what was spent today.
    fn budget(&self) -> Budget;
    /// Adds it to what was spent today.
    fn spent(&self, dollars: f64);
}

/// Can go on after some endings.
pub struct Job {
    rest: Rest,
    /// Needs no AI. With the person's words.
    local: Option<(Local, Told)>,
    /// Dollars of this task that were already added to the day.
    counted: f64,
    /// Dollars that the person allowed in addition.
    more: f64,
}

impl Job {
    pub fn new(words: &str) -> Job {
        Job {
            rest: Rest::new(told(words)),
            local: None,
            counted: 0.0,
            more: 0.0,
        }
    }

    pub fn local(words: &str, local: Local) -> Job {
        Job {
            local: Some((local, told(words))),
            ..Job::new(words)
        }
    }

    /// What the bar shows until the task itself says more.
    pub fn progress(&self) -> Progress {
        self.rest.progress().clone()
    }

    /// Blocks until the task ends. Gives back the last scene, and the job if it can go on. Calls `begins` once nothing is missing
    /// any more.
    pub fn run(
        self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(),
    ) -> (Scene, Option<Job>) {
        self.try_to_run(tools, face, signal, begins)
            .unwrap_or_else(|problem| (problem.into(), None))
    }

    fn try_to_run(
        self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(),
    ) -> Result<(Scene, Option<Job>), Problem> {
        if let Some((local, told)) = &self.local {
            let scene = self.at_once(local, told, tools, face, signal, begins)?;
            return Ok((scene, None));
        }
        let ai = tools.ai()?.ok_or_else(no_ai)?;
        let _watch = tools.watch(signal)?;
        let mut desktop = tools.desktop()?;
        begins();
        let rules = tools.rules();
        let first = tools.budget();
        let mut worker = Worker {
            desktop: &mut *desktop,
            ai: &*ai,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            budget: Budget {
                per_day: first.per_day + self.more,
                per_command: first.per_command + self.more,
                spent_today: first.spent_today - self.counted,
            },
        };
        let report = worker.go_on(self.rest);
        let cost = report.usage.dollars.unwrap_or_default();
        tools.spent(cost - self.counted);
        let job = report.rest.map(|rest| Job {
            rest,
            local: None,
            counted: cost,
            more: match report.outcome {
                Outcome::TooExpensive => self.more + first.per_command,
                _ => self.more,
            },
        });
        let more = format!("${:.2}", first.per_command);
        let scene = ending::scene(report.outcome, face.progress().clone(), &more);
        Ok((scene, job))
    }

    /// Nothing watches the stop keys here, because it is over before anybody could press them. So this also works before the
    /// person allowed openctrl to notice keys.
    fn at_once(
        &self,
        local: &Local,
        told: &Told,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(),
    ) -> Result<Scene, Problem> {
        let mut desktop = tools.desktop()?;
        begins();
        let rules = tools.rules();
        let mut hands = Hands {
            desktop: &mut *desktop,
            person: face,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
        };
        let outcome = local.carry_out(told, &mut hands);
        Ok(ending::scene(outcome, self.progress(), ""))
    }
}

fn told(words: &str) -> Told {
    Told {
        words: Some(words.into()),
        ..Told::default()
    }
}

fn no_ai() -> Problem {
    problem(
        "This needs an AI",
        "Without one I open apps and websites, arrange windows and set the sound. For everything else, choose one in the settings.",
        Some(("Choose an AI", Way::Settings(Part::Ai))),
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::face::{PATIENCE, face};
    use openctrl_core::action::Action;
    use openctrl_core::ai::{AiTrouble, Reply, Request, Step, Usage};
    use openctrl_core::safety::Approved;
    use openctrl_core::screen::{
        Control, ControlId, Look, Place, Role, Settled, Target, Trouble, Window, WindowId,
    };
    use openctrl_ui::Show;
    use std::collections::VecDeque;
    use std::ops::ControlFlow;
    use std::sync::Mutex;
    use std::time::Duration;

    /// A notes app with one button, an AI that says what the test wrote down, and a purse.
    #[derive(Clone, Default)]
    pub struct FakeTools(pub Arc<Inside>);

    #[derive(Default)]
    pub struct Inside {
        pub replies: Mutex<VecDeque<Result<Vec<Step>, AiTrouble>>>,
        /// What one reply costs.
        pub price: Mutex<f64>,
        pub asked: Mutex<usize>,
        pub pressed: Mutex<usize>,
        pub spent: Mutex<Vec<f64>>,
        pub no_ai: Mutex<bool>,
        pub cannot_stop: Mutex<bool>,
        pub no_agents: Mutex<bool>,
        /// The person presses Stop as soon as something was pressed.
        pub stops: Mutex<bool>,
        /// As many as run at the same moment.
        pub watching: Arc<()>,
        /// While the test holds it, the AI thinks.
        pub thinking: Mutex<()>,
    }

    impl FakeTools {
        pub fn saying(replies: impl IntoIterator<Item = Vec<Step>>) -> FakeTools {
            let tools = FakeTools::default();
            *tools.0.replies.lock().unwrap() = replies.into_iter().map(Ok).collect();
            tools
        }
    }

    pub fn press() -> Step {
        Step::Do(Action::Press(ControlId(1)))
    }

    impl Tools for FakeTools {
        fn watch(&self, _: &Signal) -> Result<Box<dyn Any>, Problem> {
            if *self.0.cannot_stop.lock().unwrap() {
                return Err(problem("The stop keys do not work", "", None));
            }
            Ok(Box::new(self.0.watching.clone()))
        }

        fn ai(&self) -> Result<Option<Arc<dyn Ai>>, Problem> {
            let there = !*self.0.no_ai.lock().unwrap();
            Ok(there.then(|| Arc::new(self.clone()) as Arc<dyn Ai>))
        }

        fn desktop(&self) -> Result<Box<dyn Desktop>, Problem> {
            Ok(Box::new(self.clone()))
        }

        fn rules(&self) -> Rules {
            Rules::default()
        }

        fn agents(&self) -> bool {
            !*self.0.no_agents.lock().unwrap()
        }

        fn app_of(&self, process: u32) -> Option<Running> {
            assert_eq!(process, std::process::id());
            Some(Running {
                name: "Terminal".into(),
                id: "com.example.terminal".into(),
                pid: 2,
            })
        }

        fn budget(&self) -> Budget {
            Budget {
                per_day: 5.0,
                per_command: 1.0,
                spent_today: self.0.spent.lock().unwrap().iter().sum(),
            }
        }

        fn spent(&self, dollars: f64) {
            self.0.spent.lock().unwrap().push(dollars);
        }
    }

    impl Ai for FakeTools {
        fn ask(
            &self,
            _: &Request,
            signal: &Signal,
            each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        ) -> Result<Reply, AiTrouble> {
            *self.0.asked.lock().unwrap() += 1;
            drop(self.0.thinking.lock());
            if signal.check() == Err(Trouble::Stopped) {
                return Err(AiTrouble::Stopped);
            }
            let reply = self.0.replies.lock().unwrap().pop_front();
            for step in reply.unwrap_or(Err(AiTrouble::Other("Nothing prepared".into())))? {
                if each(step).is_break() {
                    break;
                }
            }
            Ok(Reply {
                text: "…".into(),
                usage: Usage {
                    dollars: Some(*self.0.price.lock().unwrap()),
                    ..Usage::default()
                },
            })
        }
    }

    impl Desktop for FakeTools {
        fn look(&mut self, _: bool) -> Result<Look, Trouble> {
            let control = |id, role, name: String| Control {
                id: ControlId(id),
                role,
                name,
                enabled: true,
                ..Control::default()
            };
            let notes = *self.0.pressed.lock().unwrap();
            let window = Window {
                id: WindowId(1),
                app: app(),
                title: "Notes".into(),
                place: Place::default(),
                ..Window::default()
            };
            Ok(Look {
                number: 1,
                front: app(),
                window: Some(window),
                controls: vec![
                    control(1, Role::Button, "New note".into()),
                    control(2, Role::Text, format!("{notes} notes")),
                ],
                ..Look::default()
            })
        }

        fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
            let id = match action {
                Action::Press(id) => *id,
                Action::Adjust(_) => return Ok(Target::default()),
                Action::Arrange(..) => {
                    return Ok(Target {
                        app: app(),
                        window: look.window.clone(),
                        ..Target::default()
                    });
                }
                _ => return Err(Trouble::Gone),
            };
            Ok(Target {
                app: app(),
                window: look.window.clone(),
                control: look.controls.iter().find(|c| c.id == id).cloned(),
                language: Some("en".into()),
                ..Target::default()
            })
        }

        fn act(&mut self, _: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
            signal.check()?;
            *self.0.pressed.lock().unwrap() += 1;
            if *self.0.stops.lock().unwrap() {
                signal.stop();
            }
            Ok(None)
        }

        fn settle(&mut self, _: Duration) -> Settled {
            Settled::Quiet
        }
    }

    fn app() -> Running {
        Running {
            name: "Notes".into(),
            id: "com.example.notes".into(),
            pid: 1,
        }
    }

    fn run(job: Job, tools: &FakeTools) -> (Scene, Option<Job>) {
        let (show, scenes) = Show::new();
        let signal = Signal::default();
        let (mut face, _buttons) = face(show, &signal, PATIENCE);
        let end = job.run(tools, &mut face, &signal, &|| {});
        drop(scenes);
        end
    }

    #[test]
    fn a_task_ends_with_what_was_done_and_what_it_cost() {
        let tools = FakeTools::saying([vec![press(), Step::Done("A new note is open.".into())]]);
        *tools.0.price.lock().unwrap() = 0.25;
        let (scene, job) = run(Job::new("make a new note"), &tools);
        let Scene::Done { progress, text, .. } = scene else {
            panic!("{scene:?}")
        };
        assert_eq!(
            (text.as_str(), progress.finished()),
            ("A new note is open", 1)
        );
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
        assert_eq!(tools.0.spent.lock().unwrap().iter().sum::<f64>(), 0.25);
        assert!(job.is_none());
    }

    #[test]
    fn nothing_starts_without_an_ai_or_without_stop() {
        let tools = FakeTools::default();
        *tools.0.no_ai.lock().unwrap() = true;
        let (scene, _) = run(Job::new("make a new note"), &tools);
        let Scene::Problem { title, fix, .. } = scene else {
            panic!("{scene:?}")
        };
        assert_eq!(title, "This needs an AI");
        assert_eq!(fix.unwrap().way, Way::Settings(Part::Ai));

        let tools = FakeTools::saying([vec![press(), Step::Done("Done".into())]]);
        *tools.0.cannot_stop.lock().unwrap() = true;
        let (scene, _) = run(Job::new("make a new note"), &tools);
        assert_eq!(scene, problem("The stop keys do not work", "", None).into());
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
    }

    /// The person can let it go on. That allows one more helping, not everything.
    #[test]
    fn going_on_never_counts_money_twice_and_allows_only_a_little_more() {
        let steps = std::iter::repeat_with(|| vec![press()]);
        let tools = FakeTools::saying(steps.take(9));
        *tools.0.price.lock().unwrap() = 0.6;
        let (scene, job) = run(Job::new("make many notes"), &tools);
        let Scene::Problem { fix, .. } = &scene else {
            panic!("{scene:?}")
        };
        assert_eq!(fix.as_ref().unwrap().way, Way::GoOn);
        assert_eq!(*tools.0.asked.lock().unwrap(), 2);
        let (_, job) = run(job.unwrap(), &tools);
        assert_eq!(*tools.0.asked.lock().unwrap(), 4);
        let spent: f64 = tools.0.spent.lock().unwrap().iter().sum();
        assert!((spent - 2.4).abs() < 0.001, "{spent}");
        assert!(job.is_some());
    }

    #[test]
    fn also_the_limit_of_the_day_can_be_passed_once() {
        let tools = FakeTools::saying([vec![press()], vec![Step::Done("Done".into())]]);
        tools.0.spent.lock().unwrap().push(5.0);
        let (scene, job) = run(Job::new("make a new note"), &tools);
        assert!(matches!(scene, Scene::Problem { .. }), "{scene:?}");
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
        let (scene, _) = run(job.unwrap(), &tools);
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
    }

    #[test]
    fn a_lost_connection_does_not_start_it_all_over() {
        let tools = FakeTools::default();
        *tools.0.replies.lock().unwrap() = VecDeque::from([
            Ok(vec![press()]),
            Err(AiTrouble::NoInternet),
            Err(AiTrouble::NoInternet),
            Err(AiTrouble::NoInternet),
            Ok(vec![Step::Done("Done".into())]),
        ]);
        let (_, job) = run(Job::new("make a new note"), &tools);
        let (scene, _) = run(job.unwrap(), &tools);
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
    }
}
