//! Lets the benchmark work openctrl from outside: it hears in events how a task goes, and its answer to a question counts like one
//! from the person. Only a build with the feature "benchmark" has this, and only after `--benchmark`. No package is built with it,
//! or any program could say yes for a person. The safety rules are the same as in every other build.

mod costs;
mod event;
mod hearing;
// The tests are compiled with it, although they never start it. Otherwise no usual check would notice a mistake in it.
#[cfg_attr(
    not(feature = "benchmark"),
    expect(dead_code, reason = "only a build for the benchmark starts it")
)]
mod run;
mod stopwatch;
#[cfg(test)]
mod tests;
mod way;
#[cfg(all(test, target_os = "macos"))]
mod whole;

use crate::ending::Problem;
use crate::engine::{LocalEngine, System, Then};
use crate::home;
use crate::job::{Service, Tools};
use crate::learned::Learned;
use crate::slides::Slides;
use costs::Counted;
pub use event::Event;
use event::{Tell, outcome};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use futures::executor::block_on;
use openctrl_core::ai::{DecisionModel, Thought};
use openctrl_core::decisions::{Deciding, DecidingWith, DecisionsFrom};
use openctrl_core::hands::{FOR_THEIR_HANDS, PersonDid};
use openctrl_core::hearing::Hears;
use openctrl_core::insert::Loan;
use openctrl_core::learned::Task;
use openctrl_core::preset::Presets;
use openctrl_core::projects::Workshop;
use openctrl_core::safety::{Approved, Rules, Told};
use openctrl_core::screen::{
    ControlId, Desktop, InFront, Left, Look, Picture, Running, Settled, Signal, Target, Trouble,
    WindowId, Word,
};
use openctrl_core::settings::{AiChoice, Settings};
use openctrl_core::taking::{NotTaken, Take, Taken};
use openctrl_core::task::{Budget, Decided, Hands, Outcome, Report};
use openctrl_core::{
    AboutDeciding, AboutMode, Action, Address, App, Choice, Fix, Mode, Part, Scene, Way, Weight,
    Wish, action,
};
use openctrl_ui::{AboutVideo, AskedOfEditor, Engine, Films, Finished, Pictures, Show, Suggestion};
#[cfg(feature = "benchmark")]
pub use run::run;
use serde_json::Value;
use std::any::Any;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use stopwatch::{Mark, Stopwatch};
use way::{Timed, Wanted, with_wanted_way};

/// The engine as always, with the benchmark in the place of the person. `tell` gets the events, and `input` is what the program
/// says. The settings are in the folder. The AI decides alone if nobody wanted another way, whatever the person chose: whoever
/// compares two results wants them to have been made in the same way.
pub fn engine<S: System, T: Tools>(
    system: S,
    tools: T,
    folder: &Path,
    wanted: Option<Wanted>,
    tell: impl Fn(&Event) + Send + Sync + 'static,
    input: impl BufRead + Send + 'static,
) -> Watched<LocalEngine<Opens<S>>> {
    let observer = Arc::new(Observer {
        tell: Arc::new(tell),
        now: Mutex::default(),
        watch: Arc::default(),
    });
    let tools = Measured {
        tools,
        folder: folder.into(),
        learned: own_tasks(folder),
        decides: wanted.unwrap_or_default().way,
        observer: observer.clone(),
    };
    let system = Opens {
        system,
        observer: observer.clone(),
    };
    let engine = Watched {
        engine: Arc::new(LocalEngine::new(system, tools)),
        observer,
    };
    engine.listen(input);
    engine
}

/// Not those of the person, so that forgetting them costs nobody anything.
fn own_tasks(folder: &Path) -> Learned {
    Learned::new(&folder.join("benchmark"))
}

/// Another AI than the one in the settings, as "Claude Code/sonnet". So several can be compared, and the settings of the person
/// stay as they are.
pub fn wanted_ai() -> Option<String> {
    std::env::var("OPENCTRL_BENCH_AI").ok()
}

/// For this run, and nothing of it is saved. `run` has looked at the words before anything began.
pub fn as_wanted(settings: Settings) -> Settings {
    let way = way::wanted().ok().flatten();
    with_wanted_way(with_wanted_ai(settings, wanted_ai()), way)
}

pub fn with_wanted_ai(mut settings: Settings, wanted: Option<String>) -> Settings {
    let wanted = wanted.as_deref().and_then(|wanted| wanted.split_once('/'));
    if let Some((provider, model)) = wanted {
        settings.ai = Some(AiChoice {
            provider: provider.into(),
            address: None,
            model: model.into(),
        });
    }
    settings
}

