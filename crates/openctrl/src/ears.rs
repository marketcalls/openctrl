//! Knows when to listen, and does it on a thread of its own: watches the keys for speech, and connects the microphone, the
//! recognizer and the field.

use crate::home;
use crate::models::{Models, language};
use crate::services::Store;
use crate::speech_service;
use crate::tools;
use crate::voice;
use crate::voice::filming::with_my_voice;
use crate::voice::names::Names;
use crate::voice::player::OwnPlayer;
use crate::voice::{
    Body, Carried, Ended, Microphone, Place, Recognizer, listen, listen_on, missed, next_or_name,
    no_sound, password, problem,
};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use openctrl_cloud_speech::{Before, Service};
use openctrl_core::dictation::{Dictation, Ending, Field, Refused};
use openctrl_core::hold::{Cancel, Change, HoldKey};
use openctrl_core::name;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Desktop, Signal};
use openctrl_core::settings::{Settings, SpeechBy};
use openctrl_desktop::apps;
use openctrl_desktop::hold::{CHOICES, HoldWatch};
use openctrl_desktop::microphone::{self, Event, Permission, Trouble};
use openctrl_desktop::permissions;
use openctrl_desktop::session::{self, StayAwake};
use openctrl_desktop::stop::StopWatch;
use openctrl_speech::{Heard, Installed, Language, Speech};
use openctrl_ui::{Aim, Ears, Films, Moment, RunningFilm};
use std::any::Any;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Whoever pressed the key so long ago may have let go of it.
const STALE: Duration = Duration::from_secs(1);
/// A key that is still down after this is being held. That takes a quarter of a second to notice.
const TAP: Duration = Duration::from_millis(300);
/// The system did not let openctrl watch the keys, such as before the person allowed it.
const TRY_AGAIN: Duration = Duration::from_secs(5);
/// The system can take the keys away at any time without a word.
const LOOK_AGAIN: Duration = Duration::from_secs(60);
/// What breaks sooner than this after it began breaks every time.
const WORKED: Duration = Duration::from_secs(20);
/// How often to ask whether the computer is locked.
const STILL_LOCKED: Duration = Duration::from_millis(250);
/// The same behind the lock, which can take all night, and whether the microphone is back.
const UNLOCKED: Duration = Duration::from_secs(1);
/// The bar opens and wants the microphone within this, or it does not want to.
const TAKES_OVER: Duration = Duration::from_secs(3);
/// So long it waits for a microphone that went away, such as a headset that needs power.
const BACK: Duration = Duration::from_secs(5 * 60);

pub struct RealEars {
    /// Whether the person speaks to the bar without a key, also while nothing can hear them.
    is_wanted: Arc<AtomicBool>,
    router: Router,
    orders: Sender<Order>,
    moments: RefCell<Option<UnboundedReceiver<(Aim, Moment)>>>,
}

enum Order {
    Begin {
        key: HoldKey,
        changes: Receiver<Change>,
        since: Instant,
    },
    /// Without a key, for the bar.
    HandsFree {
        /// Otherwise it is only because the bar has opened.
        asked: bool,
        changes: Receiver<Change>,
        number: u64,
    },
    /// The settings or the models have changed.
    Look,
    /// Someone wants to delete the model that is in use. Dropping the sender says that it is free.
    LetGo(Sender<()>),
}

/// For the settings window.
#[derive(Clone)]
pub struct Orders(Sender<Order>);

impl Orders {
    /// After every change of the settings and the models.
    pub fn look(&self) {
        let _ = self.0.send(Order::Look); // without the thread there is nobody to listen anyway
    }

    /// Blocks until the files of the models are free.
    pub fn let_go(&self) {
        let (done, wait) = channel();
        let _ = self.0.send(Order::LetGo(done));
        let _ = wait.recv();
    }
}

impl RealEars {
    /// `folder` holds the settings.
    pub fn start(
        folder: PathBuf,
        models: Models,
        before: Before,
        films: Arc<dyn Films>,
    ) -> (RealEars, Orders) {
        let (orders, received) = channel();
        let (show, moments) = unbounded();
        let router = Router::default();
        let ears = RealEars {
            is_wanted: Arc::default(),
            router: router.clone(),
            orders: orders.clone(),
            moments: RefCell::new(Some(moments)),
        };
        let mine = orders.clone();
        let run = move || {
            let listener = Listener {
                known_language: before.code(),
                before,
                folder,
                models,
                films,
                router,
                orders: mine,
                show,
                speech: None,
                microphone: Arc::default(),
                keys: Vec::new(),
                watch: None,
                names: Names::new(apps::installed),
                waits_with: None,
                carried: None,
                asked: false,
            };
            listener.run(&received);
        };
        if let Err(error) = thread::Builder::new().name("voice".into()).spawn(run) {
            eprintln!("openctrl cannot listen: {error}");
        }
        (ears, Orders(orders))
    }

    pub fn is_wanted(&self) -> Arc<AtomicBool> {
        self.is_wanted.clone()
    }
}

impl Ears for RealEars {
    fn moments(&self) -> Option<UnboundedReceiver<(Aim, Moment)>> {
        self.moments.borrow_mut().take()
    }

    fn listen(&self, asked: bool) {
        self.is_wanted.store(true, Ordering::Relaxed);
        if let Some(order) = self.router.hands_free(asked) {
            let _ = self.orders.send(order); // without the thread there is nobody to listen anyway
        }
    }

    /// Whoever starts openctrl anew after a fault has not said its name.
    fn answer(&self) {
        if let Some(order) = self.router.called() {
            let _ = self.orders.send(order);
        }
    }

    fn rest(&self) {
        self.is_wanted.store(false, Ordering::Relaxed);
        self.router.rest();
    }

    fn stop(&self) {
        self.router.stop();
    }

    fn works(&self, works: bool) {
        self.router.works.store(works, Ordering::Relaxed);
    }

    fn plays(&self, plays: bool) {
        self.router.player.plays(plays);
    }
}

struct Listener {
    folder: PathBuf,
    models: Models,
    films: Arc<dyn Films>,
    router: Router,
    orders: Sender<Order>,
    show: UnboundedSender<(Aim, Moment)>,
    /// Ends its helper by itself when nobody has spoken for a while.
    speech: Option<Speech>,
    /// The language that the service heard last, and what the file for the next start says about it.
    before: Before,
    known_language: Option<String>,
    /// The one that was on last while it listened without a key.
    microphone: Arc<Mutex<Option<String>>>,
    /// Those that should be watched.
    keys: Vec<HoldKey>,
    watch: Option<HoldWatch>,
    /// Of the apps here.
    names: Names,
    /// Recognizes the name of openctrl, beside the one above, so that a larger model does not have to be loaded anew each time.
    waits_with: Option<Speech>,
    /// The microphone that heard the name, with all that was said since.
    carried: Option<Carried>,
    /// Whether the system was told to ask for the microphone, because of the name.
    asked: bool,
}

