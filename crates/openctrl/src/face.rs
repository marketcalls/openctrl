//! The person in front of the screen, as a task sees them: it shows what happens in the bar, asks, and waits for the answer.

use crate::tools::who_hides_keys;
use openctrl_core::answer::ByVoice;
use openctrl_core::safety::{Question, Sensitive, Wording};
use openctrl_core::screen::{Signal, Trouble};
use openctrl_core::task::{Consent, Person};
use openctrl_core::{Action, Choice, Progress, Scene, Weight, Wish};
use openctrl_desktop::Press;
use openctrl_ui::Show;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a question waits for the person. Then it counts as no.
pub const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// How long a pause may be before the computer may lock itself.
const AWAY: Duration = Duration::from_secs(5 * 60);
/// Stop can also come from the keyboard, and that wakes nobody here.
const LOOK_AGAIN: Duration = Duration::from_millis(50);
/// Whoever watches the keys can hear of a press a little later than the button.
const LATE: Duration = Duration::from_millis(400);
/// Two people can get the same message, so this is no warning yet.
const AGAIN: &str = "openctrl has done this step before in this task.";
/// A coding agent runs on this computer, and could press the button for itself.
const SAY_YES: &str = "A program pressed this, or nobody could tell. Please say “yes”, or use the mouse, the touchpad or the keyboard of \
                       this computer.";

/// The side of the task.
pub struct Face {
    show: Show,
    signal: Signal,
    shared: Arc<Shared>,
    /// What was under way when the question came.
    progress: Progress,
    patience: Duration,
    /// After so long in a pause, nobody may be there any more.
    away: Duration,
    /// The app in which a password is being typed, if the system tells.
    who_hides_keys: fn() -> Option<String>,
    /// Tells who pressed last, if only a person may say yes.
    who: Option<Box<dyn Fn() -> Press + Send>>,
    /// Whether the person has chosen safe mode. Asked before every step, because they can change it while a task runs.
    asks: Box<dyn Fn() -> bool + Send>,
}

/// The side of the bar.
#[derive(Clone)]
pub struct Buttons {
    signal: Signal,
    shared: Arc<Shared>,
    /// Whether anyone asks for words that the person adds.
    pub hears: bool,
    /// What the bar shows until the task itself says more.
    pub progress: Progress,
}

#[derive(Default)]
struct Shared {
    now: Mutex<Now>,
    answered: Condvar,
}

#[derive(Default)]
struct Now {
    /// Only then an answer counts.
    asking: Option<Takes>,
    answer: Option<Answer>,
    /// What the person said meanwhile, until the task asks for it.
    added: Vec<Wish>,
    /// It types or presses keys, and that has an end. Then the next command waits for it.
    finishes: bool,
    /// Where the person looks since they said the next thing.
    show: Option<Show>,
    /// The last that the bar showed of the steps.
    progress: Option<Progress>,
    /// The last question, without what was said about it since.
    question: Option<Scene>,
    between: Option<Between>,
}

/// What openctrl itself has answered in the meantime, and what the AI had said last by then.
struct Between {
    text: String,
    after: Option<String>,
}

/// What the words of the person mean while a question waits, if they are no answer to it.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    /// They are the answer.
    Words,
    /// They want something else, so the question is over and the task hears them.
    Wishes,
    /// They are a new command, and that ends whatever waits here.
    Commands,
}

enum Answer {
    Choice(usize),
    /// The same, said aloud.
    Aloud(usize),
    Words(Wish),
    /// The person wants something else than what they were asked about.
    Wish,
}

pub fn face(show: Show, signal: &Signal, patience: Duration) -> (Face, Buttons) {
    let shared = Arc::<Shared>::default();
    let buttons = Buttons {
        signal: signal.clone(),
        shared: shared.clone(),
        hears: true,
        progress: Progress::default(),
    };
    let face = Face {
        show,
        signal: signal.clone(),
        shared,
        progress: Progress::default(),
        patience,
        away: AWAY,
        who_hides_keys,
        who: None,
        asks: Box::new(|| true),
    };
    (face, buttons)
}

impl Buttons {
    /// The one that the task looks at.
    pub fn signal(&self) -> Signal {
        self.signal.clone()
    }

    pub fn press(&self, action: Action) {
        match action {
            Action::Stop => self.signal.stop(),
            Action::Resume => self.signal.resume(),
            Action::Choose(number) => self.shared.answered_with(Answer::Choice(number)),
            Action::Undo | Action::Show | Action::Fix => return, // only after the task
        }
        self.shared.answered.notify_all();
    }

    pub fn choose_aloud(&self, choice: usize) {
        self.shared.answered_with(Answer::Aloud(choice));
        self.shared.answered.notify_all();
    }

    /// The person speaks, and may want something else than what comes next. Returns whether it waits for their words.
    pub fn wait(&self) -> bool {
        if self.hears {
            self.signal.pause();
        }
        self.hears
    }

