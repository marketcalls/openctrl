//! Work for a coding agent. It thinks for itself and comes in single calls, so there is no AI here, and nobody knows the words of
//! the person. Everything else is the same as in a task: the same steps, rules and questions.

use super::done::Done;
use super::memory::Rest;
use super::no_questions::{FOR_AN_AGENT, NOT_ABOUT_SLIDES};
use super::page::Seen;
use super::run::Run;
use super::{Budget, Computer, Outcome, Person, Worker, words};
use crate::action::Action;
use crate::ai::{Ai, AiTrouble, Reply, Request, Step, Turn, Usage};
use crate::privacy::Masked;
use crate::safety::{Told, Verdict};
use crate::scene::State;
use crate::screen::{Desktop, Signal, Target, Trouble};
use crate::slides::Presenter;
use std::fmt;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

/// How long one call may take. An agent that gives up earlier never hears what was done, and does it once more.
#[derive(Clone, Copy)]
pub struct Limit {
    /// The first step always runs, or a slow computer would never get anywhere.
    pub end: Instant,
    /// How long a question to the person may stand there. One that has less time waits for the next call.
    pub question: Duration,
}

/// What openctrl keeps from one call of an agent to the next.
pub struct Visit {
    rest: Rest,
    /// What the agent saw last. Its numbers count until it sees something newer.
    shown: Seen,
    /// Of the call that begins now.
    pub limit: Option<Limit>,
    /// Something was done in the last call.
    ran: bool,
    /// The agent does not know what that was.
    is_cut_off: bool,
}

impl Visit {
    /// With what the agent is called, for the person.
    pub fn new(agent: &str) -> Visit {
        let mut rest = Rest::new(Told::default());
        rest.progress.title = words::title(agent);
        Visit {
            rest,
            shown: Seen::default(),
            limit: None,
            ran: false,
            is_cut_off: false,
        }
    }

    /// The agent gave up on the last call, so nobody has heard the answer.
    pub fn was_cut_off(&mut self) {
        self.is_cut_off |= self.ran;
        let after = std::mem::replace(&mut self.rest.notes, std::mem::take(&mut self.rest.report));
        self.rest.notes.extend(after);
    }

    /// What agents have done before this call, perhaps in another visit.
    pub fn goes_on_after(&mut self, done: Done) {
        let Done {
            deeds,
            paid,
            newest,
        } = done.still_counting();
        self.rest.paid = paid;
        self.rest.paid.add_payments(deeds.clone());
        self.rest.deeds = deeds;
        self.rest.newest = newest;
    }

    /// The same after the call. Less than before it if the person has ordered a payment once more meanwhile.
    pub fn done(&self) -> Done {
        Done {
            deeds: self.rest.deeds.clone(),
            paid: self.rest.paid.clone(),
            newest: self.rest.newest.clone(),
        }
    }

    /// The person let it go on after they had stopped it.
    pub fn begins_anew(&mut self) {
        self.rest.refused_once = false;
    }
}

/// Without anything that was shown.
impl fmt::Debug for Visit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Visit")
    }
}

/// What the agent gets to hear.
#[derive(Debug)]
pub struct Heard {
    /// What came of the steps, and what is on the screen now.
    pub text: Masked,
    /// A step did not work, or none could be tried.
    pub failed: bool,
    /// The person pressed Stop or said no twice. The agent gets nothing more until they allow it again.
    pub over: bool,
}

/// What it takes to work for a coding agent.
pub struct Hands<'a> {
    pub desktop: &'a mut dyn Desktop,
    pub person: &'a mut dyn Person,
    /// `Rules::judge`. Whatever stands here, only the rules can make an approval.
    pub judge: &'a dyn Fn(&Action, &Target, &Told) -> Verdict,
    pub signal: &'a Signal,
    /// As in [`Worker`].
    pub presenter: Option<&'a dyn Presenter>,
    /// Set as soon as something was done without an AI that a second time would do once more, or may have been.
    pub did: bool,
    /// The Return key did something else than begin a new line, as far as anybody knows: it sent a message or a form, or opened
    /// what was chosen. The undo keys would take back something else then.
    pub entered: bool,
}

impl Hands<'_> {
    /// Carries out the steps in order, up to the first one that fails, and tells what is on the screen then. Without steps it only
    /// looks. Blocks, so never on the UI thread.
    pub fn work(&mut self, visit: &mut Visit, steps: Vec<Step>) -> Heard {
        let is_cut_off = std::mem::take(&mut visit.is_cut_off);
        let only_tells = is_cut_off && !steps.is_empty();
        if only_tells {
            // Whoever does not know what ran often sends the same again.
            visit.rest.notes.push(CUT_OFF.into());
        }
        let steps = if only_tells { vec![] } else { steps };
        let mut heard = self.run(visit, |run| run.carry_out_all(steps));
        heard.failed |= only_tells;
        visit.ran |= is_cut_off; // perhaps nobody hears this answer either
        heard
    }

    /// Lets the agent ask the person something. The answer never counts as a yes to anything.
    pub fn ask(&mut self, visit: &mut Visit, question: String, choices: Vec<String>) -> Heard {
        self.run(visit, |run| run.ask_for_agent(question, choices))
    }

    /// `part` leaves what the agent hears as the last part of the talk.
    fn run(
        &mut self,
        visit: &mut Visit,
        part: impl FnOnce(&mut Run) -> Result<bool, Outcome>,
    ) -> Heard {
        let mut worker = Worker {
            desktop: &mut *self.desktop,
            ai: &Nobody,
            person: &mut *self.person,
            judge: self.judge,
            signal: self.signal,
            budget: Budget::default(),
            computer: Computer::default(),
            workshop: None,
            hears: None,
            presenter: self.presenter,
            decisions: None, // the agent decides
        };
        // The agent decides for itself how often it tries something.
        visit.rest.failed.clear();
        visit.rest.progress.steps.clear();
        visit.rest.report.clear(); // the last answer was heard
        let rest = std::mem::replace(&mut visit.rest, Rest::new(Told::default()));
        let mut run = Run::new(&mut worker, rest);
        run.shown = std::mem::take(&mut visit.shown);
        run.limit = visit.limit.take();
        let result = part(&mut run);
        visit.ran = run.reply.ran;
        let heard;
        (heard, visit.rest, visit.shown) = run.leave(result);
        heard
    }
}

impl Worker<'_> {
    /// For what openctrl does without an AI in the middle of a task.
    pub(super) fn hands(&mut self) -> Hands<'_> {
        Hands {
            desktop: &mut *self.desktop,
            person: &mut *self.person,
            judge: self.judge,
            signal: self.signal,
            presenter: self.presenter,
            did: false,
            entered: false,
        }
    }
}