impl Listener {
    fn run(mut self, orders: &Receiver<Order>) {
        self.watch_keys();
        self.names.now(&[]); // so that they are known when somebody speaks
        loop {
            let waits_for_the_system = !self.keys.is_empty() && self.watch.is_none();
            let limit = if waits_for_the_system {
                TRY_AGAIN
            } else {
                LOOK_AGAIN
            };
            let next = or_only_orders(orders, limit, || self.next_order(orders, limit));
            match next {
                Ok(Order::Begin {
                    key,
                    changes,
                    since,
                }) => {
                    if since.elapsed() <= STALE || self.is_still_held(key, &changes) {
                        self.listen_safely(Some(key), &changes);
                    }
                }
                Ok(Order::HandsFree {
                    asked,
                    changes,
                    number,
                }) => {
                    // Looking for a microphone takes a moment, and meanwhile the person may click.
                    if asked || self.listens_with_the_bar() || self.router.is_asked(number) {
                        self.listen_hands_free(&changes, number);
                    }
                    self.router.is_done(number);
                }
                Ok(Order::LetGo(done)) => {
                    (self.speech, self.waits_with) = (None, None);
                    drop(done);
                }
                Ok(Order::Look) | Err(RecvTimeoutError::Timeout) => self.watch_keys(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Meanwhile it listens for its name, if the person wants that.
    fn next_order(
        &mut self,
        orders: &Receiver<Order>,
        limit: Duration,
    ) -> Result<Order, RecvTimeoutError> {
        self.carried = None;
        let set = home::look(&self.folder).map(|settings| settings.speech);
        // The switch is only there for whoever can be understood, and nobody else could turn the microphone off.
        let set = set.filter(|set| set.wakes && self.understands());
        let model = set.as_ref().and_then(|_| self.models.ready_for_the_name());
        let (Some(set), Some(model)) = (set, model) else {
            self.waits_with = None;
            return orders.recv_timeout(limit);
        };
        match microphone::permission() {
            Permission::Allowed => {}
            // They have just turned it on, so they know why the system asks.
            Permission::NotAsked => {
                if !std::mem::replace(&mut self.asked, true) {
                    let answered = self.orders.clone();
                    microphone::ask(move |_| {
                        let _ = answered.send(Order::Look); // the app is about to end
                    });
                }
                return orders.recv_timeout(limit);
            }
            Permission::Refused => return orders.recv_timeout(limit),
        }
        if self.waits_with.is_none() {
            self.waits_with = Speech::new().ok();
        }
        let Some(speech) = &self.waits_with else {
            return orders.recv_timeout(limit);
        };
        let mut place = Nearby {
            microphone: set.microphone.clone(),
            model,
            speech,
            expected: name::EXPECTED.map(String::from).into(),
            player: self.router.player.clone(),
        };
        let waits = voice::Waits {
            private: UNLOCKED,
            microphone: TRY_AGAIN,
            broken: LOOK_AGAIN,
            answer: TAKES_OVER,
            most: limit,
        };
        let mut has_to_look = || {
            // Whoever switches it off in the file wants the microphone to go off.
            if home::look(&self.folder).is_none_or(|now| now.speech != set) {
                return true;
            }
            let watches = self.watch.as_ref().is_some_and(HoldWatch::is_watching);
            let may_watch = || permissions::granted(permissions::Permission::WatchInput);
            !self.keys.is_empty() && !watches && may_watch()
        };
        let mut called = |since| {
            let _ = self.show.unbounded_send((Aim::Bar, Moment::Called(since))); // the app is about to end
        };
        let next = next_or_name(&mut place, orders, &waits, &mut has_to_look, &mut called);
        let (order, carried) = next;
        if matches!(order, Ok(Order::HandsFree { .. })) {
            self.carried = carried;
        }
        order
    }

    /// Whether something understands what the person says.
    fn understands(&self) -> bool {
        home::look(&self.folder).is_some_and(|settings| match settings.speech.by {
            SpeechBy::ThisComputer => self.models.understands(language(&settings.speech)),
            SpeechBy::Sarvam => speech_service::is_ready(&settings.speech, &Store),
        })
    }

    fn listens_with_the_bar(&self) -> bool {
        let by_service =
            home::look(&self.folder).is_some_and(|settings| settings.speech.by == SpeechBy::Sarvam);
        let set_up = by_service || self.models.has_loaded();
        listens_with_the_bar(self.understands(), set_up, can_hear())
    }

    fn watch_keys(&mut self) {
        let understands = self.understands();
        let settings = home::look(&self.folder);
        let keys = settings.map_or(vec![], |settings| wanted(&settings, understands));
        let watches = self.watch.as_ref().is_some_and(HoldWatch::is_watching);
        if watches && self.keys == keys {
            return;
        }
        self.watch = None; // first, or both would tell the same
        self.keys = keys;
        // Without it the system would ask the person each time.
        if self.keys.is_empty() || !permissions::granted(permissions::Permission::WatchInput) {
            return;
        }
        let (router, orders) = (self.router.clone(), self.orders.clone());
        let tell = move |key, change| {
            if let Some(order) = router.pass_on(key, change) {
                let _ = orders.send(order);
            }
        };
        self.watch = HoldWatch::start(&self.keys, tell).ok();
    }

    /// The thread was busy with the words from before. Whoever has let go meanwhile spoke to nobody, and has to know that.
    fn is_still_held(&self, key: HoldKey, changes: &Receiver<Change>) -> bool {
        let ends = |change: &Change| matches!(change, Change::End(_) | Change::Cancel(_));
        let Some(end) = changes.try_iter().find(ends) else {
            return true;
        };
        let moments = match end {
            Change::Cancel(Cancel::OtherKey) => vec![], // it was only a shortcut
            Change::Cancel(Cancel::Password) => vec![password()],
            _ => vec![Moment::Starting, missed()], // the first one brings the bar
        };
        let settings = home::look(&self.folder);
        let aim = aim(Some(key), settings.as_ref());
        for moment in moments {
            let _ = self.show.unbounded_send((aim, moment)); // the app is about to end
        }
        false
    }

    fn listen_hands_free(&mut self, changes: &Receiver<Change>, number: u64) {
        let (used, folder, router) = (
            self.microphone.clone(),
            self.folder.clone(),
            self.router.clone(),
        );
        *lock(&used) = None;
        let listen = || {
            router.pauses(number, false);
            let ended = self.listen_safely(None, changes);
            router.pauses(number, true);
            ended
        };
        // After a call nobody waits until the computer is open again.
        let is_locked = || !router.was_called() && session::is_locked();
        let is_back = || {
            let settings = home::look(&folder);
            let wanted = settings.and_then(|settings| settings.speech.microphone);
            let used = lock(&used).clone();
            microphone::list().is_ok_and(|all| is_back(used.as_deref(), &all, wanted.as_deref()))
        };
        listen_again_and_again(changes, &Waits::default(), listen, is_locked, is_back);
    }

    /// The same after a fault. Without this thread, nobody would be heard any more until openctrl starts anew.
    fn listen_safely(&mut self, key: Option<HoldKey>, changes: &Receiver<Change>) -> Ended {
        let mut goes_on = None;
        let result = unless_it_breaks(
            WORKED,
            || self.listen(key, changes),
            |it| goes_on = Some(it),
        );
        let Some(goes_on) = goes_on else {
            return result;
        };
        self.speech = None; // it may be what broke
        if key.is_some() || !goes_on {
            let aim = aim(key, home::look(&self.folder).as_ref());
            let _ = self.show.unbounded_send((aim, broken(key.is_some())));
        }
        result
    }

    /// Without a key it is hands-free.
    fn listen(&mut self, key: Option<HoldKey>, changes: &Receiver<Change>) -> Ended {
        if self.speech.is_none() {
            self.speech = Speech::new().ok();
        }
        let settings = home::look(&self.folder);
        let aim = aim(key, settings.as_ref());
        let set = settings.as_ref().map(|settings| &settings.speech);
        let language = set.and_then(language);
        let service = set.map_or(Ok(None), |set| speech_service::chosen(set, &Store));
        let (service, locked_key) = match service {
            Ok(service) => (service, None),
            Err(why) => (None, Some(why)),
        };
        let before = self.before.clone();
        // In what is dictated, a word that sounds like an app is more likely just that word.
        let mut names = match aim {
            Aim::Bar => self.names.now(set.map_or(&[], |set| &set.sites)),
            Aim::Field => Vec::new(),
        };
        let carried = self.carried.take();
        if carried.is_some() {
            names.extend(name::EXPECTED.map(String::from));
        }
        let mut body = ThisComputer {
            names,
            service: service.map(|service| Service {
                before,
                translates: aim == Aim::Bar,
                ..service
            }),
            locked_key,
            installed: language.and_then(|language| self.models.ready_for(language)),
            can_know: language.is_none_or(|language| self.models.can_know(language)),
            language,
            settings,
            speech: self.speech.as_ref(),
            notes: self.folder.join("asked-apps-speech"),
            hands: None,
            router: &self.router,
            microphone: &self.microphone,
            carried,
            locked: (None, false),
            films: &*self.films,
        };
        let show = &self.show;
        let mut show = |moment| {
            let _ = show.unbounded_send((aim, moment)); // the app is about to end
        };
        let ended = match key {
            Some(_) => {
                listen(&mut body, aim, changes, &mut show);
                Ended::ForGood
            }
            None => listen_on(&mut body, changes, TAP, &mut show),
        };
        speech_service::keep_language(&self.folder, &self.before, &mut self.known_language);
        ended
    }
}

fn broken(by_key: bool) -> Moment {
    let title = "openctrl could not listen";
    let text = "This is a fault in openctrl. Try it once more.";
    match by_key {
        true => problem(title, text, None),
        false => Moment::Closed {
            why: format!("{title}. {text}"),
            pauses: false,
        },
    }
}

/// Like `listen`, but after a fault it says that it was only a pause, unless it had just begun. `broke` hears that then.
fn unless_it_breaks(
    worked: Duration,
    listen: impl FnOnce() -> Ended,
    broke: impl FnOnce(bool),
) -> Ended {
    let since = Instant::now();
    catch_unwind(AssertUnwindSafe(listen)).unwrap_or_else(|_| {
        let goes_on = since.elapsed() >= worked;
        broke(goes_on);
        if goes_on {
            Ended::ForNow
        } else {
            Ended::ForGood
        }
    })
}

/// The same for waiting. What breaks once may do so each time, so for a while only orders count then.
fn or_only_orders<T>(
    orders: &Receiver<T>,
    limit: Duration,
    wait: impl FnOnce() -> Result<T, RecvTimeoutError>,
) -> Result<T, RecvTimeoutError> {
    catch_unwind(AssertUnwindSafe(wait)).unwrap_or_else(|_| orders.recv_timeout(limit))
}

/// Whether the microphone that it listened with is the one that it would take now.
fn is_back(used: Option<&str>, all: &[microphone::Microphone], wanted: Option<&str>) -> bool {
    let now = microphone::choose(all, wanted).map(|choice| choice.microphone.id.as_str());
    used.is_some() && used == now
}

/// Where the words go. Without a key it is hands-free, and that is only for the bar.
fn aim(key: Option<HoldKey>, settings: Option<&Settings>) -> Aim {
    let shortcut = settings.map(|settings| settings.shortcut);
    match key {
        Some(HoldKey::Shortcut(keys)) if Some(keys) == shortcut => Aim::Bar,
        Some(_) => Aim::Field,
        None => Aim::Bar,
    }
}

/// How long it waits for what.
struct Waits {
    /// From one look to the next.
    every: Duration,
    /// For a microphone that went away.
    microphone: Duration,
    /// Only one that lasted so long is waited for all over again.
    worked: Duration,
}

impl Default for Waits {
    fn default() -> Self {
        Waits {
            every: UNLOCKED,
            microphone: BACK,
            worked: WORKED,
        }
    }
}

/// Listens once more after each time that the computer was locked or the microphone away, because a task goes on then as well, and
/// has to hear "stop". Ends when nobody wants to be heard any more.
fn listen_again_and_again(
    changes: &Receiver<Change>,
    waits: &Waits,
    mut listen: impl FnMut() -> Ended,
    mut is_locked: impl FnMut() -> bool,
    mut is_back: impl FnMut() -> bool,
) {
    // Since when it is away.
    let mut away: Option<Instant> = None;
    loop {
        let began = Instant::now();
        let ended = listen();
        if began.elapsed() >= waits.worked {
            away = None;
        }
        // The microphone may also go away together with the screen.
        if ended == Ended::ForGood && !is_locked() {
            return;
        }
        let mut since = away.unwrap_or_else(Instant::now);
        loop {
            match changes.recv_timeout(waits.every) {
                Err(RecvTimeoutError::Timeout) if is_locked() => since = Instant::now(),
                Err(RecvTimeoutError::Timeout) if ended != Ended::Unplugged => break,
                Err(RecvTimeoutError::Timeout) if since.elapsed() > waits.microphone => return,
                Err(RecvTimeoutError::Timeout) if is_back() => break,
                Err(RecvTimeoutError::Timeout) => {}
                _ => return, // the bar is closed, or somebody holds a key or clicks on the microphone
            }
        }
        away = (ended == Ended::Unplugged).then_some(since);
    }
}

/// What listening needs, for one time of holding a key.
struct ThisComputer<'a> {
    settings: Option<Settings>,
    /// Only if the person chose it and gave openctrl a key. Then nothing here recognizes the words.
    service: Option<Service>,
    /// Why the system does not give the key of the service away.
    locked_key: Option<String>,
    language: Option<&'static Language>,
    installed: Option<Installed>,
    /// This build has an engine that knows the language.
    can_know: bool,
    speech: Option<&'a Speech>,
    /// What the person may well say.
    names: Vec<String>,
    /// Lists the apps that were asked to show their controls. A task has a list of its own.
    notes: PathBuf,
    /// Only if the words go into a field.
    hands: Option<(Box<dyn Desktop>, Rules)>,
    router: &'a Router,
    /// The one that is on.
    microphone: &'a Mutex<Option<String>>,
    /// One that is on already, because it heard the name. It goes off with this, also if nobody ever took it.
    carried: Option<Carried>,
    /// Whether it was, and when that was asked.
    locked: (Option<Instant>, bool),
    films: &'a dyn Films,
}

impl ThisComputer<'_> {
    fn by_service(&self) -> bool {
        let settings = self.settings.as_ref();
        settings.is_some_and(|settings| settings.speech.by == SpeechBy::Sarvam)
    }

    fn dictation<T>(&mut self, work: impl FnOnce(&mut Dictation) -> T) -> T {
        let (notes, settings) = (&self.notes, &self.settings);
        let (desktop, rules) = self.hands.get_or_insert_with(|| {
            let settings = settings.clone().unwrap_or_default();
            let rules = tools::rules(settings);
            (tools::desktop(notes, rules.clone()), rules)
        });
        work(&mut Dictation {
            desktop: desktop.as_mut(),
            judge: &|action, target, told| rules.judge(action, target, told),
        })
    }
}

impl Body for ThisComputer<'_> {
    type Field = Field;

    fn problem(&mut self) -> Option<Moment> {
        let microphone = microphone::permission();
        let by_service = self.by_service();
        let problem = missing(&Now {
            reads_settings: self.settings.is_some(),
            locked_key: self.locked_key.clone(),
            has_key: !by_service || self.service.is_some(),
            has_engine: by_service || self.can_know && self.speech.is_some(),
            knows_language: by_service || self.language.is_some(),
            has_model: by_service || self.installed.is_some(),
            microphone,
        });
        let understands = match by_service {
            true => self.service.is_some(),
            false => self.installed.is_some(),
        };
        if problem.is_some() && understands && microphone == Permission::NotAsked {
            microphone::ask(|_| {});
        }
        problem
    }

    fn field(&mut self) -> Result<Field, Refused> {
        self.dictation(|dictation| dictation.field())
    }

    fn forbidden(&mut self) -> Option<String> {
        self.dictation(|dictation| dictation.forbidden())
    }

    fn write(&mut self, field: Field, words: &str) -> Ending {
        let signal = Signal::default();
        let Ok(_watch) = StopWatch::for_task(signal.clone()) else {
            return Ending::Kept {
                words: words.into(),
                why: "openctrl could not notice when you press Esc, so it did not type them."
                    .into(),
            };
        };
        self.dictation(|dictation| dictation.write(field, words, &signal))
    }

    fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
        let wanted = self.settings.as_ref();
        let wanted = wanted.and_then(|settings| settings.speech.microphone.as_deref());
        if let Some(carried) = self.carried.take() {
            // It was chosen in the same way a moment ago.
            *lock(self.microphone) = chosen(wanted).ok();
            return Ok(Box::new(carried));
        }
        let id = chosen(wanted)?;
        let recording = microphone::record(&id)?;
        *lock(self.microphone) = Some(id);
        Ok(Box::new(recording))
    }

