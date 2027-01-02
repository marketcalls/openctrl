//! The AI begins to think while the person still speaks. As long as it is not certain that the sentence is over, nobody carries out
//! its steps: they wait here. If the words or the screen have become others, its reply is thrown away, and what it cost is paid.

mod decided;

#[cfg(test)]
pub use self::decided::fake;
use self::decided::{Early, Known};
use crate::job::{Job, Service, Tools, computer};
use openctrl_core::ai::{Ai, AiTrouble, DecisionModel, Reply, Request, Step, Usage};
use openctrl_core::early::{Moved, are_the_same_words, is_as_good};
use openctrl_core::hands::PersonDid;
use openctrl_core::privacy::Mark;
use openctrl_core::safety::{Approved, Question};
use openctrl_core::screen::{
    ControlId, Desktop, InFront, Left, Look, Picture, Settled, Signal, Target, Trouble, WindowId,
    Word,
};
use openctrl_core::task::{Computer, Consent, Person};
use openctrl_core::{Scene, Wish};
use std::cell::{Cell, OnceCell, RefCell};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// The early request was sent a moment before this one was ready. If it is even later, it is no gain.
const MOST: Duration = Duration::from_millis(150);
/// Stop counts so quickly.
const LOOK: Duration = Duration::from_millis(20);
/// Nobody speaks for so long without a new word. Until then, the line to the AI stays open.
const LONGEST: Duration = Duration::from_secs(20);

pub struct Draft {
    /// What was said until then.
    words: String,
    /// What the AI was told about the computer. A minute later, the time would be another one.
    computer: Arc<OnceLock<Computer>>,
    news: Receiver<News>,
    /// What came of the newest step.
    goes_on: Sender<ControlFlow<()>>,
    signal: Signal,
    /// The decision model was asked as well, if the person wants one.
    decided: Arc<Early>,
    /// What is hidden from the AI has to be called the same in the request of the task.
    pub mark: Mark,
    /// Somebody pays for it: the task that goes on with it, or its own thread.
    is_paid: Arc<AtomicBool>,
    has_task: Cell<bool>,
}

enum News {
    Asked(Box<Request>, Service),
    Step(Step),
    Over(Result<Reply, AiTrouble>),
}

impl Draft {
    /// Looks at the screen and asks the AI, on a thread of its own. Whoever calls this draws the window.
    pub fn begin(tools: Arc<dyn Tools>, wish: &Wish, job: Job) -> Draft {
        let (tell, news) = channel();
        let (goes_on, next) = channel();
        let draft = Draft {
            words: wish.words.clone(),
            computer: Arc::default(),
            news,
            goes_on,
            signal: Signal::default(),
            decided: Arc::default(),
            mark: job.mark(),
            is_paid: Arc::default(),
            has_task: Cell::default(),
        };
        let (signal, is_paid) = (draft.signal.clone(), draft.is_paid.clone());
        let (known, decided) = (draft.computer.clone(), draft.decided.clone());
        // Without a thread, the AI is asked after the sentence.
        let _ = std::thread::Builder::new().spawn(move || {
            let Ok(Some(ai)) = tools.ai() else { return };
            let model = tools.decisions();
            let paid = |used: Usage| used.dollars.unwrap_or_default();
            let (before, asked_before) = (paid(ai.used()), model.as_ref().map(|it| it.used()));
            let aside = Aside {
                ai: ai.clone(),
                asked: OnceCell::new(),
                tell,
                next,
                signal: signal.clone(),
            };
            let decides = model.clone().map(|model| {
                let (early, signal) = (decided.clone(), signal.clone());
                Arc::new(decided::Aside {
                    model,
                    early,
                    signal,
                }) as Arc<dyn DecisionModel>
            });
            let computer = known.get_or_init(|| computer(&*tools));
            job.think_ahead(&*tools, &aside, decides, &signal, computer.clone());
            let Aside {
                asked, tell, next, ..
            } = aside;
            drop(tell); // whoever waits for a request learns that none comes any more
            // Until somebody takes the end of it or drops all of it.
            let _ = next.recv_timeout(LONGEST);
            let mut cost = 0.0;
            if asked.get().is_some() && !is_paid.swap(true, Ordering::SeqCst) {
                cost += paid(ai.used()) - before;
            }
            if let Some(model) = model
                && !decided.is_over()
            {
                cost += paid(model.used()) - asked_before.map_or(0.0, paid);
            }
            if cost > 0.0 {
                tools.spent(cost);
            }
        });
        draft
    }

