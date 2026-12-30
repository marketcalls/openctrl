//! Carries out what the person asks for: by itself if it can, otherwise as a task with the AI.

mod agents;
mod early;

use crate::ending::{answer, hint, problem, with_what_waits};
use crate::face::{Buttons, PATIENCE, face};
use crate::job::{Ended, Job, Tools};
use crate::services::{LastAgent, about_ai};
use agents::Agents;
use early::Early;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use openctrl_core::action::Dial;
use openctrl_core::answer::ByVoice;
use openctrl_core::local::{self, Local};
use openctrl_core::safety::messenger_site;
use openctrl_core::screen::{InFront, Signal, Trouble};
use openctrl_core::short::{Short, goes_on_playing};
use openctrl_core::task::{Earlier, End};
use openctrl_core::touch::{self, Numbered, Touch, Typed, says_no_thanks};
use openctrl_core::{
    Action, Address, App, Choice, Meaning, Progress, Refused, Scene, State, Step, Weight, Wish,
    asks_for_the_browser, meant, suggest, understand,
};
use openctrl_ui::{Engine, Show, Suggestion};
use std::borrow::Cow;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant, SystemTime};

/// Why something did not open, in words for the person.
pub type Outcome = Result<(), String>;
pub type Then = Box<dyn FnOnce(Outcome) + Send>;

/// What the engine needs from the system. Tests bring their own.
pub trait System: Send + Sync + 'static {
    /// Takes a moment, so it never runs on the main thread.
    fn installed(&self) -> Vec<App>;
    /// The one among these that the person has chosen for web pages.
    fn browser(&self, apps: &[App]) -> Option<App>;
    fn open_app(&self, app: &App, then: Then);
    fn open_address(&self, address: &Address, then: Then);
    /// The person said something that is no command here. Perhaps they speak another language now, and nobody has noticed.
    fn not_understood(&self);
    /// Its id, if openctrl stays out of this app until the person allows it. Takes a moment.
    fn private(&self, app: &App) -> Option<String>;
    /// Whether the computer plays sound right now. Takes a moment.
    fn plays(&self) -> bool;
    /// The names of the AIs that the person has used.
    fn used_ais(&self) -> Vec<String>;
}

pub struct LocalEngine<S> {
    system: Arc<S>,
    apps: Arc<Apps>,
    /// The last command, until it is finished.
    task: Arc<Mutex<Task>>,
    worker: Worker,
    /// When the line to the AI was opened in advance. By the clock, because no other time goes on while the computer sleeps.
    warmed: Mutex<Option<SystemTime>>,
    /// Where the bar learns about work for others, and the end that it takes.
    visits: (
        Visits,
        Mutex<Option<UnboundedReceiver<UnboundedReceiver<Scene>>>>,
    ),
}

type Visits = UnboundedSender<UnboundedReceiver<Scene>>;

/// The apps on this computer. Looking for them takes a moment, so it happens in the background.
#[derive(Default)]
struct Apps {
    found: Mutex<Option<Found>>,
    arrived: Condvar,
}

#[derive(Clone)]
struct Found {
    known: Arc<Known>,
    since: Instant,
}

#[derive(Default)]
struct Known {
    apps: Vec<App>,
    /// The one of them that the person has chosen for web pages.
    browser: Option<App>,
}

/// A line that nobody uses is closed soon after this.
const STAYS_OPEN: Duration = Duration::from_secs(100);

/// After this time an app may have been added or removed.
const FOUND_IS_OLD: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Task {
    /// Counts the commands, so that a late answer does not reach a newer one.
    number: u64,
    show: Option<Show>,
    now: Now,
    /// What the person asked for, until it is over.
    wish: Option<Wish>,
    /// What they asked for in the meantime, one after the other.
    next: VecDeque<Next>,
    /// They only said that the last command was wrong. What they say next is what they want instead.
    instead: Option<(SystemTime, Wish)>,
    /// What they asked for before that.
    before: Vec<Before>,
    /// A task that ended early, with its number. Then a short command came in between, and it can still go on after that.
    left: Option<(u64, Box<Job>)>,
    /// The person types or speaks into the bar, and may be about to ask for something.
    is_used: bool,
    /// Counts how often they began to.
    began: u64,
    /// What the sentence that they are saying has begun already.
    early: Early,
    /// The last thing that they said came with its meaning in English, which the AI gets too. Nobody knows it before the end.
    brings_english: bool,
    /// When the last command was over.
    over_since: Option<Instant>,
    /// What was in front when they began to speak, until their next command. Nothing if openctrl was still at work then.
    said_to: Option<InFront>,
    /// What was typed for the person a moment ago. They may go on with it.
    typed: Option<Typed>,
    /// The coding agent that called last.
    agent: Option<LastCall>,
    /// The last one that changed something.
    agent_did: Option<LastCall>,
    /// When the person stopped the agents between two calls. Each one that worked before has to be allowed again.
    agents_stopped: Option<Instant>,
}

/// A coding agent thinks between its calls, and only it knows whether it will go on.
#[derive(Clone)]
struct LastCall {
    name: String,
    /// By the clock, because no other time goes on while the computer sleeps.
    since: SystemTime,
}

impl LastCall {
    fn is_within(&self, time: Duration) -> bool {
        self.since.elapsed().is_ok_and(|ago| ago < time)
    }
}

/// A command that is over.
struct Before {
    number: u64,
    /// By the clock, because no other time goes on while the computer sleeps.
    since: SystemTime,
    earlier: Earlier,
    worked: Worked,
    /// The words are a text that was written.
    wrote: bool,
    /// The Return key did something that the undo keys cannot take back.
    entered: bool,
}

impl Before {
    fn did_nothing(&self) -> bool {
        self.worked != Worked::Perhaps && self.earlier.end.did_nothing()
    }
}

/// What came of a command that needs no AI.
#[derive(Clone, Copy, PartialEq)]
enum Worked {
    /// Or it was one for the AI, which does not begin anew.
    Yes,
    /// Nothing was done.
    No,
    /// Some of it was done, or all of it.
    Perhaps,
}

const PERHAPS_DONE: &str =
    "Part of it may have been done already. Say the command itself once more";

impl Before {
    fn is_recent(&self) -> bool {
        self.is_within(STILL_MEANT)
    }

    fn is_within(&self, time: Duration) -> bool {
        self.since.elapsed().is_ok_and(|ago| ago < time)
    }
}

/// What the person wants as soon as the command before it is over.
struct Next {
    wish: Wish,
    begins: Begins,
}

type Begins = Box<dyn FnOnce(&Wish) + Send>;

/// What a new command turned out to be.
enum Begun {
    New,
    /// It says what openctrl should have done instead of the last one, after this "no".
    Instead(Wish),
    /// It is the one before, which goes on.
    GoesOn(Box<Job>),
    /// The words are no command. This is what there is to say to them.
    Says(Cow<'static, str>),
    /// They were meant for an app that asks something. This is how to answer it.
    HowTo(String),
}

/// Like a talk that goes on. After a longer time, nobody means what was said before, and more would only make each command slower
/// and dearer. It is never written to the disk.
const STILL_MEANT: Duration = Duration::from_secs(60 * 60);
const MOST_BEFORE: usize = 12;
/// So long after a call, "stop" is meant for the agent if nothing else runs.
const AGENT_THINKS: Duration = Duration::from_secs(2 * 60);
/// "No, the other one", "don't delete it"
fn takes_back(wish: &Wish) -> bool {
    let words = wish.in_english().replace(['\'', '’'], "").to_lowercase();
    let mut words = words
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty());
    match words.next() {
        Some("no") => {
            const NO_REFUSAL: [&str; 5] = ["problem", "worries", "one", "rush", "hurry"];
            !words.next().is_some_and(|word| NO_REFUSAL.contains(&word))
        }
        Some("dont") => words.next() != Some("worry"),
        Some("wrong") => true,
        Some("do") => words.next() == Some("not"),
        _ => false,
    }
}

/// So long after "no", the next words can say what they want instead.
const SAYS_IT_NEXT: Duration = Duration::from_secs(60);
/// Later, "undo that" is more likely about their own work.
const JUST_DONE: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
enum Now {
    #[default]
    Finished,
    Opening(Opening),
    Asking(Vec<App>),
    /// With the AI.
    Working(Buttons),
    /// It ended early, and the person can let it go on.
    Unfinished(Box<Job>),
    /// These have their numbers on the screen.
    Numbered(Numbered),
}

struct Opening {
    /// The app or the website, as the person knows it.
    name: String,
    since: Instant,
    /// What the AI would do for it, if the person is still speaking.
    early: Option<openctrl_core::action::Action>,
}

/// Then the app may be there and has only not said so.
const LONGEST_OPENING: Duration = Duration::from_secs(10);

impl Opening {
    fn progress(&self, state: State) -> Progress {
        Progress {
            title: format!("Open {}", self.name),
            steps: vec![Step {
                text: format!("Opening {}", self.name),
                state,
            }],
            said: None,
        }
    }
}

impl Apps {
    fn get(&self) -> Option<Found> {
        lock(&self.found).clone()
    }

    /// Only for a thread that may stand still.
    fn wait(&self) -> Arc<Known> {
        let mut found = lock(&self.found);
        loop {
            if let Some(found) = &*found {
                return found.known.clone();
            }
            let waited = self.arrived.wait(found);
            found = waited.unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn set(&self, known: Arc<Known>) {
        *lock(&self.found) = Some(Found {
            known,
            since: Instant::now(),
        });
        self.arrived.notify_all();
    }
}

impl<S: System> LocalEngine<S> {
    pub fn new(system: S, tools: impl Tools) -> Self {
        let (visits, shown) = unbounded();
        let engine = LocalEngine {
            visits: (visits, Mutex::new(Some(shown))),
            system: Arc::new(system),
            apps: Arc::default(),
            task: Arc::default(),
            worker: Worker {
                tools: Arc::new(tools),
                turn: Arc::default(),
                patience: LONGEST_OPENING,
            },
            warmed: Mutex::default(),
        };
        engine.find_apps();
        engine
    }

    /// Whether something runs, for somebody who must not wait, such as while openctrl breaks off.
    pub fn works(&self) -> impl Fn() -> bool + Send + Sync + 'static {
        let task = self.task.clone();
        move || match task.try_lock() {
            Ok(task) => task.is_at_work(),
            Err(TryLockError::Poisoned(task)) => task.into_inner().is_at_work(),
            // Whoever holds it is doing something.
            Err(TryLockError::WouldBlock) => true,
        }
    }

    /// Give it a thread of its own.
    /// `show` is called when the person starts openctrl once more.
    pub fn agents(&self, last: LastAgent, show: impl Fn() + Send + Sync + 'static) -> Agents {
        Agents::new(
            self.task.clone(),
            self.worker.clone(),
            self.visits.0.clone(),
            last,
            Box::new(show),
        )
    }

    /// Opens the line to the AI, because that takes some trips to the service and back. It sends no key and no words.
    fn warm_up(&self) {
        let mut warmed = lock(&self.warmed);
        let is_open = |since: SystemTime| since.elapsed().is_ok_and(|it| it < STAYS_OPEN);
        if warmed.is_some_and(is_open) {
            return;
        }
        *warmed = Some(SystemTime::now());
        let tools = self.worker.tools.clone();
        // The key store can take its time. If there is no thread for it, the first request is a little slower.
        let _ = std::thread::Builder::new().spawn(move || tools.warm_up());
    }

    fn find_apps(&self) {
        let (system, apps) = (self.system.clone(), self.apps.clone());
        std::thread::spawn(move || {
            let installed = system.installed();
            apps.set(Arc::new(Known {
                browser: system.browser(&installed),
                apps: installed,
            }));
        });
    }

    /// The apps found last. If that was long ago, it looks again for the next time.
    fn known_apps(&self) -> Option<Arc<Known>> {
        let found = self.apps.get()?;
        if found.since.elapsed() > FOUND_IS_OLD {
            self.apps.set(found.known.clone()); // so that the next letter does not start a second search
            self.find_apps();
        }
        Some(found.known)
    }

    /// Begins with what the person asks for, now or later.
    fn begins(&self) -> Begins {
        let (system, worker) = (self.system.clone(), self.worker.clone());
        let (task, apps) = (self.task.clone(), self.apps.clone());
        let known = self.known_apps();
        Box::new(move |wish| {
            let mut now = lock(&task);
            match wish.spoken {
                true => now.brings_english = wish.english.is_some(),
                false => now.early = Early::default(),
            }
            let number = now.number + 1;
            let numbered = now.has_the_number(wish);
            if let Some(words) = now.what_was_wrong(wish) {
                let tools = worker.tools.clone();
                // It is on the disk, and that can take a moment.
                let _ = std::thread::Builder::new().spawn(move || tools.forget(&words));
            }
            let no = match now.begin(wish) {
                Begun::New => None,
                Begun::Instead(no) => Some(no),
                Begun::Says(text) => return now.ends_here(only_says(text)),
                Begun::HowTo(text) => {
                    let answer = answer(&text, None);
                    return now.ends_here(hint(answer, &End::Answered(text.into())));
                }
                Begun::GoesOn(job) => {
                    drop(now);
                    return worker.work(&task, number, *job);
                }
            };
            drop(now);
            let wish = wish.clone();
            if let Some(touch) = numbered {
                return worker.work(&task, number, Job::touch(wish, touch));
            }
            let start = move |known: &Known| {
                start(&system, &worker, &task, number, &wish, no, known);
            };
            match known {
                Some(known) => start(&known),
                None => {
                    std::thread::spawn(move || start(&apps.wait()));
                }
            }
        })
    }

    /// As soon as what is still under way is over.
    fn comes_next(&self, task: &mut Task, wish: &Wish) {
        let is_opening = matches!(task.now, Now::Opening(_));
        if is_opening && task.next.is_empty() {
            self.worker.waits_only_so_long(&self.task, task.number);
        }
        if is_opening && self.is_a_half(task, wish) {
            if let Some(last) = task.next.back_mut() {
                last.wish.add(wish);
            }
            return;
        }
        task.next.push_back(Next {
            wish: wish.clone(),
            begins: self.begins(),
        });
    }

    /// "Make a new note", and then "called plan": the AI gets both at once. After a text, it can be the next sentence of that.
    /// Whether the last thing they asked for is a text, so that the next sentence can belong to it.
    fn writes(&self, task: &Task) -> bool {
        let known = self.known_apps().unwrap_or_default();
        let last = task.next.back().map(|next| &next.wish);
        let last = last.or(task.wish.as_ref());
        last.is_some_and(
            |wish| matches!(meant(wish, &known.apps), Meaning::Touch(touch) if touch.writes()),
        )
    }

    fn is_a_half(&self, task: &Task, wish: &Wish) -> bool {
        let known = self.known_apps().unwrap_or_default();
        let meant = |wish: &Wish| meant(wish, &known.apps);
        let mut waiting = task.next.iter().map(|next| meant(&next.wish)).rev();
        waiting.next() == Some(Meaning::Unknown)
            && meant(wish) == Meaning::Unknown
            && !waiting.any(|it| matches!(it, Meaning::Touch(Touch::Type(..))))
    }
}

fn only_says(text: impl Into<String>) -> Scene {
    Scene::Done {
        progress: Progress::default(),
        text: text.into(),
        undo: None,
    }
}

impl<S: System> Engine for LocalEngine<S> {
    fn suggest(&self, text: &str) -> Vec<Suggestion> {
        let known = self.known_apps().unwrap_or_default();
        let apps = &known.apps;
        // What the words mean already. It comes first, or Return would do something else.
        let meant = |label, note: &str| Suggestion {
            label,
            note: note.into(),
            text: text.trim().into(),
            likely: true,
        };
        let meant = match understand(text, apps) {
            Meaning::Visit(address) => {
                return vec![meant(format!("Open {}", address.host()), "Website")];
            }
            Meaning::Do(Local::Close(_) | Local::End(_) | Local::Photograph(Some(_))) => {
                return vec![meant(sentence(text), "App")];
            }
            Meaning::Do(_)
            | Meaning::Touch(
                Touch::Keys(..) | Touch::Type(..) | Touch::ShowNumbers | Touch::ShowGrid,
            ) => Some(meant(sentence(text), COMPUTER)),
            _ => None,
        };
        let found = suggest(text, apps).into_iter();
        let apps = found.map(|(app, likely)| Suggestion {
            label: format!("Open {}", app.name),
            note: "App".into(),
            text: format!("open {}", app.name),
            likely,
        });
        let commands = match meant {
            Some(_) => Vec::new(),
            None => local::suggest(text),
        };
        let commands = commands.into_iter().map(|label| Suggestion {
            label: label.into(),
            note: COMPUTER.into(),
            text: label.into(),
            likely: true,
        });
        let all = meant.into_iter().chain(apps).chain(commands);
        all.take(MOST_SUGGESTIONS).collect()
    }

    fn submit(&self, wish: &Wish, show: Show) {
        let mut task = lock(&self.task);
        task.show = Some(show);
        let failed = wish.says_again().then(|| task.what_failed()).flatten();
        let wish = failed.as_ref().unwrap_or(wish);
        if task.is_about_what_plays(wish) {
            let (system, begins) = (self.system.clone(), self.begins());
            let plain = wish.clone();
            // "Continue" itself would bring back the task.
            let music = Wish {
                words: "play or pause the music".into(),
                english: None,
                ..wish.clone()
            };
            // One key does both, so it is right only while nothing plays. The system can take a moment to say so, and this thread
            // draws the window.
            std::thread::spawn(move || begins(if system.plays() { &plain } else { &music }));
            return;
        }
        let short = wish.short();
        let is_recent = task.before.last().is_some_and(Before::is_recent);
        let goes_on = short == Some(Short::GoOn) || short == Some(Short::Yes) && is_recent;
        if goes_on && matches!(task.now, Now::Unfinished(_)) {
            drop(task);
            return self.press(Action::Fix);
        }
        let is_opening = matches!(task.now, Now::Opening(_));
        let is_no = matches!(short, Some(Short::No | Short::Wait));
        let ends_the_row = is_no && !task.next.is_empty();
        if is_opening && (short == Some(Short::Stop) || ends_the_row) {
            drop(task);
            return self.press(Action::Stop);
        }
        let ends_it = is_no || matches!(short, Some(Short::Stop | Short::Afresh));
        let is_chosen = task.has_the_number(wish).is_some();
        let under_way = task.is_over_soon().filter(|_| is_opening || !ends_it);
        let takes_back = under_way.is_some() && takes_back(wish) && !self.writes(&task);
        if takes_back {
            // The AI has to know what it is about.
            task.instead = task.all_that_waits().map(|all| (SystemTime::now(), all));
            task.next.clear();
        }
        let Some(progress) = under_way.filter(|_| is_opening || !takes_back) else {
            if !is_chosen {
                task.next.clear();
            }
            drop(task);
            return self.begins()(wish);
        };
        let wants_nothing = match short {
            // With the task from before, as soon as this one is over.
            Some(Short::GoOn) => !task.next.is_empty() || task.left.is_none(),
            short => matches!(short, Some(Short::Yes | Short::Wait)),
        };
        if !wants_nothing {
            self.comes_next(&mut task, wish);
        }
        if let Now::Working(buttons) = &task.now
            && let Some(show) = &task.show
        {
            buttons.goes_on_in(show.clone());
        }
        task.show(Scene::Working(progress));
    }

    fn press(&self, action: Action) {
        let mut task = lock(&self.task);
        if action == Action::Stop {
            task.next.clear();
        }
        // Whatever comes next, the same button never counts twice.
        match (std::mem::take(&mut task.now), action) {
            (Now::Asking(apps), Action::Choose(choice)) => {
                let number = task.number;
                match apps.into_iter().nth(choice) {
                    Some(app) => {
                        drop(task);
                        stays_allowed(&self.system, &self.worker, &app);
                        open_app(&self.system, &self.worker, &self.task, number, &app);
                    }
                    None => {
                        task.over(End::nothing());
                        task.ends_here(only_says("Nothing was opened"));
                    }
                }
            }
            (Now::Asking(_), Action::Stop) => {
                task.over(End::nothing());
                task.show(only_says("Nothing was opened"));
            }
            (Now::Opening(opening), Action::Stop) => {
                let name = opening.name;
                task.failed(End::nothing());
                task.show(only_says(format!("Stopped. {name} may still open")));
            }
            (Now::Unfinished(job), Action::Fix) => {
                let number = task.number;
                let before = task.take_back(number);
                task.wish = before.map(|before| before.earlier.wish);
                drop(task);
                self.worker.work(&self.task, number, *job);
            }
            (Now::Working(buttons), action) => {
                buttons.press(action);
                task.now = Now::Working(buttons);
            }
            (now, _) => task.now = now,
        }
    }

    fn is_working(&self) -> bool {
        lock(&self.task).is_at_work()
    }

    fn has_agent(&self) -> bool {
        lock(&self.task).has_agent()
    }

    fn answer(&self, wish: &Wish) {
        // Someone who types can mean the word itself.
        match wish.short().filter(|_| wish.spoken) {
            Some(Short::Stop) if !wish.is_enough() => return self.press(Action::Stop),
            Some(Short::Wait) => return,
            _ => {}
        }
        if let Now::Working(buttons) = &lock(&self.task).now {
            buttons.answer(wish);
        }
    }