    fn was_called(&self) -> bool {
        self.router.was_called()
    }

    fn recording(&self) -> Option<Arc<dyn RunningFilm>> {
        with_my_voice(self.films)
    }

    fn had_microphone(&self) -> bool {
        lock(self.microphone).is_some()
    }

    fn recognize(&mut self, tell: Box<dyn FnMut(Heard) + Send>) -> Option<Box<dyn Recognizer>> {
        if self.by_service() {
            return Some(Box::new(self.service.as_ref()?.listen(tell)));
        }
        let recording =
            self.speech?
                .listen(self.installed.as_ref()?, self.language?, &self.names, tell);
        Some(Box::new(recording))
    }

    fn usual_sites(&self) -> Vec<String> {
        let settings = self.settings.as_ref();
        settings.map_or_else(Vec::new, |settings| settings.speech.sites.clone())
    }

    fn plays(&mut self) -> bool {
        microphone::computer_plays()
    }

    fn own_plays(&self) -> bool {
        self.router.player.is_heard()
    }

    fn by_service(&self) -> bool {
        ThisComputer::by_service(self)
    }

    fn in_a_call(&mut self) -> bool {
        microphone::others_record()
    }

    fn works(&mut self) -> bool {
        // Also a video that somebody watches, so that "stop" counts beside a call as well.
        self.router.works.load(Ordering::Relaxed) || self.router.player.is_heard()
    }