const CUT_OFF: &str = "The call before this one was cut off, so you did not hear what ran. It stands above. Nothing of the \
    steps that you sent now was tried. Look at what is there, and send only what is still to do.";
const HAD_BEGUN: &str = "The step after that had begun, so it may have run as well.";
const STOPPED: &str =
    "The person pressed Stop. openctrl does nothing more for you until they allow it again.";
const REFUSED: &str = "openctrl asked the person twice and got no yes. It does nothing more for you until they allow it again.";

impl Run<'_, '_> {
    /// Whether all of them worked. An error is the end of the visit, or something that no step can get around.
    fn carry_out_all(&mut self, steps: Vec<Step>) -> Result<bool, Outcome> {
        self.show();
        let mut worked = true;
        for step in steps {
            if self.hear(step).is_break() {
                worked = false;
                break;
            }
        }
        if let Some(outcome) = self.reply.end.take() {
            return Err(outcome);
        }
        let mut said = std::mem::take(&mut self.reply.answers);
        said.extend(self.take_added());
        for words in said {
            if let Turn::Person(words) = words {
                self.note(format!("The person said: {}", words.as_str()));
            }
        }
        let seen = self.look(false)?;
        let memory = &mut self.memory;
        // What a step does can come late, and the person works here as well between two calls.
        if seen.hidden.is_none() && !memory.newest.same(&seen, &memory.touched) {
            memory.is_another_screen();
        }
        self.tell(&seen);
        self.shown = seen.clone();
        self.memory.is_shown(seen);
        Ok(worked)
    }

    /// Whether there was an answer.
    fn ask_for_agent(&mut self, question: String, choices: Vec<String>) -> Result<bool, Outcome> {
        // In a task, whoever did not answer once is asked no more. An agent asks again much later.
        self.memory.unanswered.clear();
        self.memory.asks_again = false;
        let before = self.memory.notes.len();
        let _ = self.hear(Step::Ask(question, choices));
        if let Some(outcome) = self.reply.end.take() {
            return Err(outcome);
        }
        let answer = self.reply.answers.pop();
        let answered = answer.is_some();
        let notes = self.memory.notes.split_off(before);
        let mut not_shown = [FOR_AN_AGENT.not_shown, NOT_ABOUT_SLIDES].into_iter();
        let why = not_shown.find(|why| notes.iter().any(|it| it == why));
        let text = match answer {
            Some(Turn::Person(text)) => text,
            _ => Masked::fixed(why.unwrap_or("The person did not answer.")),
        };
        self.memory.talk.push(Turn::Screen(text));
        Ok(answered)
    }

    fn leave(mut self, result: Result<bool, Outcome>) -> (Heard, Rest, Seen) {
        let fixed = |text, over| Heard {
            text: Masked::fixed(text),
            failed: true,
            over,
        };
        // Whoever stopped it wants to know what is there.
        let saved = self.memory.shelf.is_saved();
        let saved = saved.map(|saved| format!("{STOPPED} {saved}"));
        let stopped = match saved {
            Some(text) => Heard {
                text: self.memory.masker.mask(&text),
                ..fixed(STOPPED, true)
            },
            None => fixed(STOPPED, true),
        };
        let steps = &self.memory.progress.steps;
        let has_begun = steps.last().is_some_and(|it| it.state == State::Now);
        if self.reply.ran && has_begun {
            self.note(HAD_BEGUN.into());
        }
        let heard = match result {
            // Whatever else was the reason, the person pressed Stop.
            Err(_) if self.worker.signal.check() == Err(Trouble::Stopped) => stopped,
            Err(Outcome::Stopped) => stopped,
            Err(Outcome::Refused) => fixed(REFUSED, true),
            Err(outcome) => {
                let why = match outcome {
                    Outcome::Stuck(trouble) => words::why(&trouble),
                    _ => "openctrl could not go on.".into(),
                };
                Heard {
                    text: self.memory.masker.mask(&why),
                    failed: true,
                    over: false,
                }
            }
            Ok(worked) => Heard {
                text: match self.memory.talk.pop() {
                    Some(Turn::Screen(text)) => text,
                    _ => Masked::fixed(""),
                },
                failed: !worked,
                over: false,
            },
        };
        self.memory.talk.clear();
        (heard, self.memory, self.shown)
    }
}

/// The agent is the one that thinks.
pub(crate) struct Nobody;

impl Ai for Nobody {
    fn ask(
        &self,
        _: &Request,
        _: &Signal,
        _: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        Err(AiTrouble::Other("Nobody is asked here.".into()))
    }

    fn sees(&self) -> bool {
        false
    }