    /// Whether it is over soon by itself. Not while it waits for an answer.
    pub fn finishes(&self) -> bool {
        let now = self.shared.now();
        now.finishes && now.asking.is_none() && !self.hears
    }

    /// Somebody who said the next thing looks there from now on.
    pub fn goes_on_in(&self, show: Show) {
        self.shared.now().show = Some(show);
    }

    /// Returns whether the task can hear it. What it cannot hear is a command of its own.
    pub fn add(&self, wish: &Wish) -> bool {
        if self.hears {
            let mut now = self.shared.now();
            match now.asking {
                Some(Takes::Words) => now.end(Answer::Words(wish.clone())),
                Some(Takes::Commands) => return false,
                asking => {
                    // Before the task goes on, or it would take one more step without them.
                    now.added.push(wish.clone());
                    now.between = None;
                    if asking.is_some() {
                        now.end(Answer::Wish);
                    }
                }
            }
            drop(now);
            self.signal.resume();
            self.shared.answered.notify_all();
        }
        self.hears
    }

    /// Whether it does its steps. While it asks, what the person says can be the answer.
    pub fn is_at_work(&self) -> bool {
        self.hears && self.shared.now().asking.is_none()
    }

    /// What the AI wants to know and what can be chosen, if it waits for that. Nothing if it is a question for a yes or a no.
    pub fn asks_for_words(&self) -> Option<String> {
        let now = self.shared.now();
        now.asking.filter(|it| *it == Takes::Words)?;
        let Some(Scene::Question {
            title,
            about,
            choices,
            ..
        }) = &now.question
        else {
            return None;
        };
        let labels = choices.iter().map(|choice| choice.label.as_str());
        let all: Vec<&str> = [title.as_str(), about].into_iter().chain(labels).collect();
        Some(all.join("\n"))
    }

    /// Above the question on the screen, which stays. Gives back what the bar shows now. Nothing if there is none.
    pub fn says_above_the_question(&self, text: &str) -> Option<Scene> {
        let now = self.shared.now();
        now.asking?;
        let mut scene = now.question.clone()?;
        if let Scene::Question { about, .. } = &mut scene {
            *about = format!("{text}\n\n{about}").trim_end().into();
        }
        Some(scene)
    }

    /// Below the steps, until the AI says something there or the person adds something. Gives back what the bar shows now.
    pub fn says_between(&self, text: String) -> Scene {
        let waits = self.signal.check() == Err(Trouble::Paused);
        let mut now = self.shared.now();
        let progress = now.progress.clone();
        let progress = progress.unwrap_or_else(|| self.progress.clone());
        now.between = Some(Between {
            text,
            after: progress.said.clone(),
        });
        let progress = now.with_between(progress);
        match waits {
            true => Scene::Paused(progress),
            false => Scene::Working(Progress {
                waits_for: None,
                ..progress
            }),
        }
    }

    pub fn answer(&self, wish: &Wish) {
        self.shared.answered_with(Answer::Words(wish.clone()));
        self.shared.answered.notify_all();
    }
}

impl Now {
    fn end(&mut self, answer: Answer) {
        if self.asking.take().is_some() {
            self.answer = Some(answer);
        }
    }

    fn with_between(&mut self, mut progress: Progress) -> Progress {
        self.between.take_if(|it| it.after != progress.said);
        if let Some(between) = &self.between {
            progress.said = Some(between.text.clone());
        }
        progress
    }
}

impl Shared {
    /// A thread that panicked leaves nothing half done here.
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn answered_with(&self, answer: Answer) {
        self.now().end(answer);
    }

    /// Sleeps until something may have changed.
    fn wait<'a>(&self, now: MutexGuard<'a, Now>) -> MutexGuard<'a, Now> {
        let woken = self.answered.wait_timeout(now, LOOK_AGAIN);
        woken.unwrap_or_else(PoisonError::into_inner).0
    }
}

impl Face {
    /// What it does now has an end, so the next command can wait for it.
    pub fn finishes(&mut self) {
        self.shared.now().finishes = true;
    }

    /// Where the person looks now. Returns whether anybody does.
    fn shows(&mut self, scene: Scene) -> bool {
        loop {
            let newer = self.shared.now().show.take();
            let is_newer = newer.is_some();
            self.show = newer.unwrap_or_else(|| self.show.clone());
            if self.show.scene(scene.clone()) {
                return true;
            }
            // They can have said the next thing right now.
            if !is_newer && self.shared.now().show.is_none() {
                return false;
            }
        }
    }

    /// Of the last scene that showed any.
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// A question of openctrl itself about whoever works here. Nothing if there was no answer. A person without a hand can answer it
    /// aloud, and go on with something else instead.
    pub fn confirms(
        &mut self,
        title: String,
        about: String,
        yes: &str,
        no: &str,
        signal: &Signal,
    ) -> Option<bool> {
        let choices = vec![choice(yes, Weight::Main), choice(no, Weight::No)];
        let asked = Asked {
            title,
            about,
            choices,
            write: false,
            by_voice: ByVoice::Plainly,
            takes: Takes::Commands,
            is_a_yes: true,
        };
        self.ask(asked, signal)
            .map(|answer| matches!(answer, Answer::Choice(0)))
    }