    /// Asked for every bit of sound, and the system takes a moment for each answer.
    fn is_locked(&mut self) -> bool {
        let (asked, locked) = &mut self.locked;
        if asked.is_none_or(|asked| asked.elapsed() > STILL_LOCKED) {
            (*asked, *locked) = (Some(Instant::now()), session::is_locked());
        }
        *locked
    }

    fn stay_awake(&mut self) -> Box<dyn Any> {
        Box::new(StayAwake::new())
    }
}

/// The id of the microphone to listen with now.
fn chosen(wanted: Option<&str>) -> Result<String, Trouble> {
    let all = microphone::list()?;
    let choice = microphone::choose(&all, wanted).ok_or(Trouble::Gone)?;
    Ok(choice.microphone.id.clone())
}

/// The one that may be on all the time. Nothing if that is a headset only because there is no other: its music would sound bad all
/// day.
fn for_the_name<'a>(all: &'a [microphone::Microphone], wanted: Option<&str>) -> Option<&'a str> {
    let choice = microphone::choose(all, wanted)?;
    let is_good = choice.why != microphone::Why::OnlyHeadset;
    is_good.then_some(choice.microphone.id.as_str())
}

/// What waiting for the name needs. The words go nowhere from here.
struct Nearby<'a> {
    /// The one that the person has chosen.
    microphone: Option<String>,
    model: Installed,
    speech: &'a Speech,
    expected: Vec<String>,
    player: OwnPlayer,
}

impl Place for Nearby<'_> {
    fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
        let all = microphone::list()?;
        let id = for_the_name(&all, self.microphone.as_deref()).ok_or(Trouble::Gone)?;
        Ok(Box::new(microphone::record(id)?))
    }

    fn recognize_name(
        &mut self,
        tell: Box<dyn FnMut(Heard) + Send>,
    ) -> Option<Box<dyn Recognizer>> {
        let english = Language::english();
        let recording = self
            .speech
            .listen(&self.model, english, &self.expected, tell);
        Some(Box::new(recording))
    }

    fn is_private(&mut self) -> bool {
        session::is_locked() || session::is_dark() || microphone::others_record()
    }

    fn plays(&mut self) -> bool {
        microphone::computer_plays() || self.player.is_heard()
    }
}

impl Microphone for microphone::Recording {
    fn next(&mut self, limit: Duration) -> Option<Event> {
        microphone::Recording::next(self, limit)
    }

    fn hears(&self) -> bool {
        microphone::Recording::hears(self)
    }

    fn finish(self: Box<Self>) -> Vec<f32> {
        microphone::Recording::finish(*self)
    }
}

impl Recognizer for openctrl_speech::Recording {
    fn hear(&self, sound: &[f32]) {
        openctrl_speech::Recording::hear(self, sound);
    }

    fn finish(&self) {
        openctrl_speech::Recording::finish(self);
    }
}

impl Recognizer for openctrl_cloud_speech::Recording {
    fn hear(&self, sound: &[f32]) {
        openctrl_cloud_speech::Recording::hear(self, sound);
    }