    pub fn is_about(&self, words: &str) -> bool {
        are_the_same_words(&self.words, words)
    }

    /// The decision model of the task. It may have answered the first question already.
    pub fn decides(&self, model: Arc<dyn DecisionModel>, wish: &Wish) -> Arc<dyn DecisionModel> {
        match self.is_about(&wish.words) {
            true => Arc::new(Known::new(model, self.decided.clone())),
            false => model,
        }
    }

    pub fn computer(&self) -> Option<Computer> {
        self.computer.get().cloned()
    }

    /// The one that thinks already, if it was asked the same, and what has moved since then.
    fn fits(&self, request: &Request, wish: &Wish) -> Option<(Service, Moved)> {
        match self.news.recv_timeout(MOST) {
            Ok(News::Asked(sent, ai)) => {
                is_as_good(&sent, &self.words, request, wish).map(|moved| (ai, moved))
            }
            _ => None,
        }
    }

    /// From now on, the task goes on with it and pays for it. Unless it is too late for that.
    fn is_taken(&self) -> bool {
        let too_late = self.is_paid.swap(true, Ordering::SeqCst);
        self.has_task.set(!too_late);
        !too_late
    }

    /// As if the AI had only been asked now. Nothing if it has to be, because the first step already is of no use. `takes` runs
    /// before the first one goes on.
    fn follow(
        &self,
        moved: &Moved,
        signal: &Signal,
        takes: impl Fn(),
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Option<Result<Reply, AiTrouble>> {
        // The rest of the reply is of no use.
        let mut broke_off = false;
        loop {
            if signal.check() == Err(Trouble::Stopped) {
                self.signal.stop();
                return Some(Err(AiTrouble::Stopped));
            }
            let news = match self.news.recv_timeout(LOOK) {
                Ok(News::Asked(..)) | Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Some(Err(AiTrouble::BrokenReply)),
                Ok(news) => news,
            };
            let is_of_use = !matches!(&news, News::Step(step) if moved.touches(step));
            if !self.has_task.get() {
                if !is_of_use || !self.is_taken() {
                    return None;
                }
                takes();
            }
            match news {
                News::Step(step) => {
                    broke_off |= !is_of_use;
                    let next = match broke_off {
                        true => ControlFlow::Break(()),
                        false => each(step),
                    };
                    let _ = self.goes_on.send(next);
                }
                // The task asks for the rest then.
                News::Over(Ok(_)) if broke_off => return Some(Err(AiTrouble::BrokenReply)),
                News::Over(end) => return Some(end),
                News::Asked(..) => {}
            }
        }
    }
}

impl Drop for Draft {
    /// Whatever is still on its way would only cost more. A reply that was used may still tell what it cost.
    fn drop(&mut self) {
        if !self.has_task.get() {
            self.signal.stop();
        }
    }
}

/// The AI of a task, which may have begun to think already.
pub struct Ahead {
    ai: Service,
    draft: RefCell<Option<Draft>>,
    /// The one that has. It knows what it thought, so it is asked from then on.
    thinks: OnceCell<Service>,
    wish: Wish,
}

impl Ahead {
    pub fn new(ai: Service, draft: Option<Draft>, wish: Wish) -> Ahead {
        Ahead {
            ai,
            draft: RefCell::new(draft),
            thinks: OnceCell::new(),
            wish,
        }
    }

