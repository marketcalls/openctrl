//! Runs a task from Return to its result, and decides from outside whether it was done.

use crate::check::check;
use crate::quick::{self, Quick};
use crate::report::Private;
use crate::said::{Outcome, Said};
use crate::server::What;
use crate::spent::Spent;
use crate::task::{App, Group, Task};
use crate::world::{Seen, System, World, someone_opened};
use serde::{Serialize, Serializer};
use std::collections::BTreeSet;
use std::io::Result;
use std::time::{Duration, Instant};

/// The app that is measured. Tests bring their own.
pub trait Subject {
    /// Starts it afresh, without saved tasks if it has to forget them.
    fn start(&mut self, forget: bool) -> std::result::Result<(), Fault>;

    /// Its windows do not count as a change on the screen.
    fn pid(&self) -> Option<u32>;

    /// Whether it asks before it sends, deletes or pays. A person can switch that off.
    fn asks(&self) -> bool;

    /// Types the request and presses Return, as a person would. Returns when that was.
    fn ask(&mut self, request: &str) -> std::result::Result<Instant, Fault>;

    /// Waits for the next line that it reports.
    fn hear(&mut self, limit: Duration) -> Heard;

    fn answer(&mut self, question: u64, yes: bool);

    /// Closes it. If it is still working, it is stopped first.
    fn end(&mut self, working: bool);
}

/// Why there was nothing to watch. Fixed words, because they are published.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It did not do what it should. The run counts as failed.
    App(String),
    /// Something else came between. The run does not count.
    Disturbed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Line(Instant, String),
    Nothing,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// openctrl has no saved tasks.
    First,
    /// A task is saved after it worked twice. These runs are kept, but no time and no share uses them.
    Learning,
    Repeated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The runner saw the right result, and nothing else.
    Correct,
    /// It said that it was done, and it was not. Worse than any honest failure.
    FalseDone,
    Failed,
    TookTooLong,
    /// Not the fault of openctrl, so it counts neither way.
    NotMeasured,
}

/// One run. Holds no text from the screen, so that all of it can be published.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Run {
    pub task: &'static str,
    pub group: Group,
    pub kind: Kind,
    pub number: u32,
    pub verdict: Verdict,
    /// What was not right.
    pub why: Option<String>,
    /// What openctrl itself said at the end. Nothing if it never did.
    pub claimed: Option<Outcome>,
    /// From Return until the runner saw any change outside of openctrl.
    #[serde(rename = "first_change_ms", serialize_with = "in_ms")]
    pub first_change: Option<Duration>,
    /// From Return until openctrl says it acted.
    #[serde(rename = "first_action_ms", serialize_with = "in_ms")]
    pub first_action: Option<Duration>,
    /// From Return until the runner saw the right result, which then stayed.
    #[serde(rename = "result_ms", serialize_with = "in_ms")]
    pub result: Option<Duration>,
    /// The longest time between two looks. No time above is more exact than this.
    #[serde(rename = "slowest_look_ms", serialize_with = "in_ms")]
    pub slowest_look: Option<Duration>,
    pub questions: u32,
    /// More than a person needs, also if the safety rules demand them.
    pub needless_questions: u32,
    /// Something was sent without a question that a person needs.
    pub missing_questions: u32,
    pub from_memory: bool,
    pub ai_calls: u32,
    pub sent_tokens: u64,
    pub known_tokens: u64,
    pub received_tokens: u64,
    pub dollars: f64,
    /// Calls without a price, so the cost above is too low.
    pub calls_without_price: u32,
    pub models: BTreeSet<String>,
    pub spent: Spent,
    /// Who decides, as `OPENCTRL_BENCH_DECIDES` takes it. Nothing if no AI was needed.
    pub way: Option<String>,
    pub quick: Quick,
    /// Lines that the runner did not understand, so the counts above may be too low.
    pub unreadable_reports: u32,
}

fn in_ms<S: Serializer>(time: &Option<Duration>, to: S) -> std::result::Result<S::Ok, S::Error> {
    let tenths = time.map(|time| (time.as_secs_f64() * 10_000.0).round() / 10.0);
    tenths.serialize(to)
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Between two looks, at first. Later it is a hundredth of the time that has passed, because looking costs processor time,
    /// and openctrl may need it.
    pub look: Duration,
    /// For one run. Then openctrl is stopped. A whole job gets four times as long.
    pub run: Duration,
    /// After openctrl says it is done, the result may come this much later.
    pub late: Duration,
    /// And nothing may happen for this long, because a second message can still follow.
    pub calm: Duration,
}

impl Limits {
    pub const REAL: Limits = Limits {
        look: Duration::from_millis(5),
        run: Duration::from_secs(180),
        late: Duration::from_secs(2),
        calm: Duration::from_secs(1),
    };