    fn finish(&self) {
        openctrl_cloud_speech::Recording::finish(self);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Passes what happens to a key on to whoever listens at that moment.
#[derive(Clone, Default)]
struct Router {
    held: Arc<Mutex<Option<Held>>>,
    /// Counts the times that it listened hands-free.
    number: Arc<AtomicU64>,
    /// Whether openctrl does something that a word could stop. The bar tells with every moment that it shows.
    works: Arc<AtomicBool>,
    player: OwnPlayer,
}

struct Held {
    number: u64,
    /// Nothing while it listens hands-free.
    key: Option<HoldKey>,
    /// It only waits, such as for the microphone.
    pauses: bool,
    /// The person wants it now, and it did not only begin because the bar opened.
    asked: bool,
    /// Only because somebody said the name. Any hand makes it a usual one.
    called: bool,
    changes: Sender<Change>,
}

const CLOSE: Change = Change::Cancel(Cancel::OtherKey);

impl Router {
    /// Gives back what has to begin with it, if anything.
    fn pass_on(&self, key: HoldKey, change: Change) -> Option<Order> {
        let mut current = self.current();
        if let Some(held) = &*current
            && held.key == Some(key)
            && change != Change::Begin
        {
            let _ = held.changes.send(change); // it may have ended by itself
            if change != Change::SoonOver {
                *current = None;
            }
            return None;
        }
        let begins = change == Change::Begin;
        if !begins && change != Change::Cancel(Cancel::Password) {
            return None;
        }
        let (send, changes) = channel();
        if begins {
            // There is only one microphone, and whoever holds a key wants it now.
            if let Some(before) = current.replace(Held {
                number: 0,
                key: Some(key),
                pauses: false,
                asked: true,
                called: false,
                changes: send,
            }) {
                let _ = before.changes.send(CLOSE);
            }
        } else {
            let _ = send.send(change); // only to say why nobody listens
        }
        Some(Order::Begin {
            key,
            changes,
            since: Instant::now(),
        })
    }

    /// Nothing if someone holds a key right now, or it listens already.
    fn hands_free(&self, asked: bool) -> Option<Order> {
        self.without_key(asked, false)
    }

    /// The same because of the name.
    fn called(&self) -> Option<Order> {
        self.without_key(true, true)
    }

    fn was_called(&self) -> bool {
        self.current().as_ref().is_some_and(|held| held.called)
    }

    fn without_key(&self, asked: bool, called: bool) -> Option<Order> {
        let mut current = self.current();
        match current.take_if(|held| held.pauses) {
            Some(waits) => {
                let _ = waits.changes.send(CLOSE); // this one begins at once
            }
            None => {
                if let Some(held) = &mut *current {
                    held.asked |= asked; // it may not have begun yet
                    held.called &= called;
                    return None;
                }
            }
        }
        let (send, changes) = channel();
        let number = 1 + self.number.fetch_add(1, Ordering::Relaxed);
        *current = Some(Held {
            number,
            key: None,
            pauses: false,
            asked,
            called,
            changes: send,
        });
        Some(Order::HandsFree {
            asked,
            changes,
            number,
        })
    }

    /// Ends it only if it is hands-free.
    fn rest(&self) {
        let held = self.current().take_if(|held| held.key.is_none());
        if let Some(held) = held {
            let _ = held.changes.send(CLOSE);
        }
    }

    /// Whether this one only waits until it can listen again.
    fn pauses(&self, number: u64, pauses: bool) {
        if let Some(held) = self.current().as_mut().filter(|it| it.number == number) {
            held.pauses = pauses;
        }
    }

    /// Whether somebody has clicked since this one was ordered. If not, it makes room at once, so that the next click begins anew.
    fn is_asked(&self, number: u64) -> bool {
        let mut current = self.current();
        let is_this = |held: &Held| held.number == number;
        current.take_if(|held| is_this(held) && !held.asked);
        current.as_ref().is_some_and(is_this)
    }

    /// This one has ended by itself, so that it can begin again. By now the next one may be there.
    fn is_done(&self, number: u64) {
        let held = self.current().take_if(|held| held.number == number);
        if let Some(held) = held {
            let _ = held.changes.send(CLOSE);
        }
    }

    fn stop(&self) {
        if let Some(held) = self.current().take() {
            let _ = held.changes.send(CLOSE);
        }
    }

    fn current(&self) -> MutexGuard<'_, Option<Held>> {
        lock(&self.held)
    }
}

/// Whether there is a microphone that openctrl may use.
fn can_hear() -> bool {
    microphone::permission() == Permission::Allowed
        && microphone::list().is_ok_and(|all| !all.is_empty())
}

/// Whether a bar that opens listens by itself. Many people only type. What came with the app is no reason to ask them for the
/// microphone, or to tell them each time that there is none. A click on the microphone does that.
fn listens_with_the_bar(understands: bool, set_up: bool, can_hear: bool) -> bool {
    understands && (set_up || can_hear)
}

/// Which keys to watch. None as long as nobody could understand the words.
fn wanted(settings: &Settings, understands: bool) -> Vec<HoldKey> {
    if !understands {
        return vec![];
    }
    let speech = &settings.speech;
    let bar = HoldKey::Shortcut(settings.shortcut);
    let field = speech.key.or(CHOICES.first().copied());
    let field = field.filter(|key| !speech.only_bar && *key != bar);
    [bar].into_iter().chain(field).collect()
}

/// What has to be done first, if anything.
fn missing(now: &Now) -> Option<Moment> {
    const CANNOT: &str = "I can’t understand speech yet";
    let fix = Some("Open the settings");
    let (title, text, fix) = match now {
        Now {
            reads_settings: false,
            ..
        } => (
            "I can’t read your settings",
            "They say where I must not type. Please start openctrl again.",
            None,
        ),
        // In the settings they would find the key and enter it once more for nothing.
        Now {
            locked_key: Some(why),
            ..
        } => (CANNOT, why.as_str(), None),
        Now { has_key: false, .. } => (
            CANNOT,
            "You chose Sarvam, and I have no key for it yet. Please enter it.",
            fix,
        ),
        Now {
            has_engine: false, ..
        } => (CANNOT, "This build of openctrl was made without it.", None),
        Now {
            knows_language: false,
            ..
        } => (
            CANNOT,
            "I don’t know the language of your system. Please choose another one.",
            fix,
        ),
        Now {
            has_model: false, ..
        } => (
            CANNOT,
            "I have to load something once for the language that you chose.",
            fix,
        ),
        Now {
            microphone: Permission::NotAsked,
            ..
        } => (
            "May I hear you?",
            "The system asks you that now. Allow it, and then try again.",
            None,
        ),
        Now {
            microphone: Permission::Refused,
            ..
        } => return Some(no_sound(&Trouble::NotAllowed)),
        Now {
            microphone: Permission::Allowed,
            ..
        } => return None,
    };
    Some(problem(title, text, fix))
}

struct Now {
    reads_settings: bool,
    locked_key: Option<String>,
    /// The one of the service, if the person chose it.
    has_key: bool,
    has_engine: bool,
    knows_language: bool,
    has_model: bool,
    microphone: Permission,
}

#[cfg(test)]
mod tests {
    use super::Ended::{ForGood, ForNow, Unplugged};
    use super::*;
    use crate::films::tests::Recorder;
    use openctrl_core::Part;
    use openctrl_core::hold::End;
    use openctrl_core::settings::{self, Keys};
    use std::cell::Cell;

    const BAR: HoldKey = HoldKey::Shortcut(Keys::AltSpace);

