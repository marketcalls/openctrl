//! Loads what understands speech, and knows what is here. The settings window and whoever listens share it.

use openctrl_core::settings::Speech;
use openctrl_desktop::language;
use openctrl_speech::{
    Cancel, Installed, Kind, Language, Model, Progress, Store, Trouble, models, wanted_first,
};
use openctrl_ui::SpeechModel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Where the models are. Tests bring their own.
pub trait Shelf: Send + Sync + 'static {
    fn has(&self, model: &'static Model) -> bool;
    /// It is here because it came with the app.
    fn came_with_the_app(&self, model: &'static Model) -> bool;
    /// This build has the engine for it.
    fn can_use(&self, model: &'static Model) -> bool;
    /// How many bytes are here from a download that ended early.
    fn here(&self, model: &'static Model) -> u64;
    fn load(
        &self,
        model: &'static Model,
        cancel: &Cancel,
        so_far: &mut dyn FnMut(Progress),
    ) -> Result<(), Trouble>;
    /// Everything that was loaded.
    fn delete(&self) -> Result<(), Trouble>;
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

    /// Whether somebody who speaks could be understood. Whoever loaded something wants to speak, also if it is for another
    /// language.
    pub fn understands(&self, language: Option<&'static Language>) -> bool {
        let listens = |language| self.listens(language).is_some();
        self.has_loaded() || language.is_some_and(listens)
    }

    /// Whether the person loaded something. What came with the app says nothing about what they want.
    pub fn has_loaded(&self) -> bool {
        let shelf = &self.0.shelf;
        let mut usable = models().filter(|model| shelf.can_use(model));
        usable.any(|model| shelf.has(model) && !shelf.came_with_the_app(model))
    }

    /// The one that listens in this language now.
    fn listens(&self, language: &Language) -> Option<&'static Model> {
        let shelf = &self.0.shelf;
        let mut known = wanted_first().filter(|model| model.knows(language));
        known.find(|model| shelf.can_use(model) && shelf.has(model))
    }

    /// The one that waits for the name of openctrl, in English. A small one, because it is there from the start, is told what to
    /// expect, and may run all day.
    fn waits_for_the_name(&self) -> Option<&'static Model> {
        let mut small = models().filter(|model| model.kind == Kind::Small);
        small.find(|model| model.knows(Language::english()) && self.0.shelf.has(model))
    }

    /// Whether there is anything that can be deleted.
    fn takes_room(&self) -> bool {
        let shelf = &self.0.shelf;
        let loaded = |model| shelf.has(model) && !shelf.came_with_the_app(model);
        models().any(|model| loaded(model) || shelf.here(model) > 0)
    }

    /// Whether this build can understand the language at all, now or after a download.
    pub fn can_know(&self, language: &Language) -> bool {
        self.0.shelf.can_use(Model::best_for(language))
    }

    pub fn state(&self, language: &'static Language) -> SpeechModel {
        let best = Model::best_for(language);
        if let Doing::NotDeleted(why) = &self.work().now {
            return SpeechModel::NotDeleted(words(*why));
        }
        if let Some(state) = self.on_the_way(best) {
            return state;
        }
        match self.listens(language) {
            Some(model) if self.0.shelf.came_with_the_app(model) => SpeechModel::BuiltIn {
                more: self.takes_room(),
            },
            Some(_) => SpeechModel::Ready,
            None if !self.can_know(language) => SpeechModel::Never,
            None => self.missing(best),
        }
    }

    /// Whether it is being loaded, or could not be.
    fn on_the_way(&self, model: &'static Model) -> Option<SpeechModel> {
        match &self.work().now {
            Doing::Loading(this, state) if this.id == model.id => Some(state.clone()),
            Doing::Failed(this, why) if this.id == model.id => {
                Some(SpeechModel::Failed(words(*why)))
            }
            _ => None,
        }
    }

    fn missing(&self, model: &'static Model) -> SpeechModel {
        SpeechModel::Missing {
            size: model.size(),
            here: self.0.shelf.here(model),
        }
    }

    /// The larger one that can be loaded instead, if there is one that is not here yet.
    pub fn larger(&self, language: &'static Language) -> Option<SpeechModel> {
        let model = Model::larger_for(language).filter(|model| self.0.shelf.can_use(model))?;
        if let Some(state) = self.on_the_way(model) {
            return Some(state);
        }
        // Any large one will do. It is in use then.
        let listens = self.listens(language).map(|model| model.kind);
        (listens != Some(Kind::Large)).then(|| self.missing(model))
    }

    /// Loads what the language needs. `then` runs on another thread when it is there.
    pub fn load(&self, language: &'static Language, then: impl FnOnce() + Send + 'static) {
        self.load_model(Model::best_for(language), then);
    }

    /// The same for the larger one, if there is one.
    pub fn load_larger(&self, language: &'static Language, then: impl FnOnce() + Send + 'static) {
        if let Some(model) = Model::larger_for(language) {
            self.load_model(model, then);
        }
    }

    fn load_model(&self, model: &'static Model, then: impl FnOnce() + Send + 'static) {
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

    /// Everything that was loaded. `let_go` runs first, on another thread, and frees the files.
    pub fn delete(&self, let_go: impl FnOnce() + Send + 'static) {
        self.start(
            Doing::Nothing,
            |_| false,
            move |this, _, _| {
                let_go();
                let end = Instant::now() + PATIENCE;
                while let Err(why) = this.0.shelf.delete() {
                    if Instant::now() > end {
                        return Doing::NotDeleted(why);
                    }
                    thread::sleep(Duration::from_millis(50));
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

    pub fn ready_for_the_name(&self) -> Option<Installed> {
        self.0.shelf.installed(self.waits_for_the_name()?)
    }
}

impl Shelf for Store {
    fn has(&self, model: &'static Model) -> bool {
        self.installed(model).is_some()
    }

    fn came_with_the_app(&self, model: &'static Model) -> bool {
        self.installed(model)
            .is_some_and(|it| it.came_with_the_app())
    }

    fn can_use(&self, model: &'static Model) -> bool {
        Store::can_use(self, model)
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

    fn delete(&self) -> Result<(), Trouble> {
        Store::delete(self)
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
        came_with_the_app: Vec<&'static str>,
        /// This build was made without their engine.
        no_large_ones: bool,
        /// A download of this one ended early.
        left_over: Option<&'static str>,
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
            self.came_with_the_app(model) || self.here.lock().unwrap().contains(model.id)
        }

        fn came_with_the_app(&self, model: &'static Model) -> bool {
            self.came_with_the_app.contains(&model.id)
        }

        fn can_use(&self, model: &'static Model) -> bool {
            model.kind == Kind::Small || !self.no_large_ones
        }

        fn here(&self, model: &'static Model) -> u64 {
            u64::from(self.left_over == Some(model.id)) * 7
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

        fn delete(&self) -> Result<(), Trouble> {
            if *self.locked.lock().unwrap() {
                return Err(Trouble::CannotWrite);
            }
            self.did.lock().unwrap().push("delete".into());
            self.here.lock().unwrap().clear();
            Ok(())
        }
    }

    /// The one that comes with the app.
    const PACKED: &str = "small-en-es-it-pt";
    const HINDI: &str = "small-hi-mr-ur";

    struct Desk {
        models: Models<Pretend>,
        steps: Sender<Step>,
        did: Arc<Mutex<Vec<String>>>,
    }

    impl Desk {
        /// Nothing came with the app, as in a build that nobody packed.
        fn with(here: &[&'static str]) -> Desk {
            Desk::made(here, |_| ())
        }

        /// As people get it.
        fn packed(here: &[&'static str]) -> Desk {
            Desk::made(here, |shelf| shelf.came_with_the_app = vec![PACKED])
        }

        fn made(here: &[&'static str], change: impl FnOnce(&mut Pretend)) -> Desk {
            let (steps, receiver) = channel();
            let did = Arc::default();
            let mut shelf = Pretend {
                here: Mutex::new(here.iter().copied().collect()),
                came_with_the_app: vec![],
                no_large_ones: false,
                left_over: None,
                steps: Mutex::new(receiver),
                did: Arc::clone(&did),
                locked: Mutex::default(),
            };
            change(&mut shelf);
            let models = Models::new(shelf);
            Desk { models, steps, did }
        }

        fn load(&self, language: &'static Language) {
            let did = self.did.clone();
            self.models
                .load(language, move || did.lock().unwrap().push("then".into()));
        }

        fn load_larger(&self, language: &'static Language) {
            let did = self.did.clone();
            self.models
                .load_larger(language, move || did.lock().unwrap().push("then".into()));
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

    /// Whoever loaded a larger one still waits with the small one.
    #[test]
    fn a_small_model_waits_for_the_name() {
        let waits = |desk: Desk| desk.models.waits_for_the_name().map(|model| model.kind);
        let small = Model::best_for(english()).id;
        let large = Model::larger_for(english()).unwrap().id;
        assert_eq!(waits(Desk::packed(&[small])), Some(Kind::Small));
        assert_eq!(waits(Desk::with(&[small, large])), Some(Kind::Small));
        assert_eq!(waits(Desk::with(&[large])), None);
    }

    fn hindi() -> &'static Language {
        Language::read("hi-IN").unwrap()
    }

    fn missing(id: &str) -> SpeechModel {
        let size = Model::from_id(id).unwrap().size();
        SpeechModel::Missing { size, here: 0 }
    }

    const ONLY_BUILT_IN: SpeechModel = SpeechModel::BuiltIn { more: false };

    #[test]
    fn whoever_has_chosen_nothing_is_understood_at_once() {
        let desk = Desk::packed(&[]);
        for code in ["en-US", "en-IN", "es-ES"] {
            let language = Language::read(code).unwrap();
            assert_eq!(desk.models.state(language), ONLY_BUILT_IN);
            assert!(desk.models.understands(Some(language)));
        }
        assert!(!desk.models.has_loaded());
        // Another language has to be loaded first.
        assert_eq!(desk.models.state(hindi()), missing(HINDI));
        assert!(!desk.models.understands(Some(hindi())));
        assert!(!desk.models.understands(None));
    }

    /// They pressed a button for it, so they want to speak. The bar tells them what is still missing.
    #[test]
    fn whoever_loaded_something_wants_to_speak_in_every_language() {
        let desk = Desk::packed(&["english-1"]);
        assert!(desk.models.has_loaded());
        assert!(desk.models.understands(Some(hindi())) && desk.models.understands(None));
    }

    #[test]
    fn whoever_has_a_large_model_keeps_it_and_can_go_back() {
        let desk = Desk::packed(&["english-1"]);
        assert_eq!(desk.models.state(english()), SpeechModel::Ready);
        assert_eq!(desk.models.larger(english()), None, "it is in use");
        desk.delete();
        desk.waits_for(english(), &ONLY_BUILT_IN);
        assert_eq!(desk.models.larger(english()), Some(missing("english-1")));
        // This one knows English, too, so nobody needs another half a gigabyte.
        let desk = Desk::packed(&["languages-1"]);
        assert_eq!(desk.models.state(english()), SpeechModel::Ready);
        assert_eq!(desk.models.larger(english()), None);
    }

    #[test]
    fn a_larger_model_is_loaded_while_the_small_one_works() {
        let desk = Desk::packed(&[]);
        assert_eq!(desk.models.larger(hindi()), Some(missing("languages-1")));
        assert_eq!(desk.models.larger(Language::read("ta-IN").unwrap()), None);
        desk.load_larger(english());
        let half = Progress::Loading { done: 5, of: 10 };
        desk.steps.send(Step::Tell(half)).unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while desk.models.larger(english()) != Some(SpeechModel::Loading(50)) {
            assert!(Instant::now() < end, "{:?}", desk.models.larger(english()));
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(desk.models.state(english()), ONLY_BUILT_IN);
        assert_eq!(desk.models.larger(hindi()), Some(missing("languages-1")));
        desk.steps.send(Step::End(Err(Trouble::Offline))).unwrap();
        while !matches!(desk.models.larger(english()), Some(SpeechModel::Failed(_))) {
            assert!(Instant::now() < end, "{:?}", desk.models.larger(english()));
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            desk.models.state(english()),
            ONLY_BUILT_IN,
            "that one still works"
        );
        desk.load_larger(english());
        desk.steps.send(Step::End(Ok(()))).unwrap();
        desk.waits_for(english(), &SpeechModel::Ready);
        assert_eq!(desk.models.larger(english()), None);
        thread::sleep(Duration::from_millis(20));
        assert_eq!(desk.did(), ["load english-1", "load english-1", "then"]);
    }

    #[test]
    fn one_file_for_several_languages_is_loaded_once() {
        let desk = Desk::packed(&[HINDI]);
        for code in ["hi-IN", "mr-IN", "ur-IN"] {
            assert_eq!(
                desk.models.state(Language::read(code).unwrap()),
                SpeechModel::Ready
            );
        }
    }

    /// Without this, somebody could only get their disk space back in the language that they no longer speak.
    #[test]
    fn what_is_here_for_another_language_can_be_deleted_in_english() {
        let more = SpeechModel::BuiltIn { more: true };
        let desk = Desk::packed(&[HINDI]);
        assert_eq!(desk.models.state(english()), more);
        desk.delete();
        desk.waits_for(english(), &ONLY_BUILT_IN);
        let desk = Desk::made(&[], |shelf| {
            shelf.came_with_the_app = vec![PACKED];
            shelf.left_over = Some("english-1");
        });
        assert_eq!(desk.models.state(english()), more);
        assert!(!desk.models.has_loaded(), "it is not complete");
    }

    #[test]
    fn a_download_that_ended_early_says_how_much_is_here() {
        let desk = Desk::made(&[], |shelf| shelf.left_over = Some(HINDI));
        let size = Model::from_id(HINDI).unwrap().size();
        assert_eq!(
            desk.models.state(hindi()),
            SpeechModel::Missing { size, here: 7 }
        );
    }

    /// Only the few languages without a small model need the other engine.
    #[test]
    fn a_build_without_the_large_models_knows_what_the_small_ones_know() {
        let polish = Language::read("pl-PL").unwrap();
        assert!(Desk::packed(&[]).models.can_know(polish));
        let desk = Desk::made(&["english-1"], |shelf| {
            shelf.came_with_the_app = vec![PACKED];
            shelf.no_large_ones = true;
        });
        assert_eq!(desk.models.state(polish), SpeechModel::Never);
        assert!(!desk.models.can_know(polish) && desk.models.can_know(hindi()));
        // The large one is of no use here, but it takes room.
        assert_eq!(
            desk.models.state(english()),
            SpeechModel::BuiltIn { more: true }
        );
        assert_eq!(desk.models.larger(english()), None);
        assert_eq!(desk.models.state(hindi()), missing(HINDI));
    }

    #[test]
    fn a_model_is_loaded_and_everyone_hears_how_far_it_is() {
        let desk = Desk::with(&[]);
        assert!(!desk.models.understands(Some(english())));
        assert_eq!(desk.models.state(english()), missing(PACKED));
        desk.load(english());
        assert_eq!(desk.models.state(english()), SpeechModel::Loading(0));
        let half = Progress::Loading { done: 5, of: 10 };
        desk.steps.send(Step::Tell(half)).unwrap();
        desk.waits_for(english(), &SpeechModel::Loading(50));
        assert_eq!(
            desk.models.state(hindi()),
            missing(HINDI),
            "this one is another file"
        );
        let unpacking = Progress::Unpacking { done: 0, of: 10 };
        desk.steps.send(Step::Tell(unpacking)).unwrap();
        desk.waits_for(english(), &SpeechModel::Unpacking);
        desk.steps.send(Step::End(Ok(()))).unwrap();
        desk.waits_for(english(), &SpeechModel::Ready);
        assert!(desk.models.understands(Some(english())) && desk.models.has_loaded());
        // The one who listens hears of it when it is there, and not before.
        thread::sleep(Duration::from_millis(20));
        assert_eq!(desk.did(), ["load small-en-es-it-pt", "then"]);
    }

    #[test]
    fn who_stops_and_goes_on_at_once_is_not_told_that_it_is_busy() {
        let desk = Desk::with(&[]);
        desk.load(english());
        desk.steps.send(Step::UntilCancelled).unwrap();
        thread::sleep(Duration::from_millis(20));
        desk.models.stop();
        assert_eq!(desk.models.state(english()), missing(PACKED));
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
        assert_eq!(desk.did(), ["load small-en-es-it-pt", "then"]);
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
        // Where the large ones are. That place only leads to the other one, where the small ones are, too.
        assert!(why.contains("github.com"), "{why}");
        assert!(why.contains("githubusercontent.com"), "{why}");
        for model in models() {
            let host = model.address().split('/').nth(2).expect("a host");
            let known = ["github.com", "raw.githubusercontent.com"];
            assert!(known.contains(&host), "{host}");
        }
    }

    #[test]
    fn a_model_that_knows_the_language_too_is_good_enough() {
        let desk = Desk::with(&["languages-1"]);
        assert_eq!(desk.models.state(hindi()), SpeechModel::Ready);
        assert_eq!(desk.models.state(english()), SpeechModel::Ready);
        let desk = Desk::with(&["english-1"]);
        assert_eq!(desk.models.state(hindi()), missing(HINDI));
    }

    #[test]
    fn deleting_takes_everything_after_the_one_who_listens_let_go() {
        let desk = Desk::with(&["english-1", "languages-1"]);
        desk.delete();
        desk.waits_for(english(), &missing(PACKED));
        assert_eq!(desk.did(), ["let go", "delete"]);
        assert!(!desk.models.has_loaded());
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
        desk.waits_for(english(), &missing(PACKED));
    }
}