    /// Whether the person wants to be asked before something is sent, paid or deleted, as it is at that moment.
    pub fn asks(&mut self, asks: impl Fn() -> bool + Send + 'static) {
        self.asks = Box::new(asks);
    }

    /// For someone who could press the buttons of openctrl as well, because they run on the same computer.
    pub fn only_from_a_person(mut self, who: impl Fn() -> Press + Send + 'static) -> Face {
        self.who = Some(Box::new(who));
        self
    }

    fn ask(&mut self, mut question: Asked, signal: &Signal) -> Option<Answer> {
        let about = question.about.clone();
        loop {
            let (answer, is_aloud) = match self.ask_once(question.clone(), signal)? {
                Answer::Aloud(number) => (Answer::Choice(number), true),
                answer => (answer, false),
            };
            let is_no = match answer {
                Answer::Choice(number) => {
                    let choice = question.choices.get(number);
                    choice.is_none_or(|choice| choice.weight == Weight::No)
                }
                _ => true, // words are never a yes
            };
            // A program can press a button, but it cannot say a plain yes: beside any sound the bar wants the number.
            if is_no || !question.is_a_yes || is_aloud || self.is_from_a_person() {
                return Some(answer);
            }
            question.about = format!("{SAY_YES}\n\n{about}");
        }
    }

    fn is_from_a_person(&self) -> bool {
        let Some(who) = &self.who else {
            return true;
        };
        let until = Instant::now() + LATE;
        while who() != Press::Person {
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(LOOK_AGAIN);
        }
        true
    }

    fn ask_once(&mut self, question: Asked, signal: &Signal) -> Option<Answer> {
        let scene = Scene::Question {
            progress: self.progress.clone(),
            title: question.title,
            about: question.about,
            choices: question.choices,
            write: question.write,
            by_voice: question.by_voice,
        };
        {
            let mut now = self.shared.now();
            now.answer = None;
            now.asking = Some(question.takes);
            now.question = Some(scene.clone());
        }
        if !self.shows(scene) {
            signal.stop();
        }
        let until = Instant::now() + self.patience;
        let mut now = self.shared.now();
        while now.answer.is_none()
            && signal.check() != Err(Trouble::Stopped)
            && Instant::now() < until
        {
            now = self.shared.wait(now);
        }
        now.asking = None;
        let answer = now.answer.take();
        drop(now);
        // Whoever speaks the answer pauses the task for so long. That was no wish to wait.
        signal.resume();
        answer.filter(|_| signal.check().is_ok())
    }
}

#[derive(Clone)]
struct Asked {
    title: String,
    about: String,
    choices: Vec<Choice>,
    write: bool,
    by_voice: ByVoice,
    takes: Takes,
    /// Something happens because of it, so it has to come from a person. What they only choose for the AI is a word like others.
    is_a_yes: bool,
}

fn choice(label: impl Into<String>, weight: Weight) -> Choice {
    Choice {
        label: label.into(),
        weight,
    }
}

impl Person for Face {
    fn show(&mut self, mut scene: Scene) {
        if let Scene::Working(progress) | Scene::Paused(progress) = &scene {
            self.progress = progress.clone();
        }
        if let Scene::Paused(progress) = &mut scene
            && self.signal.waits_for_keys()
        {
            progress.waits_for = Some(match (self.who_hides_keys)() {
                Some(app) => format!("Password field in {app}"),
                None => "A password field is open".into(),
            });
        }
        if let Scene::Working(progress) | Scene::Paused(progress) = &mut scene {
            let mut now = self.shared.now();
            now.progress = Some(progress.clone());
            *progress = now.with_between(std::mem::take(progress));
        }
        if !self.shows(scene) {
            self.signal.stop();
        }
    }

    fn wants_no_questions(&self) -> bool {
        !(self.asks)()
    }

    fn allows(&mut self, question: &Question, again: bool, signal: &Signal) -> Consent {
        let Wording {
            title,
            about,
            yes,
            no,
        } = question.wording();
        let about = match (again, about.is_empty()) {
            (false, _) => about,
            (true, true) => AGAIN.into(),
            (true, false) => format!("{AGAIN}\n\n{about}"),
        };
        let weight = match question.sensitive() {
            Some(Sensitive::Deletes) => Weight::Danger,
            _ => Weight::Main,
        };
        let asked = Asked {
            title,
            about,
            choices: vec![choice(yes, weight), choice(no, Weight::No)],
            write: false,
            by_voice: ByVoice::Clearly,
            takes: Takes::Wishes,
            is_a_yes: true,
        };
        match self.ask(asked, signal) {
            Some(Answer::Choice(0)) => Consent::Yes,
            Some(Answer::Wish) => Consent::Instead,
            None if signal.check().is_ok() => Consent::NoAnswer,
            _ => Consent::No,
        }
    }