    fn now(&self) -> &Service {
        self.thinks.get().unwrap_or(&self.ai)
    }
}

impl Ai for Ahead {
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        let draft = self.draft.take();
        if let Some(draft) = draft
            && let Some((ai, moved)) = draft.fits(request, &self.wish)
        {
            let takes = || {
                ai.is_taken_over();
                let _ = self.thinks.set(ai.clone());
            };
            if let Some(end) = draft.follow(&moved, signal, takes, each) {
                return end;
            }
        }
        self.now().ask(request, signal, each)
    }

    fn used(&self) -> Usage {
        self.now().used()
    }

    fn sees(&self) -> bool {
        self.now().sees()
    }
}

/// Hands every step to whoever waits for it, and never to the task that asked.
struct Aside {
    ai: Service,
    /// It asks only once.
    asked: OnceCell<()>,
    tell: Sender<News>,
    next: Receiver<ControlFlow<()>>,
    /// Of the early look, which ends after the request.
    signal: Signal,
}

impl Ai for Aside {
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        _: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        // A picture is never the same twice.
        let has_picture = request.picture.is_some() || request.kept.is_some();
        if has_picture || self.asked.set(()).is_err() {
            self.signal.stop();
            return Err(AiTrouble::Stopped);
        }
        let asked = News::Asked(Box::new(request.clone()), self.ai.clone());
        let _ = self.tell.send(asked);
        let end = self.ai.ask(request, signal, &mut |step| {
            let _ = self.tell.send(News::Step(step));
            let next = self.next.recv_timeout(LONGEST);
            next.unwrap_or(ControlFlow::Break(()))
        });
        let _ = self.tell.send(News::Over(end));
        self.signal.stop(); // that was all of it
        Err(AiTrouble::Stopped)
    }

    fn used(&self) -> Usage {
        self.ai.used()
    }

    fn sees(&self) -> bool {
        self.ai.sees()
    }
}

/// Can look at everything and touch nothing.
pub struct OnlyLooks(pub Box<dyn Desktop>);

impl Desktop for OnlyLooks {
    fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.0.look(picture)
    }

    fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.0.look_at_front(picture)
    }

    fn words(&mut self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        self.0.words(picture)
    }

    fn find(
        &mut self,
        action: &openctrl_core::action::Action,
        look: &Look,
    ) -> Result<Target, Trouble> {
        self.0.find(action, look)
    }

    fn act(&mut self, _: Approved, _: &Signal) -> Result<Option<String>, Trouble> {
        Err(Trouble::Stopped)
    }

    fn copies(&mut self) -> Option<u64> {
        self.0.copies()
    }

    fn texts_in(&mut self, window: WindowId) -> Result<Vec<String>, Trouble> {
        self.0.texts_in(window)
    }

    fn in_front(&mut self) -> Option<InFront> {
        self.0.in_front()
    }

    fn person_did(&mut self) -> PersonDid {
        self.0.person_did()
    }

    fn person_clicked_here(&mut self) -> Option<Instant> {
        self.0.person_clicked_here()
    }

    fn out_of_sight(&mut self, look: &Look, controls: &[ControlId]) -> Vec<ControlId> {
        self.0.out_of_sight(look, controls)
    }

    fn settle(&mut self, limit: Duration) -> Settled {
        self.0.settle(limit)
    }

    fn person_left(&mut self) {
        self.0.person_left();
    }

    fn leaves(&mut self) -> Option<Left> {
        self.0.leaves()
    }

    fn goes_on_with(&mut self, left: Left) {
        self.0.goes_on_with(left);
    }
}

/// The person is still speaking, so nobody asks them anything.
pub struct StillSpeaks {
    pub asks: bool,
}

impl Person for StillSpeaks {
    fn show(&mut self, _: Scene) {}

    fn allows(&mut self, _: &Question, _: bool, _: &Signal) -> Consent {
        Consent::No
    }

    fn wants_no_questions(&self) -> bool {
        !self.asks
    }

    fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<Wish> {
        None
    }