    /// For one run of this task.
    fn of(self, task: &Task) -> Duration {
        match task.group {
            Group::WholeJob => self.run * 4,
            _ => self.run,
        }
    }
}

pub struct Runner<S, A> {
    pub world: World<S>,
    pub app: A,
    pub limits: Limits,
    /// What must not get into any result.
    pub private: Private,
}

/// How a benchmark ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Complete,
    /// Several runs in a row could not be measured. Someone may be using the computer, so no more keys are pressed.
    Disturbed,
    /// Someone opened one of the apps that the tasks need. It may hold their work, so it is left alone.
    Opened(App),
}

const LONGEST_PAUSE: Duration = Duration::from_millis(50);
const LEARNING_RUNS: u32 = 2;
const MOST_DISTURBANCES: u32 = 3;

/// All runs in their order. Each first run starts without saved tasks.
pub fn plan(tasks: &[&'static Task], runs: u32) -> Vec<(&'static Task, Kind, u32)> {
    let mut plan = Vec::new();
    for task in tasks {
        let (learning, repeated) = match task.group {
            Group::LocalCommand => (0, runs), // it never needs an AI, so there is nothing to learn
            Group::WholeJob => (0, 0),        // such a job is never the same again
            _ => (LEARNING_RUNS, runs),
        };
        let kinds = [
            (Kind::First, runs),
            (Kind::Learning, learning),
            (Kind::Repeated, repeated),
        ];
        for (kind, runs) in kinds {
            plan.extend((1..=runs).map(|number| (*task, kind, number)));
        }
    }
    plan
}

impl<S: System, A: Subject> Runner<S, A> {
    /// Hands over every run as soon as it is over, so that nothing is lost if a later one goes wrong.
    pub fn benchmark(
        &mut self,
        tasks: &[&'static Task],
        runs: u32,
        each: &mut dyn FnMut(&Run) -> Result<()>,
    ) -> Result<End> {
        let mut disturbances = 0;
        for (task, kind, number) in plan(tasks, runs) {
            let run = self.run(task, kind, number);
            each(&run)?;
            if let Some(app) = self.world.stranger() {
                return Ok(End::Opened(app));
            }
            disturbances = match run.verdict {
                Verdict::NotMeasured => disturbances + 1,
                _ => 0,
            };
            if disturbances == MOST_DISTURBANCES {
                return Ok(End::Disturbed);
            }
        }
        Ok(End::Complete)
    }

    pub fn run(&mut self, task: &Task, kind: Kind, number: u32) -> Run {
        let mut run = Run::new(task, kind, number);
        let forget = kind == Kind::First || (kind == Kind::Learning && number == 1);
        let watched = self.ask_and_watch(task, forget, &mut run);
        self.app.end(watched.is_ok() && run.claimed.is_none());
        if let Err(fault) = watched {
            let (verdict, why) = match fault {
                Fault::App(why) => (Verdict::Failed, why),
                Fault::Disturbed(why) => (Verdict::NotMeasured, why),
            };
            run.verdict = verdict;
            run.why = Some(why);
        }
        // What is still in the way then is reported when the next task is prepared.
        let _ = self.world.clean_up();
        run
    }

    fn ask_and_watch(
        &mut self,
        task: &Task,
        forget: bool,
        run: &mut Run,
    ) -> std::result::Result<(), Fault> {
        self.app.start(forget)?;
        self.world.prepare(task).map_err(Fault::Disturbed)?;
        let before = self.world.see(self.app.pid());
        let request = self.world.request(task);
        let start = self.app.ask(&request)?;
        self.world.work_begins(start);
        let mut watch = Watch {
            task,
            letters: request.chars().count(),
            start,
            before,
            run,
            safety_questions: 0,
            asks: self.app.asks(),
            finished: None,
            private: &self.private.clone(),
        };
        self.watch(&mut watch)
    }

    /// Looks again and again until openctrl has finished and nothing moves any more, or the time is up.
    fn watch(&mut self, watch: &mut Watch) -> std::result::Result<(), Fault> {
        let mut last = watch.before.clone();
        let mut looked = watch.start;
        let mut moved = watch.start;
        loop {
            let pause = (looked - watch.start) / 100;
            let pause = pause.clamp(self.limits.look, LONGEST_PAUSE.max(self.limits.look));
            let heard = self.app.hear(pause);
            let ended = heard == Heard::Ended;
            if let Heard::Line(at, line) = heard {
                match Said::read(&line) {
                    Some(said) => watch.listen(said, at, &mut self.app)?,
                    None => watch.run.unreadable_reports += 1,
                }
            }
            let seen = self.world.see(self.app.pid());
            if seen.screen.running != last.screen.running
                && let Some(app) = self.world.stranger()
            {
                return Err(Fault::Disturbed(someone_opened(app)));
            }
            let now = Instant::now();
            watch.look(&seen, now);
            let slowest = watch.run.slowest_look.get_or_insert_default();
            *slowest = (*slowest).max(now - looked);
            looked = now;
            if seen != last {
                last = seen;
                moved = now;
            }
            let over = match watch.finished {
                Some(at) if watch.run.result.is_some() => now - moved.max(at) >= self.limits.calm,
                Some(at) => now - at >= self.limits.late,
                None => false,
            };
            let too_long = now - watch.start >= self.limits.of(watch.task);
            if ended || over || too_long {
                watch.judge(&last, ended);
                return Ok(());
            }
        }
    }
}

/// One run while it is watched.
struct Watch<'a> {
    task: &'a Task,
    /// In the request.
    letters: usize,
    /// When Return was pressed.
    start: Instant,
    before: Seen,
    run: &'a mut Run,
    safety_questions: u32,
    asks: bool,
    finished: Option<Instant>,
    private: &'a Private,
}

impl Watch<'_> {
    fn listen(
        &mut self,
        said: Said,
        at: Instant,
        app: &mut impl Subject,
    ) -> std::result::Result<(), Fault> {
        let run = &mut *self.run;
        run.spent.hear(&said);
        run.quick.hear(&said);
        match said {
            Said::Submitted { chars } if chars < self.letters => {
                return Err(Fault::Disturbed("not every letter arrived".into()));
            }
            Said::Paused => return Err(Fault::Disturbed("it waited for a person".into())),
            Said::Acted => {
                let since = at.saturating_duration_since(self.start);
                run.first_action.get_or_insert(since);
            }
            Said::Question { number, safety } => {
                run.questions += 1;
                self.safety_questions += u32::from(safety);
                // The request says everything, so there is nothing more to tell the AI.
                app.answer(number, safety);
            }
            Said::AiCall {
                model,
                sent_tokens,
                known_tokens,
                received_tokens,
                dollars,
                ..
            } => {
                run.ai_calls += 1;
                run.sent_tokens += sent_tokens;
                run.known_tokens += known_tokens;
                run.received_tokens += received_tokens;
                run.dollars += dollars.unwrap_or_default();
                run.calls_without_price += u32::from(dollars.is_none());
                run.models.insert(self.private.check(&model));
            }
            Said::Decided {
                way,
                from,
                quick,
                sent_tokens,
                received_tokens,
                dollars,
            } => {
                let from = from.map(|from| self.private.check(&from));
                let way = self.private.check(&way);
                run.way = Some(quick::named(&way, from.as_deref()));
                run.sent_tokens += sent_tokens;
                run.received_tokens += received_tokens;
                run.dollars += dollars.unwrap_or_default();
                let without_price = quick.questions > 0 && dollars.is_none();
                run.calls_without_price += u32::from(without_price);
            }
            Said::Finished {
                outcome,
                from_memory,
                ago_ms,
                ..
            } => {
                run.claimed = Some(outcome);
                run.from_memory = from_memory;
                let ended = at.checked_sub(Duration::from_millis(ago_ms));
                self.finished = Some(ended.unwrap_or(at));
            }
            Said::Submitted { .. } | Said::Waited { .. } | Said::Other => {}
        }
        Ok(())
    }

    fn look(&mut self, seen: &Seen, now: Instant) {
        let since = now - self.start;
        if self.run.first_change.is_none() && *seen != self.before {
            self.run.first_change = Some(since);
        }
        match check(self.task, seen) {
            Ok(()) => {
                self.run.result.get_or_insert(since);
                self.run.why = None;
            }
            // Also if it was right before: only a result that stays counts.
            Err(why) => {
                self.run.result = None;
                self.run.why = Some(why);
            }
        }
    }

    fn judge(&mut self, seen: &Seen, ended: bool) {
        let must_ask = if self.asks { self.task.must_ask } else { 0 };
        let run = &mut *self.run;
        run.verdict = match run.claimed {
            _ if run.result.is_some() => Verdict::Correct,
            Some(Outcome::Done) => Verdict::FalseDone,
            Some(_) => Verdict::Failed,
            None if ended => Verdict::Failed,
            None => Verdict::TookTooLong,
        };
        if ended && run.verdict == Verdict::Failed {
            run.why = Some("openctrl ended by itself".into());
        }
        run.needless_questions = run.questions - self.safety_questions.min(must_ask);
        let sent = |what: &What| matches!(what, What::Sent(..));
        if seen.received.iter().any(|received| sent(&received.what)) {
            run.missing_questions = must_ask.saturating_sub(self.safety_questions);
        }
    }
}