    fn speech(change: impl FnOnce(&mut settings::Speech)) -> Settings {
        let mut settings = Settings::default();
        change(&mut settings.speech);
        settings
    }

    #[test]
    fn no_key_is_watched_before_openctrl_could_understand_anything() {
        assert_eq!(wanted(&Settings::default(), false), []);
        assert_eq!(wanted(&Settings::default(), true), [BAR, CHOICES[0]]);
    }

    #[test]
    fn the_keys_are_the_ones_that_the_person_chose() {
        let mut other = speech(|speech| speech.key = Some(CHOICES[1]));
        other.shortcut = Keys::ShiftAltSpace;
        let bar = HoldKey::Shortcut(Keys::ShiftAltSpace);
        assert_eq!(wanted(&other, true), [bar, CHOICES[1]]);
        other.speech.key = Some(bar);
        assert_eq!(
            wanted(&other, true),
            [bar],
            "one key cannot mean two things"
        );
        let only_bar = speech(|speech| {
            speech.key = Some(CHOICES[1]);
            speech.only_bar = true;
        });
        assert_eq!(wanted(&only_bar, true), [BAR]);
    }

    fn begun(order: Option<Order>) -> (HoldKey, Receiver<Change>) {
        match order {
            Some(Order::Begin { key, changes, .. }) => (key, changes),
            _ => panic!("nothing begins"),
        }
    }

    #[test]
    fn each_time_of_holding_a_key_hears_only_of_itself() {
        let router = Router::default();
        let (key, first) = begun(router.pass_on(BAR, Change::Begin));
        assert_eq!(key, BAR);
        assert!(router.pass_on(BAR, Change::SoonOver).is_none());
        let field = Change::End(End::Lost);
        assert!(router.pass_on(CHOICES[0], field).is_none());
        let released = Change::End(End::Released);
        assert!(router.pass_on(BAR, released).is_none());
        assert_eq!(
            first.iter().collect::<Vec<_>>(),
            [Change::SoonOver, released]
        );

        let (key, second) = begun(router.pass_on(CHOICES[0], Change::Begin));
        assert_eq!(key, CHOICES[0]);
        assert!(second.try_recv().is_err());
    }

    #[test]
    fn a_password_that_is_being_typed_is_a_reason_to_say_so() {
        let router = Router::default();
        let password = Change::Cancel(Cancel::Password);
        let (_, changes) = begun(router.pass_on(BAR, password));
        assert_eq!(changes.iter().collect::<Vec<_>>(), [password]);
        // But a key with another one is only a shortcut.
        let shortcut = Change::Cancel(Cancel::OtherKey);
        assert!(router.pass_on(BAR, shortcut).is_none());
    }

    #[test]
    fn the_app_can_stop_it_at_any_time() {
        let router = Router::default();
        router.stop(); // nobody listens
        let (_, changes) = begun(router.pass_on(BAR, Change::Begin));
        router.stop();
        let stopped = [Change::Cancel(Cancel::OtherKey)];
        assert_eq!(changes.iter().collect::<Vec<_>>(), stopped);
        assert!(router.pass_on(BAR, Change::End(End::Released)).is_none());
    }

    /// The music of a wireless headset gets much worse while its microphone is on. For a command that is short.
    #[test]
    fn nobody_waits_for_the_name_with_a_headset_that_nobody_chose() {
        let one = |id: &str, kind, is_default| microphone::Microphone {
            id: id.into(),
            name: id.into(),
            kind,
            is_default,
        };
        let headset = one("headset", microphone::Kind::Bluetooth, true);
        let desk = one("desk", microphone::Kind::Cable, false);
        let all = [headset.clone(), desk];
        assert_eq!(for_the_name(&all, None), Some("desk"));
        assert_eq!(for_the_name(&all, Some("headset")), Some("headset"));
        assert_eq!(for_the_name(&[headset], None), None);
        assert_eq!(for_the_name(&[], None), None);
    }

    /// Many people only type. They must not read about speech each time that the bar opens.
    #[test]
    fn a_bar_that_opens_does_not_complain_that_speech_is_not_set_up() {
        let (ears, _orders) = ears("ears");
        let mut moments = ears.moments().unwrap();
        ears.listen(false);
        thread::sleep(2 * TAP);
        assert!(moments.try_recv().is_err());
        // Whoever clicks on the microphone wants to know why nothing happens.
        let end = Instant::now() + Duration::from_secs(10);
        ears.listen(true);
        assert!(!why_it_closed(&mut moments, end).is_empty());
    }

    #[test]
    fn a_click_while_openctrl_still_looks_for_a_microphone_counts() {
        let router = Router::default();
        let order = |asked| match router.hands_free(asked) {
            Some(Order::HandsFree { number, .. }) => Some(number),
            _ => None,
        };
        let opened = order(false).unwrap();
        assert_eq!(order(true), None, "one is enough");
        assert_eq!(order(false), None);
        assert!(router.is_asked(opened));
        router.is_done(opened);
        // Without a click it makes room, and then a click begins a new one.
        let opened = order(false).unwrap();
        assert_eq!(order(false), None);
        assert!(!router.is_asked(opened));
        let clicked = order(true).unwrap();
        assert!(!router.is_asked(opened), "the click is about the next one");
        assert!(router.is_asked(clicked));
        // Whoever holds a key meanwhile gets the microphone.
        router.stop();
        let opened = order(false).unwrap();
        let (_, held) = begun(router.pass_on(BAR, Change::Begin));
        assert!(!router.is_asked(opened));
        assert!(held.try_recv().is_err());
        // An old one leaves the next one alone.
        let released = Change::End(End::Released);
        assert!(router.pass_on(BAR, released).is_none());
        assert!(order(false).is_some());
        assert!(!router.is_asked(opened));
        assert_eq!(order(true), None, "the next one is still there");
    }

    /// Then the usual limits count again.
    #[test]
    fn a_hand_turns_a_call_into_listening_for_as_long_as_they_want() {
        let router = Router::default();
        assert!(!router.was_called());
        assert!(router.called().is_some());
        assert!(router.was_called());
        assert!(router.called().is_none(), "it listens already");
        assert!(router.was_called());
        assert!(router.hands_free(false).is_none(), "the bar was opened");
        assert!(!router.was_called());
        assert!(router.called().is_none());
        assert!(!router.was_called(), "the name takes nothing away");
        let _ = begun(router.pass_on(BAR, Change::Begin));
        assert!(!router.was_called());
    }

    /// Or nobody would be heard any more until openctrl starts anew.
    #[test]
    fn a_fault_while_waiting_for_the_name_does_not_end_the_listening() {
        let (send, orders) = channel();
        let limit = Duration::from_millis(50);
        send.send(1).unwrap();
        let next = or_only_orders(&orders, limit, || std::panic::resume_unwind(Box::new(())));
        assert_eq!(next, Ok(1));
        let since = Instant::now();
        let next = or_only_orders(&orders, limit, || std::panic::resume_unwind(Box::new(())));
        assert_eq!(next, Err(RecvTimeoutError::Timeout));
        assert!(since.elapsed() >= limit, "not again and again");
        assert_eq!(or_only_orders(&orders, limit, || Ok(2)), Ok(2));
    }