    fn wait_for_resume(&mut self, signal: &Signal) {
        signal.stop();
    }

    fn added(&mut self) -> Vec<Wish> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::tests::{FakeTools, press, run};
    use openctrl_core::action::Action;
    use openctrl_core::projects::{At, Work};
    use std::time::Instant;

    fn ends(tools: &FakeTools) -> Vec<f64> {
        std::thread::sleep(Duration::from_millis(100));
        tools.0.spent.lock().unwrap().clone()
    }

    fn begin(tools: &FakeTools) -> Draft {
        begin_with(tools, "make a new note")
    }

    fn begin_with(tools: &FakeTools, words: &str) -> Draft {
        let wish = Wish::spoken(words, None);
        *tools.0.no_questions.lock().unwrap() = true;
        let draft = Draft::begin(Arc::new(tools.clone()), &wish, Job::new(wish.clone()));
        let begin = Instant::now();
        while *tools.0.asked.lock().unwrap() == 0 {
            assert!(begin.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        draft
    }

    fn thinks(tools: &FakeTools) -> Request {
        let draft = begin(tools);
        match draft.news.recv_timeout(Duration::from_secs(5)) {
            Ok(News::Asked(request, _)) => *request,
            _ => panic!("it was asked"),
        }
    }

    /// While they still speak, there is a thought and no file.
    #[test]
    fn software_is_written_only_when_they_have_finished() {
        let folder = std::env::temp_dir().join(format!("openctrl-early-{}", std::process::id()));
        let file = || std::fs::read_to_string(folder.join("snake/a.txt")).ok();
        let steps = || {
            let at = At {
                project: "snake".into(),
                file: "a.txt".into(),
            };
            let write = Step::Project(Work::Write(at, "a".into()));
            vec![write, Step::Done("Written.".into())]
        };
        let tools = FakeTools::saying([steps(), steps()]);
        *tools.0.projects.lock().unwrap() = Some(folder.clone());
        let draft = begin(&tools);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(file(), None);
        let mut job = Job::new(Wish::spoken("make a new note", None));
        job.was_thought_about(Some(draft));
        let (scene, _) = run(job, &tools);
        let written = file();
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(written.as_deref(), Some("a"), "{scene:?}");
    }

    /// The AI plans it already, and it is not asked twice. Only its plan would be different without the step.
    #[test]
    fn a_clip_is_recorded_only_when_they_have_finished() {
        let words = "what do they say in this clip";
        let steps = vec![Step::Listen(Duration::from_secs(60))];
        let tools = FakeTools::saying([steps, vec![Step::Say("They say hello.".into())]]);
        *tools.0.clip.lock().unwrap() = Some("Hello.".into());
        let draft = begin_with(&tools, words);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(*tools.0.listened.lock().unwrap(), 0);
        assert_eq!(*tools.0.asked.lock().unwrap(), 1);
        let mut job = Job::new(Wish::spoken(words, None));
        job.was_thought_about(Some(draft));
        let (scene, _) = run(job, &tools);
        assert_eq!(*tools.0.listened.lock().unwrap(), 1, "{scene:?}");
        assert_eq!(
            *tools.0.asked.lock().unwrap(),
            2,
            "once early and once after it"
        );
        assert!(format!("{scene:?}").contains("They say hello"), "{scene:?}");
    }

    /// It knows what it thought before its first steps, and the other one does not.
    #[test]
    fn the_ai_that_began_early_is_asked_to_the_end() {
        let request = thinks(&FakeTools::saying([vec![press()]]));
        let early = FakeTools::saying([vec![press()], vec![Step::Done("Made it".into())]]);
        let other = FakeTools::saying([vec![press()]]);
        *early.0.sees.lock().unwrap() = true;
        *early.0.price.lock().unwrap() = 0.01;
        let ai = Ahead::new(
            Arc::new(other.clone()),
            Some(begin(&early)),
            "make a new note".into(),
        );
        assert!(!ai.sees());
        let mut steps = Vec::new();
        for _ in 0..2 {
            let end = ai.ask(&request, &Signal::default(), &mut |step| {
                steps.push(step);
                ControlFlow::Break(())
            });
            assert!(end.is_ok(), "{end:?}");
        }
        assert_eq!(steps, [press(), Step::Done("Made it".into())]);
        assert_eq!(*other.0.asked.lock().unwrap(), 0);
        assert_eq!(*early.0.taken_over.lock().unwrap(), 1, "only once");
        assert!(ai.sees());
        assert_eq!(ai.used().dollars, Some(0.02));
        drop(ai);
        assert!(ends(&early).is_empty(), "the task counts it");
    }

    /// The task says to the AI then that its reply broke off, and what has run.
    #[test]
    fn a_reply_ends_before_the_first_step_that_touches_what_has_moved() {
        let shows = |text: &str, tools: &FakeTools| {
            *tools.0.text.lock().unwrap() = Some(text.into());
        };
        let write = Step::Do(Action::Type(ControlId(5), "hello".into()));
        let later = FakeTools::default();
        shows("9:41:08", &later);
        let request = thinks(&later);
        let early = FakeTools::saying([
            vec![press(), write.clone(), press()],
            vec![Step::Done("Made it".into())],
        ]);
        shows("9:41:07", &early);
        let other = FakeTools::default();
        let ai = Ahead::new(
            Arc::new(other.clone()),
            Some(begin(&early)),
            "make a new note".into(),
        );
        let mut steps = Vec::new();
        let mut ask = || {
            ai.ask(&request, &Signal::default(), &mut |step| {
                steps.push(step);
                ControlFlow::Continue(())
            })
        };
        assert!(matches!(ask(), Err(AiTrouble::BrokenReply)));
        assert!(ask().is_ok(), "the same AI goes on");
        assert_eq!(steps, [press(), Step::Done("Made it".into())]);
        assert_eq!(*other.0.asked.lock().unwrap(), 0);

        // If it is the first one, the early reply is no help at all, and its own thread pays for it.
        let early = FakeTools::saying([vec![write]]);
        *early.0.price.lock().unwrap() = 0.01;
        shows("9:41:07", &early);
        let other = FakeTools::saying([vec![press()]]);
        let ai = Ahead::new(
            Arc::new(other.clone()),
            Some(begin(&early)),
            "make a new note".into(),
        );
        let mut steps = Vec::new();
        let end = ai.ask(&request, &Signal::default(), &mut |step| {
            steps.push(step);
            ControlFlow::Continue(())
        });
        assert!(end.is_ok());
        assert_eq!(steps, [press()]);
        assert_eq!(*other.0.asked.lock().unwrap(), 1);
        assert_eq!(*early.0.taken_over.lock().unwrap(), 0);
        assert_eq!(ends(&early), [0.01]);
    }

    /// Every word more would cost more.
    #[test]
    fn nobody_thinks_on_for_a_sentence_that_went_on() {
        let tools = FakeTools::saying([vec![press()]]);
        *tools.0.price.lock().unwrap() = 0.01;
        let thinking = tools.0.thinking.lock().unwrap();
        drop(begin(&tools));
        drop(thinking);
        assert!(ends(&tools).is_empty(), "it was stopped before the reply");
        assert_eq!(tools.0.replies.lock().unwrap().len(), 1);
    }

    /// Keeps what it was asked.
    #[derive(Default)]
    struct Keeps(RefCell<Vec<Request>>);

    impl Ai for Keeps {
        fn ask(
            &self,
            request: &Request,
            _: &Signal,
            _: &mut dyn FnMut(Step) -> ControlFlow<()>,
        ) -> Result<Reply, AiTrouble> {
            self.0.borrow_mut().push(request.clone());
            Err(AiTrouble::Stopped)
        }

        fn used(&self) -> Usage {
            Usage::default()
        }

        fn sees(&self) -> bool {
            false
        }
    }

    /// Or all that the AI thinks early would be thrown away. Tells only the shape of what is different, because it is private.
    #[test]
    #[ignore = "reads what is on the screen of this computer"]
    fn two_looks_at_a_real_screen_make_the_same_request() {
        let words = "make a new note";
        let folder = std::env::temp_dir().join(format!("openctrl-looks-{}", std::process::id()));
        let rules = crate::tools::rules(Default::default());
        let computer = Computer::default();
        let mark = Job::new(words).mark();
        let ask = || {
            let begin = Instant::now();
            let ai = Keeps::default();
            let mut worker = openctrl_core::task::Worker {
                desktop: &mut OnlyLooks(crate::tools::desktop(&folder, rules.clone())),
                ai: &ai,
                person: &mut StillSpeaks { asks: false },
                judge: &|action, target, told| rules.judge(action, target, told),
                signal: &Signal::default(),
                budget: Default::default(),
                computer: computer.clone(),
                workshop: None,
                hears: None,
                presenter: None,
                decisions: None,
            };
            let told = openctrl_core::safety::Told {
                words: Some(words.into()),
                ..Default::default()
            };
            let mut rest = openctrl_core::task::Rest::new(told);
            rest.hides_like(mark.clone());
            worker.go_on(rest);
            let request = ai.0.borrow_mut().pop().expect("a request");
            (request, begin.elapsed())
        };
        let mut as_good = 0;
        for _ in 0..5 {
            let (one, first) = ask();
            std::thread::sleep(Duration::from_millis(600));
            let (other, second) = ask();
            let same = is_as_good(&one, words, &other, &words.into()).is_some();
            as_good += usize::from(same);
            println!(
                "{same}, {} ms and {} ms",
                first.as_millis(),
                second.as_millis()
            );
            let lines = |request: &Request| -> Vec<String> {
                let text = |turn: &openctrl_core::ai::Turn| match turn {
                    openctrl_core::ai::Turn::Person(it)
                    | openctrl_core::ai::Turn::Ai(it)
                    | openctrl_core::ai::Turn::Screen(it) => it.as_str().to_string(),
                };
                let all: Vec<_> = request.turns.iter().map(text).collect();
                all.join("\n").lines().map(String::from).collect()
            };
            // Only signs and the words that openctrl itself writes there. All else is private.
            let own = [
                "Button", "Row", "Text", "Link", "Field", "Window", "Tab", "Image", "Group",
                "Menu", "focused", "selected", "on", "off", "front", "title", "app", "page",
                "address", "more", "not", "shown", "controls", "in", "of", "with", "the",
            ];
            let shape = |line: &str| -> String {
                let mut out = String::new();
                let mut word = String::new();
                for c in line.chars().take(400).chain([' ']) {
                    if c.is_alphabetic() {
                        word.push(c);
                        continue;
                    }
                    let known = own.iter().any(|it| it.eq_ignore_ascii_case(&word));
                    out += &if known {
                        word.clone()
                    } else {
                        "x".repeat(word.chars().count().min(3))
                    };
                    word.clear();
                    out.push(match c {
                        _ if c.is_numeric() => '0',
                        _ if c.is_ascii() => c,
                        _ => '?',
                    });
                }
                out.chars().take(150).collect()
            };
            let (one, other) = (lines(&one), lines(&other));
            println!("  {} and {} lines", one.len(), other.len());
            let shapes =
                |lines: &[String]| -> Vec<String> { lines.iter().map(|it| shape(it)).collect() };
            let (one, other) = (shapes(&one), shapes(&other));
            if one.len() != other.len() {
                let at = one
                    .iter()
                    .zip(&other)
                    .take_while(|(one, other)| one == other)
                    .count();
                for at in at.saturating_sub(1)..at + 2 {
                    println!("  - {at}: {:?}", one.get(at));
                    println!("  + {at}: {:?}", other.get(at));
                }
            }
        }
        assert_eq!(as_good, 5);
    }
}
