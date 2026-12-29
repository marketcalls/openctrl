//! Knows when to listen, and does it on a thread of its own: watches the keys for speech, and connects the microphone, the
//! recognizer and the field.

use crate::home;
use crate::models::{Models, language};
use crate::services::Store;
use crate::speech_service;
use crate::tools;
use crate::voice::{
    Body, Microphone, Recognizer, listen, listen_on, missed, no_sound, password, problem,
};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use openctrl_cloud_speech::{Before, Service};
use openctrl_core::dictation::{Dictation, Ending, Field, Refused};
use openctrl_core::hold::{Cancel, Change, HoldKey};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Desktop, Signal};
use openctrl_core::settings::{Settings, SpeechBy};
use openctrl_desktop::hold::{CHOICES, HoldWatch};
use openctrl_desktop::microphone::{self, Event, Permission, Trouble};
use openctrl_desktop::permissions;
use openctrl_desktop::session::{self, StayAwake};
use openctrl_desktop::stop::StopWatch;
use openctrl_speech::{Heard, Installed, Language, Speech};
use openctrl_ui::{Aim, Ears, Moment};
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
/// The same behind the lock, which can take all night.
const UNLOCKED: Duration = Duration::from_secs(1);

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
    pub fn start(folder: PathBuf, models: Models, before: Before) -> (RealEars, Orders) {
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
                router,
                orders: mine,
                show,
                speech: None,
                keys: Vec::new(),
                watch: None,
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
}

struct Listener {
    folder: PathBuf,
    models: Models,
    router: Router,
    orders: Sender<Order>,
    show: UnboundedSender<(Aim, Moment)>,
    /// Ends its helper by itself when nobody has spoken for a while.
    speech: Option<Speech>,
    /// The language that the service heard last, and what the file for the next start says about it.
    before: Before,
    known_language: Option<String>,
    /// Those that should be watched.
    keys: Vec<HoldKey>,
    watch: Option<HoldWatch>,
}

