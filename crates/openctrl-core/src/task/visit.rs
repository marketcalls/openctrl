//! Work for a coding agent. It thinks for itself and comes in single calls, so there is no AI here, and nobody knows the words of
//! the person. Everything else is the same as in a task: the same steps, rules and questions.

use super::memory::Rest;
use super::page::Seen;
use super::run::Run;
use super::{Budget, Computer, Outcome, Person, Worker, words};
use crate::action::Action;
use crate::ai::{Ai, AiTrouble, Reply, Request, Step, Turn, Usage};
use crate::privacy::Masked;
use crate::safety::{Told, Verdict};
use crate::scene::State;
use crate::screen::{Desktop, Signal, Target};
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
        if is_cut_off && !steps.is_empty() {
            // Whoever does not know what ran often sends the same again.
            visit.rest.notes.push(CUT_OFF.into());
            let heard = self.run(visit, |run| run.carry_out_all(vec![]));
            return Heard {
                failed: true,
                ..heard
            };
        }
        self.run(visit, |run| run.carry_out_all(steps))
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
        };
        // The agent decides for itself how often it tries something.
        visit.rest.failed.clear();
        visit.rest.progress.steps.clear();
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
        self.tell(&seen);
        self.shown = seen.clone();
        self.memory.is_shown(seen);
        Ok(worked)
    }

    /// Whether there was an answer.
    fn ask_for_agent(&mut self, question: String, choices: Vec<String>) -> Result<bool, Outcome> {
        let before = self.memory.notes.len();
        let _ = self.hear(Step::Ask(question, choices));
        if let Some(outcome) = self.reply.end.take() {
            return Err(outcome);
        }
        let answer = self.reply.answers.pop();
        let answered = answer.is_some();
        let text = match answer {
            Some(Turn::Person(text)) => text,
            _ => Masked::fixed("The person did not answer."),
        };
        self.memory.talk.push(Turn::Screen(text));
        self.memory.notes.truncate(before);
        Ok(answered)
    }

    fn leave(mut self, result: Result<bool, Outcome>) -> (Heard, Rest, Seen) {
        let fixed = |text, over| Heard {
            text: Masked::fixed(text),
            failed: true,
            over,
        };
        let steps = &self.memory.progress.steps;
        let has_begun = steps.last().is_some_and(|it| it.state == State::Now);
        if self.reply.ran && has_begun {
            self.note(HAD_BEGUN.into());
        }
        let heard = match result {
            // Whatever else was the reason, the person pressed Stop.
            Err(_) if self.worker.signal.check().is_err() => fixed(STOPPED, true),
            Err(Outcome::Stopped) => fixed(STOPPED, true),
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
    use crate::address::Address;
    use crate::safety::Rules;
    use crate::scene::Scene;
    use crate::screen::{ControlId, Role, Trouble};
    use crate::task::fake::*;
    use crate::task::stage::{Stage, stage};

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
}