    fn answers(
        &mut self,
        question: &str,
        about: &str,
        choices: &[String],
        signal: &Signal,
    ) -> Option<Wish> {
        let buttons = choices.iter().map(|label| choice(label, Weight::Quiet));
        let asked = Asked {
            title: question.into(),
            about: about.into(),
            choices: buttons.chain([choice("Skip", Weight::No)]).collect(),
            write: choices.is_empty(),
            by_voice: ByVoice::Plainly,
            takes: Takes::Words,
            is_a_yes: false,
        };
        match self.ask(asked, signal)? {
            Answer::Choice(number) => choices.get(number).map(|label| label.as_str().into()),
            Answer::Words(words) => Some(words),
            Answer::Aloud(_) | Answer::Wish => None,
        }
    }

    fn wait_for_resume(&mut self, signal: &Signal) {
        while signal.check() == Err(Trouble::Paused) {
            self.wait_until_back(signal, None, &mut || {});
        }
    }

    fn wait_until_back(&mut self, signal: &Signal, end: Option<Instant>, left: &mut dyn FnMut()) {
        let since = Instant::now();
        let why = signal.waits_for_keys();
        let is_over = || end.is_some_and(|end| Instant::now() >= end);
        let mut is_told = false;
        let mut now = self.shared.now();
        while signal.check() == Err(Trouble::Paused) && signal.waits_for_keys() == why && !is_over()
        {
            now = self.shared.wait(now);
            if !is_told && since.elapsed() >= self.away {
                left();
                is_told = true;
            }
        }
    }