impl Listener {
    fn run(mut self, orders: &Receiver<Order>) {
        self.watch_keys();
        loop {
            let waits_for_the_system = !self.keys.is_empty() && self.watch.is_none();
            let limit = if waits_for_the_system {
                TRY_AGAIN
            } else {
                LOOK_AGAIN
            };
            match orders.recv_timeout(limit) {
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
                    if asked || self.understands() {
                        let listen = || self.listen_safely(None, &changes);
                        listen_between_locks(&changes, UNLOCKED, listen, session::is_locked);
                    }
                    self.router.is_done(number);
                }
                Ok(Order::LetGo(done)) => {
                    self.speech = None;
                    drop(done);
                }
                Ok(Order::Look) | Err(RecvTimeoutError::Timeout) => self.watch_keys(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Whether the person has set up something that understands speech.
    fn understands(&self) -> bool {
        home::look(&self.folder).is_some_and(|settings| match settings.speech.by {
            SpeechBy::ThisComputer => cfg!(feature = "engine") && self.models.any(),
            SpeechBy::Sarvam => speech_service::is_ready(&settings.speech, &Store),
        })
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

    /// The same after a fault. Without this thread, nobody would be heard any more until openctrl starts anew.
    fn listen_safely(&mut self, key: Option<HoldKey>, changes: &Receiver<Change>) -> bool {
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

    /// Without a key it is hands-free. Returns whether only the lock has ended that.
    fn listen(&mut self, key: Option<HoldKey>, changes: &Receiver<Change>) -> bool {
        if self.speech.is_none() {
            self.speech = Speech::new().ok();
        }
        let settings = home::look(&self.folder);
        let aim = aim(key, settings.as_ref());
        let set = settings.as_ref().map(|settings| &settings.speech);
        let language = set.and_then(language);
        let service = set.and_then(|set| speech_service::chosen(set, &Store));
        let before = self.before.clone();
        let mut body = ThisComputer {
            service: service.map(|service| Service {
                before,
                translates: aim == Aim::Bar,
                ..service
            }),
            installed: language.and_then(|language| self.models.ready_for(language)),
            language,
            settings,
            speech: self.speech.as_ref(),
            notes: self.folder.join("asked-apps-speech"),
            hands: None,
            works: &self.router.works,
            locked: (None, false),
        };
        let show = &self.show;
        let mut show = |moment| {
            let _ = show.unbounded_send((aim, moment)); // the app is about to end
        };
        let is_locked = match key {
            Some(_) => {
                listen(&mut body, aim, changes, &mut show);
                false
            }
            None => listen_on(&mut body, changes, TAP, &mut show),
        };
        speech_service::keep_language(&self.folder, &self.before, &mut self.known_language);
        is_locked
    }
}

fn broken(by_key: bool) -> Moment {
    let title = "openctrl could not listen";
    let text = "This is a fault in openctrl. Try it once more.";
    match by_key {
        true => problem(title, text, None),
        false => Moment::Closed {
            why: format!("{title}. {text}"),
        },
    }
}

/// Like `listen`, but after a fault it says that it was only a pause, unless it had just begun. `broke` hears that then.
fn unless_it_breaks(
    worked: Duration,
    listen: impl FnOnce() -> bool,
    broke: impl FnOnce(bool),
) -> bool {
    let since = Instant::now();
    catch_unwind(AssertUnwindSafe(listen)).unwrap_or_else(|_| {
        let goes_on = since.elapsed() >= worked;
        broke(goes_on);
        goes_on
    })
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

/// Listens once more after each time that the computer was locked, because a task goes on then as well, and has to hear "stop".
/// Ends when nobody wants to be heard any more. `listen` returns whether only the lock or a fault has ended it.
fn listen_between_locks(
    changes: &Receiver<Change>,
    every: Duration,
    mut listen: impl FnMut() -> bool,
    mut is_locked: impl FnMut() -> bool,
) {
    // The microphone may also go away together with the screen.
    while listen() || is_locked() {
        loop {
            match changes.recv_timeout(every) {
                Err(RecvTimeoutError::Timeout) if is_locked() => {}
                Err(RecvTimeoutError::Timeout) => break,
                _ => return, // the bar is closed, or somebody holds a key
            }
        }
    }
}

/// What listening needs, for one time of holding a key.
struct ThisComputer<'a> {
    settings: Option<Settings>,
    /// Only if the person chose it and gave openctrl a key. Then nothing here recognizes the words.
    service: Option<Service>,
    language: Option<&'static Language>,
    installed: Option<Installed>,
    speech: Option<&'a Speech>,
    /// Lists the apps that were asked to show their controls. A task has a list of its own.
    notes: PathBuf,
    /// Only if the words go into a field.
    hands: Option<(Box<dyn Desktop>, Rules)>,
    works: &'a AtomicBool,
    /// Whether it was, and when that was asked.
    locked: (Option<Instant>, bool),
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
            (tools::desktop(notes), tools::rules(settings))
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
            has_key: !by_service || self.service.is_some(),
            has_engine: by_service || cfg!(feature = "engine") && self.speech.is_some(),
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
        let all = microphone::list()?;
        let choice = microphone::choose(&all, wanted).ok_or(Trouble::Gone)?;
        Ok(Box::new(microphone::record(&choice.microphone.id)?))
    }

    fn recognize(&mut self, tell: Box<dyn FnMut(Heard) + Send>) -> Option<Box<dyn Recognizer>> {
        if self.by_service() {
            return Some(Box::new(self.service.as_ref()?.listen(tell)));
        }
        let recording = self
            .speech?
            .listen(self.installed.as_ref()?, self.language?, tell);
        Some(Box::new(recording))
    }

    fn plays(&mut self) -> bool {
        microphone::computer_plays()
    }

    fn in_a_call(&mut self) -> bool {
        microphone::others_record()
    }

    fn works(&mut self) -> bool {
        self.works.load(Ordering::Relaxed)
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

/// Passes what happens to a key on to whoever listens at that moment.
#[derive(Clone, Default)]
struct Router {
    held: Arc<Mutex<Option<Held>>>,
    /// Counts the times that it listened hands-free.
    number: Arc<AtomicU64>,
    /// Whether openctrl does something that a word could stop. The bar tells with every moment that it shows.
    works: Arc<AtomicBool>,
}

struct Held {
    number: u64,
    /// Nothing while it listens hands-free.
    key: Option<HoldKey>,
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
        let mut current = self.current();
        if current.is_some() {
            return None;
        }
        let (send, changes) = channel();
        let number = 1 + self.number.fetch_add(1, Ordering::Relaxed);
        *current = Some(Held {
            number,
            key: None,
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
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Which keys to watch. None as long as nobody could understand the words, so that a person who never speaks to openctrl is not
/// watched for it.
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
    /// The one of the service, if the person chose it.
    has_key: bool,
    has_engine: bool,
    knows_language: bool,
    has_model: bool,
    microphone: Permission,
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::Part;
    use openctrl_core::hold::End;
    use openctrl_core::settings::{self, Keys};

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
        let why = loop {
            assert!(Instant::now() < end, "nobody said why");
            match moments.try_recv() {
                Ok((Aim::Bar, Moment::Closed { why })) => break why,
                _ => thread::sleep(Duration::from_millis(5)),
            }
        };
        assert!(!why.is_empty());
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
            (vec![true, false], vec![true, true, true, false, false], 2),
            (vec![true, true, false], vec![true, false, true, false], 3),
            // It was open again before anybody asked.
            (vec![true, false], vec![false], 2),
            // The microphone went away with the screen.
            (vec![false, false], vec![true, true, false, false], 2),
            (vec![false], vec![false], 1),
        ] {
            let (_wants, changes) = channel();
            let (mut ends, mut locked) = (ends.into_iter(), locked.into_iter());
            let mut listened = 0;
            let listen = || {
                listened += 1;
                ends.next().unwrap()
            };
            let is_locked = || locked.next().unwrap_or(false);
            listen_between_locks(&changes, every, listen, is_locked);
            assert_eq!(listened, times);
        }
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
                false
            };
            unless_it_breaks(Duration::ZERO, hears, |goes_on| told.push(goes_on))
        };
        listen_between_locks(&changes, Duration::from_millis(5), listen, || false);
        assert_eq!((listened, told), (3, vec![true, true]));

        // It breaks every time, so it ends and says so.
        let (mut listened, mut told) = (0, vec![]);
        let listen = || {
            listened += 1;
            let hears = || panic!("a fault");
            unless_it_breaks(STALE, hears, |goes_on| told.push(goes_on))
        };
        listen_between_locks(&changes, Duration::from_millis(5), listen, || false);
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
            true
        };
        listen_between_locks(&changes, Duration::from_millis(5), listen, is_locked);
        assert_eq!(listened, 1);
    }

    fn ears(name: &str) -> (RealEars, Orders) {
        let folder =
            std::env::temp_dir().join(format!("openctrl-test-{}-{name}", std::process::id()));
        let store = openctrl_speech::Store::new(folder.join("speech"), "http://127.0.0.1:9");
        RealEars::start(folder, Models::new(store), Before::default())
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