pub fn forget_tasks(folder: &Path) -> io::Result<()> {
    own_tasks(folder).forget(None)
}

/// Follows one task after the other, and knows which question is open.
struct Observer {
    tell: Tell,
    now: Mutex<Now>,
    watch: Arc<Stopwatch>,
}

#[derive(Default)]
struct Now {
    /// Since the start, so that no number comes twice.
    questions: u64,
    asked: Option<Asked>,
    /// Only a task says how it ended.
    ended: Option<End>,
    stopped: bool,
}

struct Asked {
    number: u64,
    /// Nothing if it is no question of the safety rules. Then only the person knows the answer.
    yes: Option<usize>,
    no: Action,
}

struct End {
    outcome: &'static str,
    from_memory: bool,
    at: Instant,
}

impl Observer {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begins(&self, spoken: bool) {
        self.watch.order(spoken, Instant::now());
        let mut now = self.now();
        *now = Now {
            questions: now.questions,
            ..Now::default()
        };
    }

    /// Directly before anything is done on the screen.
    fn acts(&self) {
        self.watch.mark(Mark::Acts, Instant::now());
        (self.tell)(&Event::Acted);
    }

    /// Whatever is shown next, the question before it is over.
    fn sees(&self, scene: &Scene) {
        let mut now = self.now();
        now.asked = None;
        let event = match scene {
            Scene::Working(progress) if FOR_THEIR_HANDS.contains(&progress.now()) => Event::Paused,
            Scene::Working(_) | Scene::Sketch(_) => return,
            Scene::Paused(_) => Event::Paused,
            Scene::Question { choices, .. } => {
                now.questions += 1;
                let asked = Asked::new(now.questions, choices);
                let (number, safety) = (asked.number, asked.yes.is_some());
                now.asked = Some(asked);
                Event::Question { number, safety }
            }
            Scene::Answer { .. }
            | Scene::Numbers(_)
            | Scene::Studio(_)
            | Scene::Offer { .. }
            | Scene::Done { .. }
            | Scene::Problem { .. } => {
                let end = now.ended.take();
                let end = end.unwrap_or_else(|| End::without_task(scene, now.stopped));
                Event::Finished {
                    outcome: end.outcome,
                    from_memory: end.from_memory,
                    ago: end.at.elapsed(),
                    first: self.watch.first_step(),
                }
            }
        };
        drop(now);
        (self.tell)(&event);
    }

    /// Presses the button for the program, if this is the question that is open now.
    fn hears(&self, number: u64, yes: bool, press: impl FnOnce(Action)) {
        let mut now = self.now();
        let Some(asked) = now.asked.take_if(|asked| asked.number == number) else {
            return;
        };
        let yes = asked.yes.filter(|_| yes);
        (self.tell)(&Event::Answered {
            number,
            yes: yes.is_some(),
        });
        // Nobody else can ask or answer in between, because `now` is still held.
        press(yes.map_or(asked.no, Action::Choose));
    }

    /// The person was faster than the program.
    fn person_pressed(&self, action: Action) {
        let mut now = self.now();
        now.asked = None;
        now.stopped |= action == Action::Stop;
    }
}

impl Asked {
    fn new(number: u64, choices: &[Choice]) -> Asked {
        let place = |weights: &[Weight]| choices.iter().position(|c| weights.contains(&c.weight));
        Asked {
            number,
            // What the AI wants to know has no such button, and neither has "Which one?".
            yes: place(&[Weight::Main, Weight::Danger]),
            no: place(&[Weight::No]).map_or(Action::Stop, Action::Choose),
        }
    }
}

impl End {
    /// Something was opened, or nothing could begin.
    fn without_task(scene: &Scene, stopped: bool) -> End {
        const AI: Way = Way::Settings(Part::Ai);
        let outcome = match scene {
            _ if stopped => "stopped",
            Scene::Answer { .. } => "said",
            Scene::Done { progress, .. } if progress.finished() == 0 => "refused",
            Scene::Problem {
                fix: Some(Fix { way: AI, .. }),
                ..
            } => "ai_failed",
            Scene::Problem { .. } => "stuck",
            _ => "done",
        };
        End {
            outcome,
            from_memory: false,
            at: Instant::now(),
        }
    }
}

/// Watches what the engine shows, and presses a button when the program says so.
pub struct Watched<E> {
    engine: Arc<E>,
    observer: Arc<Observer>,
}

