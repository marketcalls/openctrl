//! Loads what understands speech, and knows what is here. The settings window and whoever listens share it.

use openctrl_core::settings::Speech;
use openctrl_desktop::language;
use openctrl_speech::{Cancel, Installed, Language, MODELS, Model, Progress, Store, Trouble};
use openctrl_ui::SpeechModel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Where the models are. Tests bring their own.
pub trait Shelf: Send + Sync + 'static {
    fn has(&self, model: &'static Model) -> bool;
    /// How many bytes are here from a download that ended early.
    fn here(&self, model: &'static Model) -> u64;
    fn load(
        &self,
        model: &'static Model,
        cancel: &Cancel,
        so_far: &mut dyn FnMut(Progress),
    ) -> Result<(), Trouble>;
    fn delete(&self, model: &'static Model) -> Result<(), Trouble>;
}

pub struct Models<S = Store>(Arc<Shared<S>>);

struct Shared<S> {
    shelf: S,
    work: Mutex<Work>,
}

#[derive(Default)]
struct Work {
    now: Doing,
    /// Counts what was started, so that a late word of something older does not count any more.
    number: u64,
    cancel: Cancel,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
enum Doing {
    #[default]
    Nothing,
    Loading(&'static Model, SpeechModel),
    Failed(&'static Model, Trouble),
    NotDeleted(Trouble),
}

impl<S> Clone for Models<S> {
    fn clone(&self) -> Self {
        Models(self.0.clone())
    }
}

impl<S: Shelf> Models<S> {
    pub fn new(shelf: S) -> Models<S> {
        let work = Mutex::default();
        Models(Arc::new(Shared { shelf, work }))
    }

    pub fn any(&self) -> bool {
        MODELS.iter().any(|model| self.0.shelf.has(model))
    }

    pub fn state(&self, language: &'static Language) -> SpeechModel {
        let best = Model::best_for(language);
        match &self.work().now {
            Doing::Loading(model, state) if model.id == best.id => return state.clone(),
            Doing::Failed(model, why) if model.id == best.id => {
                return SpeechModel::Failed(words(*why));
            }
            Doing::NotDeleted(why) => return SpeechModel::NotDeleted(words(*why)),
            _ => {}
        }
        let mut known = MODELS.iter().filter(|model| model.knows(language));
        if known.any(|model| self.0.shelf.has(model)) {
            return SpeechModel::Ready;
        }
        SpeechModel::Missing {
            size: best.size(),
            here: self.0.shelf.here(best),
        }
    }

    /// Loads what the language needs. `then` runs on another thread when it is there.
    pub fn load(&self, language: &'static Language, then: impl FnOnce() + Send + 'static) {
        let model = Model::best_for(language);
        let loads = |now: &Doing| matches!(now, Doing::Loading(same, _) if same.id == model.id);
        let first = Doing::Loading(model, SpeechModel::Loading(0));
        self.start(first, loads, move |this, number, cancel| {
            let mut so_far = |progress| {
                let state = match progress {
                    Progress::Loading { done, of } => {
                        let percent = done.saturating_mul(100) / of.max(1);
                        SpeechModel::Loading(percent.min(100) as u8)
                    }
                    Progress::Unpacking { .. } => SpeechModel::Unpacking,
                };
                this.set(number, Doing::Loading(model, state));
            };
            match this.0.shelf.load(model, cancel, &mut so_far) {
                Ok(()) => {
                    then();
                    Doing::Nothing
                }
                Err(Trouble::Cancelled) => Doing::Nothing,
                Err(why) => Doing::Failed(model, why),
            }
        });
    }

    /// What is here stays, so that it can go on from there.
    pub fn stop(&self) {
        let mut work = self.work();
        work.cancel.now();
        work.number += 1;
        work.now = Doing::Nothing;
    }

    /// Everything. `let_go` runs first, on another thread, and frees the files.
    pub fn delete(&self, let_go: impl FnOnce() + Send + 'static) {
        self.start(
            Doing::Nothing,
            |_| false,
            move |this, _, _| {
                let_go();
                let end = Instant::now() + PATIENCE;
                for model in &MODELS {
                    while let Err(why) = this.0.shelf.delete(model) {
                        if Instant::now() > end {
                            return Doing::NotDeleted(why);
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
                Doing::Nothing
            },
        );
    }

    /// Ends what was going on, unless that is the same, and goes on after it on a thread of its own.
    fn start(
        &self,
        first: Doing,
        is_same: impl FnOnce(&Doing) -> bool,
        run: impl FnOnce(&Models<S>, u64, &Cancel) -> Doing + Send + 'static,
    ) {
        let mut work = self.work();
        if is_same(&work.now) {
            return;
        }
        work.cancel.now();
        let cancel = Cancel::default();
        work.cancel = cancel.clone();
        work.number += 1;
        work.now = first;
        let number = work.number;
        let before = work.thread.take();
        let this = self.clone();
        let run = move || {
            if let Some(before) = before {
                let _ = before.join(); // or both would write the same file
            }
            let end = run(&this, number, &cancel);
            this.set(number, end);
        };
        match thread::Builder::new().name("models".into()).spawn(run) {
            Ok(thread) => work.thread = Some(thread),
            Err(_) => work.now = Doing::Nothing,
        }
    }

    fn set(&self, number: u64, now: Doing) {
        let mut work = self.work();
        if work.number == number {
            work.now = now;
        }
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        let work = &self.0.work;
        work.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What a person can do about it.
fn words(why: Trouble) -> String {
    let gigabytes = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1e9);
    match why {
        Trouble::Offline => "It cannot be reached. Are you online? If other pages open, your network may not let openctrl \
                             through: it needs github.com and githubusercontent.com. What is here already stays."
            .into(),
        Trouble::NoSpace { needed: 0, .. } => "There is too little free space.".into(),
        Trouble::NoSpace { needed, free } => format!(
            "It needs {} of free space, and there are {}.",
            gigabytes(needed),
            gigabytes(free)
        ),
        Trouble::Damaged => "It arrived damaged and was deleted. Please try it again.".into(),
        Trouble::CannotWrite => "Its files cannot be written or deleted.".into(),
        Trouble::Busy => "Another openctrl is loading it already.".into(),
        Trouble::Cancelled => "It was stopped.".into(),
    }
}

impl Models<Store> {
    /// The best one that is here.
    pub fn ready_for(&self, language: &Language) -> Option<Installed> {
        self.0.shelf.ready_for(language)
    }
}

impl Shelf for Store {
    fn has(&self, model: &'static Model) -> bool {
        self.installed(model).is_some()
    }

    fn here(&self, model: &'static Model) -> u64 {
        self.already_loaded(model)
    }

    fn load(
        &self,
        model: &'static Model,
        cancel: &Cancel,
        so_far: &mut dyn FnMut(Progress),
    ) -> Result<(), Trouble> {
        Store::load(self, model, cancel, so_far).map(|_| ())
    }

    fn delete(&self, model: &'static Model) -> Result<(), Trouble> {
        Store::delete(self, model)
    }
}

/// The one that the person chose, or the one of their system. Nothing if openctrl does not understand it.
pub fn language(set: &Speech) -> Option<&'static Language> {
    match &set.language {
        Some(chosen) => Language::read(chosen),
        None => Language::read(&language::of_system()?),
    }
}

/// Windows deletes no file that is still in use, and the helper needs a moment to end.
const PATIENCE: Duration = if cfg!(test) {
    Duration::from_millis(200)
} else {
    Duration::from_secs(3)
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::mpsc::{Receiver, Sender, channel};

    /// A shelf where the test says how a download goes on.
    struct Pretend {
        here: Mutex<HashSet<&'static str>>,
        steps: Mutex<Receiver<Step>>,
        did: Arc<Mutex<Vec<String>>>,
        locked: Mutex<bool>,
    }

    enum Step {
        Tell(Progress),
        End(Result<(), Trouble>),
        /// Goes on until someone cancels it, and takes its time then.
        UntilCancelled,
    }

    impl Shelf for Pretend {
        fn has(&self, model: &'static Model) -> bool {
            self.here.lock().unwrap().contains(model.id)
        }

        fn here(&self, _: &'static Model) -> u64 {
            7
        }

        fn load(
            &self,
            model: &'static Model,
            cancel: &Cancel,
            so_far: &mut dyn FnMut(Progress),
        ) -> Result<(), Trouble> {
            // As the real one, which holds on to the file.
            let steps = self.steps.try_lock().map_err(|_| Trouble::Busy)?;
            self.did.lock().unwrap().push(format!("load {}", model.id));
            loop {
                match steps.recv().unwrap() {
                    Step::Tell(progress) => so_far(progress),
                    Step::End(end) => {
                        if end.is_ok() {
                            self.here.lock().unwrap().insert(model.id);
                        }
                        return end;
                    }
                    Step::UntilCancelled => {
                        while !cancel.is_set() {
                            thread::sleep(Duration::from_millis(1));
                        }
                        thread::sleep(Duration::from_millis(50));
                        so_far(Progress::Loading { done: 9, of: 10 });
                        return Err(Trouble::Cancelled);
                    }
                }
            }
        }

        fn delete(&self, model: &'static Model) -> Result<(), Trouble> {
            if *self.locked.lock().unwrap() {
                return Err(Trouble::CannotWrite);
            }
            self.did
                .lock()
                .unwrap()
                .push(format!("delete {}", model.id));
            self.here.lock().unwrap().remove(model.id);
            Ok(())
        }
    }

    struct Desk {
        models: Models<Pretend>,
        steps: Sender<Step>,
        did: Arc<Mutex<Vec<String>>>,
    }

    impl Desk {
        fn with(here: &[&'static str]) -> Desk {
            let (steps, receiver) = channel();
            let did = Arc::default();
            let models = Models::new(Pretend {
                here: Mutex::new(here.iter().copied().collect()),
                steps: Mutex::new(receiver),
                did: Arc::clone(&did),
                locked: Mutex::default(),
            });
            Desk { models, steps, did }
        }

        fn load(&self, language: &'static Language) {
            let did = self.did.clone();
            self.models
                .load(language, move || did.lock().unwrap().push("then".into()));
        }

        fn delete(&self) {
            let did = self.did.clone();
            self.models
                .delete(move || did.lock().unwrap().push("let go".into()));
        }

        fn waits_for(&self, language: &'static Language, state: &SpeechModel) {
            let end = Instant::now() + Duration::from_secs(10);
            while self.models.state(language) != *state {
                assert!(
                    Instant::now() < end,
                    "{:?} instead of {state:?}",
                    self.models.state(language)
                );
                thread::sleep(Duration::from_millis(1));
            }
        }

        fn did(&self) -> Vec<String> {
            self.did.lock().unwrap().clone()
        }
    }

    fn english() -> &'static Language {
        Language::read("en-US").unwrap()
    }

    fn hindi() -> &'static Language {
        Language::read("hi-IN").unwrap()
    }

    fn missing(model: &Model) -> SpeechModel {
        let size = model.size();
        SpeechModel::Missing { size, here: 7 }
    }

    #[test]
    fn a_model_is_loaded_and_everyone_hears_how_far_it_is() {
        let desk = Desk::with(&[]);
        assert!(!desk.models.any());
        assert_eq!(desk.models.state(english()), missing(&MODELS[0]));
        desk.load(english());
        assert_eq!(desk.models.state(english()), SpeechModel::Loading(0));
        let half = Progress::Loading { done: 5, of: 10 };
        desk.steps.send(Step::Tell(half)).unwrap();
        desk.waits_for(english(), &SpeechModel::Loading(50));
        assert_eq!(
            desk.models.state(hindi()),
            missing(&MODELS[1]),
            "this one is another file"
        );
        let unpacking = Progress::Unpacking { done: 0, of: 10 };
        desk.steps.send(Step::Tell(unpacking)).unwrap();
        desk.waits_for(english(), &SpeechModel::Unpacking);
        desk.steps.send(Step::End(Ok(()))).unwrap();
        desk.waits_for(english(), &SpeechModel::Ready);
        assert!(desk.models.any());
        // The one who listens hears of it when it is there, and not before.
        thread::sleep(Duration::from_millis(20));
        assert_eq!(desk.did(), ["load english-1", "then"]);
    }

    #[test]
    fn who_stops_and_goes_on_at_once_is_not_told_that_it_is_busy() {
        let desk = Desk::with(&[]);
        desk.load(english());
        desk.steps.send(Step::UntilCancelled).unwrap();
        thread::sleep(Duration::from_millis(20));
        desk.models.stop();
        assert_eq!(desk.models.state(english()), missing(&MODELS[0]));
        desk.load(english());
        desk.steps.send(Step::End(Ok(()))).unwrap();
        desk.waits_for(english(), &SpeechModel::Ready);
    }

    #[test]
    fn pressing_twice_loads_once() {
        let desk = Desk::with(&[]);
        desk.load(english());
        desk.load(english());
        desk.steps.send(Step::End(Ok(()))).unwrap();
        desk.waits_for(english(), &SpeechModel::Ready);
        thread::sleep(Duration::from_millis(20));
        assert_eq!(desk.did(), ["load english-1", "then"]);
    }

    #[test]
    fn a_failure_says_what_a_person_can_do_and_goes_away_with_the_next_try() {
        let no_space = Trouble::NoSpace {
            needed: 1_400_000_000,
            free: 200_000_000,
        };
        for (trouble, word) in [
            (Trouble::Offline, "online"),
            (no_space, "1.4 GB"),
            (Trouble::NoSpace { needed: 0, free: 0 }, "space"),
            (Trouble::Damaged, "again"),
            (Trouble::CannotWrite, "written"),
            (Trouble::Busy, "already"),
        ] {
            let desk = Desk::with(&[]);
            desk.load(english());
            desk.steps.send(Step::End(Err(trouble))).unwrap();
            let end = Instant::now() + Duration::from_secs(10);
            let why = loop {
                if let SpeechModel::Failed(why) = desk.models.state(english()) {
                    break why;
                }
                assert!(Instant::now() < end, "{trouble:?}");
            };
            assert!(why.contains(word), "{why}");
            desk.load(english());
            assert_eq!(desk.models.state(english()), SpeechModel::Loading(0));
            desk.steps.send(Step::End(Ok(()))).unwrap();
        }
    }

    /// In a company the browser may work while openctrl gets no answer. Then its administrator has to know what to allow.
    #[test]
    fn who_is_online_and_gets_no_model_reads_which_places_it_needs() {
        let why = words(Trouble::Offline);
        let host = openctrl_speech::MODELS_ADDRESS.split('/').nth(2);
        assert!(why.contains(host.expect("a host")), "{why}");
        // That one only leads to the file.
        assert!(why.contains("githubusercontent.com"), "{why}");
    }

    #[test]
    fn a_model_that_knows_the_language_too_is_good_enough() {
        let desk = Desk::with(&["languages-1"]);
        assert_eq!(desk.models.state(hindi()), SpeechModel::Ready);
        assert_eq!(desk.models.state(english()), SpeechModel::Ready);
        let desk = Desk::with(&["english-1"]);
        assert_eq!(desk.models.state(hindi()), missing(&MODELS[1]));
    }

    #[test]
    fn deleting_takes_everything_after_the_one_who_listens_let_go() {
        let desk = Desk::with(&["english-1", "languages-1"]);
        desk.delete();
        desk.waits_for(english(), &missing(&MODELS[0]));
        assert_eq!(
            desk.did(),
            ["let go", "delete english-1", "delete languages-1"]
        );
        assert!(!desk.models.any());
    }

    #[test]
    fn what_cannot_be_deleted_is_said() {
        let desk = Desk::with(&["english-1"]);
        *desk.models.0.shelf.locked.lock().unwrap() = true;
        desk.delete();
        let end = Instant::now() + 2 * PATIENCE;
        while !matches!(desk.models.state(english()), SpeechModel::NotDeleted(_)) {
            assert!(Instant::now() < end);
            thread::sleep(Duration::from_millis(5));
        }
        *desk.models.0.shelf.locked.lock().unwrap() = false;
        desk.delete();
        desk.waits_for(english(), &missing(&MODELS[0]));
    }
}