    fn used(&self) -> Usage {
        Usage::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Dial;
    use crate::address::Address;
    use crate::safety::{ForAgent, Rules};
    use crate::scene::Scene;
    use crate::screen::{ControlId, Role, WindowId};
    use crate::task::fake::*;
    use crate::task::run::KEYS_HIDDEN;
    use crate::task::stage::{Stage, stage};
    use std::time::SystemTime;

    struct Agent {
        stage: Stage,
        visit: Visit,
        /// The newest answer.
        screen: String,
    }

    impl Agent {
        fn new(panes: Vec<Pane>) -> Agent {
            let mut agent = Agent {
                stage: stage(panes, []),
                visit: Visit::new("Agent"),
                screen: String::new(),
            };
            let heard = agent.asks(vec![]);
            assert!(!heard.failed && !heard.over);
            agent
        }

        fn asks(&mut self, steps: Vec<Action>) -> Heard {
            self.gives(steps.into_iter().map(Step::Do).collect())
        }

        fn gives(&mut self, steps: Vec<Step>) -> Heard {
            let visit = &mut self.visit;
            let heard = self.stage.hands(|hands| hands.work(visit, steps));
            self.screen = heard.text.as_str().into();
            heard
        }

        /// The number in front of this name, as the agent reads it.
        fn number(&self, name: &str) -> ControlId {
            let name = format!("\"{name}\"");
            let line = self.screen.lines().find(|line| line.contains(&name));
            let line = line.unwrap_or_else(|| panic!("{name} in {}", self.screen));
            let number = line.trim_start_matches('[').split(']').next().unwrap();
            ControlId(number.parse().unwrap())
        }

        fn press(&self, name: &str) -> Action {
            Action::Press(self.number(name))
        }
    }

    fn page() -> Vec<Pane> {
        let next = pane(3, "Notes", "Second", vec![field("Title", "")]);
        let things = vec![
            button("Light", Effect::Switch),
            button("Next", Effect::Open(Box::new(next))),
            button("Delete", Effect::Remove("Light")),
            field("Name", ""),
        ];
        vec![pane(2, "Notes", "First", things)]
    }

    #[test]
    fn an_agent_sees_the_screen_and_works_on_it() {
        let mut agent = Agent::new(page());
        assert!(
            agent.screen.contains("Window: \"First\""),
            "{}",
            agent.screen
        );
        let name = Action::SetValue(agent.number("Name"), "hall".into());
        let heard = agent.asks(vec![agent.press("Light"), name, agent.press("Next")]);
        assert!(!heard.failed && !heard.over);
        assert_eq!(agent.stage.inputs().len(), 3);
        assert!(agent.screen.contains("\"Pressing Light\": done"));
        assert!(
            agent.screen.contains("Window: \"Second\""),
            "what is there now"
        );
        // The numbers come from this answer now.
        let title = Action::SetValue(agent.number("Title"), "plan".into());
        assert!(!agent.asks(vec![title]).failed);
        assert_eq!(agent.stage.value("Title"), "plan");
        let last = agent.stage.person.scenes.last();
        let Some(Scene::Working(progress)) = last else {
            panic!("{last:?}");
        };
        assert_eq!(progress.steps.len(), 1, "only those of this call");
        assert!(
            !agent.screen.contains("Pressing Light"),
            "that was told before"
        );
    }

    #[test]
    fn what_the_person_says_meanwhile_reaches_the_agent() {
        let mut agent = Agent::new(page());
        agent.stage.person.in_pause = ["not the light".into()].into();
        agent.stage.after(0, Moment::Find, |w| w.signal.pause());
        let name = Action::SetValue(agent.number("Name"), "hall".into());
        let heard = agent.asks(vec![agent.press("Light"), name]);
        assert!(heard.failed && !heard.over);
        assert_eq!(agent.stage.inputs(), [""; 0]);
        assert!(agent.screen.contains("The person said: not the light"));
        // It was told, and does not hold back anything any more.
        assert!(!agent.asks(vec![agent.press("Next")]).failed);
        assert!(!agent.screen.contains("not the light"));
    }

    #[test]
    fn words_after_the_last_step_reach_the_agent_too() {
        let mut agent = Agent::new(page());
        agent.stage.person.adds = [vec![], vec!["now the attic".into()]].into();
        let heard = agent.asks(vec![agent.press("Light")]);
        assert!(!heard.failed && !heard.over);
        assert_eq!(agent.stage.inputs(), ["Press Light in First"]);
        assert!(agent.screen.contains("The person said: now the attic"));
    }

    #[test]
    fn the_first_step_that_fails_ends_the_list() {
        let mut agent = Agent::new(page());
        let steps = vec![Action::Press(ControlId(9)), agent.press("Light")];
        let heard = agent.asks(steps);
        assert!(heard.failed && !heard.over);
        assert_eq!(agent.stage.inputs().len(), 0);
        assert!(agent.screen.contains("not done"));
        assert!(agent.screen.contains("\"Light\" = \"off\"") || agent.screen.contains("\"Light\""));
        // It may try again, as often as it likes.
        for _ in 0..3 {
            let heard = agent.asks(vec![Action::Press(ControlId(9))]);
            assert!(heard.failed && !heard.over);
        }
        assert!(!agent.asks(vec![agent.press("Light")]).failed);
    }

    /// The agent does not even hear of it. Only if there is no time left to wait for them, the rest comes in its next call.
    #[test]
    fn a_click_into_another_window_does_not_end_a_call() {
        let letter = || pane(5, "Letters", "To Kim", vec![field("Name", "Kim")]);
        for (left, is_done) in [(60, true), (0, false)] {
            let mut panes = page();
            panes.insert(0, letter());
            let mut agent = Agent::new(panes);
            agent.visit.limit = limit(Duration::from_millis(left * 1_000 + 50), 0);
            let goes = move |w: &mut World| w.person_goes_to(letter());
            agent.stage.after(1, Moment::Find, goes);
            let name = Action::SetValue(agent.number("Name"), "hall".into());
            let heard = agent.asks(vec![agent.press("Light"), name]);
            assert_eq!(!heard.failed, is_done, "{}", agent.screen);
            let typed = agent.stage.inputs().into_iter();
            let typed: Vec<_> = typed.filter(|it| it.starts_with("Fill")).collect();
            assert_eq!(typed == ["Fill Name in First"], is_done, "{typed:?}");
            assert_eq!(agent.screen.contains("not done yet"), !is_done);
        }
    }

    /// An agent thinks for a while between two calls, and the person goes on with their own work. Somebody still notes that, or the next
    /// text would go to where they have just clicked.
    #[test]
    fn what_the_person_did_between_two_calls_counts_in_the_next_one() {
        let letter = || pane(5, "Letters", "To Kim", vec![field("Name", "Kim")]);
        let mut panes = page();
        panes.insert(0, letter());
        let mut agent = Agent::new(panes);
        let types = |agent: &Agent| vec![Action::Type(agent.number("Name"), "hall".into())];
        agent.stage.world.borrow_mut().person_clicks(WindowId(2));
        let heard = agent.asks(types(&agent));
        assert!(heard.failed && !heard.over);
        let told = "The person clicked or typed in this window themselves";
        assert!(agent.screen.contains(told), "{}", agent.screen);
        assert_eq!(agent.stage.inputs(), [""; 0]);

        agent.stage.world.borrow_mut().person_goes_to(letter());
        assert!(!agent.asks(types(&agent)).failed, "{}", agent.screen);
        let sent = agent.stage.inputs();
        assert_eq!(sent, ["Focus a window in To Kim", "Type Name in First"]);
    }

    /// Otherwise it would wait in vain, give up, and hear nothing of what it has done or of what was in the way.
    #[test]
    fn an_agent_hears_that_a_password_is_in_the_way() {
        let mut agent = Agent::new(page());
        agent.visit.limit = limit(Duration::from_millis(50), 0);
        agent
            .stage
            .after(1, Moment::Find, |w| w.signal.keys_are_hidden());
        let name = Action::SetValue(agent.number("Name"), "hall".into());
        let heard = agent.asks(vec![agent.press("Light"), name]);
        assert!(heard.failed && !heard.over, "nobody has stopped it");
        assert_eq!(agent.screen, KEYS_HIDDEN);
        assert_eq!(agent.stage.inputs(), ["Press Light in First"]);
        // What ran before stands in its next answer.
        agent.stage.world.borrow().signal.keys_are_back();
        assert!(!agent.asks(vec![]).failed);
        assert!(agent.screen.contains("\"Pressing Light\": done"));
    }

    fn limit(end: Duration, question: u64) -> Option<Limit> {
        Some(Limit {
            end: Instant::now() + end,
            question: Duration::from_secs(question),
        })
    }

    /// Many agents give up on a call after a minute, hear nothing of it, and do all of it once more.
    #[test]
    fn a_call_ends_in_time_and_says_what_ran() {
        let mut agent = Agent::new(page());
        agent.visit.limit = limit(Duration::from_millis(200), 0);
        let slow = |_: &mut World| std::thread::sleep(Duration::from_millis(300));
        agent.stage.at(Moment::Act, slow);
        let heard = agent.asks(vec![agent.press("Light"), agent.press("Next")]);
        assert!(heard.failed && !heard.over);
        assert_eq!(agent.stage.inputs(), ["Press Light in First"]);
        assert!(agent.screen.contains("\"Pressing Light\": done"));
        let late = "\"Pressing Next\": not done yet, because this call has taken too long";
        assert!(agent.screen.contains(late), "{}", agent.screen);
        // However slow the computer is, each call does something.
        agent.visit.limit = limit(Duration::ZERO, 45);
        assert!(!agent.asks(vec![agent.press("Next")]).failed);
        assert!(agent.screen.contains("Window: \"Second\""));
        // The end of one call is not that of the next.
        let write = |text: &str| Action::SetValue(agent.number("Title"), text.into());
        let both = vec![write("a"), write("b")];
        assert!(!agent.asks(both).failed);
    }

    #[test]
    fn nobody_is_asked_what_came_of_a_step_if_there_is_no_time_to_answer() {
        for (left, asked) in [(40, 0), (50, 1)] {
            let mut agent = Agent::new(page());
            agent.stage.world.borrow_mut().reports = vec![Trouble::Unclear];
            agent.visit.limit = limit(Duration::from_secs(left), 45);
            assert!(agent.asks(vec![agent.press("Light")]).failed);
            assert_eq!(agent.stage.person.questions.len(), asked, "{left}");
        }
    }

    #[test]
    fn a_question_comes_only_if_there_is_time_to_answer_it() {
        let mut agent = Agent::new(vec![chat()]);
        agent.stage.person.yes = [true].into();
        agent.visit.limit = limit(Duration::from_secs(40), 45);
        let write = Action::SetValue(agent.number("Message"), "hi".into());
        let heard = agent.asks(vec![write, agent.press("Send")]);
        assert!(heard.failed && !heard.over);
        assert_eq!(agent.stage.person.questions.len(), 0);
        assert_eq!(agent.stage.value("Message"), "hi");
        assert!(agent.screen.contains("not done yet"), "{}", agent.screen);
        // At the beginning of a call there is.
        assert!(!agent.asks(vec![agent.press("Send")]).failed);
        assert_eq!(agent.stage.sent(), ["hi"]);
    }

    #[test]
    fn a_wait_that_was_cut_short_does_not_say_that_nothing_came() {
        let mut agent = Agent::new(page());
        let wait = |seconds| Action::WaitFor("Moon".into(), Duration::from_secs(seconds));
        for (seconds, says) in [(60, "not done yet"), (5, "It did not appear")] {
            agent.visit.limit = limit(Duration::from_secs(20), 45);
            assert!(agent.asks(vec![wait(seconds)]).failed);
            assert!(agent.screen.contains(says), "{}", agent.screen);
            let waited = agent.stage.world.borrow_mut().waits_for.take();
            assert!(waited.unwrap() <= Duration::from_secs(seconds.min(20)));
        }
    }

    #[test]
    fn an_agent_that_gave_up_hears_first_what_ran() {
        let mut agent = Agent::new(page());
        let give_up = |agent: &mut Agent| {
            let signal = Signal::default();
            agent.stage.world.borrow_mut().signal = signal.clone();
            agent.stage.after(1, Moment::Act, move |_| signal.stop());
            agent.asks(vec![agent.press("Light"), agent.press("Next")]);
            agent.visit.was_cut_off();
            agent.stage.world.borrow_mut().signal = Signal::default();
        };
        let plan = vec![agent.press("Light"), agent.press("Next")];
        give_up(&mut agent);
        let ran = agent.stage.inputs();
        // It sends the same once more.
        let heard = agent.asks(plan);
        assert!(heard.failed && !heard.over);
        assert_eq!(agent.stage.inputs(), ran);
        for says in [
            "\"Pressing Light\": done",
            "cut off",
            "may have run as well",
        ] {
            assert!(agent.screen.contains(says), "{says}: {}", agent.screen);
        }
        let name = Action::SetValue(agent.number("Name"), "plan".into());
        assert!(!agent.asks(vec![name]).failed, "it knows now");
        assert!(!agent.screen.contains("cut off"));

        // With a look it knows as well.
        let mut agent = Agent::new(page());
        give_up(&mut agent);
        assert!(!agent.asks(vec![]).failed);
        assert!(agent.screen.contains("\"Pressing Light\": done"));
        let name = Action::SetValue(agent.number("Name"), "plan".into());
        assert!(!agent.asks(vec![name]).failed);

        // Whatever it asks the person in between.
        let mut agent = Agent::new(page());
        give_up(&mut agent);
        agent.stage.person.answers = ["Tea".into()].into();
        let visit = &mut agent.visit;
        let ask = |hands: &mut Hands| hands.ask(visit, "Which one?".into(), vec![]);
        agent.stage.hands(ask);
        agent.asks(vec![]);
        assert!(agent.screen.contains("may have run"), "{}", agent.screen);

        // Nothing had run, so there is nothing to hear.
        let mut agent = Agent::new(page());
        let signal = Signal::default();
        agent.stage.world.borrow_mut().signal = signal.clone();
        agent.stage.at(Moment::Find, move |_| signal.stop());
        let light = agent.press("Light");
        agent.asks(vec![light.clone()]);
        agent.visit.was_cut_off();
        agent.stage.world.borrow_mut().signal = Signal::default();
        assert_eq!(agent.stage.inputs(), [""; 0]);
        assert!(!agent.asks(vec![light]).failed);
        assert!(!agent.screen.contains("may have run"), "{}", agent.screen);
    }

    /// "Go on" is a new beginning.
    #[test]
    fn whoever_is_allowed_again_may_hear_one_no() {
        let mut agent = Agent::new(vec![chat()]);
        agent.stage.person.yes = [false, false, false].into();
        let write = Action::SetValue(agent.number("Message"), "hi".into());
        assert!(!agent.asks(vec![write]).failed);
        assert!(!agent.asks(vec![agent.press("Send")]).over);
        assert!(agent.asks(vec![agent.press("Send")]).over);
        agent.visit.begins_anew();
        agent.stage.world.borrow_mut().noes = 0;
        assert!(!agent.asks(vec![]).over);
        assert!(!agent.asks(vec![agent.press("Send")]).over);
    }

    #[test]
    fn it_asks_the_person_every_time_and_a_second_no_is_the_end() {
        let mut agent = Agent::new(vec![chat()]);
        agent.stage.person.yes = [true, false, false].into();
        let write = |agent: &Agent| Action::SetValue(agent.number("Message"), "hi".into());
        assert!(!agent.asks(vec![write(&agent), agent.press("Send")]).failed);
        assert_eq!(agent.stage.sent(), ["hi"]);

        let heard = agent.asks(vec![write(&agent), agent.press("Send")]);
        assert!(heard.failed && !heard.over);
        assert!(agent.screen.contains("The person said no"));
        let heard = agent.asks(vec![agent.press("Send")]);
        assert!(heard.failed && heard.over);
        assert_eq!(agent.stage.person.questions.len(), 3);
        assert_eq!(agent.stage.sent(), ["hi"]);
    }

    #[test]
    fn a_question_that_nobody_answered_is_not_called_a_no() {
        let mut agent = Agent::new(vec![chat()]);
        agent.stage.person.is_away = true;
        let heard = agent.asks(vec![agent.press("Send")]);
        assert!(heard.failed && !heard.over);
        assert!(!agent.screen.contains("said no"), "{}", agent.screen);
        assert!(agent.screen.contains("Nobody answered"), "{}", agent.screen);
        // Without a yes, asking on and on would not help either.
        let heard = agent.asks(vec![agent.press("Send")]);
        assert!(heard.failed && heard.over);
        assert!(!heard.text.as_str().contains("said no"), "{heard:?}");
        assert_eq!(agent.stage.sent(), [""; 0]);
    }

    #[test]
    fn a_site_that_the_person_agreed_to_is_remembered() {
        let mut agent = Agent::new(page());
        agent.stage.person.yes = [true].into();
        let site = |address| Action::OpenUrl(Address::read(address).unwrap().unwrap());
        assert!(!agent.asks(vec![site("https://example.org/one")]).failed);
        assert!(!agent.asks(vec![site("https://example.org/two")]).failed);
        assert_eq!(agent.stage.person.questions.len(), 1);
        assert!(agent.asks(vec![site("https://example.com/")]).failed);
        assert_eq!(agent.stage.person.questions.len(), 2);
    }

    fn site(path: &str) -> Action {
        let address = Address::read(&format!("https://example.org{path}"));
        Action::OpenUrl(address.unwrap().unwrap())
    }

    /// How many of these asked, with the real rules and a yes to each.
    fn questions(agent: &mut Agent, paths: &[&str]) -> usize {
        agent.stage.world.borrow_mut().rules = Some(Rules::default());
        let before = agent.stage.person.questions.len();
        for path in paths {
            agent.stage.person.yes = [true].into();
            assert!(!agent.asks(vec![site(path)]).failed, "{path}");
        }
        agent.stage.person.questions.len() - before
    }

    #[test]
    fn a_text_does_not_leave_through_the_path_of_an_address() {
        let mut agent = Agent::new(page());
        assert_eq!(
            questions(&mut agent, &["/", "/news", "/news/garden", "/contact"]),
            1
        );
        let secret = "/Anna-moves-on-Friday-door-code-4711";
        assert_eq!(questions(&mut agent, &[secret]), 1);
        // The person has seen it now.
        assert_eq!(questions(&mut agent, &[secret]), 0);
        // Bit by bit it is the same.
        let bits = [
            "/",
            "/anna",
            "/moves/friday",
            "/door/code",
            "/seven/stairs",
            "/hall/left",
            "/up/twice",
        ];
        assert_eq!(questions(&mut Agent::new(page()), &bits), 2);
    }

    #[test]
    fn a_link_that_stood_on_the_site_opens_without_a_question() {
        let link = thing(
            Role::Link,
            "How to prune old roses in spring",
            Effect::Nothing,
        );
        let mut start = pane(2, "Browser", "Garden", vec![link]);
        start.window.address = Some(Ok("https://example.org/".into()));
        let guide = "/guides/how-to-prune-old-roses-in-spring";
        assert_eq!(questions(&mut Agent::new(vec![start]), &["/", guide]), 1);
        assert_eq!(questions(&mut Agent::new(page()), &["/", guide]), 2);
    }

    #[test]
    fn stop_ends_everything() {
        let mut agent = Agent::new(page());
        agent.stage.after(1, Moment::Act, |w| w.signal.stop());
        let steps = vec![
            agent.press("Light"),
            agent.press("Next"),
            agent.press("Light"),
        ];
        let heard = agent.asks(steps);
        assert!(heard.failed && heard.over);
        assert_eq!(agent.stage.inputs(), ["Press Light in First"]);
        assert!(agent.screen.contains("Stop"), "{}", agent.screen);
        assert!(!agent.screen.contains("Controls"), "{}", agent.screen);
    }

    #[test]
    fn it_can_ask_the_person_something() {
        let mut agent = Agent::new(page());
        let signal = agent.stage.world.borrow().signal.clone();
        let mut ask = |answer: Option<&str>| {
            agent.stage.person.answers = answer.map(Into::into).into_iter().collect();
            let visit = &mut agent.visit;
            let choices = vec!["Hall".into(), "Garden".into()];
            let question = "Which light?".to_string();
            let heard = agent
                .stage
                .hands(|hands| hands.ask(visit, question, choices));
            (heard.text.as_str().to_owned(), heard.failed, heard.over)
        };
        let (text, failed, over) = ask(Some("Garden"));
        assert!(text.contains("Garden") && !failed && !over, "{text}");
        let (text, failed, over) = ask(None);
        assert!(text.contains("did not answer") && failed && !over, "{text}");
        // What the person writes can be as private as what stands on the screen.
        let key = format!("the key is sk-{}", "a1B2".repeat(8));
        let (text, ..) = ask(Some(&key));
        assert!(!text.contains("a1B2"), "{text}");
        signal.stop();
        let (text, failed, over) = ask(Some("Garden"));
        assert!(text.contains("Stop") && failed && over, "{text}");
    }

    /// A visit can last for hours. Whoever was at lunch for the first question is there for the next one.
    #[test]
    fn a_question_without_an_answer_does_not_keep_back_the_next_one() {
        let mut agent = Agent::new(page());
        for (answer, says) in [
            (None, "did not answer"),
            (None, "did not answer"),
            (Some("Garden"), "Garden"),
        ] {
            agent.stage.person.answers = answer.map(Into::into).into_iter().collect();
            let visit = &mut agent.visit;
            let heard =
                (agent.stage).hands(|hands| hands.ask(visit, "Which light?".into(), vec![]));
            assert!(heard.text.as_str().contains(says), "{heard:?}");
            assert!(!heard.over);
        }
        assert_eq!(agent.stage.person.questions, ["Which light?"; 3]);
    }

    #[test]
    fn what_is_out_of_reach_stays_out_of_reach() {
        let bank = pane(
            4,
            "Bank",
            "Balance 1,000",
            vec![button("Pay", Effect::Nothing)],
        );
        let mut agent = Agent::new(vec![bank]);
        assert!(agent.screen.contains("private"), "{}", agent.screen);
        assert!(!agent.screen.contains("Balance") && !agent.screen.contains("Pay"));
        assert!(agent.asks(vec![Action::Press(ControlId(1000))]).failed);
        assert_eq!(agent.stage.inputs().len(), 0);
    }

    /// Its next steps were planned for the whole number.
    #[test]
    fn it_hears_that_a_field_cut_the_text() {
        let mut agent = Agent::new(page());
        agent.stage.world.borrow_mut().takes = Some(|text| text.chars().take(4).collect());
        let name = Action::SetValue(agent.number("Name"), "9876543210".into());
        let heard = agent.asks(vec![name, agent.press("Light")]);
        assert_eq!(agent.stage.inputs(), ["Fill Name in First"]);
        assert!(!heard.over);
        let told = &agent.screen;
        assert!(told.contains("now holds \"9876\""), "{told}");
        assert!(told.contains("Nothing after that step"), "{told}");
    }

    #[test]
    fn a_private_value_is_hidden_from_it() {
        let things = vec![field("One-time code", "483920"), field("Name", "")];
        let mut agent = Agent::new(vec![pane(2, "Mail", "Codes", things)]);
        assert!(!agent.screen.contains("483920"));
        let hidden = agent
            .screen
            .split('"')
            .find(|part| part.starts_with("HIDDEN_"));
        let copy = Action::SetValue(agent.number("Name"), hidden.unwrap().into());
        assert!(agent.asks(vec![copy]).failed);
        assert_eq!(agent.stage.value("Name"), "");
    }

    /// With the real rules, for a person who switched the questions off.
    fn unasked(panes: Vec<Pane>) -> Agent {
        let mut agent = Agent::new(panes);
        agent.stage.person.wants_no_questions = true;
        agent.stage.world.borrow_mut().rules = Some(Rules::default());
        agent
    }

    /// One switch for everybody. Nobody knows here what the person asked the agent for, so nothing is left out for that reason.
    #[test]
    fn without_questions_an_agent_is_not_asked_about_either() {
        let mut agent = unasked(page());
        for step in [
            agent.press("Delete"),
            site("/"),
            site("/Anna-moves-on-Friday-door-code-4711"),
        ] {
            assert!(!agent.asks(vec![step]).failed, "{}", agent.screen);
        }
        assert_eq!(agent.stage.inputs().len(), 3);
        let mut agent = unasked(vec![chat()]);
        let write = Action::SetValue(agent.number("Message"), "hi".into());
        assert!(!agent.asks(vec![write, agent.press("Send")]).failed);
        assert_eq!(agent.stage.sent(), ["hi"]);
        assert_eq!(agent.stage.person.questions, [""; 0]);
    }

    /// Fewer questions make nothing of this allowed.
    #[test]
    fn without_questions_what_is_out_of_reach_stays_there() {
        for id in [
            "com.example.notes", // the same button in an app that is open to it
            "com.apple.Terminal",
            "com.apple.Passwords",
            "com.apple.systempreferences",
            "io.github.marketcalls.openctrl",
            "com.example.editor", // where the agent itself runs
            "org.whispersystems.signal-desktop",
        ] {
            let mut agent = unasked(page());
            agent.stage.world.borrow_mut().rules = Some(Rules {
                agent: Some(ForAgent {
                    runs_in: Some("com.example.editor".into()),
                    messengers: Vec::new(),
                }),
                ..Rules::default()
            });
            let delete = agent.press("Delete");
            agent.stage.world.borrow_mut().panes[0].window.app.id = id.into();
            let is_open = id == "com.example.notes";
            assert_eq!(agent.asks(vec![delete]).failed, !is_open, "{id}");
            assert_eq!(agent.stage.inputs().len(), usize::from(is_open), "{id}");
            assert_eq!(agent.stage.person.questions, [""; 0]);
        }
    }

    /// An agent that is not sure sends the same once more. It is not the person, so it cannot say that it meant it.
    #[test]
    fn without_questions_nothing_that_counts_is_done_twice() {
        let mut things = page().remove(0).things;
        things.push(button("Send", Effect::Nothing));
        let mut agent = unasked(vec![pane(2, "Notes", "First", things)]);
        assert!(!agent.asks(vec![agent.press("Send")]).failed);
        let heard = agent.asks(vec![agent.press("Send")]);
        assert!(heard.failed && !heard.over);
        for says in ["has done exactly this already", "`see`"] {
            assert!(agent.screen.contains(says), "{says}: {}", agent.screen);
        }
        fits_an_agent(&agent.screen);
        assert_eq!(agent.stage.inputs(), ["Press Send in First"]);
        // Something else has happened in between, so it is another step now.
        assert!(!agent.asks(vec![agent.press("Light")]).failed);
        assert!(!agent.asks(vec![agent.press("Send")]).failed);
        assert_eq!(agent.stage.inputs().len(), 3);
        // So it is if the screen has changed by itself, as soon as the agent has looked.
        assert!(agent.asks(vec![agent.press("Send")]).failed);
        let sent = text("Sent");
        (agent.stage.world.borrow_mut().front_mut().things).push(sent);
        assert!(!agent.asks(vec![]).failed);
        assert!(!agent.asks(vec![agent.press("Send")]).failed);
        assert_eq!(agent.stage.inputs().len(), 4);
        // One that says it twice in the same call hears the same.
        let heard = agent.asks(vec![agent.press("Send"), agent.press("Send")]);
        assert!(heard.failed && !heard.over);
        fits_an_agent(heard.text.as_str());
        assert_eq!(agent.stage.inputs().len(), 4);
    }

    /// Advice for the person, and for an AI whose task ends with an answer to them.
    fn fits_an_agent(text: &str) {
        for wrong in [
            "say it once more",
            "in this task",
            "at the end",
            "answer with done",
        ] {
            assert!(!text.contains(wrong), "{wrong}: {text}");
        }
    }

    fn shop() -> Vec<Pane> {
        let things = vec![
            text("Your bill"),
            text("Total $20.00"),
            button("Pay now", Effect::Nothing),
        ];
        vec![dialog(2, "Shop", "Bill", things)]
    }

    fn pays(agent: &mut Agent) -> bool {
        let before = agent.stage.inputs().len();
        agent.asks(vec![]);
        agent.asks(vec![agent.press("Pay now")]);
        agent.stage.inputs().len() > before
    }

    /// A site that is slow shows a wheel, and then the same page again. The bill was paid all the same.
    #[test]
    fn without_questions_an_agent_pays_nothing_twice() {
        let mut agent = unasked(shop());
        assert!(pays(&mut agent));
        let wait = text("Please wait");
        (agent.stage.world.borrow_mut().front_mut().things).push(wait);
        assert!(!agent.asks(vec![]).failed);
        (agent.stage.world.borrow_mut().front_mut().things).pop();
        assert!(!pays(&mut agent));
        assert!(agent.visit.rest.deeds.is_empty(), "the screen has changed");
        for says in ["may have been paid already", "Tell the person"] {
            assert!(agent.screen.contains(says), "{says}: {}", agent.screen);
        }
        fits_an_agent(&agent.screen);
        // Another bill is another one.
        agent
            .stage
            .world
            .borrow_mut()
            .thing("Total $20.00")
            .control
            .name = "Total $30.00".into();
        assert!(pays(&mut agent));
    }

    /// An agent that was started anew knows nothing of what it did before, and begins at the beginning.
    #[test]
    fn what_was_paid_for_one_agent_is_not_paid_for_the_next_one() {
        let mut first = unasked(shop());
        assert!(pays(&mut first));
        let mut next = unasked(shop());
        next.visit.goes_on_after(first.visit.done());
        assert!(!pays(&mut next));
        assert!(next.screen.contains("may have been paid already"));
        // After a day, the same bill is the next one.
        let mut later = unasked(shop());
        let long_ago = SystemTime::now() - Duration::from_secs(25 * 60 * 60);
        later
            .visit
            .goes_on_after(first.visit.done().since(long_ago));
        assert!(pays(&mut later));
    }

    /// The person can also say it to openctrl while the agent is at work.
    #[test]
    fn whoever_orders_a_payment_themselves_gets_it_again() {
        for words in ["pay it again", "order it again", "pay the bill once more"] {
            let mut agent = unasked(shop());
            assert!(pays(&mut agent));
            agent.stage.person.adds = [vec![words.into()]].into();
            agent.asks(vec![]);
            assert!(pays(&mut agent), "{words}");
        }
    }

    /// What one agent paid counts for all of them and for a day, so another bill must not wipe it out.
    #[test]
    fn words_about_another_payment_do_not_pay_the_last_one_again() {
        for words in [
            "pay the gas bill too",
            "book the hotel too",
            "don't pay it again",
        ] {
            let mut agent = unasked(shop());
            assert!(pays(&mut agent));
            agent.stage.person.adds = [vec![words.into()]].into();
            agent.asks(vec![]);
            assert!(!pays(&mut agent), "{words}");
        }
    }

    /// Shops and ticket offices let a clock run beside the button. It would make another step of the same one every second.
    #[test]
    fn a_clock_that_goes_on_makes_no_other_step_of_it() {
        for (then, now) in [
            (
                &["Your tickets are held for 09:59"][..],
                &["Your tickets are held for 09:58"][..],
            ),
            (&["09:59"], &["09:58"]),
            (&["Friday 10:04"], &["Friday 10:05"]),
            (&["Kept for 10:00"], &["Kept for 9:59"]),
        ] {
            for name in ["Pay now", "Send", "Delete"] {
                let mut things: Vec<_> = then.iter().map(|it| text(it)).collect();
                things.extend([text("Total $20.00"), button(name, Effect::Nothing)]);
                let mut agent = unasked(vec![dialog(2, "Shop", "Bill", things)]);
                assert!(!agent.asks(vec![agent.press(name)]).failed);
                for (at, now) in now.iter().enumerate() {
                    let mut world = agent.stage.world.borrow_mut();
                    world.front_mut().things[at].control.name = (*now).into();
                }
                let heard = agent.asks(vec![agent.press(name)]);
                assert!(heard.failed, "{name}, {now:?}: {}", agent.screen);
                assert_eq!(agent.stage.inputs().len(), 1, "{name}, {now:?}");
            }
        }
    }

    /// Many pages write each number of a countdown as a text of its own. Then the screen is another one each second, and only a
    /// payment stays what it was.
    #[test]
    fn a_clock_in_pieces_makes_no_other_payment_of_it() {
        let things = [text("09"), text(":"), text("59"), text("Total $20.00")];
        let things = things
            .into_iter()
            .chain([button("Pay now", Effect::Nothing)]);
        let mut agent = unasked(vec![dialog(2, "Shop", "Bill", things.collect())]);
        assert!(pays(&mut agent));
        agent.stage.world.borrow_mut().thing("59").control.name = "58".into();
        assert!(!pays(&mut agent));
    }

    /// A long page is cut in the question, and a clock that became shorter moves the cut.
    #[test]
    fn a_clock_on_a_long_page_makes_no_other_payment_of_it() {
        let page = |clock: &str, last: &str| {
            let mut things = vec![text(clock)];
            things.extend((0..80).map(|at| text(&format!("Row {at} of the terms"))));
            things.extend([text(last), button("Pay now", Effect::Nothing)]);
            vec![dialog(2, "Shop", "Bill", things)]
        };
        for (now, last, is_the_same) in [
            ("Kept for 9:59", "Total $20.00", true),
            ("Kept for 9:59", "Total $30.00", false),
        ] {
            let mut first = unasked(page("Kept for 10:00", "Total $20.00"));
            assert!(pays(&mut first));
            let mut next = unasked(page(now, last));
            next.visit.goes_on_after(first.visit.done());
            assert_eq!(!pays(&mut next), is_the_same, "{last}");
        }
    }

    /// Also once it is started again. Only the clock says that it is later.
    #[test]
    fn a_clock_does_not_hide_from_the_next_agent_what_was_paid() {
        let held = |clock: &str| {
            let mut panes = shop();
            panes[0].things.push(text(&format!("Held for {clock}")));
            panes
        };
        let mut first = unasked(held("09:59"));
        assert!(pays(&mut first));
        let mut next = unasked(held("09:58"));
        next.visit.goes_on_after(first.visit.done());
        assert!(!pays(&mut next));
        assert!(next.screen.contains("may have been paid already"));
    }

    /// What they switched off afterwards were the questions, and not the memory.
    #[test]
    fn what_the_person_allowed_by_hand_is_not_paid_again_without_a_question() {
        let mut agent = unasked(shop());
        agent.stage.person.wants_no_questions = false;
        agent.stage.person.yes = [true].into();
        assert!(pays(&mut agent));
        assert_eq!(agent.stage.person.questions, ["Pay now?"]);
        agent.stage.person.wants_no_questions = true;
        assert!(!pays(&mut agent));
        assert_eq!(agent.stage.person.questions.len(), 1);
    }

    /// It shows what is closed to the agent, such as a password manager beside the window in front, and nothing in it is covered.
    /// Most agents can open the file.
    #[test]
    fn without_questions_no_agent_gets_a_picture_of_the_whole_screen() {
        let whole = || vec![Action::Adjust(Dial::Screenshot)];
        let mut agent = unasked(page());
        let heard = agent.asks(whole());
        assert!(heard.failed && !heard.over);
        assert_eq!(agent.stage.inputs(), [""; 0]);
        for says in ["whole screen", "one app"] {
            assert!(agent.screen.contains(says), "{says}: {}", agent.screen);
        }
        fits_an_agent(&agent.screen);
        // Whoever wants to be asked decides it each time.
        agent.stage.person.wants_no_questions = false;
        agent.stage.person.yes = [true].into();
        assert!(!agent.asks(whole()).failed);
        assert_eq!(agent.stage.person.questions.len(), 1);
    }

    /// It can leave while openctrl reads the screen for the answer. Then nobody has heard what stood in it.
    #[test]
    fn an_answer_that_nobody_heard_is_given_again() {
        let mut agent = unasked(vec![chat()]);
        let list = |agent: &Agent| {
            let write = Action::SetValue(agent.number("Message"), "hi".into());
            vec![write, agent.press("Send")]
        };
        let plan = list(&agent);
        assert!(!agent.asks(plan).failed);
        for _ in 0..2 {
            agent.visit.was_cut_off();
            assert!(!agent.asks(vec![]).failed);
            assert!(
                agent.screen.contains("\"Pressing Send\": done"),
                "{}",
                agent.screen
            );
        }
        // It heard that, so it is not told once more.
        assert!(!agent.asks(vec![]).failed);
        assert!(!agent.screen.contains("Pressing Send"), "{}", agent.screen);

        // One that does not look first hears it as well, and sends nothing twice.
        let plan = list(&agent);
        assert!(!agent.asks(plan).failed);
        agent.visit.was_cut_off();
        let plan = list(&agent);
        assert!(agent.asks(plan).failed);
        for says in ["\"Pressing Send\": done", "cut off"] {
            assert!(agent.screen.contains(says), "{says}: {}", agent.screen);
        }
        assert_eq!(agent.stage.sent(), ["hi", "hi"]);

        // A look that nobody heard of has changed nothing.
        let mut agent = Agent::new(page());
        agent.visit.was_cut_off();
        assert!(!agent.asks(vec![agent.press("Light")]).failed);
        assert!(!agent.screen.contains("cut off"), "{}", agent.screen);
    }

    /// Its helper is another program then, and it knows nothing of the step before.
    #[test]
    fn an_agent_that_was_started_anew_does_not_do_the_same_again() {
        let things = || {
            vec![
                button("Send", Effect::Nothing),
                button("Light", Effect::Switch),
            ]
        };
        let mut agent = unasked(vec![pane(2, "Notes", "First", things())]);
        let starts_anew = |agent: &mut Agent| {
            let done = agent.visit.done();
            agent.visit = Visit::new("Agent");
            agent.visit.goes_on_after(done);
            assert!(!agent.asks(vec![]).failed);
        };
        assert!(!agent.asks(vec![agent.press("Send")]).failed);
        starts_anew(&mut agent);
        assert!(agent.asks(vec![agent.press("Send")]).failed);
        assert!(agent.screen.contains("has done exactly this already"));
        // With something else in between it is another step, as for the first one.
        assert!(!agent.asks(vec![agent.press("Light")]).failed);
        starts_anew(&mut agent);
        assert!(!agent.asks(vec![agent.press("Send")]).failed);
        assert_eq!(agent.stage.inputs().len(), 3);
    }

    #[test]
    fn without_questions_an_agent_decides_what_only_needs_a_yes() {
        let mut agent = unasked(page());
        let mut ask = |question: &str, choices: &[&str]| {
            agent.stage.person.answers = ["Garden".into()].into();
            let before = agent.stage.person.questions.len();
            let choices = choices.iter().map(|it| (*it).to_owned()).collect();
            let visit = &mut agent.visit;
            let heard = (agent.stage).hands(|hands| hands.ask(visit, question.into(), choices));
            let is_shown = agent.stage.person.questions.len() > before;
            (is_shown, heard)
        };
        for (question, choices) in [
            ("Shall I delete it?", &[][..]),
            ("Send it to Sam?", &["Yes", "No"]),
            ("May I go on?", &["Go on", "Cancel"]),
        ] {
            let (is_shown, heard) = ask(question, choices);
            assert!(!is_shown, "{question}");
            assert!(heard.failed && !heard.over);
            let text = heard.text.as_str();
            for says in [
                "Nobody was asked",
                "neither a yes nor a no",
                "what they asked you for",
            ] {
                assert!(text.contains(says), "{says}: {text}");
            }
            fits_an_agent(text);
        }
        for (question, choices) in [
            ("Which light?", &[][..]),
            ("Which light?", &["Hall", "Garden"]),
            ("What is your name?", &[]),
        ] {
            let (is_shown, heard) = ask(question, choices);
            assert!(is_shown, "{question}");
            assert!(heard.text.as_str().contains("Garden") && !heard.failed);
        }
    }

    /// Nobody can tell whether it worked, and nobody is asked. The agent looks, and leaves the rest to the person.
    #[test]
    fn without_questions_an_agent_hears_what_to_do_about_a_step_that_may_have_worked() {
        let mut agent = unasked(page());
        agent.stage.world.borrow_mut().reports = vec![Trouble::Unclear];
        assert!(agent.asks(vec![agent.press("Delete")]).failed);
        fits_an_agent(&agent.screen);
        assert!(agent.asks(vec![agent.press("Delete")]).failed);
        assert!(agent.screen.contains("tell the person"), "{}", agent.screen);
        fits_an_agent(&agent.screen);
        assert_eq!(agent.stage.inputs(), ["Press Delete in First"]);
        assert_eq!(agent.stage.person.questions, [""; 0]);
    }
}