    fn is_used(&self, used: bool) {
        if used {
            self.warm_up();
        }
        let mut task = lock(&self.task);
        task.is_used = used;
        if used {
            task.began += 1;
            task.said_to = None;
            if let Some(wait) = task.until_all_came_up() {
                self.worker.notes_the_window(&self.task, task.began, wait);
            }
        }
        if let Some(typed) = task.typed.as_mut().filter(|_| used) {
            typed.begins_to_go_on();
        }
    }

    fn has_typed(&self) -> bool {
        lock(&self.task)
            .typed
            .as_ref()
            .is_some_and(Typed::is_recent)
    }

    fn hears(&self, words: &str, rests: bool) {
        self.hears_so_far(words, rests);
    }

    fn is_unfinished(&self) -> bool {
        matches!(lock(&self.task).now, Now::Unfinished(_))
    }

    fn asked_back(&self) -> bool {
        let task = lock(&self.task);
        let is_recent = task.before.last().is_some_and(Before::is_recent);
        matches!(task.now, Now::Unfinished(_)) && is_recent || task.asked_back()
    }

    fn app_asks(&self) -> bool {
        lock(&self.task).app_asks().is_some()
    }

    fn numbers_left(&self) {
        let mut task = lock(&self.task);
        if let Now::Numbered(_) = task.now {
            task.now = Now::Finished;
            task.next.clear(); // it waited for one of the numbers
        }
    }

    fn wait(&self) -> bool {
        matches!(&lock(&self.task).now, Now::Working(buttons) if buttons.wait())
    }

    fn add(&self, wish: &Wish) -> bool {
        match wish.short() {
            Some(Short::Stop) => {
                self.press(Action::Stop); // if it has just ended by itself, that is what they wanted, too
                return true;
            }
            Some(Short::Afresh) if self.is_working() => {
                self.press(Action::Stop);
                let mut task = lock(&self.task);
                task.wish = None;
                task.forget();
                return true;
            }
            _ => {}
        }
        let mut task = lock(&self.task);
        let taken_back = takes_back(wish).then(|| task.all_that_waits()).flatten();
        let with_that = taken_back.map(|mut all| {
            all.add(wish);
            all
        });
        let wish = with_that.as_ref().unwrap_or(wish);
        let added = matches!(&task.now, Now::Working(buttons) if buttons.add(wish));
        if added && with_that.is_some() {
            task.next.clear();
        }
        if added && let Some(all) = &mut task.wish {
            all.add(wish);
        }
        added
    }

    fn visits(&self) -> Option<UnboundedReceiver<UnboundedReceiver<Scene>>> {
        lock(&self.visits.1).take()
    }
}

/// Lets the AI work, on a thread of its own.
#[derive(Clone)]
struct Worker {
    tools: Arc<dyn Tools>,
    /// Two tasks at once would share one mouse and one keyboard.
    turn: Arc<Mutex<()>>,
    /// How long the next command waits for an app that opens.
    patience: Duration,
}

impl Worker {
    /// Remembers what the person speaks to. Not on this thread, because the app in front can take its time to answer.
    fn notes_the_window(&self, task: &Arc<Mutex<Task>>, began: u64, wait: Duration) {
        let (tools, task) = (self.tools.clone(), task.clone());
        // Without a thread, the command goes to what is in front when it is carried out.
        let _ = std::thread::Builder::new().spawn(move || {
            std::thread::sleep(wait);
            let is_wanted = |task: &Task| task.began == began && !task.is_at_work();
            if !is_wanted(&lock(&task)) {
                return;
            }
            let front = tools.desktop().ok().and_then(|mut it| it.in_front());
            let mut task = lock(&task);
            if is_wanted(&task) {
                task.said_to = front;
            }
        });
    }

    /// An app that never says whether it opened does not hold up the next command for ever.
    fn waits_only_so_long(&self, task: &Arc<Mutex<Task>>, number: u64) {
        let (task, patience) = (task.clone(), self.patience);
        std::thread::spawn(move || {
            std::thread::sleep(patience);
            opened(&task, number, None);
        });
    }

    fn work(&self, task: &Arc<Mutex<Task>>, number: u64, mut job: Job) {
        let signal = Signal::default();
        let mut face = {
            let mut task = lock(task);
            let Some(show) = task.show.clone().filter(|_| task.number == number) else {
                return;
            };
            let (mut face, mut buttons) = face(show, &signal, PATIENCE);
            buttons.hears = job.hears();
            buttons.progress = job.progress();
            if job.finishes() {
                face.finishes();
            }
            job.was_said_to(task.said_to.take());
            let early = std::mem::take(&mut task.early);
            job.has_opened(early.opened);
            job.was_thought_about(early.draft);
            let next = task.next.iter().map(|next| next.wish.words.clone());
            job.comes_before(next.collect());
            task.now = Now::Working(buttons);
            let tools = self.tools.clone();
            face.keeps_a_yes(move |place| tools.allow(place))
        };
        let (worker, task) = (self.clone(), task.clone());
        std::thread::spawn(move || {
            let progress = job.progress();
            // Not earlier, because this gives the keyboard back to the app in front. If something is missing, the person's next
            // Return belongs to the bar.
            let begins = |hears: bool| {
                let mut task = lock(&task);
                if task.number == number {
                    if let Now::Working(buttons) = &mut task.now {
                        buttons.hears = hears;
                    }
                    if hears {
                        task.left = None; // now this is the one that can go on
                    }
                    task.show(Scene::Working(progress.clone()));
                }
            };
            let turn = match worker.turn.try_lock() {
                Ok(turn) => turn,
                Err(_) => {
                    begins(false); // the task before has to end first, and that can take a moment
                    lock(&worker.turn)
                }
            };
            // Not earlier, because the task before may have done something until now.
            let (before, mut typed) = {
                let mut task = lock(&task);
                (task.just_before(SystemTime::now()), task.typed.take())
            };
            let job = job.after(before);
            let end = job.end().clone();
            let run = || job.run(&*worker.tools, &mut face, &signal, &begins, &mut typed);
            let ended = catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| {
                let text = "This is a fault in openctrl. What was done before that stays done.";
                let problem = problem("Something went wrong", text, None);
                // Whoever is told only that it is not finished sends the same message once more.
                let so_far = Some(End::so_far(face.progress()));
                Ended {
                    end: so_far.filter(|it| *it != End::nothing()).unwrap_or(end),
                    in_part: true,
                    ..problem.into()
                }
            });
            let mut task = lock(&task);
            if signal.check() == Err(Trouble::Stopped) && task.number == number {
                task.next.clear(); // Stop is for everything
            }
            drop(turn);
            // Whoever says something new has not answered yet. Whoever says "stop" has.
            if let Some(typed) = typed.as_mut().filter(|_| task.number == number) {
                typed.unanswered = None;
            }
            task.typed = typed;
            if task.number != number {
                task.ended_late(number, ended.end);
            } else {
                let needed_no_ai = matches!(&task.now, Now::Working(buttons) if !buttons.hears);
                let worked = matches!(ended.end, End::Done(_));
                let is_over = worked && ended.job.is_none() && !ended.must_be_read;
                let shows_numbers = ended.numbered.is_some();
                task.now = match (ended.job, ended.numbered) {
                    (Some(job), _) => Now::Unfinished(Box::new(job)),
                    (None, Some(numbered)) => Now::Numbered(numbered),
                    (None, None) => Now::Finished,
                };
                let worked = match needed_no_ai && !worked {
                    true if ended.in_part => Worked::Perhaps,
                    true => Worked::No,
                    false => Worked::Yes,
                };
                task.ended(ended.end, worked);
                if let Some(last) = task.before.last_mut().filter(|it| it.number == number) {
                    last.wrote = ended.wrote;
                    last.entered = ended.entered;
                }
                let next = task.next.front();
                let is_chosen = next.is_some_and(|it| task.has_the_number(&it.wish).is_some());
                match () {
                    () if is_over || is_chosen => goes_on_or_shows(task, ended.scene),
                    // Which one is meant is not certain yet. What waits begins after one of them.
                    () if shows_numbers => task.show(ended.scene),
                    () => task.ends_here(ended.scene),
                }
            }
        });
    }
}

impl Task {
    fn show(&self, scene: Scene) {
        if let Some(show) = &self.show {
            show.scene(scene);
        }
    }

    fn is_at_work(&self) -> bool {
        matches!(self.now, Now::Working(_) | Now::Opening(_))
    }

    /// What waits, as one request.
    fn all_that_waits(&self) -> Option<Wish> {
        let mut waiting = self.next.iter().map(|next| &next.wish);
        let mut all = waiting.next()?.clone();
        waiting.for_each(|wish| all.add(wish));
        Some(all)
    }

    /// What to show while the next command waits for this one. Nothing if that ends it instead.
    fn is_over_soon(&self) -> Option<Progress> {
        match &self.now {
            Now::Opening(opening) => Some(opening.progress(State::Now)),
            Now::Working(buttons) => {
                let is_in_a_row = !self.next.is_empty() && !buttons.hears;
                (buttons.finishes() || is_in_a_row).then(|| buttons.progress.clone())
            }
            _ => None,
        }
    }

    /// It did not work, so what they asked for in the meantime would happen in the wrong place. They hear that it is not done.
    fn ends_here(&mut self, scene: Scene) {
        let words = self.next.drain(..).map(|next| next.wish.words);
        let words: Vec<_> = words.collect();
        self.show(with_what_waits(scene, &words));
    }

    /// What they mean if the numbers are on the screen.
    fn has_the_number(&self, wish: &Wish) -> Option<Touch> {
        let Now::Numbered(numbered) = &self.now else {
            return None;
        };
        let read = |words| touch::read_number(words, numbered);
        read(wish.in_english()).or_else(|| read(&wish.words))
    }

    /// The words of the last command, if they say now that it was wrong. It must not be done like that once more.
    fn what_was_wrong(&self, wish: &Wish) -> Option<String> {
        if self.asked_back() {
            return None; // then it is an answer
        }
        let words = wish.in_english();
        let first = words
            .split(|letter: char| !letter.is_alphanumeric())
            .find(|word| !word.is_empty())?;
        let says_no = ["no", "not", "wrong"]
            .iter()
            .any(|it| first.eq_ignore_ascii_case(it));
        let goes_back = touch::takes_back(words) || touch::puts_back(words);
        let is_wrong = says_no
            || goes_back
            || wish.short() == Some(Short::No)
            || touch::says_it_was_wrong(words);
        let last = match &self.now {
            Now::Working(_) => self.wish.as_ref(),
            _ if goes_back => self.last_done().map(|last| &last.earlier.wish),
            // It is about what they see now, and that can be an answer.
            _ => {
                let last = self.before.last();
                let last = last.filter(|it| it.is_within(JUST_DONE) && !it.did_nothing());
                last.map(|last| &last.earlier.wish)
            }
        };
        last.filter(|_| is_wrong).map(|last| last.words.clone())
    }

    /// How long until everything has come up that the last command brings to the front. Nothing if it is still at work.
    fn until_all_came_up(&self) -> Option<Duration> {
        const COMES_UP: Duration = Duration::from_secs(2);
        let over = self.over_since.map(|since| since.elapsed());
        let wait = over.map_or(Duration::ZERO, |over| COMES_UP.saturating_sub(over));
        (!self.is_at_work()).then_some(wait)
    }

    /// Makes room for a new command.
    fn begin(&mut self, wish: &Wish) -> Begun {
        self.over(End::nothing()); // what was done of it follows when it has really ended
        let last = std::mem::take(&mut self.now);
        let no = self.instead.take();
        // Nobody looks at the one before any more, so it must not go on by itself.
        if let Now::Working(buttons) = &last {
            buttons.press(Action::Stop);
        }
        let before = self.number;
        self.number += 1;
        if let Now::Finished = last
            && let Some(how) = self.app_asks()
            && (matches!(wish.short(), Some(Short::Yes | Short::No)) || says_no_thanks(wish))
        {
            return Begun::HowTo(how.into());
        }
        if let Now::Finished = last
            && matches!(wish.short(), Some(Short::Stop | Short::Wait))
            && !pauses_something(wish)
            && let Some(name) = self.stops_the_agent()
        {
            let text = format!("Stopped. {name} does nothing more until you allow it");
            return Begun::Says(text.into());
        }
        let says = match (wish.short(), last) {
            (Some(Short::Afresh), _) => {
                self.forget();
                "Forgotten. We start afresh"
            }
            (_, Now::Finished) if wish.says_again() && self.is_done_perhaps() => PERHAPS_DONE,
            (Some(Short::Wait), Now::Unfinished(job)) => {
                self.now = Now::Unfinished(job);
                self.number = before;
                "Say “go on” when I should continue"
            }
            (Some(Short::Stop | Short::No), Now::Unfinished(_)) => {
                self.left = None;
                "Left as it is"
            }
            (Some(Short::Stop | Short::No), Now::Numbered(_)) => "Left as it is",
            (Some(Short::Stop | Short::Wait), Now::Working(_)) => "Stopped",
            (Some(Short::Wait), _) if says_pause(wish) && !pauses_something(wish) => {
                "Nothing is running. Say “press space” to pause a video"
            }
            (short @ Some(Short::Stop | Short::Wait), _)
                if short == Some(Short::Stop) || !pauses_something(wish) =>
            {
                "Nothing is running"
            }
            (Some(Short::No), _) if !self.asked_back() => {
                self.instead = Some((SystemTime::now(), wish.clone()));
                "What should I do instead?"
            }
            (short, last) => {
                if let Now::Unfinished(job) = last {
                    self.left = Some((before, job));
                }
                if short == Some(Short::GoOn)
                    && let Some(job) = self.go_on_with_what_was_left()
                {
                    return Begun::GoesOn(job);
                }
                self.wish = Some(wish.clone());
                let is_recent =
                    |since: SystemTime| since.elapsed().is_ok_and(|it| it < SAYS_IT_NEXT);
                return match no {
                    Some((since, no)) if wish.spoken && is_recent(since) => Begun::Instead(no),
                    _ => Begun::New,
                };
            }
        };
        Begun::Says(says.into())
    }

    fn has_agent(&self) -> bool {
        let agent = self.agent.as_ref();
        agent.is_some_and(|agent| agent.is_within(AGENT_THINKS))
    }

    /// Its name, if one may be about to go on.
    fn stops_the_agent(&mut self) -> Option<String> {
        if !self.has_agent() {
            return None;
        }
        self.agents_stopped = Some(Instant::now());
        Some(self.agent.take()?.name)
    }

    /// Its name, if the last thing that was done is something that a coding agent did.
    fn agent_did_it(&self) -> Option<&str> {
        let agent = self.agent_did.as_ref()?;
        let is_newest = self.last_done().is_none_or(|own| own.since < agent.since);
        (is_newest && agent.is_within(JUST_DONE)).then_some(&agent.name)
    }

    /// "Pause the music", and then "continue". A task that stopped long before stays as it is.
    fn is_about_what_plays(&self, wish: &Wish) -> bool {
        let pauses = |last: &Before| {
            let meant = meant(&last.earlier.wish, &[]);
            let is_it = matches!(meant, Meaning::Do(Local::Adjust(Dial::PlayOrPause)));
            is_it && last.is_recent()
        };
        let is_free = matches!(self.now, Now::Finished);
        is_free && goes_on_playing(wish.in_english()) && self.before.last().is_some_and(pauses)
    }

    /// Nothing if there is none, or if nobody means it any more.
    fn go_on_with_what_was_left(&mut self) -> Option<Box<Job>> {
        let (number, job) = self.left.take()?;
        let before = self.take_back(number)?;
        if !before.is_recent() {
            return None;
        }
        self.wish = Some(before.earlier.wish);
        Some(job)
    }

    /// It is not over after all.
    fn take_back(&mut self, number: u64) -> Option<Before> {
        let is_it = |before: &Before| before.number == number;
        let place = self.before.iter().rposition(is_it)?;
        Some(self.before.remove(place))
    }

    /// A new command ended it, and only now it is known what it had done until then. Whoever is told only that it is not
    /// finished does everything once more.
    fn ended_late(&mut self, number: u64, end: End) {
        let mut before = self.before.iter_mut().rev();
        if let Some(before) = before.find(|before| before.number == number) {
            before.earlier.end = end;
        }
    }

    fn forget(&mut self) {
        self.before.clear();
        self.next.clear();
        self.left = None;
        self.typed = None;
    }

    /// Whether the last thing that the person was told is a question.
    fn asked_back(&self) -> bool {
        let last = self.before.last();
        last.is_some_and(|last| last.is_recent() && last.earlier.end.asks())
    }

    /// How to answer an app that asks something, if they were told that last.
    fn app_asks(&self) -> Option<&str> {
        let last = self.before.last().filter(|last| last.is_recent())?;
        let end = &last.earlier.end;
        end.app_asks().then(|| end.text())
    }

    fn over(&mut self, end: End) {
        self.ended(end, Worked::Yes);
    }

    /// A command that needs no AI did not work.
    fn failed(&mut self, end: End) {
        self.ended(end, Worked::No);
    }

    /// What "try again" is about, if it is only that. A task that ended in the middle goes on with these words.
    fn what_failed(&mut self) -> Option<Wish> {
        let is_free = matches!(self.now, Now::Finished);
        let last = self.before.last().filter(|_| is_free)?;
        if last.worked != Worked::No || !last.is_recent() {
            return None;
        }
        Some(self.before.pop()?.earlier.wish)
    }

    /// The command that openctrl has just done something for. An answer changed nothing, and whoever says "undo that" twice still
    /// means the same.
    fn last_done(&self) -> Option<&Before> {
        let just_now = self.before.iter().rev();
        let mut just_now = just_now.take_while(|it| it.is_within(JUST_DONE));
        just_now.find(|it| {
            let wish = &it.earlier.wish;
            !it.did_nothing() && !touch::takes_back(wish.in_english())
        })
    }

    /// What "undo that" is about, if openctrl has just done something. Otherwise they mean what they did themselves.
    fn what_was_done(&self, apps: &[App]) -> Option<Touch> {
        let last = self.last_done()?;
        let by_keys = match meant(&last.earlier.wish, apps) {
            // As if they had begun with "type".
            _ if last.wrote => Touch::Type(String::new(), None).taken_back_by(),
            _ if last.entered => None,
            Meaning::Touch(touch) => touch.taken_back_by(),
            _ => None,
        };
        Some(by_keys.unwrap_or(Touch::TakeBack))
    }

    /// What they asked for then, as long as nothing was done about it since. Otherwise it may be gone already, and the same words
    /// fit something else too.
    fn is_to_be_taken_back(&self) -> Option<String> {
        let last = self.last_done()?;
        let mut done = self.before.iter().rev();
        let newest = done.find(|it| !it.did_nothing())?;
        let is_newest = newest.number == last.number;
        is_newest.then(|| last.earlier.wish.in_english().to_owned())
    }

    /// Whether "try again" would do something a second time.
    fn is_done_perhaps(&self) -> bool {
        let last = self.before.last();
        last.is_some_and(|last| last.worked == Worked::Perhaps && last.is_recent())
    }

    fn ended(&mut self, end: End, worked: Worked) {
        let Some(wish) = self.wish.take() else { return };
        self.over_since = Some(Instant::now());
        let ago = Duration::ZERO;
        self.before.push(Before {
            number: self.number,
            since: SystemTime::now(),
            earlier: Earlier { wish, end, ago },
            worked,
            wrote: false,
            entered: false,
        });
        let old = self.before.len().saturating_sub(MOST_BEFORE);
        self.before.drain(..old);
    }

    /// What the next command may go on from.
    fn just_before(&self, now: SystemTime) -> Vec<Earlier> {
        let before = self.before.iter().filter_map(|before| {
            Some(Earlier {
                ago: now.duration_since(before.since).ok()?,
                ..before.earlier.clone()
            })
        });
        before.filter(|earlier| earlier.ago < STILL_MEANT).collect()
    }
}

/// A film without sound seems to be nothing that plays.
fn says_pause(wish: &Wish) -> bool {
    wish.in_english().to_lowercase().contains("pause")
}

/// Whether they say what to pause. Without a task, that is something else, such as a film.
fn pauses_something(wish: &Wish) -> bool {
    let words = wish.in_english().to_lowercase();
    let mut things = ["it", "this", "that"].iter();
    things.any(|thing| words.contains(&format!("pause {thing}")))
}

/// With what they asked for in the meantime. If that is nothing, they see how this one ended.
fn goes_on_or_shows(mut task: MutexGuard<Task>, scene: Scene) {
    match task.next.pop_front() {
        Some(Next { wish, begins }) => {
            drop(task);
            begins(&wish);
        }
        None => task.show(scene),
    }
}