    fn added(&mut self) -> Vec<Wish> {
        std::mem::take(&mut self.shared.now().added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt;
    use futures::channel::mpsc::UnboundedReceiver;
    use futures::executor::block_on;
    use openctrl_core::safety::{Rules, Told, Verdict};
    use openctrl_core::screen::{Control, ControlId, Role, Running, Target};
    use openctrl_core::{State, Step, action};
    use std::thread;

    /// "Delete this note?", as the real rules ask it.
    fn question() -> Question {
        let button = Control {
            id: ControlId(1),
            role: Role::Button,
            name: "Delete".into(),
            enabled: true,
            ..Control::default()
        };
        let target = Target {
            app: Running {
                name: "Notes".into(),
                id: "com.example.notes".into(),
                pid: 1,
            },
            control: Some(button),
            language: Some("en".into()),
            ..Target::default()
        };
        let press = action::Action::Press(ControlId(1));
        match Rules::default().judge(&press, &target, &Told::default()) {
            Verdict::Ask(question) => question,
            other => panic!("{other:?}"),
        }
    }

    /// Nobody looks at the old place any more as soon as something new is said, and that alone must not stop what runs.
    #[test]
    fn whoever_says_the_next_thing_goes_on_looking() {
        let mut desk = Desk::new(PATIENCE);
        let (show, mut later) = Show::new();
        desk.buttons.goes_on_in(show);
        drop(desk.scenes);
        desk.face.show(Scene::Working(Progress::default()));
        assert!(desk.signal.check().is_ok());
        assert!(matches!(later.try_recv(), Ok(Scene::Working(_))));
        drop(later);
        desk.face.show(Scene::Working(Progress::default()));
        assert!(desk.signal.check().is_err(), "now nobody looks");
    }

    #[test]
    fn the_next_command_waits_only_for_what_ends_by_itself() {
        let mut desk = Desk::new(PATIENCE);
        desk.buttons.hears = false;
        assert!(!desk.buttons.finishes());
        desk.face.finishes();
        assert!(desk.buttons.finishes());
        let mut with_ai = desk.buttons.clone();
        with_ai.hears = true;
        assert!(!with_ai.finishes());
        // What they say then is the answer.
        let during = Arc::new(Mutex::new(None));
        let said = during.clone();
        desk.then(move |buttons, _| {
            *said.lock().unwrap() = Some(buttons.finishes());
            buttons.press(Action::Choose(1));
        });
        let signal = desk.signal.clone();
        desk.face.allows(&question(), false, &signal);
        assert_eq!(*during.lock().unwrap(), Some(false));
        assert!(desk.buttons.finishes());
    }

    /// One switch for what they ask for themselves and for what a coding agent wants.
    #[test]
    fn whoever_wants_no_questions_gets_none_for_an_agent_either() {
        for is_for_an_agent in [false, true] {
            let mut face = Desk::new(PATIENCE).face;
            if is_for_an_agent {
                face = face.only_from_a_person(|| Press::Program);
            }
            assert!(!face.wants_no_questions());
            // They can change it at any moment, and the next step goes by it.
            let asks = Arc::new(Mutex::new(false));
            let now = asks.clone();
            face.asks(move || *now.lock().unwrap());
            assert!(face.wants_no_questions());
            *asks.lock().unwrap() = true;
            assert!(!face.wants_no_questions());
        }
    }

    /// If the person finds something else than expected, the test ends at once instead of waiting for an answer.
    struct Ends(Signal);

    impl Drop for Ends {
        fn drop(&mut self) {
            self.0.stop();
        }
    }

    struct Desk {
        face: Face,
        buttons: Buttons,
        signal: Signal,
        scenes: UnboundedReceiver<Scene>,
    }

    impl Desk {
        fn new(patience: Duration) -> Desk {
            let (show, scenes) = Show::new();
            let signal = Signal::default();
            let (face, buttons) = face(show, &signal, patience);
            Desk {
                face,
                buttons,
                signal,
                scenes,
            }
        }

        /// The person does this as soon as the question is there.
        fn then(&mut self, what: impl FnOnce(&Buttons, Scene) + Send + 'static) {
            let (_, unused) = Show::new();
            let mut scenes = std::mem::replace(&mut self.scenes, unused);
            let buttons = self.buttons.clone();
            let ends = Ends(self.signal.clone());
            thread::spawn(move || {
                let ends = ends;
                let scene = block_on(async {
                    loop {
                        match scenes.next().await.expect("a question") {
                            Scene::Working(_) => {}
                            other => return other,
                        }
                    }
                });
                what(&buttons, scene);
                std::mem::forget(ends);
                // Someone keeps looking until the end.
                block_on(async { while scenes.next().await.is_some() {} });
            });
        }
    }

    fn working() -> Scene {
        Scene::Working(Progress {
            title: "Tidy up".into(),
            steps: vec![Step {
                text: "Pressing Delete".into(),
                state: State::Now,
            }],
            ..Progress::default()
        })
    }

    #[test]
    fn a_question_shows_the_step_it_is_about_and_yes_is_yes() {
        let mut desk = Desk::new(PATIENCE);
        desk.face.show(working());
        desk.then(|buttons, scene| {
            let Scene::Question {
                progress,
                title,
                choices,
                write,
                ..
            } = scene
            else {
                panic!("{scene:?}");
            };
            assert_eq!(progress.now(), "Pressing Delete");
            assert!(title.contains("Delete"), "{title}");
            assert!(!write, "nobody can talk their way past a rule");
            assert_eq!(choices[0].weight, Weight::Danger);
            assert_eq!(choices[1].weight, Weight::No);
            assert_eq!(choices[1].label, "Don’t delete");
            buttons.press(Action::Choose(0));
        });
        let signal = desk.signal.clone();
        assert_eq!(desk.face.allows(&question(), false, &signal), Consent::Yes);
    }

    /// Nobody who speaks presses anything, and this is a yes to nothing.
    #[test]
    fn a_choice_for_a_coding_agent_can_be_spoken() {
        let desk = Desk::new(Duration::from_secs(5));
        let mut desk = Desk {
            face: desk.face.only_from_a_person(|| Press::Unknown),
            ..desk
        };
        desk.then(|buttons, _| buttons.press(Action::Choose(0)));
        let signal = desk.signal.clone();
        let days = ["Friday".into(), "Monday".into()];
        let answer = desk.face.answers("Which day?", "", &days, &signal);
        assert_eq!(answer.map(|wish| wish.words).as_deref(), Some("Friday"));
    }

    /// Otherwise the same card stands there as for the first message, and somebody gets it twice.
    #[test]
    fn a_question_about_a_second_time_says_so() {
        for (again, first) in [(true, AGAIN), (false, "")] {
            let mut desk = Desk::new(PATIENCE);
            desk.then(move |buttons, scene| {
                let Scene::Question { about, .. } = scene else {
                    panic!("{scene:?}");
                };
                assert_eq!(about.starts_with(AGAIN), !first.is_empty(), "{about}");
                buttons.press(Action::Choose(1));
            });
            let signal = desk.signal.clone();
            assert_eq!(desk.face.allows(&question(), again, &signal), Consent::No);
        }
    }

    #[test]
    fn everything_else_is_a_no() {
        for answer in [Action::Choose(1), Action::Choose(7), Action::Stop] {
            let mut desk = Desk::new(PATIENCE);
            desk.then(move |buttons, _| buttons.press(answer));
            let signal = desk.signal.clone();
            assert_eq!(
                desk.face.allows(&question(), false, &signal),
                Consent::No,
                "{answer:?}"
            );
            assert_eq!(signal.check().is_err(), answer == Action::Stop);
        }
        let mut desk = Desk::new(Duration::from_millis(80));
        desk.then(|_, _| {});
        let signal = desk.signal.clone();
        assert_eq!(
            desk.face.allows(&question(), false, &signal),
            Consent::NoAnswer,
            "nobody answered"
        );
        let mut desk = Desk::new(PATIENCE);
        desk.then(|buttons, _| buttons.answer(&"yes".into()));
        let stop = desk.signal.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            stop.stop(); // Escape twice
        });
        let signal = desk.signal.clone();
        assert_eq!(
            desk.face.allows(&question(), false, &signal),
            Consent::No,
            "words are no yes"
        );
    }