impl<E: Engine + Send + Sync + 'static> Watched<E> {
    /// For whatever else belongs to an order, such as its words.
    fn stopwatch(&self) -> Arc<Stopwatch> {
        self.observer.watch.clone()
    }

    /// Hears the program on a thread of its own, until it says nothing more.
    fn listen(&self, input: impl BufRead + Send + 'static) {
        let (engine, observer) = (self.engine.clone(), self.observer.clone());
        thread::spawn(move || {
            for line in input.lines().map_while(Result::ok) {
                if let Some((number, yes)) = answer(&line) {
                    observer.hears(number, yes, |action| engine.press(action));
                }
            }
        });
    }
}

/// Such as `{"answer":3,"yes":true}`. Anything else is no answer.
fn answer(line: &str) -> Option<(u64, bool)> {
    let line: Value = serde_json::from_str(line).ok()?;
    Some((line.get("answer")?.as_u64()?, line.get("yes")?.as_bool()?))
}

impl<E: Engine + Send + Sync + 'static> Engine for Watched<E> {
    fn is_working(&self) -> bool {
        self.engine.is_working()
    }

    fn suggest(&self, text: &str) -> Vec<Suggestion> {
        self.engine.suggest(text)
    }

    fn submit(&self, wish: &Wish, show: Show) {
        self.observer.begins(wish.spoken);
        let (inside, mut scenes) = Show::new();
        self.engine.submit(wish, inside);
        // The bar shows at once what is there already, so that must not wait for the thread.
        let mut early = Vec::new();
        while let Ok(scene) = scenes.try_recv() {
            show.scene(scene.clone());
            early.push(scene);
        }
        let observer = self.observer.clone();
        thread::spawn(move || {
            early.iter().for_each(|scene| observer.sees(scene));
            while let Some(scene) = block_on(scenes.next()) {
                // If nobody looks any more, this ends here, and with it the task.
                if !show.scene(scene.clone()) {
                    return;
                }
                observer.sees(&scene);
            }
        });
    }

    fn press(&self, action: Action) {
        self.observer.person_pressed(action);
        self.engine.press(action);
    }

    fn choose_aloud(&self, choice: usize) {
        self.observer.person_pressed(Action::Choose(choice));
        self.engine.choose_aloud(choice);
    }

    fn wait(&self) -> bool {
        self.engine.wait()
    }

    fn answers_between(&self, wish: &Wish) -> bool {
        self.engine.answers_between(wish)
    }

    fn add(&self, wish: &Wish) -> bool {
        self.engine.add(wish)
    }

    fn answer(&self, wish: &Wish) {
        self.observer.now().asked = None;
        self.engine.answer(wish);
    }

    fn is_used(&self, used: bool) {
        self.engine.is_used(used);
    }

    fn hears(&self, words: &str, rests: bool) {
        self.engine.hears(words, rests);
    }

    fn has_agent(&self) -> bool {
        self.engine.has_agent()
    }

    fn is_unfinished(&self) -> bool {
        self.engine.is_unfinished()
    }

    fn asked_back(&self) -> bool {
        self.engine.asked_back()
    }

    fn app_asks(&self) -> bool {
        self.engine.app_asks()
    }

    fn has_typed(&self) -> bool {
        self.engine.has_typed()
    }

    fn numbers_left(&self) {
        self.engine.numbers_left();
    }

    fn visits(&self) -> Option<UnboundedReceiver<UnboundedReceiver<Scene>>> {
        self.engine.visits()
    }

    // The next five are no tasks of the benchmark.

    fn take(&self, take: &Take, more: &str, show: Show) {
        self.engine.take(take, more, show);
    }

    fn insert(&self, picture: &Finished, show: Show) {
        self.engine.insert(picture, show);
    }

    fn send(&self, wish: &Wish, picture: &Finished, show: Show) {
        self.engine.send(wish, picture, show);
    }

    fn orders(&self, asked: &AskedOfEditor, show: Show) {
        self.engine.orders(asked, show);
    }

    fn video(&self, about: AboutVideo, show: Show) {
        self.engine.video(about, show);
    }

    fn beside(&self, wish: &Wish, show: Show) -> bool {
        self.engine.beside(wish, show)
    }
}

/// The system as always, with a word before something opens.
pub struct Opens<S> {
    system: S,
    observer: Arc<Observer>,
}

impl<S: System> System for Opens<S> {
    fn installed(&self) -> Vec<App> {
        self.system.installed()
    }

