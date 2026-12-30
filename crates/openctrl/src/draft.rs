//! The AI begins to think while the person still speaks. As long as it is not certain that the sentence is over, nobody carries out
//! its steps: they wait here. If the words or the screen have become others, its reply is thrown away, and what it cost is paid.

use crate::job::{Job, Service, Tools, computer};
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Usage};
use openctrl_core::early::{are_the_same_words, is_as_good};
use openctrl_core::safety::{Approved, Question};
use openctrl_core::screen::{
    ControlId, Desktop, InFront, Look, Picture, Settled, Signal, Target, Trouble, Word,
};
use openctrl_core::task::{Computer, Consent, Person};
use openctrl_core::{Scene, Wish};
use std::cell::{Cell, OnceCell, RefCell};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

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
            is_paid: Arc::default(),
            has_task: Cell::default(),
        };
        let (signal, is_paid) = (draft.signal.clone(), draft.is_paid.clone());
        let known = draft.computer.clone();
        // Without a thread, the AI is asked after the sentence.
        let _ = std::thread::Builder::new().spawn(move || {
            let Ok(Some(ai)) = tools.ai() else { return };
            let paid = |ai: &Service| ai.used().dollars.unwrap_or_default();
            let before = paid(&ai);
            let aside = Aside {
                ai: ai.clone(),
                asked: OnceCell::new(),
                tell,
                next,
            };
            let computer = known.get_or_init(|| computer(tools.about_itself()));
            job.think_ahead(&*tools, &aside, &signal, computer.clone());
            if aside.asked.get().is_none() {
                return;
            }
            // Until somebody takes the end of it or drops all of it.
            let _ = aside.next.recv_timeout(LONGEST);
            let cost = paid(&ai) - before;
            if !is_paid.swap(true, Ordering::SeqCst) && cost > 0.0 {
                tools.spent(cost);
            }
        });
        draft
    }

    pub fn is_about(&self, words: &str) -> bool {
        are_the_same_words(&self.words, words)
    }

    pub fn computer(&self) -> Option<Computer> {
        self.computer.get().cloned()
    }

    /// The one that thinks already, if it was asked the same.
    fn fits(&self, request: &Request, words: &str) -> Option<Service> {
        match self.news.recv_timeout(MOST) {
            Ok(News::Asked(sent, ai)) if is_as_good(&sent, &self.words, request, words) => {
                let too_late = self.is_paid.swap(true, Ordering::SeqCst);
                self.has_task.set(!too_late);
                (!too_late).then_some(ai)
            }
            _ => None,
        }
    }

    /// As if the AI had only been asked now.
    fn follow(
        &self,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        loop {
            if signal.check() == Err(Trouble::Stopped) {
                self.signal.stop();
                return Err(AiTrouble::Stopped);
            }
            match self.news.recv_timeout(LOOK) {
                Ok(News::Step(step)) => {
                    let next = each(step);
                    let _ = self.goes_on.send(next);
                }
                Ok(News::Over(end)) => return end,
                Ok(News::Asked(..)) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(AiTrouble::BrokenReply),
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
    words: String,
}

impl Ahead {
    pub fn new(ai: Service, draft: Option<Draft>, words: &str) -> Ahead {
        Ahead {
            ai,
            draft: RefCell::new(draft),
            thinks: OnceCell::new(),
            words: words.into(),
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
            && let Some(ai) = draft.fits(request, &self.words)
        {
            let _ = self.thinks.set(ai);
            return draft.follow(signal, each);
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
        signal.stop(); // that was all of it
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

    fn in_front(&mut self) -> Option<InFront> {
        self.0.in_front()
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
    use crate::job::tests::{FakeTools, press};
    use std::time::Instant;

    fn ends(tools: &FakeTools) -> Vec<f64> {
        std::thread::sleep(Duration::from_millis(100));
        tools.0.spent.lock().unwrap().clone()
    }

    fn begin(tools: &FakeTools) -> Draft {
        let wish = Wish::spoken("make a new note", None);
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
            "make a new note",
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
        assert!(ai.sees());
        assert_eq!(ai.used().dollars, Some(0.02));
        drop(ai);
        assert!(ends(&early).is_empty(), "the task counts it");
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
}