    /// The coding agent runs on the same computer, and could press the button itself.
    #[test]
    fn only_a_person_can_say_yes_to_what_an_agent_wants() {
        let mut desk = Desk::new(PATIENCE);
        let person = Arc::new(Mutex::new(false));
        let by = person.clone();
        desk.face = desk
            .face
            .only_from_a_person(move || match *by.lock().unwrap() {
                true => Press::Person,
                false => Press::Program,
            });
        let (_, unused) = Show::new();
        let mut scenes = std::mem::replace(&mut desk.scenes, unused);
        let (buttons, ends) = (desk.buttons.clone(), Ends(desk.signal.clone()));
        thread::spawn(move || {
            let mut next = || block_on(scenes.next()).expect("a question");
            let Scene::Question { about: first, .. } = next() else {
                panic!("no question");
            };
            buttons.press(Action::Choose(0));
            let Scene::Question { about, choices, .. } = next() else {
                panic!("no second question");
            };
            assert!(about.starts_with(SAY_YES) && about.ends_with(&first));
            assert_eq!(choices.len(), 2);
            *person.lock().unwrap() = true;
            buttons.press(Action::Choose(0));
            std::mem::forget(ends);
            block_on(async { while scenes.next().await.is_some() {} });
        });
        let signal = desk.signal.clone();
        assert_eq!(desk.face.allows(&question(), false, &signal), Consent::Yes);
    }

    /// "Let “Agent” go on?", after the person had stopped it. Nobody who works without their hands can press that.
    #[test]
    fn whether_an_agent_may_go_on_is_answered_by_voice() {
        let says = |by: fn(&Buttons)| {
            let mut desk = Desk::new(Duration::from_millis(600));
            desk.face = desk.face.only_from_a_person(|| Press::Program);
            let (send, seen) = std::sync::mpsc::channel();
            desk.then(move |buttons, scene| {
                let Scene::Question { by_voice, .. } = scene else {
                    panic!("{scene:?}");
                };
                send.send(by_voice).unwrap();
                by(buttons);
            });
            let signal = desk.signal.clone();
            let about = "You stopped it before.".to_owned();
            let title = "Let “Agent” go on?".to_owned();
            let said = (desk.face).confirms(title, about, "Go on", "Don’t go on", &signal);
            (seen.recv().unwrap(), said)
        };
        let plainly = ByVoice::Plainly;
        assert_eq!(says(|it| it.choose_aloud(0)), (plainly, Some(true)));
        assert_eq!(says(|it| it.choose_aloud(1)), (plainly, Some(false)));
        // An agent can press the button itself, and that counts as little as before.
        let presses = |it: &Buttons| it.press(Action::Choose(0));
        assert_eq!(says(presses), (plainly, None));
    }

    /// Voice control presses as a program does. Whoever uses it has no hand for what the card would ask of them.
    #[test]
    fn after_a_press_of_a_program_the_card_says_what_counts_instead() {
        let mut desk = Desk::new(Duration::from_millis(600));
        desk.face = desk.face.only_from_a_person(|| Press::Program);
        let mut scenes = std::mem::replace(&mut desk.scenes, Show::new().1);
        let buttons = desk.buttons.clone();
        let cards = thread::spawn(move || {
            let mut cards = Vec::new();
            while cards.len() < 2 {
                if let Scene::Question { about, .. } = block_on(scenes.next()).unwrap() {
                    cards.push(about);
                    buttons.press(Action::Choose(0));
                }
            }
            cards
        });
        let signal = desk.signal.clone();
        let title = "Let “Agent” go on?".to_owned();
        let said = (desk.face).confirms(title, String::new(), "Go on", "No", &signal);
        assert_eq!(said, None);
        let cards = cards.join().unwrap();
        assert_eq!(cards[0], "");
        assert!(cards[1].contains("say “yes”"), "{}", cards[1]);
    }

    /// Otherwise nothing could be done without a hand until the card is gone.
    #[test]
    fn other_words_at_the_card_for_an_agent_are_a_new_command() {
        let mut desk = Desk::new(Duration::from_millis(200));
        let (send, heard) = std::sync::mpsc::channel();
        desk.then(move |buttons, _| {
            send.send(buttons.add(&"open the calendar".into())).unwrap();
        });
        let signal = desk.signal.clone();
        let title = "Let “Agent” go on?".to_owned();
        let said = (desk.face).confirms(title, String::new(), "Go on", "No", &signal);
        assert_eq!(said, None);
        assert!(!heard.recv().unwrap());
    }