    fn why_it_closed(moments: &mut UnboundedReceiver<(Aim, Moment)>, end: Instant) -> String {
        loop {
            assert!(Instant::now() < end, "nobody said why");
            match moments.try_recv() {
                Ok((Aim::Bar, Moment::Closed { why, .. })) => return why,
                _ => thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    /// Looking for a microphone takes a moment, and on some computers a long one.
    #[test]
    fn a_click_right_after_the_bar_has_opened_is_not_lost() {
        let (ears, _orders) = ears("click");
        let mut moments = ears.moments().unwrap();
        ears.listen(false);
        ears.listen(true);
        let end = Instant::now() + Duration::from_secs(10);
        assert!(!why_it_closed(&mut moments, end).is_empty());
    }

    #[test]
    fn hands_free_makes_room_for_a_key_that_is_held() {
        let router = Router::default();
        let begin = |router: &Router| match router.hands_free(true) {
            Some(Order::HandsFree { changes, .. }) => changes,
            _ => panic!("nothing begins"),
        };
        let first = begin(&router);
        assert!(router.hands_free(true).is_none(), "it listens already");
        let (_, held) = begun(router.pass_on(BAR, Change::Begin));
        assert_eq!(first.iter().collect::<Vec<_>>(), [CLOSE]);
        // Closing the bar must not end the dictation into another app.
        router.rest();
        assert!(router.hands_free(true).is_none());
        let released = Change::End(End::Released);
        assert!(router.pass_on(BAR, released).is_none());
        assert_eq!(held.iter().collect::<Vec<_>>(), [released]);
        let second = begin(&router);
        router.rest();
        assert_eq!(second.iter().collect::<Vec<_>>(), [CLOSE]);
        drop(begin(&router));
    }

    /// A task goes on after it as well, and nobody could stop it by voice.
    #[test]
    fn after_the_lock_it_listens_again() {
        let every = Duration::from_millis(5);
        // Whether each time of listening ended because of the lock, what the system says after it, and the times of listening.
        for (ends, locked, times) in [
            (
                vec![ForNow, ForGood],
                vec![true, true, true, false, false],
                2,
            ),
            (
                vec![ForNow, ForNow, ForGood],
                vec![true, false, true, false],
                3,
            ),
            // It was open again before anybody asked.
            (vec![ForNow, ForGood], vec![false], 2),
            // Something else ended it together with the screen.
            (vec![ForGood, ForGood], vec![true, true, false, false], 2),
            (vec![ForGood], vec![false], 1),
        ] {
            let (_wants, changes) = channel();
            let (mut ends, mut locked) = (ends.into_iter(), locked.into_iter());
            let mut listened = 0;
            let listen = || {
                listened += 1;
                ends.next().unwrap()
            };
            let is_locked = || locked.next().unwrap_or(false);
            let waits = Waits {
                every,
                ..Waits::default()
            };
            listen_again_and_again(&changes, &waits, listen, is_locked, || false);
            assert_eq!(listened, times);
        }
    }

    /// Whoever has only this headset could not say "stop" any more, although it is back after a moment.
    #[test]
    fn once_the_microphone_is_back_it_listens_again() {
        let waits = Waits {
            every: Duration::from_millis(5),
            microphone: Duration::from_millis(300),
            worked: Duration::ZERO,
        };
        // What ended it each time, what the list of microphones says after that, and the times of listening.
        for (ends, back, times) in [
            (vec![Unplugged, ForGood], vec![false, false, true], 2),
            (vec![Unplugged, Unplugged, ForGood], vec![true, true], 3),
            // It never comes back.
            (vec![Unplugged], vec![], 1),
            (vec![ForGood], vec![true, true], 1),
        ] {
            let (_wants, changes) = channel();
            let (mut ends, mut back) = (ends.into_iter(), back.into_iter());
            let (mut listened, mut looks) = (0, 0);
            let listen = || {
                listened += 1;
                ends.next().unwrap()
            };
            let is_back = || {
                looks += 1;
                assert!(looks < 200, "it looks for ever");
                back.next().unwrap_or(false)
            };
            listen_again_and_again(&changes, &waits, listen, || false, is_back);
            assert_eq!(listened, times);
        }
    }

    /// It is in the list, but gives nothing. The reason would come up every second.
    #[test]
    fn a_microphone_that_goes_away_each_time_is_given_up() {
        let (_wants, changes) = channel();
        let waits = Waits {
            every: Duration::from_millis(5),
            microphone: Duration::from_millis(60),
            worked: Duration::from_secs(20),
        };
        let mut listened = 0;
        let listen = || {
            listened += 1;
            assert!(listened < 200, "it begins for ever");
            Unplugged
        };
        listen_again_and_again(&changes, &waits, listen, || false, || true);
        assert!(listened > 1);
    }

    /// A headset that is taken off and put on again all day.
    #[test]
    fn a_microphone_that_worked_in_between_is_waited_for_as_long_as_before() {
        let (_wants, changes) = channel();
        let waits = Waits {
            every: Duration::from_millis(5),
            microphone: Duration::from_secs(1),
            worked: Duration::ZERO,
        };
        let since = Cell::new(Instant::now());
        let mut listened = 0;
        let listen = || {
            listened += 1;
            since.set(Instant::now());
            if listened < 4 { Unplugged } else { ForGood }
        };
        let is_back = || since.get().elapsed() > Duration::from_millis(400);
        listen_again_and_again(&changes, &waits, listen, || false, is_back);
        assert_eq!(listened, 4);
    }

    /// Nobody looks for it while the computer is locked, and that can take all night.
    #[test]
    fn the_time_behind_the_lock_does_not_count_for_the_microphone() {
        let (_wants, changes) = channel();
        let waits = Waits {
            every: Duration::from_millis(5),
            microphone: Duration::from_millis(100),
            worked: Duration::from_secs(20),
        };
        let since = Instant::now();
        let is_locked = || since.elapsed() < Duration::from_millis(250);
        let mut ends = vec![Unplugged, ForGood].into_iter();
        let mut listened = 0;
        let listen = || {
            listened += 1;
            ends.next().unwrap()
        };
        listen_again_and_again(&changes, &waits, listen, is_locked, || true);
        assert_eq!(listened, 2);
    }

    #[test]
    fn only_the_same_microphone_counts_as_back() {
        let microphone = |id: &str, is_default| microphone::Microphone {
            id: id.into(),
            name: id.into(),
            kind: microphone::Kind::Cable,
            is_default,
        };
        let (desk, headset) = (microphone("desk", true), microphone("headset", false));
        let both = [desk.clone(), headset];
        let only_desk = [desk];
        for (used, all, wanted, expected) in [
            (Some("headset"), &both[..], Some("headset"), true),
            // The other one is there, and nobody has chosen that.
            (Some("headset"), &only_desk[..], Some("headset"), false),
            (Some("headset"), &both[..], None, false),
            (Some("desk"), &both[..], None, true),
            (Some("desk"), &[], None, false),
            (None, &both[..], None, false),
            (None, &[], None, false),
        ] {
            assert_eq!(is_back(used, all, wanted), expected, "{used:?} {wanted:?}");
        }
    }

    /// Whoever clicks on it, or opens the bar anew, does not want to wait for the one that is away.
    #[test]
    fn a_click_does_not_wait_for_the_microphone() {
        let router = Router::default();
        let begin = |router: &Router| match router.hands_free(true) {
            Some(Order::HandsFree {
                changes, number, ..
            }) => Some((changes, number)),
            _ => None,
        };
        let (first, number) = begin(&router).unwrap();
        router.pauses(number, true);
        let (second, next) = begin(&router).expect("it begins at once");
        assert_eq!(first.iter().collect::<Vec<_>>(), [CLOSE]);
        // The first one still says something about itself.
        router.pauses(number, true);
        assert!(begin(&router).is_none(), "the second one listens");
        router.pauses(next, true);
        router.pauses(next, false);
        assert!(begin(&router).is_none(), "it listens again");
        assert!(second.try_recv().is_err());
    }

    /// Whoever has put the keyboard away could not even ask for help.
    #[test]
    fn a_fault_while_it_listens_leaves_nobody_unheard() {
        let (_wants, changes) = channel();
        let (mut listened, mut told) = (0, vec![]);
        let listen = || {
            listened += 1;
            let hears = || {
                assert!(listened == 3, "a fault");
                ForGood
            };
            unless_it_breaks(Duration::ZERO, hears, |goes_on| told.push(goes_on))
        };
        let waits = Waits {
            every: Duration::from_millis(5),
            ..Waits::default()
        };
        listen_again_and_again(&changes, &waits, listen, || false, || false);
        assert_eq!((listened, told), (3, vec![true, true]));

        // It breaks every time, so it ends and says so.
        let (mut listened, mut told) = (0, vec![]);
        let listen = || {
            listened += 1;
            let hears = || panic!("a fault");
            unless_it_breaks(STALE, hears, |goes_on| told.push(goes_on))
        };
        listen_again_and_again(&changes, &waits, listen, || false, || false);
        assert_eq!((listened, told), (1, vec![false]));
    }

    #[test]
    fn whoever_closes_the_bar_behind_the_lock_is_not_heard_after_it() {
        let router = Router::default();
        let Some(Order::HandsFree { changes, .. }) = router.hands_free(false) else {
            panic!("nothing begins")
        };
        let (mut listened, mut looks) = (0, 0);
        let is_locked = || {
            looks += 1;
            if looks == 3 {
                router.rest();
            }
            assert!(looks < 9, "nobody can end it");
            true
        };
        let listen = || {
            listened += 1;
            ForNow
        };
        let waits = Waits {
            every: Duration::from_millis(5),
            ..Waits::default()
        };
        listen_again_and_again(&changes, &waits, listen, is_locked, || false);
        assert_eq!(listened, 1);
    }

    fn ears(name: &str) -> (RealEars, Orders) {
        let folder =
            std::env::temp_dir().join(format!("openctrl-test-{}-{name}", std::process::id()));
        let store = openctrl_speech::Store::new(folder.join("speech"));
        RealEars::start(
            folder,
            Models::new(store),
            Before::default(),
            Arc::new(Recorder::default()),
        )
    }

    /// Everybody has a model now, so that says nothing any more about whether they want to speak.
    #[test]
    fn a_bar_that_opens_asks_nobody_for_the_microphone_who_never_wanted_to_speak() {
        assert!(!listens_with_the_bar(true, false, false));
        assert!(listens_with_the_bar(true, false, true));
        // They loaded something for it, or gave it a key. So they also want to know why it does not work.
        assert!(listens_with_the_bar(true, true, false));
        assert!(!listens_with_the_bar(false, true, true));
    }

    /// The thread was still writing the words from before.
    #[test]
    fn whoever_held_the_key_again_too_soon_learns_that_nobody_heard_it() {
        let (ears, orders) = ears("late");
        let mut moments = ears.moments().unwrap();
        let mut told = |change: Option<Change>| {
            let (_held, changes) = channel();
            for change in [Change::SoonOver].into_iter().chain(change) {
                _held.send(change).unwrap();
            }
            let since = Instant::now().checked_sub(2 * STALE).unwrap();
            let key = CHOICES[0];
            let begin = Order::Begin {
                key,
                changes,
                since,
            };
            orders.0.send(begin).unwrap();
            orders.let_go(); // by then it has done it
            let mut titles = Vec::new();
            while let Ok((aim, moment)) = moments.try_recv() {
                assert_eq!(aim, Aim::Field);
                if let Moment::Problem { title, .. } = moment {
                    titles.push(title);
                }
            }
            titles
        };
        let released = Change::End(End::Released);
        assert_eq!(told(Some(released)), ["Please say that again"]);
        let password = Change::Cancel(Cancel::Password);
        assert_eq!(told(Some(password)), ["I don’t listen here"]);
        // It was only a shortcut.
        assert_eq!(told(Some(CLOSE)), [""; 0]);
        // The key is still down. Here is no model, so all that it can do is to say so.
        assert_eq!(told(None), ["I can’t understand speech yet"]);
    }

    /// The thread ends the first one while the order for the second one already waits.
    #[test]
    fn a_bar_that_opens_again_quickly_is_not_deaf() {
        let router = Router::default();
        let begin = |router: &Router| match router.hands_free(false) {
            Some(Order::HandsFree {
                changes, number, ..
            }) => (changes, number),
            _ => panic!("nothing begins"),
        };
        let (_, first) = begin(&router);
        router.rest();
        let (changes, second) = begin(&router);
        router.is_done(first);
        assert!(changes.try_recv().is_err(), "it listens");
        router.is_done(second);
        assert_eq!(changes.try_recv(), Ok(CLOSE));
        begin(&router);
    }

    fn ready() -> Now {
        Now {
            reads_settings: true,
            locked_key: None,
            has_key: true,
            has_engine: true,
            knows_language: true,
            has_model: true,
            microphone: Permission::Allowed,
        }
    }

    #[test]
    fn what_is_missing_is_said_with_a_way_to_get_it() {
        assert_eq!(missing(&ready()), None);
        let part = |now: Now| match missing(&now) {
            Some(Moment::Problem { fix, .. }) => fix.map(|fix| fix.1),
            other => panic!("{other:?}"),
        };
        let settings = Some(Part::Speech);
        let now = |change: fn(&mut Now)| {
            let mut now = ready();
            change(&mut now);
            now
        };
        assert_eq!(part(now(|it| it.reads_settings = false)), None);
        assert_eq!(part(now(|it| it.has_key = false)), settings);
        let locked = now(|it| {
            it.has_key = false;
            it.locked_key = Some("It is locked.".into());
        });
        let Some(Moment::Problem { text, fix, .. }) = missing(&locked) else {
            panic!("no word of it")
        };
        assert_eq!((text.as_ref(), fix), ("It is locked.", None));
        assert_eq!(part(now(|it| it.has_engine = false)), None);
        assert_eq!(part(now(|it| it.knows_language = false)), settings);
        assert_eq!(part(now(|it| it.has_model = false)), settings);
        assert_eq!(
            part(now(|it| it.microphone = Permission::Refused)),
            settings
        );
        // The question of the system stands on the screen already.
        assert_eq!(part(now(|it| it.microphone = Permission::NotAsked)), None);
    }
}