    fn browser(&self, apps: &[App]) -> Option<App> {
        self.system.browser(apps)
    }

    fn open_app(&self, app: &App, then: Then) {
        self.observer.acts();
        self.system.open_app(app, then);
    }

    fn open_address(&self, address: &Address, then: Then) {
        self.observer.acts();
        self.system.open_address(address, then);
    }

    fn not_understood(&self) {
        self.system.not_understood();
    }

    fn plays(&self) -> bool {
        self.system.plays()
    }

    fn used_ais(&self) -> Vec<String> {
        self.system.used_ais()
    }

    fn language(&self) -> Option<String> {
        self.system.language()
    }
}

/// What a task needs, as always, except that it is told what happens and that the saved tasks are others.
struct Measured<T> {
    tools: T,
    /// With the person's settings.
    folder: PathBuf,
    learned: Learned,
    decides: Deciding,
    observer: Arc<Observer>,
}

impl<T: Tools> Measured<T> {
    /// Nothing if they cannot be read. Then nothing may be done from memory either, because nobody knows what is hidden.
    fn settings(&self) -> Option<Settings> {
        Some(as_wanted(home::look(&self.folder)?))
    }

    fn learns(&self) -> bool {
        self.settings().is_some_and(|settings| settings.learn)
    }
}

impl<T: Tools> Tools for Measured<T> {
    fn workshop(&self) -> Option<Box<dyn Workshop>> {
        self.tools.workshop()
    }

    fn slides(&self) -> Option<Arc<Slides>> {
        self.tools.slides()
    }

    fn hears(&self) -> Option<Box<dyn Hears>> {
        self.tools.hears()
    }

    fn last_press(&self) -> openctrl_desktop::Press {
        self.tools.last_press()
    }

    fn watch(&self, signal: &Signal) -> Result<Box<dyn Any + Send>, Problem> {
        self.tools.watch(signal)
    }

    fn ai(&self) -> Result<Option<Service>, Problem> {
        let ai = self.tools.ai()?;
        let model = self.settings().and_then(|settings| settings.ai);
        let model = model.map(|choice| choice.model).unwrap_or_default();
        let (tell, watch) = (self.observer.tell.clone(), self.observer.watch.clone());
        let counted = |ai| Arc::new(Counted::new(ai, model, tell, watch));
        Ok(ai.map(|ai| counted(ai) as Service))
    }

    fn warm_up(&self) {
        self.tools.warm_up();
    }

    fn desktop(&self) -> Result<Box<dyn Desktop>, Problem> {
        let desktop = self.tools.desktop()?;
        let observer = self.observer.clone();
        Ok(Box::new(Acting { desktop, observer }))
    }

    fn rules(&self) -> Result<Rules, Problem> {
        self.tools.rules()
    }

    fn asks(&self) -> bool {
        self.tools.asks()
    }

    /// The program would let them in.
    fn agents(&self) -> bool {
        false
    }

    fn agents_may_use(&self) -> Vec<String> {
        vec![]
    }

    fn app_of(&self, process: u32) -> Option<Running> {
        self.tools.app_of(process)
    }

    fn call(&self) -> Option<Vec<String>> {
        self.tools.call()
    }

    fn budget(&self) -> Budget {
        self.tools.budget()
    }

    fn about_itself(&self) -> String {
        self.tools.about_itself()
    }

    /// Whoever compares two results wants them to have been made in the same way.
    fn thinks(&self) -> Option<Thought> {
        None
    }

    fn decides(&self) -> Deciding {
        self.decides
    }

    fn decisions(&self) -> Option<Arc<dyn DecisionModel>> {
        // The person may have chosen another way than the one that is measured.
        if self.decides.group() == DecidingWith::AiOnly {
            return None;
        }
        let (model, watch) = (self.tools.decisions()?, self.observer.watch.clone());
        Some(Arc::new(Timed { model, watch }))
    }

    fn decided(&self, from: Option<DecisionsFrom>, decided: &Decided) {
        (self.observer.tell)(&Event::Decided {
            way: self.decides,
            from,
            decided: decided.clone(),
        });
    }

    fn news_of_decisions(&self, has_room: bool) -> Option<String> {
        self.tools.news_of_decisions(has_room)
    }

    fn may_mean(&self, _: AboutDeciding) -> bool {
        false
    }

    fn decide(&self, _: AboutDeciding, _: &Signal) -> Result<Outcome, Problem> {
        Ok(Outcome::Done(String::new()))
    }