    #[test]
    fn a_no_counts_whoever_says_it_and_a_late_watcher_is_waited_for() {
        for (choice, late, yes) in [(1, 99, false), (0, 3, true)] {
            let mut desk = Desk::new(PATIENCE);
            let asked = Mutex::new(0);
            desk.face = desk.face.only_from_a_person(move || {
                let mut asked = asked.lock().unwrap();
                *asked += 1;
                if *asked > late {
                    Press::Person
                } else {
                    Press::Unknown
                }
            });
            desk.then(move |buttons, _| buttons.press(Action::Choose(choice)));
            let signal = desk.signal.clone();
            let said = desk.face.allows(&question(), false, &signal);
            assert_eq!(said == Consent::Yes, yes);
        }
    }

    #[test]
    fn an_answer_from_before_the_question_does_not_count() {
        let mut desk = Desk::new(Duration::from_millis(80));
        desk.buttons.press(Action::Choose(0));
        desk.then(|_, _| {});
        let signal = desk.signal.clone();
        let said = desk.face.allows(&question(), false, &signal);
        assert_eq!(said, Consent::NoAnswer);
    }

    #[test]
    fn what_was_said_to_the_question_is_no_reason_to_wait() {
        let mut desk = Desk::new(PATIENCE);
        desk.then(|buttons, _| {
            buttons.wait(); // they began to speak
            buttons.press(Action::Choose(0));
        });
        let signal = desk.signal.clone();
        assert_eq!(desk.face.allows(&question(), false, &signal), Consent::Yes);
        assert_eq!(signal.check(), Ok(()));
    }