/// Finds out what the words mean and does it, as long as there is no newer command. `no` is what they said right before, if they
/// say now what they want instead.
fn start<S: System>(
    system: &Arc<S>,
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    wish: &Wish,
    no: Option<Wish>,
    Known { apps, browser }: &Known,
) {
    let browser = browser.clone().filter(|_| asks_for_the_browser(wish, apps));
    // A translation can name something that they never said.
    let is_named = wish.translated_from.is_none();
    let meaning = browser.map_or_else(|| meant(wish, apps), Meaning::Open);
    if lock(task).early.has_opened(&meaning) {
        return is_there(task, number, &meaning);
    }
    let scene = match meaning {
        Meaning::Open(app) => {
            if is_named {
                stays_allowed(system, worker, &app);
            }
            return open_app(system, worker, task, number, &app);
        }
        Meaning::Visit(address) => {
            if is_named && let Some(site) = messenger_site(address.host()) {
                may_be_used(worker, move || Some(site.into()));
            }
            return open(worker, task, number, address.host(), |then| {
                system.open_address(&address, then);
            });
        }
        Meaning::Several(apps) => return ask(task, number, &wish.words, apps),
        Meaning::Refused(Refused::HidesItsHost) => problem(
            "This address hides where it leads",
            "What stands before the @ looks like the website, but it is not. If you trust the address, type only what comes \
             after the @.",
            None,
        )
        .into(),
        Meaning::Refused(Refused::NotAWebPage) => problem(
            "I only open web pages",
            "Their addresses look like example.com, or begin with https.",
            None,
        )
        .into(),
        Meaning::Do(local) => return worker.work(task, number, Job::local(wish.clone(), local)),
        Meaning::Touch(touch) => {
            let is_about_the_last = touch::takes_back(wish.in_english());
            let (agent, last, before) = match lock(task) {
                now if is_about_the_last => (
                    now.agent_did_it().map(String::from),
                    now.what_was_done(apps),
                    now.is_to_be_taken_back(),
                ),
                _ => (None, None, None),
            };
            let Some(name) = agent else {
                let job = match last.unwrap_or(touch) {
                    Touch::TakeBack => Job::takes_back(wish.clone(), before),
                    touch => Job::touch(wish.clone(), touch),
                };
                return worker.work(task, number, job);
            };
            only_says(format!(
                "{name} did that. Ask it to take it back, or say “undo” for the window in front"
            ))
        }
        Meaning::Unknown => {
            // What was wrong before is not about openctrl itself.
            if let (None, Some(about)) = (&no, about_ai(wish, &system.used_ais())) {
                return worker.work(task, number, Job::about_ai(wish.clone(), about));
            }
            if wish.spoken {
                system.not_understood();
            }
            let Some(mut all) = no else {
                return worker.work(task, number, Job::new(wish.clone()));
            };
            all.add(wish);
            {
                let mut task = lock(task);
                if task.number == number {
                    task.wish = Some(all.clone());
                }
            }
            return worker.work(task, number, Job::new(all).corrects());
        }
    };
    let mut task = lock(task);
    if task.number == number {
        task.over(End::nothing());
        task.ends_here(scene);
    }
}

const COMPUTER: &str = "This computer";
const MOST_SUGGESTIONS: usize = 3;