    fn think(&self, _: Option<Thought>) -> Result<String, Problem> {
        Ok(String::new())
    }

    fn which_ai(&self) -> String {
        self.tools.which_ai()
    }

    fn mode(&self, about: AboutMode) -> Result<Mode, Problem> {
        self.tools.mode(about)
    }

    fn think_with(&self, name: &str) -> Result<String, Problem> {
        self.tools.think_with(name)
    }

    fn spent(&self, dollars: f64) {
        self.tools.spent(dollars);
    }

    fn films(&self) -> Arc<dyn Films> {
        self.tools.films()
    }

    fn pictures(&self) -> Arc<dyn Pictures> {
        self.tools.pictures()
    }

    fn take(
        &self,
        take: &Take,
        told: &Told,
        rules: &Rules,
        hands: &mut Hands,
    ) -> Result<Taken, NotTaken> {
        self.tools.take(take, told, rules, hands)
    }

    fn presets(&self) -> Presets {
        self.tools.presets()
    }

    fn keep_presets(&self, presets: Presets) -> Result<(), Problem> {
        self.tools.keep_presets(presets)
    }

    fn lend(&self, png: &[u8]) -> Result<Box<dyn Loan>, String> {
        self.tools.lend(png)
    }

    fn lend_file(&self, file: &Path) -> Result<Box<dyn Loan>, String> {
        self.tools.lend_file(file)
    }

    fn learned(&self, words: &str) -> Option<Task> {
        self.learns().then(|| self.learned.find(words))?
    }

    fn learn(&self, report: &Report) {
        if self.learns() {
            self.learned.learn(report);
        }
    }

    fn forget(&self, words: &str) {
        // If the disk is full, it stays, and they can still delete it in the settings.
        let _ = self.learned.forget(Some(words));
    }

    fn ended(&self, how: &Outcome, from_memory: bool) {
        self.observer.now().ended = Some(End {
            outcome: outcome(how),
            from_memory,
            at: Instant::now(),
        });
    }
}

/// The desktop as always, with a word before it does something.
struct Acting {
    desktop: Box<dyn Desktop>,
    observer: Arc<Observer>,
}

impl Acting {
    /// How long the words took that openctrl is to wait for. A stop ends the wait as well, and then it was not in vain.
    fn waited(&self, begin: Instant, result: &Result<Option<String>, Trouble>) {
        let is_over = matches!(
            result,
            Err(Trouble::Stopped | Trouble::Paused | Trouble::Locked)
        );
        (self.observer.tell)(&Event::Waited {
            time: begin.elapsed(),
            in_vain: result.is_err() && !is_over,
        });
    }
}

impl Desktop for Acting {
    fn out_of_sight(&mut self, look: &Look, controls: &[ControlId]) -> Vec<ControlId> {
        self.desktop.out_of_sight(look, controls)
    }

    fn in_front(&mut self) -> Option<InFront> {
        self.desktop.in_front()
    }

    fn person_did(&mut self) -> PersonDid {
        self.desktop.person_did()
    }

    fn person_clicked_here(&mut self) -> Option<Instant> {
        self.desktop.person_clicked_here()
    }

    fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.observer.watch.mark(Mark::Looks, Instant::now());
        self.desktop.look(picture)
    }

    fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.observer.watch.mark(Mark::Looks, Instant::now());
        self.desktop.look_at_front(picture)
    }

    fn find(&mut self, action: &action::Action, look: &Look) -> Result<Target, Trouble> {
        self.desktop.find(action, look)
    }

    fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        use action::Action::{ReadText, WaitFor};
        let waits = matches!(approved.action(), WaitFor(..));
        if !waits && !matches!(approved.action(), ReadText(_)) {
            self.observer.acts();
        }
        let begin = Instant::now();
        let result = self.desktop.act(approved, signal);
        if waits {
            self.waited(begin, &result);
        }
        result
    }

    fn words(&mut self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        self.desktop.words(picture)
    }

    fn copies(&mut self) -> Option<u64> {
        self.desktop.copies()
    }

    fn texts_in(&mut self, window: WindowId) -> Result<Vec<String>, Trouble> {
        self.desktop.texts_in(window)
    }

    fn person_left(&mut self) {
        self.desktop.person_left();
    }

    fn leaves(&mut self) -> Option<Left> {
        self.desktop.leaves()
    }

    fn goes_on_with(&mut self, left: Left) {
        self.desktop.goes_on_with(left);
    }

    fn settle(&mut self, limit: Duration) -> Settled {
        self.desktop.settle(limit)
    }
}