    #[test]
    fn a_task_waits_for_what_the_person_says_and_hears_it_once() {
        let mut desk = Desk::new(PATIENCE);
        let signal = desk.signal.clone();
        desk.buttons.wait();
        assert_eq!(signal.check(), Err(Trouble::Paused));
        let buttons = desk.buttons.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            buttons.add(&"no, the attic".into());
        });
        desk.face.wait_for_resume(&signal);
        assert_eq!(signal.check(), Ok(()));
        assert_eq!(desk.face.added(), ["no, the attic".into()]);
        assert!(desk.face.added().is_empty());
    }

    /// The next step must not wipe it away, and it must not hide what the AI says later.
    #[test]
    fn what_openctrl_answers_in_between_stays_until_there_is_something_new() {
        let said = |scene: Scene| match scene {
            Scene::Working(progress) | Scene::Paused(progress) => progress.said,
            other => panic!("{other:?}"),
        };
        let words = |text: &str| Some(text.to_owned());
        let of_the_ai = |text: &str| {
            Scene::Working(Progress {
                said: words(text),
                ..Progress::default()
            })
        };
        let mut desk = Desk::new(PATIENCE);
        let shows = |desk: &mut Desk, scene| {
            desk.face.show(scene);
            said(desk.scenes.try_recv().unwrap())
        };
        assert_eq!(shows(&mut desk, of_the_ai("It is 4")), words("It is 4"));
        let now = desk.buttons.says_between("AI only is on".into());
        assert_eq!(said(now), words("AI only is on"));
        desk.buttons.wait();
        let now = desk.buttons.says_between("AI only is on".into());
        assert!(matches!(now, Scene::Paused(_)), "it still waits for them");
        desk.buttons.press(Action::Resume);
        assert_eq!(
            shows(&mut desk, of_the_ai("It is 4")),
            words("AI only is on")
        );
        assert_eq!(shows(&mut desk, of_the_ai("And 5")), words("And 5"));
        assert_eq!(
            shows(&mut desk, of_the_ai("It is 4")),
            words("It is 4"),
            "it is over"
        );
        desk.buttons.says_between("AI only is on".into());
        assert!(desk.buttons.add(&"no, the attic".into()));
        assert_eq!(shows(&mut desk, of_the_ai("It is 4")), words("It is 4"));
        assert_eq!(shows(&mut desk, working()), None);
    }

    /// Before, a question on the screen made everything that was said go nowhere.
    #[test]
    fn other_words_end_a_question_and_reach_the_task() {
        let mut desk = Desk::new(PATIENCE);
        let signal = desk.signal.clone();
        desk.then(|buttons, _| assert!(buttons.add(&"no, the attic".into())));
        let said = desk.face.allows(&question(), false, &signal);
        assert_eq!(said, Consent::Instead);
        assert_eq!(desk.face.added(), ["no, the attic".into()]);
        // To the AI they are the answer.
        let mut desk = Desk::new(PATIENCE);
        desk.then(|buttons, _| assert!(buttons.add(&"the blue one".into())));
        let choices = ["Work".to_owned(), "Home".to_owned()];
        let answer = desk.face.answers("Which one?", "", &choices, &signal);
        assert_eq!(answer, Some("the blue one".into()));
        assert!(desk.face.added().is_empty());
    }

    /// Whoever works without their hands can answer what safe mode asks, also while a coding agent works.
    #[test]
    fn a_clear_yes_by_voice_is_enough_also_for_what_an_agent_wants() {
        for by_program in [false, true] {
            let mut desk = Desk::new(PATIENCE);
            if by_program {
                desk.face = desk.face.only_from_a_person(|| Press::Program);
            }
            desk.then(move |buttons, scene| {
                let Scene::Question { by_voice, .. } = scene else {
                    panic!("{scene:?}");
                };
                assert_eq!(by_voice, ByVoice::Clearly);
                buttons.choose_aloud(0);
            });
            let signal = desk.signal.clone();
            assert_eq!(desk.face.allows(&question(), false, &signal), Consent::Yes);
        }
    }

    #[test]
    fn the_ai_gets_a_choice_words_or_nothing() {
        let choices = ["Work".to_owned(), "Home".to_owned()];
        let signal = Signal::default();
        let ask = |choices: &[String], action: fn(&Buttons, Scene)| {
            let mut desk = Desk::new(PATIENCE);
            desk.then(action);
            desk.face.answers("Which one?", "", choices, &signal)
        };
        let second = ask(&choices, |buttons, _| buttons.press(Action::Choose(1)));
        assert_eq!(second, Some("Home".into()));
        let skipped = ask(&choices, |buttons, scene| {
            let Scene::Question { choices, .. } = scene else {
                panic!("{scene:?}");
            };
            assert_eq!(choices[2].weight, Weight::No);
            buttons.press(Action::Choose(2));
        });
        assert_eq!(skipped, None);
        let written = ask(&[], |buttons, scene| {
            assert!(matches!(scene, Scene::Question { write: true, .. }));
            buttons.answer(&"Blue folder".into());
        });
        assert_eq!(written, Some("Blue folder".into()));
    }

    #[test]
    fn it_waits_until_the_person_lets_it_go_on() {
        let mut desk = Desk::new(PATIENCE);
        for action in [Action::Resume, Action::Stop] {
            desk.signal.pause();
            let buttons = desk.buttons.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(60));
                buttons.press(action);
            });
            let start = Instant::now();
            let signal = desk.signal.clone();
            desk.face.wait_for_resume(&signal);
            assert!(start.elapsed() >= Duration::from_millis(50));
            assert_ne!(signal.check(), Err(Trouble::Paused));
        }
    }

    /// Nobody would know why nothing happens, or that they need not say anything.
    #[test]
    fn a_password_field_says_why_it_waits_and_nobody_has_to_go_on() {
        let mut desk = Desk::new(PATIENCE);
        desk.face.who_hides_keys = || Some("Browser".into());
        let signal = desk.signal.clone();
        let waits_for = |desk: &mut Desk| {
            desk.face.show(Scene::Paused(Progress::default()));
            match desk.scenes.try_recv() {
                Ok(Scene::Paused(progress)) => progress.waits_for,
                other => panic!("{other:?}"),
            }
        };
        signal.keys_are_hidden();
        let why = waits_for(&mut desk);
        assert_eq!(why.as_deref(), Some("Password field in Browser"));
        let field = signal.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            field.keys_are_back();
        });
        desk.face.wait_for_resume(&signal);
        assert_eq!(signal.check(), Ok(()));
        // What the person wants themselves needs no reason.
        signal.pause();
        assert_eq!(waits_for(&mut desk), None);
    }

    /// A coding agent would give up, and the bar has to say it if the person wants the pause themselves from now on.
    #[test]
    fn the_wait_for_the_keys_ends_in_time_or_with_another_reason() {
        let mut desk = Desk::new(PATIENCE);
        let signal = desk.signal.clone();
        signal.keys_are_hidden();
        let end = Instant::now() + Duration::from_millis(60);
        desk.face.wait_until_back(&signal, Some(end), &mut || {});
        assert!(Instant::now() >= end && signal.waits_for_keys());
        let person = signal.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            person.pause();
        });
        desk.face.wait_until_back(&signal, None, &mut || {});
        assert_eq!(signal.check(), Err(Trouble::Paused));
    }

    #[test]
    fn whoever_does_not_come_back_for_long_has_left() {
        for (away, times) in [(Duration::from_millis(60), 1), (PATIENCE, 0)] {
            let mut desk = Desk::new(PATIENCE);
            desk.face.away = away;
            desk.signal.pause();
            let buttons = desk.buttons.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                buttons.press(Action::Resume);
            });
            let (signal, mut left) = (desk.signal.clone(), 0);
            desk.face.wait_until_back(&signal, None, &mut || left += 1);
            assert_eq!((left, signal.check()), (times, Ok(())));
        }
    }

    #[test]
    fn a_task_that_nobody_looks_at_any_more_stops() {
        let (show, scenes) = Show::new();
        let signal = Signal::default();
        let (mut face, _buttons) = face(show, &signal, PATIENCE);
        face.show(working());
        assert_eq!(signal.check(), Ok(()));
        drop(scenes); // a new command took its place
        face.show(working());
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }
}