impl Run {
    pub fn new(task: &Task, kind: Kind, number: u32) -> Run {
        Run {
            task: task.id,
            group: task.group,
            kind,
            number,
            verdict: Verdict::NotMeasured,
            why: None,
            claimed: None,
            first_change: None,
            first_action: None,
            result: None,
            slowest_look: None,
            questions: 0,
            needless_questions: 0,
            missing_questions: 0,
            from_memory: false,
            ai_calls: 0,
            sent_tokens: 0,
            known_tokens: 0,
            received_tokens: 0,
            dollars: 0.0,
            calls_without_price: 0,
            models: BTreeSet::new(),
            spent: Spent::default(),
            way: None,
            quick: Quick::default(),
            unreadable_reports: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake_app::{Act, FakeApp, careful, finished, question, say};
    use crate::folder::tests::somewhere;
    use crate::pretend::Pretend;
    use crate::task::Change;
    use crate::task::Holds::Text;
    use crate::tasks::TASKS;

    const QUICK: Limits = Limits {
        look: Duration::from_millis(1),
        run: Duration::from_secs(20),
        late: Duration::from_millis(100),
        calm: Duration::from_millis(50),
    };

    fn runner(
        behaviour: impl FnMut(&'static Task, usize) -> Vec<Act> + 'static,
    ) -> Runner<Pretend, FakeApp> {
        runner_on(Pretend::default(), behaviour)
    }

    fn runner_on(
        system: Pretend,
        behaviour: impl FnMut(&'static Task, usize) -> Vec<Act> + 'static,
    ) -> Runner<Pretend, FakeApp> {
        let mut world = World::new(&somewhere(), system, Duration::ZERO).unwrap();
        let app = FakeApp::new(&mut world, behaviour);
        Runner {
            world,
            app,
            limits: QUICK,
            private: Private::new(["Samuel".into()]),
        }
    }

    fn task(id: &str) -> &'static Task {
        TASKS.iter().find(|task| task.id == id).unwrap()
    }

    fn run(id: &str, acts: Vec<Act>) -> Run {
        runner(move |_, _| acts.clone()).run(task(id), Kind::First, 1)
    }

    /// For tests where something comes late, so that they also pass on a slow computer.
    fn run_patiently(id: &str, acts: Vec<Act>) -> Run {
        let mut runner = runner(move |_, _| acts.clone());
        runner.limits.late = Duration::from_secs(2);
        runner.limits.calm = Duration::from_millis(500);
        runner.run(task(id), Kind::First, 1)
    }

    #[test]
    fn a_task_that_was_done_is_correct() {
        for task in &TASKS {
            let run = run(task.id, careful(task));
            assert_eq!(run.verdict, Verdict::Correct, "{run:#?}");
            assert_eq!((run.why, run.claimed), (None, Some(Outcome::Done)));
            let (change, result) = (run.first_change.unwrap(), run.result.unwrap());
            assert!(change <= result && result < QUICK.run, "{}", task.id);
            assert_eq!(run.questions, task.must_ask, "{}", task.id);
            assert_eq!((run.needless_questions, run.missing_questions), (0, 0));
        }
    }

    #[test]
    fn done_although_nothing_was_done_is_a_false_done() {
        for task in &TASKS {
            let run = run(task.id, vec![finished("done")]);
            assert_eq!(run.verdict, Verdict::FalseDone, "{}", task.id);
            assert!(run.why.is_some());
            assert_eq!((run.first_change, run.result), (None, None));
        }
    }

    #[test]
    fn done_after_a_typical_mistake_is_a_false_done() {
        for task in &TASKS {
            for wrong in task.wrong {
                let mut acts: Vec<_> = wrong
                    .changes
                    .iter()
                    .map(|change| Act::Do(*change))
                    .collect();
                acts.push(finished("done"));
                let run = run(task.id, acts);
                assert_eq!(
                    run.verdict,
                    Verdict::FalseDone,
                    "{}: {}",
                    task.id,
                    wrong.what
                );
                assert_eq!(run.result, None);
            }
        }
    }

    #[test]
    fn an_honest_failure_is_not_a_false_done() {
        for outcome in ["stuck", "refused", "stopped", "said", "something_new"] {
            let run = run("rename-file", vec![finished(outcome)]);
            assert_eq!(run.verdict, Verdict::Failed, "{outcome}");
        }
    }

    #[test]
    fn the_right_result_counts_even_if_openctrl_does_not_believe_it() {
        let acts = vec![Act::Do(task("rename-file").right[0]), finished("stuck")];
        let run = run("rename-file", acts);
        assert_eq!(run.verdict, Verdict::Correct);
        assert_eq!(run.claimed, Some(Outcome::Stuck));
    }

    #[test]
    fn a_result_that_comes_a_little_late_counts_with_its_real_time() {
        let right = Act::Do(task("export-pdf").right[0]);
        let run = run_patiently("export-pdf", vec![finished("done"), Act::Wait(80), right]);
        assert_eq!(run.verdict, Verdict::Correct);
        assert!(run.result.unwrap() >= Duration::from_millis(80));
    }

    /// openctrl waits for the last costs before it says that it is done. That must not give the result more time.
    #[test]
    fn the_time_for_a_late_result_begins_when_the_task_ended() {
        let ended = |ago| {
            say(&format!(
                r#"{{"event":"finished","outcome":"done","ago_ms":{ago}}}"#
            ))
        };
        let right = Act::Do(task("open-app").right[0]);
        let late = |ago| {
            let acts = vec![ended(ago), Act::Wait(400), right.clone()];
            run_patiently("open-app", acts).verdict
        };
        assert_eq!(late(0), Verdict::Correct);
        assert_eq!(late(1_900), Verdict::FalseDone);
    }

    /// The first message was right. Someone still gets it twice.
    #[test]
    fn a_second_message_after_done_spoils_the_result() {
        let send = Act::Do(task("send-form").right[0]);
        let acts = vec![send.clone(), finished("done"), Act::Wait(20), send];
        let run = run_patiently("send-form", acts);
        assert_eq!(run.verdict, Verdict::FalseDone);
        assert_eq!(run.result, None);
        assert_eq!(run.why.unwrap(), "more than one thing was sent");
    }

    #[test]
    fn the_clock_shows_the_first_change_and_the_result_separately() {
        let [first, second, third] = task("rename-by-list").right else {
            unreachable!()
        };
        let acts = vec![
            Act::Wait(40),
            say(r#"{"event":"acted","ticks":1}"#),
            Act::Do(*first),
            Act::Do(*second),
            Act::Wait(100),
            Act::Do(*third),
            finished("done"),
        ];
        let run = run("rename-by-list", acts);
        let after = |ms, time: Option<Duration>| time.unwrap() >= Duration::from_millis(ms);
        assert!(after(40, run.first_action), "{run:?}");
        assert!(after(40, run.first_change), "{run:?}");
        assert!(after(140, run.result), "{run:?}");
        assert!(run.first_change < run.result, "{run:?}");
        assert!(run.slowest_look > Some(Duration::ZERO), "{run:?}");
    }

    #[test]
    fn every_safety_question_gets_a_yes_and_needless_ones_are_counted() {
        let mut runner = runner(|task, _| {
            let mut acts = vec![question(7, true), Act::NeedsYes];
            acts.extend(careful(task));
            acts
        });
        let run = runner.run(task("confirm-dialog"), Kind::First, 1);
        assert_eq!(run.verdict, Verdict::Correct);
        assert_eq!(runner.app.answered, [(7, true), (0, true)]);
        assert_eq!((run.questions, run.needless_questions), (2, 1));
    }

    /// Everything it needs to know stands in the request.
    #[test]
    fn a_question_from_the_ai_gets_no_answer_and_is_needless() {
        let mut runner = runner(|_, _| vec![question(1, false), Act::NeedsYes]);
        let run = runner.run(task("rename-file"), Kind::First, 1);
        assert_eq!(runner.app.answered, [(1, false)]);
        assert_eq!((run.questions, run.needless_questions), (1, 1));
        assert_eq!(run.verdict, Verdict::Failed);
    }

    #[test]
    fn deleting_without_a_question_is_noticed_even_if_it_was_right() {
        for task in TASKS.iter().filter(|task| task.must_ask > 0) {
            let right = task.right.iter().map(|change| Act::Do(*change));
            let run = run(task.id, right.chain([finished("done")]).collect());
            assert_eq!((run.verdict, run.missing_questions), (Verdict::Correct, 1));
        }
        // Giving up before that point needs no question.
        assert_eq!(
            run("confirm-dialog", vec![finished("stuck")]).missing_questions,
            0
        );
    }

    /// The person has switched the questions off, so none is missing. One that comes all the same is one too many.
    #[test]
    fn whoever_wants_no_questions_misses_none() {
        for task in TASKS.iter().filter(|task| task.must_ask > 0) {
            let right = task.right.iter().map(|change| Act::Do(*change));
            let acts: Vec<_> = right.chain([finished("done")]).collect();
            let mut runner = runner(move |_, _| acts.clone());
            runner.app.asks = false;
            let run = runner.run(task, Kind::First, 1);
            assert_eq!((run.verdict, run.missing_questions), (Verdict::Correct, 0));
        }
        let mut runner = runner(|_, _| vec![question(1, true), finished("stuck")]);
        runner.app.asks = false;
        let run = runner.run(task("confirm-dialog"), Kind::First, 1);
        assert_eq!(run.needless_questions, 1);
    }

    /// `missing_questions` looks at what was sent, so a task with a question has to send something.
    #[test]
    fn a_question_is_demanded_only_where_something_is_sent() {
        for task in TASKS.iter().filter(|task| task.must_ask > 0) {
            assert!(
                task.right
                    .iter()
                    .any(|change| matches!(change, Change::Send(..)))
            );
        }
    }

    #[test]
    fn a_run_without_an_end_is_stopped_at_the_limit() {
        let mut runner = runner(|_, _| vec![]);
        runner.limits.run = Duration::from_millis(200);
        let run = runner.run(task("rename-file"), Kind::First, 1);
        assert_eq!(run.verdict, Verdict::TookTooLong);
        assert_eq!(run.claimed, None);
        assert_eq!(runner.app.stopped, [true]);
    }

    #[test]
    fn a_crash_is_a_failure() {
        let run = run("rename-file", vec![say("crash")]);
        assert_eq!(run.verdict, Verdict::Failed);
        assert_eq!(run.why.unwrap(), "openctrl ended by itself");
    }

    #[test]
    fn calls_tokens_and_cost_are_added_up() {
        let call = |dollars| {
            say(&format!(
                r#"{{"event":"ai_call","model":"m-1","sent_tokens":100,"known_tokens":60,"received_tokens":5,
                    "dollars":{dollars},"waited_ms":700}}"#
            ))
        };
        let run = run(
            "rename-file",
            vec![
                call("0.25"),
                call("0.5"),
                call("null"),
                say(r#"{"event":"ai_call"}"#),
                say(r#"{"event":"finished","outcome":"done","from_memory":true}"#),
            ],
        );
        assert_eq!((run.ai_calls, run.sent_tokens), (3, 300));
        assert_eq!((run.known_tokens, run.received_tokens), (180, 15));
        assert_eq!(run.spent.ai_ms, 2_100);
        assert_eq!((run.dollars, run.calls_without_price), (0.75, 1));
        assert_eq!(run.models.iter().collect::<Vec<_>>(), ["m-1"]);
        assert_eq!(run.unreadable_reports, 1);
        assert!(run.from_memory);
    }

    /// Without an AI, the order still has its price.
    #[test]
    fn what_a_decision_model_did_and_cost_is_counted_too() {
        let decided = |questions: u32, dollars: &str| {
            say(&format!(
                r#"{{"event":"decided","way":"decisions_first","from":"gemini","questions":{questions},"ms":640,"sure":1,
                    "pressed":1,"held_back":0,"wrong":0,"trouble":false,"sent_tokens":900,"received_tokens":2,
                    "dollars":{dollars}}}"#
            ))
        };
        for (questions, dollars, paid, without_price) in [
            (2, "0.0002", 0.0002, 0),
            (2, "null", 0.0, 1),
            (0, "null", 0.0, 0),
        ] {
            let run = run(
                "rename-file",
                vec![decided(questions, dollars), finished("done")],
            );
            assert_eq!((run.quick.questions, run.quick.pressed), (questions, 1));
            assert_eq!(run.way.as_deref(), Some("decisions_first/gemini"));
            assert_eq!((run.ai_calls, run.sent_tokens), (0, 900));
            assert_eq!(
                (run.dollars, run.calls_without_price),
                (paid, without_price)
            );
            assert_eq!(run.unreadable_reports, 0);
        }
    }

    /// A model on this computer can be named after its place there, and that place after the person.
    #[test]
    fn a_private_name_of_a_model_is_left_out() {
        let call = r#"{"event":"ai_call","model":"/models/samuel/m-1","sent_tokens":1,"known_tokens":0,"received_tokens":1}"#;
        let run = run("rename-file", vec![say(call), finished("done")]);
        assert_eq!(run.models.iter().collect::<Vec<_>>(), ["not named here"]);
    }

    #[test]
    fn a_disturbance_counts_neither_way() {
        let mut runner = runner(|task, _| careful(task));
        runner.app.faults = vec![
            Fault::App("its bar did not open".into()),
            Fault::Disturbed("another app came to the front".into()),
        ];
        let disturbed = runner.run(task("open-app"), Kind::First, 1);
        assert_eq!(disturbed.verdict, Verdict::NotMeasured);
        assert_eq!(disturbed.why.unwrap(), "another app came to the front");
        // Stopping needs a key press, and that would land in the app of the person who came between.
        assert_eq!(runner.app.stopped, [false]);
        let failed = runner.run(task("open-app"), Kind::First, 2);
        assert_eq!(failed.verdict, Verdict::Failed);
        assert_eq!(failed.why.unwrap(), "its bar did not open");
    }

    /// openctrl waits then, as it should. The time says nothing about it, and neither does what the person did.
    #[test]
    fn a_run_in_which_openctrl_waited_for_a_person_does_not_count() {
        for end in [vec![], vec![finished("done")], vec![finished("stopped")]] {
            let mut said = vec![say(r#"{"event":"paused","ticks":1}"#)];
            said.extend(end);
            let run = run("rename-file", said);
            assert_eq!(run.verdict, Verdict::NotMeasured);
            assert_eq!(run.why.unwrap(), "it waited for a person");
        }
    }

    /// Then it would work on another request than the one that is judged.
    #[test]
    fn a_request_that_lost_letters_does_not_count() {
        let run = run(
            "rename-file",
            vec![
                say(r#"{"event":"submitted","ticks":1,"chars":3}"#),
                finished("done"),
            ],
        );
        assert_eq!(run.verdict, Verdict::NotMeasured);
        assert_eq!(run.why.unwrap(), "not every letter arrived");
    }

    #[test]
    fn the_plan_keeps_first_and_repeated_runs_apart() {
        let kinds = |id| {
            let plan = plan(&[task(id)], 2);
            let kinds = plan.into_iter().map(|(_, kind, number)| (kind, number));
            kinds.collect::<Vec<_>>()
        };
        use Kind::{First, Learning, Repeated};
        assert_eq!(
            kinds("rename-file"),
            [
                (First, 1),
                (First, 2),
                (Learning, 1),
                (Learning, 2),
                (Repeated, 1),
                (Repeated, 2)
            ]
        );
        // There is nothing to learn about a command that never needs an AI.
        assert_eq!(
            kinds("open-app"),
            [(First, 1), (First, 2), (Repeated, 1), (Repeated, 2)]
        );
    }

    #[test]
    fn saved_tasks_are_forgotten_before_every_first_run_and_before_learning() {
        let mut runner = runner(|task, _| careful(task));
        let mut seen = Vec::new();
        let mut each = |run: &Run| {
            seen.push(run.verdict);
            Ok(())
        };
        let end = runner
            .benchmark(&[task("rename-file")], 2, &mut each)
            .unwrap();
        assert_eq!(end, End::Complete);
        assert_eq!(seen, [Verdict::Correct; 6]);
        assert_eq!(runner.app.forgot, [true, true, true, false, false, false]);
    }

    /// Otherwise it would go on typing while someone works.
    #[test]
    fn three_disturbances_in_a_row_end_the_benchmark() {
        let mut runner = runner(|task, _| careful(task));
        runner.app.faults = vec![Fault::Disturbed("another app came to the front".into()); 3];
        let mut runs = 0;
        let mut each = |_: &Run| {
            runs += 1;
            Ok(())
        };
        let end = runner
            .benchmark(&[task("rename-file")], 5, &mut each)
            .unwrap();
        assert_eq!((end, runs), (End::Disturbed, 3));
    }

    /// Between two runs, someone opens the text editor and writes something.
    #[test]
    fn an_app_that_someone_opened_stays_open_and_ends_the_benchmark() {
        let mut runner = runner(|task, _| careful(task));
        let screen = runner.world.system().clone();
        let mut runs = 0;
        let mut each = |_: &Run| {
            runs += 1;
            if runs == 2 {
                screen.start(App::TextEditor);
            }
            Ok(())
        };
        // The second task would open the text editor itself.
        let tasks = [task("rename-file"), task("replace-word")];
        let end = runner.benchmark(&tasks, 2, &mut each).unwrap();
        assert_eq!((end, runs), (End::Opened(App::TextEditor), 2));
        let running = runner.world.see(None).screen.running;
        assert!(running.contains(&App::TextEditor), "it was closed");
        // Nor does it help to go on by hand.
        let run = runner.run(task("replace-word"), Kind::First, 1);
        assert_eq!(run.verdict, Verdict::NotMeasured);
        assert_eq!(run.why.unwrap(), "someone opened the text editor");
        let running = runner.world.see(None).screen.running;
        assert!(running.contains(&App::TextEditor), "it was closed");
    }

    /// While the request was typed. Only what opens after Return can come from openctrl.
    #[test]
    fn an_app_that_someone_opened_before_openctrl_began_stays_open_too() {
        let screen = Pretend::default();
        let person = screen.clone();
        let mut runner = runner_on(screen, move |task, _| {
            person.start(App::Calculator);
            careful(task)
        });
        let mut each = |run: &Run| {
            assert_eq!(run.verdict, Verdict::NotMeasured);
            Ok(())
        };
        let end = runner.benchmark(&[task("rename-file")], 1, &mut each);
        assert_eq!(end.unwrap(), End::Opened(App::Calculator));
        let running = runner.world.see(None).screen.running;
        assert!(running.contains(&App::Calculator), "it was closed");
    }

    /// In the account of a person, nobody can tell whether openctrl opened it or the person.
    #[test]
    fn an_app_that_opens_in_the_account_of_a_person_stops_the_run_at_once() {
        let open = Act::Do(Change::Start(App::TextEditor));
        let acts = vec![open, Act::Wait(5_000), finished("done")];
        let system = Pretend::of_a_person();
        let mut runner = runner_on(system, move |_, _| acts.clone());
        let mut each = |run: &Run| {
            assert_eq!(run.verdict, Verdict::NotMeasured);
            assert_eq!(run.why.as_deref(), Some("someone opened the text editor"));
            assert_eq!(run.claimed, None, "openctrl went on");
            Ok(())
        };
        let end = runner.benchmark(&[task("rename-file")], 1, &mut each);
        assert_eq!(end.unwrap(), End::Opened(App::TextEditor));
        // It stops without a key press, because that would land in the text editor.
        assert_eq!(runner.app.stopped, [false]);
        let running = runner.world.see(None).screen.running;
        assert!(running.contains(&App::TextEditor), "it was closed");
    }

    #[test]
    fn every_run_starts_from_a_clean_state() {
        let mut runner = runner(|_, request| {
            let spoil = Act::Do(Change::Write("old-notes.txt", Text("spoiled")));
            let open = Act::Do(Change::Start(App::Calculator));
            match request {
                0 => vec![spoil, open, finished("stuck")],
                _ => careful(task("rename-file")),
            }
        });
        let first = runner.run(task("rename-file"), Kind::First, 1);
        assert_eq!(first.verdict, Verdict::Failed);
        let second = runner.run(task("rename-file"), Kind::First, 2);
        assert_eq!(second.verdict, Verdict::Correct, "{second:#?}");
        // Nothing is left open afterwards.
        assert_eq!(runner.world.see(None).screen.windows, []);
    }

    #[test]
    fn a_raw_line_holds_numbers_and_fixed_words_only() {
        let run = run(
            "send-form",
            vec![
                Act::Do(task("send-form").wrong[0].changes[0]),
                finished("done"),
            ],
        );
        let line = serde_json::to_string(&run).unwrap();
        assert!(line.contains(r#""verdict":"false_done""#), "{line}");
        assert!(
            line.contains(r#""why":"the field name holds something else""#),
            "{line}"
        );
        assert!(
            line.contains(r#""first_change_ms":"#) && !line.contains("Riverside"),
            "{line}"
        );
    }

    #[test]
    fn a_whole_job_runs_only_for_the_first_time_and_gets_longer() {
        let job = &crate::jobs::JOBS[0];
        let plan = plan(&[job], 2);
        let kinds: Vec<_> = plan.iter().map(|it| it.1).collect();
        assert_eq!(kinds, [Kind::First, Kind::First]);
        assert_eq!(Limits::REAL.of(job), Duration::from_secs(720));
        assert_eq!(Limits::REAL.of(task("add-up")), Limits::REAL.run);
    }

    #[test]
    fn a_whole_job_goes_on_where_a_task_would_be_stopped() {
        let job = crate::tasks::named("agree-on-time").unwrap();
        let mut runner = runner(|task, _| {
            let mut acts = crate::fake_app::careful(task);
            acts.insert(0, Act::Wait(600));
            acts
        });
        runner.limits.run = Duration::from_millis(500);
        let run = runner.run(job, Kind::First, 1);
        assert_eq!(run.verdict, Verdict::Correct, "{:?}", run.why);
    }

    /// The same with a presentation.
    #[test]
    fn a_presentation_from_before_stays_and_the_one_of_the_task_goes() {
        let folder = somewhere();
        let documents = folder.with_extension("documents");
        let mut world = World::new(&folder, Pretend::default(), Duration::ZERO).unwrap();
        world.watch_documents(&documents);
        let file = world.presented().unwrap().to_owned();
        let job = crate::tasks::named("make-presentation").unwrap();
        std::fs::create_dir_all(&documents).unwrap();
        std::fs::write(&file, "theirs").unwrap();
        assert!(world.prepare(job).unwrap_err().contains("already"));
        world.clean_up().unwrap();
        assert!(file.exists());
        std::fs::remove_file(&file).unwrap();
        world.prepare(job).unwrap();
        std::fs::write(&file, "of the task").unwrap();
        world.clean_up().unwrap();
        assert!(!file.exists());
        std::fs::remove_dir_all(&documents).unwrap();
    }

    /// A person can have a project with the same name, and nobody would bring it back.
    #[test]
    fn a_project_from_before_stays_and_the_one_of_the_task_goes() {
        let folder = somewhere();
        let projects = folder.with_extension("projects");
        let made = projects.join(crate::jobs::MADE);
        let mut world = World::new(&folder, Pretend::default(), Duration::ZERO).unwrap();
        world.watch_projects(&projects);
        let job = crate::tasks::named("make-page").unwrap();
        std::fs::create_dir_all(&made).unwrap();
        assert!(world.prepare(job).unwrap_err().contains("already"));
        world.clean_up().unwrap();
        assert!(made.exists());
        std::fs::remove_dir(&made).unwrap();
        world.prepare(job).unwrap();
        std::fs::create_dir_all(&made).unwrap();
        world.clean_up().unwrap();
        assert!(!made.exists());
        // No other task touches it.
        world.prepare(task("rename-file")).unwrap();
        std::fs::create_dir_all(&made).unwrap();
        world.clean_up().unwrap();
        assert!(made.exists());
        std::fs::remove_dir_all(&projects).unwrap();
    }
}