/// With a capital at the start and nothing at the end.
fn sentence(text: &str) -> String {
    let text = text.trim().trim_end_matches(['.', '!', '?']);
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

fn ask(task: &Mutex<Task>, number: u64, text: &str, mut apps: Vec<App>) {
    apps.truncate(MOST_CHOICES);
    let choice = |label: &str, weight| Choice {
        label: label.into(),
        weight,
    };
    let mut choices: Vec<_> = apps
        .iter()
        .map(|app| choice(&app.name, Weight::Quiet))
        .collect();
    choices.push(choice("Cancel", Weight::No));
    let mut task = lock(task);
    if task.number == number {
        task.now = Now::Asking(apps);
        task.show(Scene::Question {
            progress: Progress::default(),
            title: "Which one?".into(),
            about: text.into(),
            choices,
            write: false,
            by_voice: ByVoice::Plainly,
        });
    }
}

/// More would no longer be quicker than typing one more word.
const MOST_CHOICES: usize = 5;

/// Whoever wants no questions says yes to a private app or site by opening it. Otherwise it would open, and openctrl would refuse
/// everything that they ask for there.
fn may_be_used(worker: &Worker, place: impl FnOnce() -> Option<String> + Send + 'static) {
    let tools = worker.tools.clone();
    std::thread::spawn(move || {
        if !tools.asks()
            && let Some(place) = place()
        {
            tools.allow(&place);
        }
    });
}

fn stays_allowed<S: System>(system: &Arc<S>, worker: &Worker, app: &App) {
    let (system, app) = (system.clone(), app.clone());
    may_be_used(worker, move || system.private(&app));
}

fn open_app<S: System>(
    system: &Arc<S>,
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    app: &App,
) {
    open(worker, task, number, &app.name, |then| {
        system.open_app(app, then);
    });
}

fn open(
    worker: &Worker,
    task: &Arc<Mutex<Task>>,
    number: u64,
    name: &str,
    open: impl FnOnce(Then),
) {
    {
        let mut now = lock(task);
        if now.number != number {
            return;
        }
        let opening = Opening {
            name: name.into(),
            since: Instant::now(),
            early: None,
        };
        now.show(Scene::Working(opening.progress(State::Now)));
        now.now = Now::Opening(opening);
        if !now.next.is_empty() {
            worker.waits_only_so_long(task, number);
        }
    }
    let task = task.clone();
    open(Box::new(move |outcome| {
        opened(&task, number, Some(outcome));
    }));
}

/// It opened while they were still speaking, and they wanted nothing else.
fn is_there(task: &Mutex<Task>, number: u64, meaning: &Meaning) {
    let mut task = lock(task);
    if task.number != number {
        return;
    }
    let text = match meaning {
        Meaning::Open(app) => format!("Opened {}", app.name),
        Meaning::Visit(address) => format!("Opened {}", address.host()),
        _ => return,
    };
    task.over(End::Done(text.clone().into()));
    goes_on_or_shows(task, only_says(text));
}

/// Without an outcome, nobody waits for it any longer.
fn opened(task: &Mutex<Task>, number: u64, outcome: Option<Outcome>) {
    let mut task = lock(task);
    if task.number != number {
        return;
    }
    let Now::Opening(opening) = std::mem::take(&mut task.now) else {
        return; // the person pressed Stop
    };
    if let Some(deed) = opening.early {
        // If it did not open, the AI may find another way.
        if outcome.is_none_or(|outcome| outcome.is_ok()) {
            task.early.opened.push(deed);
        }
        if let Some(Next { wish, begins }) = task.next.pop_front() {
            drop(task);
            begins(&wish);
        }
        return;
    }
    let name = &opening.name;
    let text = match outcome {
        Some(_) => format!("Opened {name}"),
        None => format!("{name} is still opening"),
    };
    if let Some(reason) = outcome.and_then(Result::err) {
        task.failed(End::nothing());
        let waited = !std::mem::take(&mut task.next).is_empty();
        return task.show(Scene::Problem {
            title: format!("{name} did not open"),
            text: match waited {
                true => format!("{reason} So I did not go on from there."),
                false => reason,
            },
            fix: None,
        });
    }
    task.over(End::Done(text.clone().into()));
    let progress = opening.progress(State::Done(opening.since.elapsed()));
    let scene = Scene::Done {
        progress,
        text,
        undo: None,
    };
    goes_on_or_shows(task, scene);
}

/// A thread that panicked leaves nothing half done here, so the others go on.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::job::tests::{FakeTools, press};
    use futures::StreamExt;
    use futures::executor::block_on;
    use openctrl_core::It;
    use openctrl_core::ai::{Step as AiStep, Thought};
    use openctrl_core::sketch::{Board, OnScreen, Sketch};
    use std::path::PathBuf;

    mod early;

    /// Opens nothing, but writes down what it should have opened. The test decides when and how that ends.
    #[derive(Default)]
    pub struct FakeSystem {
        opened: Mutex<Vec<String>>,
        then: Mutex<Option<Then>>,
        /// While the test holds it, the search for apps does not end.
        searching: Arc<Mutex<()>>,
        /// The threads on which somebody asked for the browser.
        asked_on: Mutex<Vec<std::thread::ThreadId>>,
        pub not_understood: Mutex<usize>,
        /// Every app is this private one.
        private: Option<String>,
        plays: Mutex<bool>,
    }

    /// One from the long list of services.
    const USED: &str = "Cerebras";

    impl System for FakeSystem {
        fn plays(&self) -> bool {
            *self.plays.lock().unwrap()
        }

        fn used_ais(&self) -> Vec<String> {
            vec![USED.into()]
        }

        fn private(&self, _: &App) -> Option<String> {
            self.private.clone()
        }

        fn installed(&self) -> Vec<App> {
            drop(self.searching.lock());
            let names = ["Calculator", "Photo Studio", "Sound Studio"];
            let app = |name: &str| App {
                name: name.into(),
                path: PathBuf::from(name),
            };
            names.map(app).to_vec()
        }

        /// One is as good as the other here.
        fn browser(&self, apps: &[App]) -> Option<App> {
            let thread = std::thread::current().id();
            self.asked_on.lock().unwrap().push(thread);
            apps.get(1).cloned()
        }

        fn open_app(&self, app: &App, then: Then) {
            self.opened.lock().unwrap().push(app.name.clone());
            *self.then.lock().unwrap() = Some(then);
        }

        fn open_address(&self, address: &Address, then: Then) {
            self.opened.lock().unwrap().push(address.as_str().into());
            *self.then.lock().unwrap() = Some(then);
        }

        fn not_understood(&self) {
            *self.not_understood.lock().unwrap() += 1;
        }
    }

    fn eventually(is_so: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while !is_so() {
            assert!(Instant::now() < end, "it never came");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    struct Desk {
        engine: LocalEngine<FakeSystem>,
        scenes: UnboundedReceiver<Scene>,
    }

    impl Desk {
        fn submit(text: &str) -> Desk {
            Desk::with(FakeTools::default(), text)
        }

        fn with(tools: FakeTools, text: &str) -> Desk {
            let engine = LocalEngine::new(FakeSystem::default(), tools);
            engine.apps.wait();
            let (show, scenes) = Show::new();
            engine.submit(&text.into(), show);
            Desk { engine, scenes }
        }

        /// Waits for the next scene, whatever it is.
        fn first(&mut self) -> Scene {
            block_on(self.scenes.next()).expect("a scene")
        }

        /// Waits for the next scene that is not only about the way there.
        fn next(&mut self) -> Scene {
            block_on(async {
                loop {
                    match self.scenes.next().await.expect("a scene") {
                        Scene::Working(_) => {}
                        other => return other,
                    }
                }
            })
        }

        fn after_the_pause(&mut self) -> Scene {
            match self.next() {
                Scene::Paused(_) => self.next(),
                other => other,
            }
        }

        fn finish(&self, outcome: Outcome) {
            let then = self.engine.system.then.lock().unwrap().take();
            then.unwrap()(outcome);
        }

        fn opened(&self) -> Vec<String> {
            self.engine.system.opened.lock().unwrap().clone()
        }

        /// The scenes so far, in short.
        fn shown(&mut self) -> Vec<String> {
            let mut shown = Vec::new();
            while let Ok(scene) = self.scenes.try_recv() {
                shown.push(match scene {
                    Scene::Working(progress) => format!("working: {}", progress.now()),
                    Scene::Done { progress, text, .. } => {
                        format!("done after {}: {text}", progress.finished())
                    }
                    Scene::Question { title, choices, .. } => {
                        let labels: Vec<_> = choices.into_iter().map(|c| c.label).collect();
                        format!("{title} {}", labels.join(" / "))
                    }
                    Scene::Problem { title, .. } => format!("problem: {title}"),
                    other => format!("{other:?}"),
                });
            }
            shown
        }
    }

    #[test]
    fn opens_an_app_and_says_when_it_is_there() {
        let mut desk = Desk::submit("open calculator");
        assert_eq!(desk.shown(), ["working: Opening Calculator"]);
        desk.finish(Ok(()));
        assert_eq!(desk.shown(), ["done after 1: Opened Calculator"]);
        assert_eq!(desk.opened(), ["Calculator"]);
    }

    #[test]
    fn the_browser_that_the_person_has_chosen_opens() {
        let mut desk = Desk::submit("open the browser");
        assert_eq!(desk.shown(), ["working: Opening Photo Studio"]);
        assert_eq!(desk.opened(), ["Photo Studio"]);
        // The system can take a moment for it, and this thread draws the window.
        let here = std::thread::current().id();
        assert!(!desk.engine.system.asked_on.lock().unwrap().contains(&here));
    }

    /// Whoever listens then looks whether the language has changed.
    #[test]
    fn spoken_words_that_are_no_command_are_told() {
        for (wish, told) in [
            (Wish::spoken("keezhe scroll pannu", None), 1),
            (Wish::spoken("open calculator", None), 0),
            (Wish::spoken("scroll down", None), 0),
            (Wish::spoken("stop", None), 0),
            ("keezhe scroll pannu".into(), 0),
        ] {
            let engine = LocalEngine::new(FakeSystem::default(), FakeTools::default());
            engine.apps.wait();
            engine.submit(&wish, Show::new().0);
            let count = *engine.system.not_understood.lock().unwrap();
            assert_eq!(count, told, "{}", wish.words);
        }
    }

    #[test]
    fn opens_a_website_and_names_its_host() {
        let mut desk = Desk::submit("go to example.com/news");
        desk.finish(Ok(()));
        assert_eq!(
            desk.shown(),
            [
                "working: Opening example.com",
                "done after 1: Opened example.com"
            ]
        );
        assert_eq!(desk.opened(), ["https://example.com/news"]);
    }

    #[test]
    fn says_what_went_wrong() {
        let mut desk = Desk::submit("open calculator");
        desk.finish(Err("It was moved or deleted.".into()));
        assert_eq!(
            desk.shown(),
            [
                "working: Opening Calculator",
                "problem: Calculator did not open"
            ]
        );
    }

    /// An update waits for the end of it.
    #[test]
    fn something_that_runs_is_known_until_it_ends() {
        let desk = Desk::submit("open calculator");
        assert!(desk.engine.is_working());
        desk.finish(Ok(()));
        assert!(!desk.engine.is_working());
        assert!(!Desk::submit("open studio").engine.is_working());
    }

    /// A fault can end openctrl while this very thread holds the task.
    #[test]
    fn whether_something_runs_is_known_without_waiting_for_anybody() {
        let desk = Desk::submit("open calculator");
        let works = desk.engine.works();
        assert!(works());
        let held = lock(&desk.engine.task);
        assert!(works(), "whoever holds it is doing something");
        drop(held);
        desk.finish(Ok(()));
        assert!(!works());
    }

    #[test]
    fn asks_which_app_and_opens_the_chosen_one() {
        let mut desk = Desk::submit("open studio");
        assert_eq!(
            desk.shown(),
            ["Which one? Photo Studio / Sound Studio / Cancel"]
        );
        assert!(desk.opened().is_empty());
        desk.engine.press(Action::Choose(1));
        assert_eq!(desk.opened(), ["Sound Studio"]);
        // A second click on the same button opens nothing again.
        desk.engine.press(Action::Choose(1));
        assert_eq!(desk.opened().len(), 1);
    }

    #[test]
    fn a_command_waits_for_the_first_search_for_apps() {
        let system = FakeSystem::default();
        let searching = system.searching.clone();
        let search = searching.lock().unwrap();
        let engine = LocalEngine::new(system, FakeTools::default());
        let (show, scenes) = Show::new();
        engine.submit(&"open calculator".into(), show);
        let mut desk = Desk { engine, scenes };
        assert!(desk.shown().is_empty());
        drop(search);
        let first = futures::executor::block_on(futures::StreamExt::next(&mut desk.scenes));
        assert!(matches!(first, Some(Scene::Working(_))), "{first:?}");
    }

    #[test]
    fn cancel_opens_nothing() {
        let mut desk = Desk::submit("open studio");
        desk.engine.press(Action::Choose(2));
        assert!(desk.opened().is_empty());
        assert_eq!(desk.shown()[1..], ["done after 0: Nothing was opened"]);
    }

    #[test]
    fn after_stop_nothing_more_is_reported() {
        let mut desk = Desk::submit("open calculator");
        desk.engine.press(Action::Stop);
        desk.finish(Ok(()));
        assert_eq!(
            desk.shown(),
            [
                "working: Opening Calculator",
                "done after 0: Stopped. Calculator may still open"
            ]
        );
    }

    /// Or the window that was in front before would get what is meant for the new one.
    #[test]
    fn a_command_that_comes_while_an_app_opens_waits_for_it() {
        let mut desk = Desk::submit("open calculator");
        let first = desk.engine.system.then.lock().unwrap().take().unwrap();
        desk.then("open example.com");
        assert_eq!(desk.shown(), ["working: Opening Calculator"]);
        assert_eq!(desk.opened(), ["Calculator"]);
        first(Ok(()));
        assert_eq!(desk.shown(), ["working: Opening example.com"]);
        assert_eq!(desk.opened(), ["Calculator", "https://example.com/"]);
        desk.finish(Ok(()));
        assert_eq!(desk.shown(), ["done after 1: Opened example.com"]);
    }

    /// A message window can come up while somebody speaks, and "press enter" would answer it.
    #[test]
    fn a_spoken_command_counts_for_the_window_that_was_in_front_when_it_began() {
        let mail = InFront { pid: 9, window: 4 };
        let desk_over = |front| {
            let tools = FakeTools::default();
            *tools.0.in_front.lock().unwrap() = Some(front);
            let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
            engine.apps.wait();
            let (show, scenes) = Show::new();
            lock(&engine.task).show = Some(show);
            (tools, Desk { engine, scenes })
        };
        let begins_to_speak = |tools: &FakeTools, desk: &Desk| {
            desk.engine.is_used(true);
            eventually(|| *tools.0.asked_for_front.lock().unwrap() == 1);
            eventually(|| lock(&desk.engine.task).said_to.is_some());
        };
        let pressed = |tools: &FakeTools| *tools.0.pressed.lock().unwrap();
        let (tools, mut desk) = desk_over(mail);
        begins_to_speak(&tools, &desk);
        desk.hears("click new note");
        let shown = format!("{:?}", desk.next());
        assert!(shown.contains("Notes came to the front"), "{shown}");
        assert!(shown.contains("it: Window"), "that is what they close");
        assert_eq!(pressed(&tools), 0);
        // Now they have seen it. It is not compared with what they spoke to before.
        desk.hears("click new note");
        desk.next();
        assert_eq!(pressed(&tools), 1);

        // The AI hears of it as well.
        let (tools, mut desk) = desk_over(mail);
        *tools.0.replies.lock().unwrap() = [Ok(says("Ready."))].into();
        begins_to_speak(&tools, &desk);
        *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 1, window: 1 });
        desk.hears("answer this for me");
        desk.next();
        let heard = told(&tools, 0);
        assert!(heard.contains("came up while they spoke"), "{heard}");
        // Also if it looked like a command that needs no AI.
        let (tools, mut desk) = desk_over(mail);
        *tools.0.replies.lock().unwrap() = [Ok(says("Ready."))].into();
        *tools.0.text.lock().unwrap() = Some("abc".into());
        *tools.0.no_questions.lock().unwrap() = true;
        begins_to_speak(&tools, &desk);
        *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 1, window: 1 });
        desk.hears("type hello and send it to Sam");
        desk.next();
        let heard = told(&tools, 0);
        assert!(heard.contains("came up while they spoke"), "{heard}");

        // The same one is still there.
        let (tools, mut desk) = desk_over(InFront { pid: 1, window: 1 });
        begins_to_speak(&tools, &desk);
        desk.hears("click new note");
        desk.next();
        assert_eq!(pressed(&tools), 1);

        // Whoever types looks at the screen, and can have gone to another window in between.
        let (tools, mut desk) = desk_over(mail);
        begins_to_speak(&tools, &desk);
        desk.then("click new note");
        desk.next();
        assert_eq!(pressed(&tools), 1);
    }

    /// Otherwise it would open, and everything that they say after that would be refused there.
    #[test]
    fn a_private_app_that_they_open_by_its_name_stays_allowed() {
        let allowed = |words: &[&str], asks: bool| {
            let tools = FakeTools::default();
            *tools.0.no_questions.lock().unwrap() = !asks;
            let private = Some("com.example.letters".into());
            let system = FakeSystem {
                private,
                ..FakeSystem::default()
            };
            let engine = LocalEngine::new(system, tools.clone());
            engine.apps.wait();
            let (show, scenes) = Show::new();
            engine.submit(&words[0].into(), show);
            if words.len() > 1 {
                engine.press(Action::Choose(0));
            }
            eventually(|| engine.system.opened.lock().unwrap().len() == 1);
            std::thread::sleep(Duration::from_millis(30));
            drop(scenes);
            tools.0.allowed.lock().unwrap().clone()
        };
        const APP: &str = "com.example.letters";
        assert_eq!(allowed(&["open calculator"], false), [APP]);
        assert_eq!(allowed(&["open studio", "the first one"], false), [APP]);
        let site = openctrl_core::safety::messenger_sites()[0];
        assert_eq!(allowed(&[&format!("open {site}")], false), [site]);
        assert!(allowed(&["open example.com"], false).is_empty());
        // They said something else, and only its translation names the app.
        let tools = FakeTools::default();
        *tools.0.no_questions.lock().unwrap() = true;
        let private = Some(APP.to_string());
        let system = FakeSystem {
            private,
            ..FakeSystem::default()
        };
        let engine = LocalEngine::new(system, tools.clone());
        engine.apps.wait();
        let (show, _scenes) = Show::new();
        let wish = Wish::spoken("கணக்கு", Some("open calculator"));
        engine.submit(&wish.translated_from(Some("Tamil".into())), show);
        eventually(|| engine.system.opened.lock().unwrap().len() == 1);
        std::thread::sleep(Duration::from_millis(30));
        assert!(tools.0.allowed.lock().unwrap().is_empty());
        // Whoever wants questions is asked there.
        assert!(allowed(&["open calculator"], true).is_empty());
        assert!(allowed(&[&format!("open {site}")], true).is_empty());
    }

    /// Its window can take a moment to come up, and the next words are for that one.
    #[test]
    fn a_window_that_a_command_brings_up_is_the_one_they_speak_to() {
        let tools = FakeTools::default();
        *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 9, window: 4 });
        let mut desk = Desk::with(tools.clone(), "open calculator");
        let asked = || *tools.0.asked_for_front.lock().unwrap();
        // While it opens, and right after that.
        for _ in 0..2 {
            desk.engine.is_used(true);
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(asked(), 0);
            assert_eq!(lock(&desk.engine.task).said_to, None);
            desk.engine.is_used(false);
            if matches!(lock(&desk.engine.task).now, Now::Opening(_)) {
                desk.finish(Ok(()));
                desk.next();
            }
        }
        desk.hears("click new note");
        desk.next();
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
        // A little later, everything has come up that comes up.
        desk.engine.is_used(true);
        eventually(|| asked() == 1);
        desk.engine.is_used(false);
        // They said nothing after all, and the next words are for what opens now.
        desk.then("open calculator");
        desk.engine.is_used(true);
        assert_eq!(lock(&desk.engine.task).said_to, None);
        desk.engine.is_used(false);
        desk.finish(Ok(()));
        desk.next();
        // What opens by then would only be on its way.
        desk.hears("click new note");
        desk.next();
        desk.engine.is_used(true);
        desk.then("open calculator");
        std::thread::sleep(Duration::from_millis(2100));
        assert_eq!(asked(), 1);
    }

    #[test]
    fn what_was_opened_is_done_for_the_command_that_waited() {
        let tools = FakeTools::saying([new_note()]);
        let mut desk = Desk::with(tools.clone(), "open calculator");
        desk.then("make a new note");
        desk.then("called plan");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
        desk.finish(Ok(()));
        desk.answer();
        let told = told(&tools, 0);
        assert!(told.contains("\"open calculator\": done"), "{told}");
        assert!(
            told.contains("What I want now: make a new note\ncalled plan"),
            "{told}"
        );
    }

    #[test]
    fn nothing_goes_on_where_the_app_did_not_open() {
        for text in ["Stop.", "make a new note"] {
            let tools = FakeTools::saying([new_note()]);
            let mut desk = Desk::with(tools.clone(), "open calculator");
            let then = desk.engine.system.then.lock().unwrap().take().unwrap();
            desk.then(text);
            then(match text {
                "Stop." => Ok(()),
                _ => Err("It was moved or deleted.".into()),
            });
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(*tools.0.asked.lock().unwrap(), 0, "{text}");
            let shown = desk.shown();
            let expected = match text {
                "Stop." => "done after 0: Stopped. Calculator may still open",
                _ => "problem: Calculator did not open",
            };
            assert_eq!(shown.last().unwrap(), expected);
        }
    }

    #[test]
    fn an_app_that_never_reports_does_not_hold_up_the_rest_for_ever() {
        let mut desk = Desk::submit("open calculator");
        desk.engine.worker.patience = Duration::from_millis(30);
        desk.then("open example.com");
        while desk.opened().len() < 2 {
            std::thread::yield_now();
        }
        assert!(desk.first().is_about("Calculator") && desk.first().is_about("example.com"));
    }

    trait About {
        fn is_about(&self, name: &str) -> bool;
    }

    impl About for Scene {
        fn is_about(&self, name: &str) -> bool {
            matches!(self, Scene::Working(progress) if progress.now().contains(name))
        }
    }

    #[test]
    fn a_dangerous_address_opens_nothing_and_says_why() {
        for (text, title) in [
            (
                "open https://mybank.com@192.0.2.7",
                "This address hides where it leads",
            ),
            ("open file:///etc/hosts", "I only open web pages"),
        ] {
            let mut desk = Desk::submit(text);
            assert_eq!(desk.shown(), [format!("problem: {title}")]);
            assert!(desk.opened().is_empty());
        }
    }

    #[test]
    fn what_needs_an_ai_says_so() {
        let tools = FakeTools::default();
        *tools.0.no_ai.lock().unwrap() = true;
        let mut desk = Desk::with(tools, "reply to Sam");
        assert!(
            matches!(desk.first(), Scene::Problem { title, .. } if title == "This needs an AI")
        );
    }

    /// When work begins, the keyboard goes back to the app in front. If nothing begins, Return must not end up there.
    #[test]
    fn a_task_that_cannot_start_never_seems_to_work() {
        let tools = FakeTools::saying([new_note()]);
        *tools.0.cannot_stop.lock().unwrap() = true;
        let mut desk = Desk::with(tools, "make a new note");
        assert!(matches!(desk.first(), Scene::Problem { .. }));
    }

    fn new_note() -> Vec<AiStep> {
        vec![press(), AiStep::Done("A new note is open".into())]
    }

    #[test]
    fn everything_else_is_a_task_and_the_bar_shows_it_at_once() {
        let tools = FakeTools::saying([new_note()]);
        let thinking = tools.0.thinking.lock().unwrap();
        let mut desk = Desk::with(tools.clone(), "make a new note");
        let Scene::Working(progress) = desk.first() else {
            panic!("no work")
        };
        assert_eq!(progress.now(), "make a new note");
        drop(thinking);
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "A new note is open"));
        // Nothing is left to press.
        desk.engine.press(Action::Stop);
        desk.engine.press(Action::Fix);
        assert!(desk.shown().is_empty());
    }

    fn draws() -> AiStep {
        AiStep::Show(Sketch {
            marks: Vec::new(),
            board: Some(Board {
                title: "How it works".into(),
                ..Board::default()
            }),
        })
    }

    /// They still read it when the task is long over, so its end says nothing about it.
    #[test]
    fn what_the_ai_draws_reaches_the_screen_and_stays_after_the_task() {
        let tools = FakeTools::saying([vec![draws(), AiStep::Done("I drew it".into())]]);
        let mut desk = Desk::with(tools.clone(), "explain it with a drawing");
        let Scene::Sketch(OnScreen::Draw(drawn)) = desk.next() else {
            panic!("no drawing")
        };
        assert_eq!(drawn.sketch.board.unwrap().title, "How it works");
        assert_eq!(desk.answer(), "I drew it");
        assert!(desk.shown().is_empty());
        assert_eq!(pressed(&tools), 0);
    }

    #[test]
    fn stop_ends_a_task() {
        let tools = FakeTools::saying([new_note()]);
        let thinking = tools.0.thinking.lock().unwrap();
        let mut desk = Desk::with(tools.clone(), "make a new note");
        desk.engine.press(Action::Stop);
        drop(thinking);
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
        assert_eq!(*tools.0.pressed.lock().unwrap(), 0);
    }

    /// Two tasks at once would share one mouse and one keyboard.
    #[test]
    fn a_new_command_ends_the_task_before_and_waits_for_that() {
        let tools = FakeTools::saying([new_note(), new_note()]);
        let thinking = tools.0.thinking.lock().unwrap();
        let mut desk = Desk::with(tools.clone(), "make a new note");
        while *tools.0.asked.lock().unwrap() == 0 {
            std::thread::yield_now();
        }
        let (show, scenes) = Show::new();
        desk.engine.submit(&"make another note".into(), show);
        let mut old = std::mem::replace(&mut desk.scenes, scenes);
        assert!(
            matches!(desk.first(), Scene::Working(_)),
            "the person sees that it was understood"
        );
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(*tools.0.asked.lock().unwrap(), 1);
        drop(thinking);
        assert!(matches!(desk.next(), Scene::Done { .. }));
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);
        while let Ok(scene) = old.try_recv() {
            assert!(matches!(scene, Scene::Working(_)), "{scene:?}");
        }
    }

    #[test]
    fn a_task_can_go_on_after_a_problem() {
        let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Done".into())]]);
        *tools.0.price.lock().unwrap() = 1.0;
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert!(matches!(desk.next(), Scene::Problem { fix: Some(_), .. }));
        desk.engine.press(Action::Fix);
        desk.engine.press(Action::Fix); // twice by accident
        assert!(matches!(desk.next(), Scene::Done { .. }));
        assert_eq!(*tools.0.asked.lock().unwrap(), 2);
    }

    /// The same as the button, so nothing that was done is forgotten.
    #[test]
    fn a_task_goes_on_after_a_problem_when_the_person_says_so() {
        let wishes = [
            Wish::from("Keep going."),
            "try again".into(),
            "Yes.".into(),
            Wish::spoken("ಮುಂದುವರಿಸು", Some("Continue.")),
        ];
        for wish in wishes {
            let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Ready".into())]]);
            *tools.0.price.lock().unwrap() = 1.0;
            let mut desk = Desk::with(tools.clone(), "make a new note");
            assert!(matches!(desk.next(), Scene::Problem { fix: Some(_), .. }));
            let (show, scenes) = Show::new();
            desk.engine.submit(&wish, show);
            desk.scenes = scenes;
            assert_eq!(desk.answer(), "Ready");
            let told = told(&tools, 1);
            assert!(told.starts_with("make a new note"), "{told}");
            assert!(!told.contains("asked for before"), "{told}");
        }
    }

    #[test]
    fn other_words_after_a_problem_are_a_new_command() {
        let tools = FakeTools::saying([vec![press()], new_note()]);
        *tools.0.price.lock().unwrap() = 1.0;
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert!(matches!(desk.next(), Scene::Problem { .. }));
        *tools.0.price.lock().unwrap() = 0.0;
        desk.then("continue with the second page");
        desk.answer();
        assert!(told(&tools, 1).contains("What I want now: continue with the second page"));
    }

    /// With a task, "pause it" halts that. Without one, it may be a film that plays.
    #[test]
    fn what_to_pause_without_a_task_is_for_the_ai() {
        let tools = FakeTools::saying([new_note()]);
        let mut desk = Desk::with(tools.clone(), "Pause it.");
        assert_eq!(desk.answer(), "A new note is open");
        assert!(told(&tools, 0).contains("Pause it."));
    }

    /// An AI would only guess, and it costs time and money.
    #[test]
    fn a_stop_or_a_no_begins_nothing() {
        let tools = FakeTools::saying([vec![press()], new_note()]);
        *tools.0.price.lock().unwrap() = 1.0;
        for (text, says) in [
            ("Stop.", "Nothing is running"),
            ("No.", "What should I do instead?"),
            ("wait", "Nothing is running"),
            (
                "Pause.",
                "Nothing is running. Say “press space” to pause a video",
            ),
        ] {
            let mut desk = Desk::with(tools.clone(), text);
            assert_eq!(desk.shown(), [format!("done after 0: {says}")]);
        }
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert!(matches!(desk.next(), Scene::Problem { .. }));
        desk.then("no");
        assert_eq!(desk.shown(), ["done after 0: Left as it is"]);
        desk.engine.press(Action::Fix);
        assert_eq!(*tools.0.asked.lock().unwrap(), 1);
        let mut desk = Desk::submit("open studio");
        assert!(desk.engine.add(&"stop".into()));
        assert_eq!(desk.shown()[1..], ["done after 0: Nothing was opened"]);
    }

    /// "Shall I save it?" "No."
    #[test]
    fn a_short_answer_to_the_last_words_of_the_ai_goes_to_the_ai() {
        let says = |text: &str| vec![AiStep::Say(text.into())];
        let tools = FakeTools::saying([says("Shall I save it?"), says("It is not saved")]);
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert_eq!(desk.answer(), "Shall I save it?");
        assert!(desk.engine.asked_back());
        desk.then("No.");
        assert_eq!(desk.answer(), "It is not saved");
        assert!(!desk.engine.asked_back());
        desk.then("No.");
        assert_eq!(desk.answer(), "What should I do instead?");
    }

    /// The word alone is not enough for the app, and saying nothing would look as if it had been.
    #[test]
    fn a_yes_to_an_app_that_asks_something_hears_once_more_how_to_say_it() {
        const HINT: &str =
            "It asks something first.\nSay \u{201c}click\u{201d} and the name of the button.";
        let says = |text: &str| vec![AiStep::Say(text.into())];
        let tools = FakeTools::saying([says(HINT), says("It is warm")]);
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert!(matches!(desk.next(), Scene::Answer { it: It::Answer, .. }));
        for words in ["Okay.", "Yes.", "No.", "No thanks.", "yes"] {
            assert!(desk.engine.app_asks(), "{words}");
            desk.then(words);
            let Scene::Answer {
                title, text, it, ..
            } = desk.next()
            else {
                panic!("{words}");
            };
            assert_eq!(format!("{title}.\n{text}"), HINT, "{words}");
            assert_eq!(it, It::Window, "{words}");
        }
        assert_eq!(*tools.0.asked.lock().unwrap(), 1);
        assert_eq!(*tools.0.pressed.lock().unwrap(), 0);
        let age = |hours: u64| {
            let mut task = lock(&desk.engine.task);
            let last = task.before.last_mut().unwrap();
            last.since -= Duration::from_secs(hours * 60 * 60);
        };
        age(2);
        assert!(!desk.engine.app_asks(), "nobody means that any more");
        desk.then("how is the weather");
        assert_eq!(desk.answer(), "It is warm");
        assert!(!desk.engine.app_asks());
        desk.then("no");
        assert_eq!(desk.answer(), "What should I do instead?");
    }

    /// They end the task and the talk about it.
    #[test]
    fn who_forgets_it_while_it_runs_ends_it() {
        let (mut desk, tools) = while_it_thinks(vec![new_note(), new_note()], |desk| {
            assert!(desk.engine.add(&"Forget it.".into()));
        });
        assert!(matches!(desk.after_the_pause(), Scene::Done { text, .. } if text == "Stopped"));
        desk.then("open the plan");
        desk.answer();
        let last = tools.0.told.lock().unwrap().last().unwrap().clone();
        assert!(!last.contains("make a new note"), "{last}");
    }

    /// The AI thinks while this runs, and answers with a step afterwards.
    fn while_it_thinks(replies: Vec<Vec<AiStep>>, then: impl FnOnce(&Desk)) -> (Desk, FakeTools) {
        let tools = FakeTools::saying(replies);
        let thinking = tools.0.thinking.lock().unwrap();
        let desk = Desk::with(tools.clone(), "make a new note");
        while *tools.0.asked.lock().unwrap() == 0 {
            std::thread::yield_now();
        }
        then(&desk);
        drop(thinking);
        (desk, tools)
    }

    #[test]
    fn a_task_waits_while_the_person_speaks_and_goes_on_with_their_words() {
        let replies = vec![new_note(), new_note()];
        let (mut desk, tools) = while_it_thinks(replies, |desk| {
            desk.engine.wait();
        });
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(*tools.0.pressed.lock().unwrap(), 0, "it waits");
        assert!(desk.engine.add(&"no, not a new one".into()));
        assert!(matches!(desk.after_the_pause(), Scene::Done { .. }));
        assert_eq!(*tools.0.asked.lock().unwrap(), 2);
        let pressed = *tools.0.pressed.lock().unwrap();
        assert_eq!(pressed, 1, "only what the new plan says");
        assert!(
            !desk.engine.add(&"one more".into()),
            "it cannot hear this any more"
        );
    }

    #[test]
    fn a_plain_stop_ends_the_task_without_the_ai() {
        let (mut desk, tools) = while_it_thinks(vec![new_note()], |desk| {
            desk.engine.wait();
            assert!(desk.engine.add(&"Stop it.".into()));
        });
        assert!(matches!(desk.after_the_pause(), Scene::Done { text, .. } if text == "Stopped"));
        assert_eq!(*tools.0.asked.lock().unwrap(), 1);
        assert_eq!(*tools.0.pressed.lock().unwrap(), 0);
    }

    #[test]
    fn a_command_without_ai_does_not_wait_for_words_that_it_could_not_use() {
        let mut desk = Desk::submit("open calculator");
        desk.engine.wait();
        assert!(!desk.engine.add(&"now the photo studio".into()));
        desk.finish(Ok(()));
        assert!(matches!(desk.next(), Scene::Done { .. }));
        let mut desk = Desk::submit("mute");
        desk.engine.wait();
        assert!(!desk.engine.add(&"and put this window on the left".into()));
        desk.next();
    }

    impl Desk {
        fn then(&mut self, text: &str) {
            let (show, scenes) = Show::new();
            self.engine.submit(&text.into(), show);
            self.scenes = scenes;
        }

        /// Waits for the end of the command.
        fn answer(&mut self) -> String {
            match self.next() {
                Scene::Answer { title, .. } => title,
                Scene::Done { text, .. } => text,
                other => panic!("{other:?}"),
            }
        }
    }

    /// In a window where the caret stands in an empty message.
    fn dictates(first: &str, replies: Vec<Vec<AiStep>>) -> (Desk, FakeTools) {
        let tools = FakeTools::saying(replies);
        *tools.0.text.lock().unwrap() = Some(String::new());
        let mut desk = Desk::with(tools.clone(), first);
        assert_eq!(desk.answer(), "Typed it");
        (desk, tools)
    }

    impl Desk {
        fn hears(&mut self, words: &str) {
            let (show, scenes) = Show::new();
            self.engine.submit(&Wish::spoken(words, None), show);
            self.scenes = scenes;
        }

        /// What the question "Write this, or do it?" is about.
        fn asks_about(&mut self) -> String {
            match self.next() {
                Scene::Question { title, about, .. } if title == "Write this, or do it?" => about,
                other => panic!("{other:?}"),
            }
        }
    }

    fn text(tools: &FakeTools) -> String {
        tools.0.text.lock().unwrap().clone().unwrap()
    }

    fn asked(tools: &FakeTools) -> usize {
        *tools.0.asked.lock().unwrap()
    }

    const MAIL: &str = "Type: Hi Sam, the old contract is wrong.";
    const NEXT: &str = "Delete the old version and send me the new one.";
    const WRITE: Action = Action::Choose(0);
    const DO: Action = Action::Choose(1);
    const NEITHER: Action = Action::Choose(2);

    fn says(words: &str) -> Vec<AiStep> {
        vec![AiStep::Say(words.into())]
    }

    /// Nobody can see how long that takes, so they just say the next thing.
    #[test]
    fn keys_and_a_text_are_finished_before_the_next_command() {
        let pressed = |tools: &FakeTools| *tools.0.pressed.lock().unwrap();
        let slow = |first: &str| {
            let tools = FakeTools::default();
            *tools.0.text.lock().unwrap() = Some("abcdef".into());
            let held = tools.clone();
            let held = Box::leak(Box::new(held)).0.pressed.lock().unwrap();
            (Desk::with(tools.clone(), first), tools, held)
        };
        let (mut desk, tools, held) = slow("press backspace three times");
        desk.then("click new note");
        desk.then("press backspace");
        assert!(matches!(desk.first(), Scene::Working(_)));
        drop(held);
        desk.next();
        assert_eq!(pressed(&tools), 5);

        let (mut desk, tools, held) = slow("type and so on");
        desk.then("click new note");
        drop(held);
        desk.next();
        assert_eq!(pressed(&tools), 1);
        assert!(text(&tools).ends_with("and so on"), "{}", text(&tools));

        // Stop is for everything.
        for stop in ["stop", "no", "wait"] {
            let (mut desk, tools, held) = slow("press backspace three times");
            desk.then("click new note");
            desk.then(stop);
            drop(held);
            std::thread::sleep(Duration::from_millis(60));
            let shown = desk.shown();
            assert_eq!(pressed(&tools), 0, "{stop}: {shown:?}");
            let shown = format!("{shown:?}");
            assert!(!shown.contains("have not done"), "{stop}: {shown}");
        }
        let (desk, tools, held) = slow("press backspace three times");
        desk.engine.press(Action::Stop);
        drop(held);
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(pressed(&tools), 0);

        // The rest would happen in the wrong place.
        let (mut desk, tools, held) = slow("press backspace five times");
        *tools.0.covered_after.lock().unwrap() = Some(2);
        desk.then("click new note");
        desk.then("open calculator");
        drop(held);
        let shown = format!("{:?}", desk.next());
        assert!(shown.contains("I stopped after 2 of 5 times"), "{shown}");
        let left = "I have not done “click new note” and “open calculator”";
        assert!(shown.contains(left), "{shown}");
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pressed(&tools), 2);
        assert!(desk.opened().is_empty());
    }

    #[test]
    fn what_is_said_while_an_app_opens_is_done_one_after_the_other() {
        let while_it_opens = |replies: Vec<Vec<AiStep>>, words: &[&str]| {
            let tools = FakeTools::saying(replies);
            *tools.0.text.lock().unwrap() = Some(String::new());
            let mut desk = Desk::with(tools.clone(), "open calculator");
            for words in words {
                desk.then(words);
            }
            (desk, tools)
        };
        let (mut desk, tools) = while_it_opens(vec![], &["type buy milk", "new line"]);
        desk.finish(Ok(()));
        desk.next();
        assert_eq!(text(&tools), "buy milk\n");

        // One of them opens something itself, and the last one is for that.
        let words = ["type buy milk", "open photo studio", "click new note"];
        let (mut desk, tools) = while_it_opens(vec![], &words);
        desk.finish(Ok(()));
        eventually(|| desk.opened().len() == 2);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(text(&tools), "buy milk");
        assert_eq!(*tools.0.pressed.lock().unwrap(), 0);
        desk.finish(Ok(()));
        desk.next();
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);

        // Two halves of one wish are still one.
        let words = ["make a new note", "called plan", "new line"];
        let (mut desk, tools) = while_it_opens(vec![new_note()], &words);
        desk.finish(Ok(()));
        desk.next();
        let told = told(&tools, 0);
        assert!(told.contains("make a new note\ncalled plan"), "{told}");
        assert!(!told.contains("called plan\nnew line"), "{told}");
        assert_eq!(text(&tools), "\n");

        let words = ["type buy milk", "new line", "stop"];
        let (desk, tools) = while_it_opens(vec![], &words);
        desk.finish(Ok(()));
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(text(&tools), "");
    }

    /// It opens a program, presses keys or thinks, and they notice their mistake.
    #[test]
    fn whoever_takes_it_back_in_time_is_heard() {
        let pressed = |tools: &FakeTools| *tools.0.pressed.lock().unwrap();
        let while_it_opens = |words: &[&str]| {
            let tools = FakeTools::saying([says("All right.")]);
            let text = if words[0] == "type hello" {
                ""
            } else {
                "abcdef"
            };
            *tools.0.text.lock().unwrap() = Some(text.into());
            let mut desk = Desk::with(tools.clone(), "open calculator");
            for words in words {
                desk.hears(words);
            }
            desk.finish(Ok(()));
            (desk, tools)
        };
        for no in ["No.", "Wait.", "Stop.", "No, don't do it.", "No, thanks."] {
            let (mut desk, tools) = while_it_opens(&["press backspace", no]);
            std::thread::sleep(Duration::from_millis(30));
            assert_eq!(pressed(&tools), 0, "{no}: {:?}", desk.shown());
            let is_kept = lock(&desk.engine.task).instead.is_some();
            assert!(!is_kept, "the next words are something new: {no}");
        }
        // The AI hears what it is about, and nothing of it runs before that.
        for no in [
            "No, don't delete it.",
            "Don't delete anything",
            "Do not delete anything",
            "Wrong, the other one",
        ] {
            let row = ["press backspace", "click new note", no];
            let (mut desk, tools) = while_it_opens(&row);
            desk.next();
            assert_eq!(pressed(&tools), 0, "{no}");
            let all = format!("What I want now: press backspace\nclick new note\n{no}");
            let told = told(&tools, 0);
            assert!(told.contains(&all), "{told}");
        }
        for said in ["No problem.", "No rush", "No hurry.", "Don't worry"] {
            let (mut desk, tools) = while_it_opens(&["press backspace", said]);
            desk.next();
            std::thread::sleep(Duration::from_millis(30));
            assert_eq!(pressed(&tools), 1, "{said}: {:?}", desk.shown());
        }
        // This can be the next sentence for Sam.
        for no in ["No, I can't come today", "Don't wait for me"] {
            let (mut desk, tools) = while_it_opens(&["type hello", no]);
            assert_eq!(desk.asks_about(), no);
            assert_eq!(text(&tools), "hello");
        }

        let tools = FakeTools::default();
        *tools.0.text.lock().unwrap() = Some(String::new());
        let held = tools.0.pressed.lock().unwrap();
        let mut desk = Desk::with(tools.clone(), "type hello");
        desk.hears("No, I can't come today");
        drop(held);
        assert_eq!(desk.asks_about(), "No, I can't come today");
        assert_eq!(text(&tools), "hello");

        // The keys that are being pressed.
        let tools = FakeTools::saying([says("All right.")]);
        *tools.0.text.lock().unwrap() = Some("abcdef".into());
        let held = tools.0.pressed.lock().unwrap();
        let mut desk = Desk::with(tools.clone(), "press backspace ten times");
        assert!(!desk.engine.wait(), "it takes in no words");
        desk.hears("No, not in this window");
        drop(held);
        desk.next();
        assert!(pressed(&tools) <= 1, "{}", pressed(&tools));
        assert!(told(&tools, 0).contains("No, not in this window"));

        // The AI can still do something else, but the key would come after that.
        let tools = FakeTools::saying([new_note(), new_note()]);
        *tools.0.text.lock().unwrap() = Some("abcdef".into());
        let mut desk = Desk::with(tools.clone(), "open calculator");
        desk.hears("make a new note");
        desk.hears("press backspace");
        let thinking = tools.0.thinking.lock().unwrap();
        desk.finish(Ok(()));
        eventually(|| asked(&tools) == 1);
        assert!(desk.engine.wait(), "the AI waits for them");
        let no = Wish::spoken("No, don't delete anything", None);
        assert!(desk.engine.add(&no));
        drop(thinking);
        desk.after_the_pause();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pressed(&tools), 1, "only the note");
        let all = "press backspace\nNo, don't delete anything";
        let said = tools.0.said.lock().unwrap();
        assert!(said.contains(all), "{said}");
    }

    /// What was meant is not certain yet, so "press backspace" would delete something else.
    #[test]
    fn the_next_command_waits_until_one_of_the_numbers_is_chosen() {
        let pressed = |tools: &FakeTools| *tools.0.pressed.lock().unwrap();
        let which = |words: &[&str]| {
            let tools = FakeTools::default();
            *tools.0.text.lock().unwrap() = Some("abcdef".into());
            let mut desk = Desk::with(tools.clone(), "open calculator");
            for words in words {
                desk.hears(words);
            }
            desk.finish(Ok(()));
            let shown = desk.next();
            assert!(matches!(shown, Scene::Numbers { .. }), "{shown:?}");
            std::thread::sleep(Duration::from_millis(30));
            assert_eq!(pressed(&tools), 0);
            (desk, tools)
        };
        for row in [
            ["click note", "press backspace"],
            ["show numbers", "press backspace"],
        ] {
            let (mut desk, tools) = which(&row);
            desk.hears("1");
            desk.next();
            eventually(|| pressed(&tools) == 2);
        }
        // They want something else by now, or the numbers are gone.
        let (mut desk, tools) = which(&["click note", "press backspace"]);
        desk.hears("click new note");
        desk.next();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pressed(&tools), 1);
        let (mut desk, tools) = which(&["click note", "press backspace"]);
        desk.engine.numbers_left();
        assert!(lock(&desk.engine.task).next.is_empty());
        desk.hears("click new note");
        desk.next();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pressed(&tools), 1);
    }

    /// The AI found nothing, asks which one, or left something out. Then the next command would hit something else.
    #[test]
    fn after_the_ai_only_what_is_certain_goes_on() {
        let after = |steps: Vec<AiStep>| {
            let tools = FakeTools::saying([steps]);
            *tools.0.no_questions.lock().unwrap() = true;
            *tools.0.text.lock().unwrap() = Some("abcdef".into());
            let mut desk = Desk::with(tools.clone(), "open calculator");
            desk.hears("make a new note");
            desk.hears("press backspace");
            desk.finish(Ok(()));
            let shown = format!("{:?}", desk.next());
            std::thread::sleep(Duration::from_millis(30));
            let pressed = *tools.0.pressed.lock().unwrap();
            (shown, pressed, told(&tools, 0))
        };
        let press = |id| {
            use openctrl_core::action::Action;
            AiStep::Do(Action::Press(openctrl_core::screen::ControlId(id)))
        };
        let done = |text: &str| AiStep::Done(text.into());
        let (_, pressed, told) = after(vec![press(1), done("The note is there")]);
        assert_eq!(pressed, 2);
        assert!(told.contains("\"press backspace\""), "{told}");
        assert!(told.contains("end with say"), "{told}");
        for steps in [
            vec![press(1), done("Which one should I open?")],
            vec![press(1), press(4), done("The note is there")],
            vec![press(1), AiStep::Say("There is no other note.".into())],
        ] {
            let (shown, pressed, _) = after(steps.clone());
            assert_eq!(pressed, 1, "{steps:?}: {shown}");
            assert!(shown.contains("not done “press backspace” yet"), "{shown}");
        }
        // Alone, it hears of nothing that waits.
        let tools = FakeTools::saying([new_note()]);
        Desk::with(tools.clone(), "make a new note").next();
        assert!(!self::told(&tools, 0).contains("end with say"));
    }

    #[test]
    fn what_was_said_in_between_never_comes_up_after_an_end() {
        let pressed = |tools: &FakeTools| *tools.0.pressed.lock().unwrap();
        let while_it_opens = |words: &[&str]| {
            let tools = FakeTools::default();
            *tools.0.text.lock().unwrap() = Some("abcdef".into());
            let mut desk = Desk::with(tools.clone(), "open calculator");
            for words in words {
                desk.then(words);
            }
            (desk, tools)
        };
        // The button, and the word for it.
        let (mut desk, tools) = while_it_opens(&["click new note"]);
        desk.engine.press(Action::Stop);
        desk.then("press backspace");
        desk.next();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pressed(&tools), 1);
        let (desk, tools) = while_it_opens(&["click new note", "no"]);
        desk.finish(Ok(()));
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pressed(&tools), 0);
        // These ask for nothing.
        for words in ["yes", "wait"] {
            let (mut desk, _) = while_it_opens(&[words]);
            desk.finish(Ok(()));
            assert_eq!(
                desk.shown().last().unwrap(),
                "done after 1: Opened Calculator"
            );
        }
        // Esc twice, which the engine hears of only at the end.
        let (mut desk, tools) = while_it_opens(&["click new note", "press backspace"]);
        *tools.0.stops.lock().unwrap() = true;
        desk.finish(Ok(()));
        eventually(|| matches!(lock(&desk.engine.task).now, Now::Finished));
        assert_eq!(pressed(&tools), 1);
        let shown = format!("{:?}", desk.shown());
        assert!(!shown.contains("have not done"), "{shown}");
    }

    #[test]
    fn what_waits_is_one_command_after_the_other() {
        let waiting = |desk: &Desk| lock(&desk.engine.task).next.len();
        let tools = || {
            let tools = FakeTools::default();
            *tools.0.text.lock().unwrap() = Some("abcdef".into());
            tools
        };
        // After a text, an unclear sentence can be the next one of it.
        let texts = tools();
        let mut desk = Desk::with(texts.clone(), "open calculator");
        for words in ["type hello", "it was late", "and dark"] {
            desk.then(words);
        }
        assert_eq!(waiting(&desk), 3);
        let texts = tools();
        let held = texts.0.pressed.lock().unwrap();
        let mut desk = Desk::with(texts.clone(), "type hello");
        for words in ["it was late", "and dark"] {
            desk.then(words);
        }
        assert_eq!(waiting(&desk), 2);
        drop(held);

        // What it asks is asked where they look now.
        let asks = tools();
        let held = asks.0.pressed.lock().unwrap();
        let mut desk = Desk::with(asks.clone(), "press enter twice");
        desk.then("click new note");
        assert_eq!(waiting(&desk), 1);
        drop(held);
        assert!(matches!(desk.next(), Scene::Question { .. }));

        // In a row, also a click has to be over first.
        let row = tools();
        let held = row.0.pressed.lock().unwrap();
        let mut desk = Desk::with(row.clone(), "open calculator");
        desk.then("click new note");
        desk.then("press backspace");
        desk.finish(Ok(()));
        eventually(|| waiting(&desk) == 1);
        desk.then("click new note");
        assert_eq!(waiting(&desk), 2);
        drop(held);
        eventually(|| *row.0.pressed.lock().unwrap() == 3);

        // Nobody knows when the AI is done.
        let slow = FakeTools::saying([new_note()]);
        let held = slow.0.thinking.lock().unwrap();
        let mut desk = Desk::with(slow.clone(), "open calculator");
        desk.then("make a new note");
        desk.then("click new note");
        desk.finish(Ok(()));
        eventually(|| waiting(&desk) == 1);
        desk.then("open photo studio");
        assert_eq!(waiting(&desk), 0);
        eventually(|| desk.opened().len() == 2);
        drop(held);

        // The numbers are there to be chosen from.
        let numbers = tools();
        let mut desk = Desk::with(numbers.clone(), "open calculator");
        desk.then("show numbers");
        desk.then("1");
        desk.finish(Ok(()));
        eventually(|| *numbers.0.pressed.lock().unwrap() == 1);

        // An app that never says that it is open holds up nothing.
        let never = tools();
        let mut desk = Desk::with(never.clone(), "open calculator");
        desk.engine.worker.patience = Duration::from_millis(30);
        desk.then("open photo studio");
        desk.then("click new note");
        eventually(|| *never.0.pressed.lock().unwrap() == 1);
    }

    /// Whoever corrects themselves speaks to openctrl, and not to Sam.
    #[test]
    fn a_correction_is_no_part_of_the_text() {
        let corrects = |said: &[&str]| {
            let (mut desk, tools) = dictates("type Hi Sam", vec![says("Ready.")]);
            *tools.0.no_questions.lock().unwrap() = true;
            for words in said {
                desk.hears(words);
                desk.next();
            }
            assert_eq!(text(&tools), "Hi Sam", "{said:?}");
            told(&tools, 0)
        };
        let told = corrects(&["No, I meant Kim."]);
        assert!(told.contains("No, I meant Kim."), "{told}");
        corrects(&["Not Sam, Kim."]);
        // "This" would be another window by now.
        let (mut desk, tools) = dictates("type Hi Sam", vec![says("Ready.")]);
        *tools.0.no_questions.lock().unwrap() = true;
        *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 9, window: 4 });
        desk.engine.is_used(true);
        eventually(|| lock(&desk.engine.task).said_to.is_some());
        *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 1, window: 1 });
        desk.hears("Not Sam, Kim.");
        desk.next();
        let heard = self::told(&tools, 0);
        assert!(heard.contains("came up while they spoke"), "{heard}");
        let told = corrects(&["wrong", "Kim"]);
        assert!(told.contains("What I want now: wrong\nKim"), "{told}");

        let (mut desk, tools) = dictates("type Hi Sam", vec![]);
        *tools.0.no_questions.lock().unwrap() = true;
        desk.hears("Not today, but tomorrow.");
        desk.next();
        assert_eq!(text(&tools), "Hi Sam Not today, but tomorrow.");
        // Whoever wants questions decides it themselves.
        let (mut desk, _) = dictates("type Hi Sam", vec![]);
        desk.hears("Not Sam, Kim.");
        assert_eq!(desk.asks_about(), "Not Sam, Kim.");
    }

    #[test]
    fn what_was_wrong_is_not_done_again_from_memory() {
        let forgotten = |words: &str, replies: Vec<Vec<AiStep>>| {
            let tools = FakeTools::saying(replies);
            let mut desk = Desk::with(tools.clone(), "make a new note");
            desk.next();
            desk.hears(words);
            desk.next();
            std::thread::sleep(Duration::from_millis(30));
            tools.0.forgotten.lock().unwrap().clone()
        };
        let does_it = || vec![new_note(), says("Ready.")];
        for words in [
            "undo that",
            "no",
            "wrong",
            "No, the other one",
            "not that one",
            "That's not what I meant",
            "that is not what I asked for",
            "That was the wrong one",
            "wrong one, take the other",
            "I meant the other one",
            "I meant Kim",
            "Put it back",
            "okay, put it back",
            "take that back",
            "Forget that",
            "start over",
        ] {
            assert_eq!(forgotten(words, does_it()), ["make a new note"], "{words}");
        }
        for words in [
            "what is new?",
            "note that I am late",
            "stop",
            "That's not bad",
            "that's not all, open the mail too",
            "I meant to say thanks",
            "I said open the mail",
            "put it back into the folder Trips",
            "new chat",
        ] {
            assert!(forgotten(words, does_it()).is_empty(), "{words}");
        }
        // It is the answer to a question, and nothing was done yet.
        let asks_back = vec![says("Which folder?"), says("Ready.")];
        assert!(forgotten("not the first one", asks_back).is_empty());
        let tools = FakeTools::saying([new_note(), says("Which folder?"), says("Ready.")]);
        let mut desk = Desk::with(tools.clone(), "make a new note");
        desk.next();
        for words in ["tidy up a folder", "not the first one"] {
            desk.hears(words);
            desk.next();
        }
        std::thread::sleep(Duration::from_millis(30));
        assert!(tools.0.forgotten.lock().unwrap().is_empty());
        let answers = vec![says("There are two."), says("Ready.")];
        assert!(forgotten("no, there are three", answers).is_empty());

        // It is about the answer, and not about what was done before that.
        let forgotten = |words: &str| {
            let replies = [new_note(), says("68 days."), says("Ready.")];
            let tools = FakeTools::saying(replies);
            let mut desk = Desk::with(tools.clone(), "make a new note");
            desk.next();
            for words in ["how many days until Easter?", words] {
                desk.hears(words);
                desk.next();
            }
            std::thread::sleep(Duration::from_millis(30));
            tools.0.forgotten.lock().unwrap().clone()
        };
        for words in ["No, I mean without the Sundays", "no", "wrong"] {
            assert!(forgotten(words).is_empty(), "{words}");
        }
        assert_eq!(forgotten("undo that"), ["make a new note"]);
        // Nobody knows any more what they mean.
        let tools = FakeTools::saying([new_note()]);
        let mut desk = Desk::with(tools.clone(), "make a new note");
        desk.next();
        lock(&desk.engine.task).before.last_mut().unwrap().since -= 2 * JUST_DONE;
        desk.hears("no");
        desk.next();
        std::thread::sleep(Duration::from_millis(30));
        assert!(tools.0.forgotten.lock().unwrap().is_empty());

        // While it is being done, that is what they mean.
        let tools = FakeTools::saying([new_note()]);
        let thinking = tools.0.thinking.lock().unwrap();
        let mut desk = Desk::with(tools.clone(), "make a new note");
        eventually(|| asked(&tools) == 1);
        desk.hears("undo that");
        drop(thinking);
        eventually(|| *tools.0.forgotten.lock().unwrap() == ["make a new note"]);
    }

    /// They chose that nobody asks them. A text can be taken back, and what was deleted cannot.
    #[test]
    fn whoever_wants_no_questions_is_not_asked_whether_it_is_a_text() {
        let (mut desk, tools) = dictates(MAIL, vec![vec![AiStep::Say("Paris.".into())]]);
        *tools.0.no_questions.lock().unwrap() = true;
        desk.hears(NEXT);
        assert_eq!(desk.answer(), "Typed it");
        assert!(text(&tools).ends_with(NEXT), "{}", text(&tools));
        let before = text(&tools);
        desk.hears("What is the capital of France?");
        assert_eq!(desk.answer(), "Paris");
        assert_eq!(text(&tools), before);
    }

    /// Only the AI can see whether that is one sentence for Sam or a text and what to do with it.
    #[test]
    fn a_text_that_goes_on_with_an_order_goes_to_the_ai_if_nobody_may_be_asked() {
        let sends = "type I am ten minutes late and send it to Sam";
        let answer = || vec![AiStep::Say("Sent.".into())];
        let (mut desk, tools) = dictates(MAIL, vec![answer(), answer()]);
        *tools.0.no_questions.lock().unwrap() = true;
        let before = text(&tools);
        desk.hears(sends);
        assert_eq!(desk.answer(), "Sent");
        assert!(told(&tools, 0).contains("send it to Sam"));
        assert_eq!(text(&tools), before);

        let (mut desk, tools) = dictates(MAIL, vec![]);
        *tools.0.no_questions.lock().unwrap() = true;
        *tools.0.no_ai.lock().unwrap() = true;
        desk.hears(sends);
        assert_eq!(desk.answer(), "Typed it", "nobody could do the rest");
        for said in [
            "type check the numbers and send it back",
            "type we meet at the station and go together",
        ] {
            let (mut desk, tools) = dictates(MAIL, vec![answer()]);
            *tools.0.no_questions.lock().unwrap() = true;
            desk.hears(said);
            assert_eq!(desk.answer(), "Typed it", "{said}");
            assert_eq!(asked(&tools), 0, "{said}");
        }
    }

    /// People breathe between two sentences. The second one is for Sam, and no order to delete something.
    #[test]
    fn what_follows_a_text_is_written_or_done_as_the_person_says() {
        let (mut desk, tools) = dictates(MAIL, vec![]);
        desk.hears(NEXT);
        assert_eq!(desk.asks_about(), NEXT);
        assert_eq!(asked(&tools), 0, "the AI is not even asked");
        desk.engine.press(WRITE);
        assert_eq!(desk.answer(), "Typed it");
        let both = format!("Hi Sam, the old contract is wrong. {NEXT}");
        assert_eq!(text(&tools), both);
        desk.hears("See you on Monday.");
        assert_eq!(desk.asks_about(), "See you on Monday.", "it goes on");
        desk.engine.press(NEITHER);
        assert_eq!(desk.answer(), "Nothing more was done");
        assert_eq!((text(&tools), asked(&tools), pressed(&tools)), (both, 0, 0));

        let (mut desk, tools) = dictates(MAIL, vec![new_note(), new_note()]);
        desk.hears("Make a new note");
        desk.asks_about();
        desk.engine.press(DO);
        assert_eq!(desk.answer(), "A new note is open");
        assert!(told(&tools, 0).contains("Make a new note"));
        desk.hears("And another one");
        assert_eq!(desk.answer(), "A new note is open", "the text is over");
        assert_eq!(text(&tools), "Hi Sam, the old contract is wrong.");
    }

    /// Whoever goes on speaking has not seen the question, and none of their sentences may get lost.
    #[test]
    fn two_more_sentences_are_asked_about_together() {
        let (mut desk, tools) = dictates(MAIL, vec![]);
        desk.hears("Delete the old version.");
        desk.asks_about();
        desk.hears("I need the new one.");
        assert_eq!(
            desk.asks_about(),
            "Delete the old version.\nI need the new one."
        );
        desk.engine.press(WRITE);
        assert_eq!(desk.answer(), "Typed it");
        let all = "Hi Sam, the old contract is wrong. Delete the old version. I need the new one.";
        assert_eq!(text(&tools), all, "a new line could send it");

        let (mut desk, tools) = dictates(MAIL, vec![new_note()]);
        desk.hears("Make a new note");
        desk.asks_about();
        desk.hears("with the date of today");
        desk.asks_about();
        desk.engine.press(DO);
        desk.answer();
        assert!(told(&tools, 0).contains("Make a new note\nwith the date of today"));

        // Whoever says stop, or something clear, has given up the sentence before.
        for clear in ["stop", "mute", "copy", "select the word old"] {
            let (mut desk, _) = dictates(MAIL, vec![]);
            desk.hears("Delete the old version.");
            desk.asks_about();
            if !desk.engine.add(&Wish::spoken(clear, None)) {
                desk.hears(clear);
            }
            desk.answer();
            desk.hears("I need the new one.");
            assert_eq!(desk.asks_about(), "I need the new one.", "{clear}");
        }
    }

    /// To ask every app for its windows takes time, and here nobody needs them.
    #[test]
    fn writing_asks_no_other_app_for_its_windows() {
        let (mut desk, tools) = dictates(MAIL, vec![]);
        desk.hears("Delete the old version.");
        desk.asks_about();
        desk.hears("New paragraph.");
        assert_eq!(desk.answer(), "New paragraph");
        desk.hears("Type the new one is right and send it back.");
        desk.asks_about();
        assert_eq!(*tools.0.looked_around.lock().unwrap(), 0);
    }

    /// Nobody who goes on writing has given up what still waits for an answer.
    #[test]
    fn sentences_that_wait_are_written_before_the_text_goes_on() {
        const ALL: &str =
            "Hi Sam, the old contract is wrong. Delete the old version. I need the new one.";
        for (said, answer, now) in [
            ("New paragraph.", "New paragraph", format!("{ALL}\n\n")),
            ("new line", "New line", format!("{ALL}\n")),
            ("Type Bye.", "Typed it", format!("{ALL} Bye")),
            // The word is still on the card.
            (
                "replace version with copy",
                "Changed it",
                ALL.replace("version", "copy"),
            ),
            (
                "insert a comma after wrong",
                "Changed it",
                ALL.replace("wrong.", "wrong,"),
            ),
            (
                "delete the word new",
                "Took it out",
                ALL.replace(" new", ""),
            ),
            // One of the two is said once more, with the word that makes it a text.
            ("Type I need the new one.", "Typed it", {
                ALL.trim_end_matches('.').into()
            }),
            (
                "Type delete the old version. I need the new one.",
                "Typed it",
                { ALL.replace("Delete", "delete") },
            ),
        ] {
            let (mut desk, tools) = dictates(MAIL, vec![]);
            desk.hears("Delete the old version.");
            desk.asks_about();
            desk.hears("I need the new one.");
            desk.asks_about();
            desk.hears(said);
            assert_eq!(desk.answer(), answer, "{said}");
            assert_eq!(text(&tools), now, "{said}");
            assert_eq!(asked(&tools), 0, "{said}");
        }
        // It is about nothing in the text, so it can be the next sentence.
        let (mut desk, tools) = dictates(MAIL, vec![]);
        desk.hears("Delete the old version.");
        desk.asks_about();
        desk.hears("Replace the battery with a new one.");
        let both = "Delete the old version.\nReplace the battery with a new one.";
        assert_eq!(desk.asks_about(), both);
        assert_eq!(text(&tools), "Hi Sam, the old contract is wrong.");
        // The AI has to think of the text, and what was said before it is not lost.
        let (mut desk, tools) = dictates(MAIL, vec![new_note()]);
        desk.hears("Delete the old version.");
        desk.asks_about();
        desk.hears("Type my address");
        desk.answer();
        let all = "Hi Sam, the old contract is wrong. Delete the old version.";
        assert_eq!((text(&tools).as_str(), asked(&tools)), (all, 1));
    }

    /// The person has gone elsewhere, and there it may not belong.
    #[test]
    fn sentences_that_wait_are_asked_about_again_if_their_text_is_not_there() {
        let elsewhere = |replies| {
            let (mut desk, tools) = dictates(MAIL, replies);
            desk.hears("Delete the old version.");
            desk.asks_about();
            *tools.0.text.lock().unwrap() = Some("Dear Kim".into());
            desk.hears("new line");
            assert_eq!(desk.asks_about(), "Delete the old version.");
            assert_eq!(text(&tools), "Dear Kim");
            (desk, tools)
        };
        let (mut desk, tools) = elsewhere(vec![]);
        desk.engine.press(NEITHER);
        assert_eq!(desk.answer(), "New line");
        assert_eq!(text(&tools), "Dear Kim\n");

        // They went back to it before they answered.
        let (mut desk, tools) = elsewhere(vec![]);
        *tools.0.text.lock().unwrap() = Some("Hi Sam, the old contract is wrong.".into());
        desk.engine.press(WRITE);
        assert_eq!(desk.answer(), "New line");
        let all = "Hi Sam, the old contract is wrong. Delete the old version.\n";
        assert_eq!(text(&tools), all);

        let (mut desk, tools) = elsewhere(vec![]);
        desk.engine.press(WRITE);
        let Scene::Answer {
            title, text: shown, ..
        } = desk.next()
        else {
            panic!("no answer")
        };
        assert_eq!(title, "The text from before is not there any more");
        assert!(shown.contains("Delete the old version."), "{shown}");
        assert_eq!(text(&tools), "Dear Kim");

        let (mut desk, tools) = elsewhere(vec![new_note()]);
        desk.engine.press(DO);
        assert_eq!(desk.answer(), "A new note is open");
        assert!(told(&tools, 0).contains("Delete the old version.\nnew line"));

        let (mut desk, tools) = elsewhere(vec![]);
        desk.hears("new line");
        assert_eq!(
            desk.asks_about(),
            "Delete the old version.",
            "no answer yet"
        );
        assert_eq!(text(&tools), "Dear Kim");
    }

    /// Without that, Sam gets the message without the last sentence.
    #[test]
    fn nothing_is_sent_while_a_sentence_still_waits() {
        for said in ["Send it.", "press enter", "click send"] {
            let waits = |replies| {
                let (mut desk, tools) = dictates(MAIL, replies);
                desk.hears("I need the new one.");
                desk.asks_about();
                desk.hears(said);
                assert_eq!(desk.asks_about(), "I need the new one.", "{said}");
                assert_eq!((pressed(&tools), asked(&tools)), (0, 0), "{said}");
                (desk, tools)
            };
            let (mut desk, tools) = waits(vec![new_note()]);
            desk.engine.press(WRITE);
            desk.next();
            let all = "Hi Sam, the old contract is wrong. I need the new one.";
            assert!(text(&tools).starts_with(all), "{said}");
            let (mut desk, tools) = waits(vec![new_note()]);
            desk.engine.press(NEITHER);
            desk.next();
            assert!(!text(&tools).contains("new one"), "{said}");
        }
    }

    /// "That" is what the card shows, and it is not in the text yet.
    #[test]
    fn whoever_takes_back_a_sentence_that_waits_loses_nothing_else() {
        for said in ["Scratch that.", "delete that", "remove that"] {
            let (mut desk, tools) = dictates(MAIL, vec![]);
            desk.hears("Delete the cold version.");
            desk.asks_about();
            desk.hears(said);
            assert_eq!(desk.answer(), "Left out", "{said}");
            assert_eq!(text(&tools), "Hi Sam, the old contract is wrong.", "{said}");
            desk.hears("I need the new one.");
            assert_eq!(desk.asks_about(), "I need the new one.", "{said}");
            desk.engine.press(NEITHER);
            desk.answer();
            desk.hears(said);
            assert_eq!(desk.answer(), "Took it out", "{said}");
            assert_eq!(text(&tools), "", "{said}");
        }
    }

    #[test]
    fn signs_and_lines_in_the_next_sentence_are_written_as_such() {
        let (mut desk, tools) = dictates(MAIL, vec![]);
        desk.hears("New paragraph. I need the new one comma please. Full stop.");
        desk.asks_about();
        desk.engine.press(WRITE);
        assert_eq!(desk.answer(), "Typed it");
        let all = "Hi Sam, the old contract is wrong.\n\nI need the new one, please.";
        assert_eq!(text(&tools), all);
        desk.hears("new line");
        desk.answer();
        desk.hears("Type Bye");
        desk.answer();
        assert_eq!(text(&tools), format!("{all}\nBye"));
        // The dot of the model does not come back behind another sign.
        let (mut desk, tools) = dictates("type Hello", vec![]);
        desk.hears("Type Dear Sam and Kim comma.");
        desk.answer();
        desk.hears("Thank you for the plan.");
        desk.asks_about();
        desk.engine.press(WRITE);
        desk.answer();
        let all = "Hello Dear Sam and Kim, Thank you for the plan.";
        assert_eq!(text(&tools), all);
    }

    /// With or without a text before it.
    #[test]
    fn where_a_text_ends_is_asked_if_it_can_be_both() {
        const SAID: &str = "Type I will sign it and send it back.";
        const TEXT: &str = "I will sign it and send it back";
        let begins = |there: &str, replies| {
            let tools = FakeTools::saying(replies);
            *tools.0.text.lock().unwrap() = Some(there.into());
            let mut desk = Desk::with(tools.clone(), "mute");
            desk.answer();
            desk.hears(SAID);
            assert_eq!(desk.asks_about(), TEXT);
            assert_eq!((text(&tools).as_str(), asked(&tools)), (there, 0));
            (desk, tools)
        };
        let (mut desk, tools) = begins("", vec![]);
        desk.engine.press(WRITE);
        assert_eq!(desk.answer(), "Typed it");
        assert_eq!(text(&tools), TEXT);

        let (mut desk, tools) = begins("", vec![new_note()]);
        desk.engine.press(DO);
        assert_eq!(desk.answer(), "A new note is open");
        assert!(told(&tools, 0).contains(SAID));
        assert_eq!(text(&tools), "");

        let (mut desk, tools) = begins("Hi Sam. ", vec![]);
        desk.engine.press(NEITHER);
        assert_eq!(desk.answer(), "Nothing more was done");
        assert_eq!(text(&tools), "Hi Sam. ");

        // Whoever goes on speaking loses nothing.
        let (mut desk, tools) = begins("Hi Sam. ", vec![]);
        desk.hears("See you on Monday.");
        let both = format!("{TEXT}\nSee you on Monday.");
        assert_eq!(desk.asks_about(), both);
        desk.engine.press(WRITE);
        assert_eq!(desk.answer(), "Typed it");
        let both = format!("Hi Sam. {TEXT} See you on Monday.");
        assert_eq!(text(&tools), both);
        desk.hears("Scratch that.");
        assert_eq!(desk.answer(), "Took it out");
        assert_eq!(text(&tools), "Hi Sam.");

        // Without a field there is nothing to write into.
        let tools = FakeTools::saying([new_note()]);
        let mut desk = Desk::with(tools, "mute");
        desk.answer();
        desk.hears(SAID);
        assert_eq!(desk.answer(), "A new note is open");
    }

    #[test]
    fn a_text_is_not_over_because_the_ai_wrote_a_part_of_it() {
        let (mut desk, tools) = dictates(MAIL, vec![new_note(), new_note()]);
        desk.hears("Type my address");
        desk.answer();
        tools
            .0
            .text
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .push_str(" 5 Main Street. ");
        desk.hears(NEXT);
        assert_eq!(desk.asks_about(), NEXT);
        desk.engine.press(NEITHER);
        desk.answer();
        desk.hears("Type Bye");
        desk.answer();
        desk.hears("Scratch that.");
        assert_eq!(desk.answer(), "Took it out");
        // Only the AI knows what it has written last.
        desk.hears("Scratch that.");
        assert_eq!(desk.answer(), "A new note is open");
        let all = "Hi Sam, the old contract is wrong. 5 Main Street.";
        assert_eq!((text(&tools).as_str(), asked(&tools)), (all, 2));
    }

    #[test]
    fn whoever_takes_back_what_the_ai_wrote_loses_nothing_from_before() {
        let (mut desk, tools) = dictates(MAIL, vec![new_note(), new_note()]);
        desk.hears("Type my address");
        desk.answer();
        desk.hears("Scratch that.");
        assert_eq!(desk.answer(), "A new note is open");
        let mail = "Hi Sam, the old contract is wrong.";
        assert_eq!((text(&tools).as_str(), asked(&tools)), (mail, 2));
    }

    #[test]
    fn a_message_ends_with_thanks_and_openctrl_is_thanked() {
        const THANKS: &str = "Thank you so much.";
        let (mut desk, tools) = dictates(MAIL, vec![]);
        assert!(desk.engine.has_typed());
        desk.hears(THANKS);
        assert_eq!(desk.asks_about(), THANKS);
        desk.engine.press(WRITE);
        assert_eq!(desk.answer(), "Typed it");
        let all = "Hi Sam, the old contract is wrong. Thank you so much.";
        assert_eq!(text(&tools), all);
        // It is sent.
        *tools.0.text.lock().unwrap() = Some(String::new());
        desk.hears(THANKS);
        assert_eq!(
            (desk.answer().as_str(), asked(&tools)),
            ("You are welcome", 0)
        );
    }

    /// The line to the AI opens while the person still types or speaks, and the key store is not asked on the thread of the window.
    #[test]
    fn the_ai_is_reached_as_soon_as_somebody_begins_to_ask() {
        let (desk, tools) = dictates(MAIL, vec![]);
        let warmed = || tools.0.warmed.lock().unwrap().clone();
        let waits_for = |count: usize| {
            let end = Instant::now() + Duration::from_secs(5);
            while warmed().len() < count && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(5));
            }
            // One too many would come now.
            std::thread::sleep(Duration::from_millis(30));
            warmed().len()
        };
        desk.engine.is_used(false);
        assert_eq!(waits_for(0), 0);
        desk.engine.is_used(true);
        assert_eq!(waits_for(1), 1);
        assert_ne!(warmed()[0], std::thread::current().id());
        // Neither for that nor to write a text does anybody need the key. The system may ask the person before it gives it away.
        assert_eq!(*tools.0.connected.lock().unwrap(), 0);
        desk.engine.is_used(false);
        desk.engine.is_used(true);
        assert_eq!(waits_for(1), 1, "it is still open");
        // Also after a night in which the computer slept.
        *lock(&desk.engine.warmed) = Some(SystemTime::now() - Duration::from_secs(101));
        desk.engine.is_used(true);
        assert_eq!(waits_for(2), 2);
        // The clock was set back.
        *lock(&desk.engine.warmed) = Some(SystemTime::now() + Duration::from_secs(5_000));
        desk.engine.is_used(true);
        assert_eq!(waits_for(3), 3);
    }

    /// Thinking for a while and then a long sentence take more than a minute together.
    #[test]
    fn the_time_for_the_next_sentence_ends_when_it_begins() {
        let (mut desk, _) = dictates(MAIL, vec![]);
        let later = |desk: &Desk| {
            let mut task = lock(&desk.engine.task);
            task.typed.as_mut().unwrap().since -= Duration::from_secs(40);
        };
        later(&desk);
        desk.engine.is_used(true);
        later(&desk);
        desk.engine.is_used(false);
        desk.hears(NEXT);
        assert_eq!(desk.asks_about(), NEXT);
        desk.engine.press(NEITHER);
        desk.answer();
        later(&desk);
        later(&desk);
        assert!(!desk.engine.has_typed());
    }

    /// Alone, "type hello." is written without the dot.
    #[test]
    fn a_sentence_gets_its_dot_back_when_another_one_follows() {
        for (first, next, all) in [
            (
                "Type I am late today.",
                "Start without me.",
                "I am late today. Start without me.",
            ),
            (
                "Type I am late today",
                "Start without me.",
                "I am late today Start without me.",
            ),
            ("Type मैं कल आऊँगा।", "शुरू करो", "मैं कल आऊँगा। शुरू करो"),
            ("Type Sam.", "Miller", "Sam Miller"),
            ("Type 98 76 54.", "32 10", "98 76 54 32 10"),
        ] {
            let (mut desk, tools) = dictates(first, vec![]);
            desk.hears(next);
            desk.asks_about();
            desk.engine.press(WRITE);
            assert_eq!(desk.answer(), "Typed it");
            assert_eq!(text(&tools), all);
        }
    }

    #[test]
    fn who_types_twice_gets_a_space_between() {
        let (mut desk, tools) = dictates("type See you at five.", vec![]);
        desk.hears("Type Bring the tickets.");
        assert_eq!(desk.answer(), "Typed it");
        assert_eq!(text(&tools), "See you at five Bring the tickets");
    }

    /// Asked every time, nobody would like to dictate.
    #[test]
    fn what_is_certainly_no_text_is_done_without_that_question() {
        let is_done = |desk: &mut Desk, wish: Wish| {
            let (show, scenes) = Show::new();
            desk.engine.submit(&wish, show);
            desk.scenes = scenes;
            assert_eq!(desk.answer(), "A new note is open");
        };
        for words in [
            "Send it.",
            "send the message now",
            "Type a reply to Sam",
            "भेजो",
        ] {
            let (mut desk, _) = dictates(MAIL, vec![new_note()]);
            let english = (words == "भेजो").then_some("Send it.");
            is_done(&mut desk, Wish::spoken(words, english));
        }
        // Who types into the bar has the text field for texts.
        let (mut desk, _) = dictates(MAIL, vec![new_note()]);
        is_done(&mut desk, NEXT.into());
        // The mail is sent, or the person has deleted the text.
        let (mut desk, tools) = dictates(MAIL, vec![new_note()]);
        *tools.0.text.lock().unwrap() = Some(String::new());
        is_done(&mut desk, Wish::spoken(NEXT, None));
        // There is no field any more.
        let (mut desk, tools) = dictates(MAIL, vec![new_note()]);
        *tools.0.text.lock().unwrap() = None;
        is_done(&mut desk, Wish::spoken(NEXT, None));
        // Nothing was typed.
        let tools = FakeTools::saying([new_note()]);
        *tools.0.text.lock().unwrap() = Some("Hi Sam".into());
        let mut desk = Desk::with(tools, "mute");
        desk.answer();
        is_done(&mut desk, Wish::spoken(NEXT, None));
    }

    #[test]
    fn a_dictated_text_is_corrected_by_voice() {
        let (mut desk, tools) = dictates(MAIL, vec![]);
        for (words, answer, now) in [
            (
                "Replace old with new.",
                "Changed it",
                "Hi Sam, the new contract is wrong.",
            ),
            (
                "Delete the word new.",
                "Took it out",
                "Hi Sam, the contract is wrong.",
            ),
            (
                "Type Call me.",
                "Typed it",
                "Hi Sam, the contract is wrong. Call me",
            ),
            (
                "Scratch that.",
                "Took it out",
                "Hi Sam, the contract is wrong.",
            ),
        ] {
            desk.hears(words);
            assert_eq!(
                (desk.answer().as_str(), text(&tools).as_str()),
                (answer, now)
            );
        }
        // The sentence that is the last one again gets its own dot back.
        desk.hears("Start without me.");
        desk.asks_about();
        desk.engine.press(WRITE);
        desk.answer();
        let both = "Hi Sam, the contract is wrong. Start without me.";
        assert_eq!(text(&tools), both);
        // There is no battery in the text, so it can be the next sentence.
        let next = "Replace the battery with a new one.";
        desk.hears(next);
        assert_eq!(desk.asks_about(), next);
        desk.engine.press(WRITE);
        desk.answer();
        assert!(text(&tools).ends_with(next));
        assert_eq!(asked(&tools), 0);
    }

    /// Written into the letter, "Delete the word maybe" would go out with it.
    #[test]
    fn a_correction_that_finds_no_words_is_never_written() {
        for said in ["Delete the word maybe.", "Capitalize Kim."] {
            let done = vec![AiStep::Say("I changed it.".into())];
            let (mut desk, tools) = dictates(MAIL, vec![done]);
            *tools.0.no_questions.lock().unwrap() = true;
            let before = text(&tools);
            desk.hears(said);
            assert_eq!(desk.answer(), "I changed it", "{said}");
            assert_eq!(text(&tools), before, "{said}");

            let (mut desk, tools) = dictates(MAIL, vec![]);
            *tools.0.no_questions.lock().unwrap() = true;
            *tools.0.no_ai.lock().unwrap() = true;
            desk.hears(said);
            let why = desk.answer();
            assert!(why.contains("I do not find these words"), "{said}: {why}");
            assert_eq!(text(&tools), before, "{said}");
        }
    }

    /// The field can be gone when the answer comes, and then something else has the caret.
    #[test]
    fn a_text_that_was_agreed_to_goes_nowhere_else() {
        let (mut desk, tools) = dictates(MAIL, vec![]);
        desk.hears(NEXT);
        desk.asks_about();
        *tools.0.text.lock().unwrap() = Some("Password for Sam".into());
        desk.engine.press(WRITE);
        let Scene::Answer { title, it, .. } = desk.next() else {
            panic!("no answer")
        };
        assert_eq!(title, "The text from before is not there any more");
        assert_eq!(it, It::Hint);
        assert_eq!(text(&tools), "Password for Sam");
    }

    #[test]
    fn a_translation_does_not_go_on_with_a_text() {
        let (mut desk, tools) = dictates("type मैं कल आऊँगा", vec![]);
        let (show, scenes) = Show::new();
        let wish = Wish::spoken("I will bring the tickets.", None);
        let wish = wish.translated_from(Some("Hindi".into()));
        desk.engine.submit(&wish, show);
        desk.scenes = scenes;
        assert_eq!(desk.answer(), "I only caught a translation of that");
        assert_eq!((text(&tools).as_str(), asked(&tools)), ("मैं कल आऊँगा", 0));
        desk.hears("मैं टिकट लाऊँगा");
        assert_eq!(desk.asks_about(), "मैं टिकट लाऊँगा");
    }

    fn pressed(tools: &FakeTools) -> usize {
        *tools.0.pressed.lock().unwrap()
    }

    #[test]
    fn a_click_by_name_needs_no_ai() {
        let tools = FakeTools::default();
        let mut desk = Desk::with(tools.clone(), "click new note");
        assert_eq!(desk.answer(), "Pressed New note");
        assert_eq!((pressed(&tools), *tools.0.asked.lock().unwrap()), (1, 0));
    }

    /// The app in front may hold a letter of their own, and the undo keys would take the last words out of that.
    #[test]
    fn undo_that_means_what_openctrl_did_last() {
        const BY_KEY: &str = "Pressed undo";
        let after = |first: &str, then: &str, has_ai: bool| {
            let tools = FakeTools::saying([ready()]);
            *tools.0.no_ai.lock().unwrap() = !has_ai;
            *tools.0.text.lock().unwrap() = Some("abc".into());
            let mut desk = Desk::with(tools.clone(), first);
            if first.starts_with("open") {
                desk.finish(Ok(()));
            }
            desk.next();
            desk.then(then);
            (desk.answer(), desk, tools)
        };
        // No key takes these back. The AI knows what was done, and sees what is there now.
        for first in [
            "open calculator",
            "click new note",
            "press escape",
            "close window",
        ] {
            for that in ["undo that", "Undo it.", "please undo this"] {
                let (answer, _, tools) = after(first, that, true);
                assert_eq!(answer, "Ready", "{first}, {that}");
                assert!(told(&tools, 0).contains(first), "{first}, {that}");
            }
            let (answer, ..) = after(first, "undo that", false);
            assert!(answer.starts_with("I cannot take that back"), "{answer}");
            // Whoever names the key alone gets it.
            assert_eq!(after(first, "undo", true).0, BY_KEY, "{first}");
        }
        for first in [
            "type hello",
            "press delete",
            "paste",
            "new line",
            "undo",
            "redo",
        ] {
            assert_eq!(after(first, "undo that", true).0, BY_KEY, "{first}");
        }
        // Nothing was done, so they mean something of their own.
        assert_eq!(after("show me the word", "undo that", true).0, BY_KEY);
        let (_, mut desk, _) = after("open calculator", "undo", true);
        desk.then("open calculator");
        desk.finish(Ok(()));
        desk.next();
        for before in &mut lock(&desk.engine.task).before {
            before.since -= Duration::from_secs(10 * 60);
        }
        desk.then("undo that");
        assert_eq!(desk.answer(), BY_KEY, "that was long ago");
        let tools = FakeTools::default();
        assert_eq!(Desk::with(tools, "undo that").answer(), BY_KEY);
    }

    /// To take back an appointment means to delete it, and they need not say that word.
    #[test]
    fn undo_that_lets_the_ai_delete_what_was_just_made() {
        let deletes = || {
            vec![
                AiStep::Do(openctrl_core::action::Action::Press(
                    openctrl_core::screen::ControlId(4),
                )),
                AiStep::Done("It is gone".into()),
            ]
        };
        let after = |all: &[&str], replies: Vec<Vec<AiStep>>| {
            let tools = FakeTools::saying(replies);
            *tools.0.no_questions.lock().unwrap() = true;
            *tools.0.around.lock().unwrap() = vec!["Lunch with Sam".into()];
            let mut desk = Desk::with(tools.clone(), all[0]);
            for next in &all[1..] {
                desk.next();
                desk.then(next);
            }
            desk.answer();
            pressed(&tools)
        };
        let made = "make an appointment with Sam";
        let twice = || vec![new_note(), deletes(), ready(), ready()];
        assert_eq!(after(&[made, "undo that"], twice()), 2);
        assert_eq!(
            after(&["show me the notes of Sam", "undo that"], twice()),
            1
        );
        assert_eq!(after(&[made, "look at the lamp"], twice()), 1);
        // Once it is gone, the same words would delete the next one with that name.
        let again = vec![new_note(), deletes(), deletes(), ready(), ready()];
        assert_eq!(after(&[made, "undo that", "undo that"], again), 2);
    }

    /// The message is sent, and the undo keys would change something else.
    #[test]
    fn undo_that_after_return_goes_to_the_ai_unless_it_began_a_new_line() {
        for (first, answer) in [("new line", "Pressed undo"), ("press enter", "Ready")] {
            let tools = FakeTools::saying([ready()]);
            *tools.0.no_questions.lock().unwrap() = true;
            *tools.0.text.lock().unwrap() = Some("abc".into());
            let mut desk = Desk::with(tools.clone(), first);
            desk.next();
            desk.then("undo that");
            assert_eq!(desk.answer(), answer, "{first}");
        }
    }

    /// Whoever works by voice has nearly always dictated something, asked something or said it once before.
    #[test]
    fn undo_that_finds_what_openctrl_really_did_last() {
        const BY_KEY: &str = "Pressed undo";
        const REOPENED: &str = "Opened the tab again";
        let after = |all: &[&str], first: Vec<AiStep>, has_ai: bool| {
            let tools = FakeTools::saying([first, ready(), ready()]);
            *tools.0.no_ai.lock().unwrap() = !has_ai;
            *tools.0.no_questions.lock().unwrap() = true;
            *tools.0.text.lock().unwrap() = Some(String::new());
            *tools.0.is_browser.lock().unwrap() = true;
            let mut desk = Desk::with(tools.clone(), all[0]);
            for next in &all[1..] {
                desk.next();
                desk.hears(next);
            }
            let is_dictated = all.contains(&NEXT);
            assert_eq!(text(&tools).contains(NEXT), is_dictated, "{all:?}");
            desk.answer()
        };
        const NEXT: &str = "The results were good.";
        for (all, answer) in [
            (&["type hello", "close tab", "undo that"][..], REOPENED),
            (&["type hello", NEXT, "close tab", "undo that"], REOPENED),
            (&["type hello", "close tab", NEXT, "undo that"], BY_KEY),
            (&["type hello", "click new note", NEXT, "undo that"], BY_KEY),
            (&["type hello", "click new note", "undo that"], "Ready"),
            (&["type hello", "louder", "undo that"], "Ready"),
            (&["type hello", NEXT, "undo that"], BY_KEY),
            // An answer changes nothing.
            (&["close tab", "what was in it?", "undo that"], REOPENED),
            (&["close tab", "click the moon", "undo that"], REOPENED),
            // Once more, because it did not help.
            (&["click new note", "undo that", "undo that"], "Ready"),
            (&["type hello", "undo that", "undo that"], BY_KEY),
        ] {
            assert_eq!(after(all, ready(), true), answer, "{all:?}");
        }
        let twice = ["click new note", "undo that", "undo that"];
        // Also if the AI did something about it.
        assert_eq!(after(&twice, new_note(), true), "Ready");
        let answer = after(&twice, ready(), false);
        assert!(answer.starts_with("I cannot take that back"), "{answer}");
    }

    /// Nobody needs a mouse for it, and the AI has no part in it.
    #[test]
    fn the_ai_is_chosen_by_voice() {
        let tools = FakeTools::default();
        *tools.0.no_ai.lock().unwrap() = true;
        let mut desk = Desk::with(tools.clone(), "Use Claude Code.");
        assert_eq!(desk.answer(), "I think with Claude Code now");
        desk.then("codex use pannu");
        assert_eq!(desk.answer(), "I think with Codex now");
        assert_eq!(
            *tools.0.thinks_with.lock().unwrap(),
            ["Claude Code", "Codex"]
        );
        desk.then("use Cerebras");
        assert_eq!(desk.answer(), "I think with Cerebras now");
        desk.then("which AI are you using?");
        assert_eq!(desk.answer(), "I think with a fake");
        desk.then("use OpenAI");
        let Scene::Problem { title, .. } = desk.next() else {
            panic!("no problem")
        };
        assert_eq!(title, "There is no key for OpenAI yet");
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
        // This is work for the AI, and it needs one.
        desk.then("use Claude Code to write a letter");
        assert!(matches!(desk.next(), Scene::Problem { .. }));
        assert_eq!(tools.0.thinks_with.lock().unwrap().len(), 3);
    }

    /// From the next task on, and also if the AI begins while the person still speaks.
    #[test]
    fn the_effort_is_chosen_by_voice() {
        let tools = FakeTools::default();
        let mut desk = Desk::with(tools.clone(), "Set the effort to extra high.");
        assert_eq!(desk.answer(), "The effort is another one now");
        assert_eq!(*tools.0.asked.lock().unwrap(), 0, "this needs no AI");
        desk.then("tell me about the window");
        let _ = desk.next();
        desk.then("set the effort to automatic");
        assert_eq!(desk.answer(), "The effort is another one now");
        desk.then("tell me about the window");
        let _ = desk.next();
        let thought = tools.0.thought.lock().unwrap().clone();
        assert_eq!(thought, [Thought::VeryMuch, Thought::Little]);
    }

    #[test]
    fn mute_is_about_the_microphone_only_in_a_call() {
        let says = |words: &str, call: Option<Vec<String>>| {
            let tools = FakeTools::default();
            *tools.0.call.lock().unwrap() = call;
            Desk::with(tools, words).answer()
        };
        assert_eq!(says("mute", None), "The sound is off");
        let call = || Some(vec!["com.example.call".to_string()]);
        assert_eq!(says("mute", call()), "Do you mean your call or the sound?");
        assert_eq!(
            says("Unmute it.", Some(vec![])),
            "Do you mean your call or the sound?"
        );
        for words in ["unmute me", "mute myself", "mute my mic"] {
            assert_eq!(says(words, call()), "Do you mean your call or the sound?");
        }
        assert_eq!(says("mute the sound", call()), "The sound is off");
        assert_eq!(says("louder", call()), "Louder");
    }

    /// To look for the file costs half a minute, and openctrl knows where it is.
    #[test]
    fn the_screenshot_that_it_took_opens_without_the_ai() {
        let looks = || vec![AiStep::Say("I looked for it.".into())];
        let tools = FakeTools::saying([looks()]);
        let mut desk = Desk::with(tools.clone(), "take a screenshot");
        desk.answer();
        desk.hears("open the screenshot");
        assert_eq!(desk.answer(), "The screenshot is open");
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
        // The person can have taken one, and that is for the AI to find.
        let tools = FakeTools::saying([looks()]);
        let mut desk = Desk::with(tools.clone(), "open the screenshot");
        assert_eq!(desk.answer(), "I looked for it");
        // Without an AI, openctrl says why.
        let tools = FakeTools::saying([looks()]);
        *tools.0.no_ai.lock().unwrap() = true;
        let mut desk = Desk::with(tools, "open the screenshot");
        let end = desk.next();
        assert!(
            matches!(&end, Scene::Problem { text, .. } if text == "I have not taken one."),
            "{end:?}"
        );
    }

    /// A brighter display makes the photo look finished, and it is as dark as before.
    #[test]
    fn it_is_the_photo_that_was_spoken_of() {
        let says = |text: &str| vec![AiStep::Say(text.into())];
        let replies = || [says("Here it is."), says("One step."), says("One more.")];
        let photo = "show me the photo of the garden";
        let mut desk = Desk::with(FakeTools::saying(replies()), photo);
        desk.answer();
        for (words, answer) in [
            ("Make it brighter.", "One step"),
            ("make it a bit darker", "One more"),
            ("make the screen brighter", "The display is brighter"),
            ("make it darker", "The display is darker"),
        ] {
            desk.hears(words);
            assert_eq!(desk.answer(), answer, "{words}");
        }
        // After a while, nobody thinks of the photo any more.
        let mut desk = Desk::with(FakeTools::saying(replies()), photo);
        desk.answer();
        lock(&desk.engine.task).before.last_mut().unwrap().since -= Duration::from_secs(6 * 60);
        desk.hears("make it brighter");
        assert_eq!(desk.answer(), "The display is brighter");
        for first in ["what is the capital of France?", "play the video of Sam"] {
            let mut desk = Desk::with(FakeTools::saying(replies()), first);
            desk.answer();
            desk.hears("make it brighter");
            assert_eq!(desk.answer(), "The display is brighter", "{first}");
        }
        // Without an AI, the display is better than nothing.
        let tools = FakeTools::saying(replies());
        let mut desk = Desk::with(tools.clone(), photo);
        desk.answer();
        *tools.0.no_ai.lock().unwrap() = true;
        desk.hears("make it brighter");
        assert_eq!(desk.answer(), "The display is brighter");
    }

    /// Everything around the AI has to pass this on.
    #[test]
    fn an_ai_that_can_see_gets_a_picture() {
        for sees in [true, false] {
            let tools = FakeTools::saying([vec![AiStep::Say("A cat".into())]]);
            *tools.0.sees.lock().unwrap() = sees;
            let mut desk = Desk::with(tools.clone(), "what is in this photo?");
            desk.answer();
            assert_eq!(*tools.0.pictures.lock().unwrap() > 0, sees);
        }
    }

    #[test]
    fn if_nothing_has_that_name_the_ai_gets_the_words() {
        let tools = FakeTools::saying([new_note()]);
        let mut desk = Desk::with(tools.clone(), "click the pink elephant");
        assert_eq!(desk.answer(), "A new note is open");
        assert_eq!((pressed(&tools), *tools.0.asked.lock().unwrap()), (1, 1));
        assert!(told(&tools, 0).contains("click the pink elephant"));
    }

    #[test]
    fn without_an_ai_it_says_what_helps() {
        let tools = FakeTools::default();
        *tools.0.no_ai.lock().unwrap() = true;
        for (words, help) in [
            ("click pink elephant", "pink elephant"),
            ("select pink elephant", "to choose"),
            ("replace five with six", "where the caret is"),
        ] {
            *tools.0.text.lock().unwrap() = Some("Hi Sam".into());
            let said = Desk::with(tools.clone(), words).next();
            let said = format!("{said:?}");
            assert!(said.contains(help), "{said}");
            // Somebody without a mouse cannot do anything else.
            assert!(said.contains("“show numbers”"), "{said}");
        }
        let numbers = Desk::with(FakeTools::default(), "show numbers").next();
        assert!(matches!(numbers, Scene::Numbers(places) if places.len() == 3));
    }

    #[test]
    fn if_the_window_holds_more_than_the_list_it_says_so() {
        let tools = FakeTools::saying([new_note()]);
        *tools.0.cut.lock().unwrap() = true;
        *tools.0.no_ai.lock().unwrap() = true;
        let said = Desk::with(tools.clone(), "click pink elephant").answer();
        assert!(said.contains("more here than I can list"), "{said}");
        // An AI scrolls by itself.
        *tools.0.no_ai.lock().unwrap() = false;
        let scene = Desk::with(tools.clone(), "click pink elephant").after_the_pause();
        assert!(matches!(scene, Scene::Done { .. }), "{scene:?}");
    }

    /// The person adds something while a click has turned into a task.
    #[test]
    fn a_click_that_the_ai_takes_over_hears_what_is_added() {
        let tools = FakeTools::saying([new_note(), new_note()]);
        let thinks = tools.clone();
        let thinking = thinks.0.thinking.lock().unwrap();
        let mut desk = Desk::with(tools.clone(), "click pink elephant");
        while *tools.0.asked.lock().unwrap() == 0 {
            std::thread::yield_now();
        }
        desk.engine.wait();
        assert!(desk.engine.add(&"no, the new note".into()));
        drop(thinking);
        assert!(matches!(desk.after_the_pause(), Scene::Done { .. }));
        assert_eq!(*tools.0.asked.lock().unwrap(), 2);
    }

    #[test]
    fn a_number_presses_what_it_stands_on() {
        let tools = FakeTools::default();
        let mut desk = Desk::with(tools.clone(), "show numbers");
        let Scene::Numbers(places) = desk.next() else {
            panic!("no numbers")
        };
        // The text between them has none.
        let lines: Vec<_> = places.iter().map(|place| place.y).collect();
        assert_eq!(lines, [100.0, 300.0, 400.0]);
        desk.then("two");
        assert_eq!(desk.answer(), "Pressed Light");
        assert_eq!((pressed(&tools), *tools.0.asked.lock().unwrap()), (1, 0));
        // The numbers have left. Now it is only a number.
        desk.then("one");
        desk.next();
        assert_eq!(pressed(&tools), 1);
    }

    /// The second number belongs to the finer grid, and not to the one before.
    #[test]
    fn two_numbers_of_the_grid_click_where_nothing_has_a_name() {
        let tools = FakeTools::default();
        let mut desk = Desk::with(tools.clone(), "show the grid");
        let Scene::Numbers(coarse) = desk.next() else {
            panic!("no grid")
        };
        desk.then("nine");
        let Scene::Numbers(fine) = desk.next() else {
            panic!("no finer grid")
        };
        assert!((fine[0].x - coarse[8].x).abs() < 70.0);
        desk.then("2");
        assert_eq!(desk.answer(), "Clicked there");
        let clicked = *tools.0.clicked.lock().unwrap();
        assert_eq!(clicked, Some((fine[1].x, fine[1].y)));
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
    }

    #[test]
    fn a_number_that_left_the_screen_presses_nothing() {
        let tools = FakeTools::default();
        let mut desk = Desk::with(tools.clone(), "show numbers");
        desk.next();
        desk.engine.numbers_left();
        desk.then("two");
        desk.next();
        assert_eq!((pressed(&tools), *tools.0.asked.lock().unwrap()), (0, 1));
    }

    #[test]
    fn deleting_by_number_asks_like_everything_else() {
        let tools = FakeTools::default();
        let mut desk = Desk::with(tools.clone(), "show numbers");
        desk.next();
        desk.then("number three");
        assert!(matches!(desk.next(), Scene::Question { .. }));
        assert_eq!(pressed(&tools), 0);
    }

    #[test]
    fn numbers_do_not_stand_in_the_way_of_anything_else() {
        let tools = FakeTools::default();
        let mut desk = Desk::with(tools.clone(), "show numbers");
        desk.next();
        desk.then("stop");
        assert_eq!(desk.answer(), "Left as it is");
        desk.then("show numbers");
        assert!(matches!(desk.next(), Scene::Numbers(_)));
        // There are only three.
        desk.then("four");
        desk.next();
        assert_eq!(pressed(&tools), 0);
        desk.then("show numbers");
        desk.next();
        desk.then("open calculator");
        desk.finish(Ok(()));
        assert_eq!(desk.answer(), "Opened Calculator");
    }

    fn told(tools: &FakeTools, request: usize) -> String {
        tools.0.told.lock().unwrap()[request].clone()
    }

    /// People stop between two sentences, and then the second one is a command of its own.
    #[test]
    fn a_command_goes_on_from_the_ones_before() {
        let says = |text: &str| vec![AiStep::Say(text.into())];
        let tools = FakeTools::saying([says("It is -5"), says("It is 6"), says("It is 28")]);
        let mut desk = Desk::with(tools.clone(), "18 - 23");
        assert_eq!(desk.answer(), "It is -5");
        desk.then("add 11 to the answer");
        assert_eq!(desk.answer(), "It is 6");
        desk.then("and 22 to that");
        assert_eq!(desk.answer(), "It is 28");

        let first = told(&tools, 0);
        assert!(first.starts_with("18 - 23\n\nToday is "), "{first}");
        assert!(first.contains("\nIt cost $0.00 today.\n\n"), "{first}");
        let second = told(&tools, 1);
        assert!(
            second.contains("- \"18 - 23\": you answered it\n"),
            "{second}"
        );
        assert!(
            second.contains("What I want now: add 11 to the answer\n"),
            "{second}"
        );
        // There was a text on the screen that the answer may come from.
        assert!(second.contains("\"18 - 23\"\n| It is -5\n"), "{second}");
        let third = told(&tools, 2);
        let places = ["| It is -5", "\"add 11 to the answer\"\n| It is 6"];
        let places = places.map(|part| third.find(part).expect(part));
        assert!(places.is_sorted(), "{third}");
    }

    #[test]
    fn a_command_knows_what_was_opened_stopped_and_added_before() {
        let tools = FakeTools::saying([new_note(), new_note(), new_note()]);
        let mut desk = Desk::with(tools.clone(), "open calculator");
        desk.finish(Ok(()));
        desk.then("open studio");
        desk.engine.press(Action::Choose(2));
        let thinking = tools.0.thinking.lock().unwrap();
        desk.then("make a new note");
        while *tools.0.asked.lock().unwrap() == 0 {
            std::thread::yield_now();
        }
        assert!(desk.engine.add(&"called plan".into()));
        drop(thinking);
        desk.answer();
        desk.then("one more");
        desk.answer();
        let told = tools.0.told.lock().unwrap().last().unwrap().clone();
        for part in [
            "\"open calculator\": done, \"Opened Calculator\"",
            "\"open studio\": not finished",
            "\"make a new note called plan\": done",
            "| A new note is open",
        ] {
            assert!(told.contains(part), "{part}\n{told}");
        }
    }

    #[test]
    fn what_was_said_long_ago_or_before_many_others_is_over() {
        let mut task = Task::default();
        for number in 1..=MOST_BEFORE + 1 {
            task.wish = Some(number.to_string().into());
            task.over(End::Done("".into()));
        }
        let words = |before: Vec<Earlier>| -> Vec<_> {
            before
                .into_iter()
                .map(|earlier| earlier.wish.words)
                .collect()
        };
        let now = SystemTime::now();
        let known = words(task.just_before(now));
        assert_eq!((known.len(), &known[0][..]), (MOST_BEFORE, "2"));
        let later = task.just_before(now + STILL_MEANT / 2);
        assert_eq!(later.len(), MOST_BEFORE);
        assert!(later[0].ago >= STILL_MEANT / 2);
        assert!(task.just_before(now + STILL_MEANT).is_empty());
        // The clock was set back, so nobody knows how long ago it was.
        assert!(task.just_before(now - STILL_MEANT).is_empty());
    }

    #[test]
    fn a_person_can_begin_anew() {
        let says = |text: &str| vec![AiStep::Say(text.into())];
        let tools = FakeTools::saying([says("It is -5"), says("It is 6")]);
        let mut desk = Desk::with(tools.clone(), "18 - 23");
        desk.answer();
        desk.then("forget that");
        assert_eq!(desk.answer(), "Forgotten. We start afresh");
        desk.then("add 11 to the answer");
        desk.answer();
        assert!(!told(&tools, 1).contains("18 - 23"));
    }

    /// Going on after a problem is still the same command.
    #[test]
    fn a_command_that_went_on_counts_once() {
        let tools = FakeTools::saying([vec![press()], new_note(), new_note()]);
        *tools.0.price.lock().unwrap() = 1.0;
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert!(matches!(desk.next(), Scene::Problem { fix: Some(_), .. }));
        *tools.0.price.lock().unwrap() = 0.0;
        desk.engine.press(Action::Fix);
        desk.answer();
        desk.then("one more");
        desk.answer();
        let told = tools.0.told.lock().unwrap().last().unwrap().clone();
        assert_eq!(told.matches("- \"make a new note\"").count(), 1, "{told}");
        assert!(!told.contains("not finished"), "{told}");
    }

    /// One step is done, and then the service refuses the key.
    fn broken_off(more: impl IntoIterator<Item = Vec<AiStep>>) -> (Desk, FakeTools) {
        use openctrl_core::ai::AiTrouble;
        let tools = FakeTools::saying([vec![press()]]);
        {
            let mut replies = tools.0.replies.lock().unwrap();
            replies.push_back(Err(AiTrouble::KeyRefused));
            replies.extend(more.into_iter().map(Ok));
        }
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert!(matches!(desk.next(), Scene::Problem { .. }));
        assert_eq!(pressed(&tools), 1);
        (desk, tools)
    }

    fn ready() -> Vec<AiStep> {
        vec![AiStep::Say("Ready".into())]
    }

    /// Everything that was done is in there. Whoever is asked anew would do it twice.
    fn is_the_same_talk(told: &str) -> bool {
        told.starts_with("make a new note") && !told.contains("asked for before")
    }

    #[test]
    fn a_task_goes_on_as_soon_as_nothing_is_in_the_way() {
        let (mut desk, tools) = broken_off([ready(), ready()]);
        *tools.0.cannot_stop.lock().unwrap() = true;
        for _ in 0..2 {
            desk.then("go on");
            assert!(matches!(desk.next(), Scene::Problem { .. }));
        }
        *tools.0.cannot_stop.lock().unwrap() = false;
        desk.then("go on");
        assert_eq!(desk.answer(), "Ready");
        let last = told(&tools, 2);
        assert!(is_the_same_talk(&last), "{last}");
        // And it is one command, not three.
        desk.then("one more");
        desk.answer();
        let last = told(&tools, 3);
        assert_eq!(last.matches("- \"make a new note\"").count(), 1, "{last}");
    }

    /// Whoever says something else instead of "go on" has the AI know what is done, too.
    #[test]
    fn what_was_done_is_known_also_if_it_could_not_go_on() {
        let (mut desk, tools) = broken_off([ready()]);
        *tools.0.cannot_stop.lock().unwrap() = true;
        desk.then("go on");
        desk.next();
        *tools.0.cannot_stop.lock().unwrap() = false;
        desk.then("do the rest of it");
        desk.answer();
        let last = told(&tools, 2);
        assert!(
            last.contains("What I want now: do the rest of it"),
            "{last}"
        );
        assert!(last.contains("(this was done before it ended)"), "{last}");
        assert!(last.contains("New note"), "{last}");
    }

    /// The message about a password says that one can open an app first.
    #[test]
    fn a_short_command_in_between_does_not_end_the_task() {
        let between: [fn(&mut Desk); 5] = [
            |desk| {
                desk.then("open calculator");
                desk.finish(Ok(()));
                desk.answer();
            },
            |desk| {
                desk.then("mute");
                desk.answer();
                desk.then("stop");
                desk.answer();
            },
            |desk| {
                desk.then("show numbers");
                desk.next();
            },
            |desk| {
                desk.then("open studio");
                desk.next();
            },
            |desk| {
                desk.then("open file:///etc/hosts");
                assert!(matches!(desk.next(), Scene::Problem { .. }));
            },
        ];
        for between in between {
            let (mut desk, tools) = broken_off([ready(), ready()]);
            between(&mut desk);
            desk.then("go on");
            assert_eq!(desk.answer(), "Ready");
            let last = told(&tools, 2);
            assert!(is_the_same_talk(&last), "{last}");
            desk.then("one more");
            desk.answer();
            let last = told(&tools, 3);
            assert_eq!(last.matches("- \"make a new note\"").count(), 1, "{last}");
            assert!(!last.contains("\"make a new note\": not"), "{last}");
        }
    }

    /// "Try again" is about what they have just said, and not about a mail that they wanted to write before.
    #[test]
    fn try_again_means_the_short_command_that_did_not_work() {
        let (mut desk, tools) = broken_off([ready()]);
        desk.then("open calculator");
        desk.finish(Err("It is broken.".into()));
        assert!(matches!(desk.next(), Scene::Problem { .. }));
        for again in ["try again", "Retry."] {
            desk.then(again);
            assert_eq!(desk.shown(), ["working: Opening Calculator"], "{again}");
            desk.finish(Err("It is broken.".into()));
            desk.next();
        }
        desk.then("one more time");
        desk.finish(Ok(()));
        assert_eq!(desk.answer(), "Opened Calculator");
        assert_eq!(desk.opened().len(), 4);
        assert_eq!(
            *tools.0.asked.lock().unwrap(),
            2,
            "nobody needs an AI for that"
        );
        // While something opens, they mean the task that waits, and not what failed before it.
        desk.then("open calculator");
        desk.finish(Err("It is broken.".into()));
        desk.next();
        desk.then("open calculator");
        desk.then("try again");
        desk.finish(Ok(()));
        assert_eq!(desk.answer(), "Ready");
        assert_eq!(desk.opened().len(), 6);
        // What failed last night is over.
        for before in &mut lock(&desk.engine.task).before {
            before.since -= Duration::from_secs(9 * 60 * 60);
        }
        assert_eq!(lock(&desk.engine.task).what_failed(), None);
        let (mut desk, tools) = broken_off([ready()]);
        desk.then("open calculator");
        desk.finish(Ok(()));
        desk.next();
        // It worked, so now these words can only mean the task.
        desk.then("try again");
        assert_eq!(desk.answer(), "Ready");
        assert!(is_the_same_talk(&told(&tools, 2)));
    }

    #[test]
    fn try_again_means_a_click_that_did_not_work_too() {
        let tools = FakeTools::default();
        *tools.0.unreadable.lock().unwrap() = true;
        let mut desk = Desk::with(tools.clone(), "click new note");
        assert!(matches!(desk.next(), Scene::Problem { .. }));
        *tools.0.unreadable.lock().unwrap() = false;
        desk.then("try again");
        desk.next();
        assert_eq!(pressed(&tools), 1);
        // Now it worked, and a second note is not what they want.
        assert_eq!(lock(&desk.engine.task).what_failed(), None);
    }

    /// Or two more mails are deleted than they said, or the same message goes out twice.
    #[test]
    fn try_again_does_not_repeat_what_may_have_been_done() {
        let perhaps = |desk: &mut Desk, tools: &FakeTools, times: usize| {
            for again in ["try again", "one more time"] {
                desk.then(again);
                assert_eq!(desk.answer(), PERHAPS_DONE);
                assert_eq!(pressed(tools), times, "{again}");
            }
        };
        // The app says that it does not know what came of it.
        let (mut desk, tools) = broken_off([ready()]);
        *tools.0.unclear.lock().unwrap() = true;
        let before = pressed(&tools);
        desk.then("click new note");
        desk.next();
        perhaps(&mut desk, &tools, before + 1);
        // Whoever says the command itself means it, and the task from before is still there.
        desk.then("click new note");
        desk.next();
        assert_eq!(pressed(&tools), before + 2);
        desk.then("go on");
        assert_eq!(desk.answer(), "Ready");

        // Another app came to the front after the first of three.
        let tools = FakeTools::default();
        *tools.0.text.lock().unwrap() = Some("abc".into());
        *tools.0.covered_after.lock().unwrap() = Some(1);
        let mut desk = Desk::with(tools.clone(), "press delete three times");
        assert_eq!(desk.answer(), "Calendar came to the front");
        perhaps(&mut desk, &tools, 1);

        // What was dictated may stand there already.
        let (mut desk, tools) = dictates(MAIL, vec![]);
        *tools.0.no_questions.lock().unwrap() = true;
        *tools.0.unclear.lock().unwrap() = true;
        desk.hears(NEXT);
        desk.next();
        let written = text(&tools);
        assert!(written.ends_with(NEXT), "{written}");
        desk.then("try again");
        assert_eq!(desk.answer(), PERHAPS_DONE);
        assert_eq!(text(&tools), written);
        // The next morning nobody means that any more.
        assert!(lock(&desk.engine.task).is_done_perhaps());
        for before in &mut lock(&desk.engine.task).before {
            before.since -= Duration::from_secs(9 * 60 * 60);
        }
        assert!(!lock(&desk.engine.task).is_done_perhaps());

        // The fault may have come after the step.
        let tools = FakeTools::default();
        *tools.0.text.lock().unwrap() = Some("abc".into());
        *tools.0.has_a_fault.lock().unwrap() = true;
        let mut desk = Desk::with(tools.clone(), "press delete three times");
        assert!(matches!(desk.next(), Scene::Problem { .. }));
        perhaps(&mut desk, &tools, 1);
    }

    #[test]
    fn go_on_means_the_task_also_after_something_that_did_not_work() {
        let (mut desk, tools) = broken_off([ready()]);
        desk.then("open calculator");
        desk.finish(Err("It is broken.".into()));
        desk.next();
        desk.then("go on");
        assert_eq!(desk.answer(), "Ready");
        assert!(is_the_same_talk(&told(&tools, 2)));
    }

    /// The film stands still because of the last command, and the task stopped long before.
    #[test]
    fn continue_after_a_pause_is_about_the_music() {
        for word in ["Continue.", "resume", "keep playing"] {
            let (mut desk, tools) = broken_off([ready()]);
            for said in ["pause the music", word] {
                desk.hears(said);
                assert_eq!(desk.answer(), "Pressed play or pause", "{word}");
            }
            // The task is still there for whoever means that.
            desk.hears("go on");
            assert_eq!(desk.answer(), "Ready", "{word}");
            assert!(is_the_same_talk(&told(&tools, 2)), "{word}");
        }
        // Something else came in between, or the same key would stop what plays already.
        for (between, plays) in [(Some("mute the sound"), false), (None, true)] {
            let (mut desk, tools) = broken_off([ready()]);
            desk.hears("pause the music");
            desk.answer();
            if let Some(between) = between {
                desk.hears(between);
                desk.answer();
            }
            *desk.engine.system.plays.lock().unwrap() = plays;
            desk.hears("continue");
            assert_eq!(desk.answer(), "Ready", "{between:?}");
            assert!(is_the_same_talk(&told(&tools, 2)));
        }
        // Nobody thinks of yesterday's music.
        let (mut desk, tools) = broken_off([ready()]);
        desk.hears("pause the music");
        desk.answer();
        lock(&desk.engine.task).before.last_mut().unwrap().since -= 2 * STILL_MEANT;
        desk.hears("continue");
        assert_ne!(desk.answer(), "Pressed play or pause");
        drop(tools);
    }

    #[test]
    fn continue_is_not_about_the_music_while_a_task_runs() {
        let tools = FakeTools::saying(vec![new_note()]);
        let mut desk = Desk::with(tools.clone(), "pause the music");
        desk.answer();
        let thinking = tools.0.thinking.lock().unwrap();
        desk.hears("make a new note");
        while *tools.0.asked.lock().unwrap() == 0 {
            std::thread::yield_now();
        }
        let wish = Wish::spoken("continue", None);
        assert!(!lock(&desk.engine.task).is_about_what_plays(&wish));
        drop(thinking);
        eventually(|| *tools.0.pressed.lock().unwrap() == 1);
    }

    /// The first "okay" of the morning is not about the mail of last night.
    #[test]
    fn a_yes_the_next_morning_starts_nothing() {
        let (mut desk, tools) = broken_off([ready()]);
        assert!(desk.engine.asked_back());
        for before in &mut lock(&desk.engine.task).before {
            before.since -= Duration::from_secs(9 * 60 * 60);
        }
        assert!(!desk.engine.asked_back());
        // Whoever says what they mean gets it, also after the night.
        desk.then("go on");
        assert_eq!(desk.answer(), "Ready");
        assert!(is_the_same_talk(&told(&tools, 2)));

        let (mut desk, tools) = broken_off([ready()]);
        for before in &mut lock(&desk.engine.task).before {
            before.since -= Duration::from_secs(9 * 60 * 60);
        }
        desk.then("yes");
        desk.answer();
        assert!(!is_the_same_talk(&told(&tools, 2)));
    }

    /// Otherwise the same request sends the same message once more.
    #[test]
    fn after_a_fault_the_next_request_knows_what_was_done() {
        let tools = FakeTools::saying([vec![press()], new_note()]);
        *tools.0.has_a_fault.lock().unwrap() = true;
        let mut desk = Desk::with(tools.clone(), "make a new note");
        assert!(
            matches!(desk.next(), Scene::Problem { title, .. } if title == "Something went wrong")
        );
        assert_eq!(pressed(&tools), 1);
        // "Try again" does not do all of it anew either.
        assert_eq!(lock(&desk.engine.task).what_failed(), None);
        desk.then("make a new note");
        desk.answer();
        let last = told(&tools, 1);
        for part in [
            "further down is what was done of it",
            "New note",
            "may have been done",
        ] {
            assert!(last.contains(part), "{part}\n{last}");
        }
    }

    #[test]
    fn it_goes_on_after_the_app_that_opens() {
        let (mut desk, tools) = broken_off([ready()]);
        desk.then("open calculator");
        let opens = desk.engine.system.then.lock().unwrap().take().unwrap();
        desk.then("go on");
        opens(Ok(()));
        assert_eq!(desk.answer(), "Ready");
        assert!(is_the_same_talk(&told(&tools, 2)));
    }

    /// Then "go on" can mean the new one, and only the AI can tell.
    #[test]
    fn another_task_takes_the_place_of_the_one_before() {
        let (mut desk, tools) = broken_off([ready(), ready()]);
        desk.then("add a title");
        desk.answer();
        desk.then("go on");
        desk.answer();
        let last = told(&tools, 3);
        assert!(last.contains("What I want now: go on"), "{last}");
        assert!(last.contains("(this was done before it ended)"), "{last}");
    }

    #[test]
    fn who_wants_nothing_more_of_it_is_not_asked_again() {
        let (mut desk, tools) = broken_off([ready()]);
        desk.then("forget it");
        desk.answer();
        desk.then("go on");
        desk.answer();
        assert!(told(&tools, 2).starts_with("go on"));
    }

    /// It has sent the message already, and "now the title" must not send it once more.
    #[test]
    fn a_new_command_knows_what_the_one_that_it_ends_has_done() {
        use openctrl_core::ai::AiTrouble;
        let tools = FakeTools::saying([vec![press()]]);
        {
            let mut replies = tools.0.replies.lock().unwrap();
            let busy = AiTrouble::Wait(Duration::from_secs(30), "Busy.".into());
            replies.extend([Err(busy), Ok(ready())]);
        }
        let mut desk = Desk::with(tools.clone(), "make a new note");
        while tools.0.replies.lock().unwrap().len() > 1 {
            std::thread::yield_now();
        }
        desk.then("now the title");
        desk.answer();
        let last = tools.0.told.lock().unwrap().last().unwrap().clone();
        assert!(last.contains("What I want now: now the title"), "{last}");
        assert!(
            last.contains("\"make a new note\": not finished, and further down"),
            "{last}"
        );
        assert!(last.contains("(this was done before it ended)"), "{last}");
    }

    #[test]
    fn an_answer_in_words_reaches_the_task() {
        let ask = AiStep::Ask("What should it be called?".into(), vec![]);
        let tools = FakeTools::saying([vec![ask], new_note()]);
        let mut desk = Desk::with(tools, "make a new note");
        assert!(matches!(desk.next(), Scene::Question { write: true, .. }));
        desk.engine.answer(&"Shopping".into());
        assert!(matches!(desk.next(), Scene::Done { .. }));
    }

    #[test]
    fn a_stop_that_is_said_to_a_question_is_no_name() {
        for (wish, end) in [
            (Wish::spoken("Stop.", None), "Stopped"),
            (Wish::spoken("நிறுத்து", Some("Stop it.")), "Stopped"),
            (Wish::spoken("போதும்", Some("Enough.")), "Stopped"),
            (Wish::spoken("बस, रुको", None), "Stopped"),
            (Wish::spoken("Never mind.", None), "Stopped"),
            ("Stop".into(), "A new note is open"),
            // "Not needed" and "just two" are answers.
            (
                Wish::spoken("வேண்டாம்", Some("No need.")),
                "A new note is open",
            ),
            (
                Wish::spoken("बस दो", Some("Just two.")),
                "A new note is open",
            ),
            (Wish::spoken("vendam", None), "A new note is open"),
        ] {
            let ask = AiStep::Ask("What should it be called?".into(), vec![]);
            let tools = FakeTools::saying([vec![ask], new_note()]);
            let mut desk = Desk::with(tools, "make a new note");
            assert!(matches!(desk.next(), Scene::Question { .. }));
            desk.engine.answer(&Wish::spoken("One moment.", None));
            desk.engine.answer(&wish);
            assert_eq!(desk.answer(), end);
        }
    }

    #[test]
    fn commands_for_the_computer_need_no_ai() {
        let tools = FakeTools::default();
        *tools.0.no_ai.lock().unwrap() = true;
        // Nor the permission that only the stop keys need: it is over before anybody could press them.
        *tools.0.cannot_stop.lock().unwrap() = true;
        let mut desk = Desk::with(tools.clone(), "mute");
        assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "The sound is off"));
        assert_eq!(*tools.0.pressed.lock().unwrap(), 1);

        let mut desk = Desk::with(tools.clone(), "put this window on the left");
        assert!(matches!(desk.first(), Scene::Working(_)));
        assert!(
            matches!(desk.next(), Scene::Done { text, .. } if text == "The window is on the left")
        );
        let mut desk = Desk::with(tools.clone(), "side by side");
        assert!(matches!(desk.next(), Scene::Answer { .. }));
        assert_eq!(*tools.0.pressed.lock().unwrap(), 2);
        assert_eq!(*tools.0.asked.lock().unwrap(), 0);
    }

    #[test]
    fn suggests_commands_for_the_computer_after_the_apps() {
        let desk = Desk::submit("open calculator");
        let suggested = |text: &str| {
            let found = desk.engine.suggest(text).into_iter();
            let short = found.map(|s| (s.label, s.text, s.likely));
            short.collect::<Vec<_>>()
        };
        let both = |label: &str, likely| (label.to_string(), label.to_string(), likely);
        assert_eq!(suggested("mu"), [both("Mute the sound", true)]);
        // What the words mean already comes first, or Return would do something else.
        assert_eq!(
            suggested("mute"),
            [("Mute".to_string(), "mute".to_string(), true)]
        );
        let closing = suggested("close calculator");
        assert_eq!(closing[0].0, "Close calculator");
        let app = (
            "Open Photo Studio".to_string(),
            "open Photo Studio".to_string(),
            true,
        );
        assert_eq!(suggested("ph"), [app]);
    }

    #[test]
    fn suggests_apps_and_the_website_that_was_typed() {
        let desk = Desk::submit("open calculator");
        let suggested = |text: &str| {
            let found = desk.engine.suggest(text).into_iter();
            let short = found.map(|s| (s.label, s.note, s.text, s.likely));
            short.collect::<Vec<_>>()
        };
        let app = |name: &str, likely| {
            let text = format!("open {name}");
            (format!("Open {name}"), "App".to_string(), text, likely)
        };
        assert_eq!(suggested("cal"), [app("Calculator", true)]);
        assert_eq!(
            suggested("studio"),
            [app("Photo Studio", false), app("Sound Studio", false)]
        );
        let site = suggested("example.com/a");
        assert_eq!(site[0].0, "Open example.com");
        assert_eq!(site[0].2, "example.com/a");
        assert!(suggested("reply to Sam").is_empty());
    }
}
