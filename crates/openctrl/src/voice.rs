//! Listens while the person holds a key, and brings the words where they belong.

mod after;
mod alone;
mod aside;
pub mod filming;
mod hands_free;
pub mod names;
mod own_sound;
pub mod player;
mod reach;
mod recognizing;
mod sentence;
mod unheard;
pub mod wake;

pub use aside::Besides;
pub use hands_free::{Ended, listen_on};
use openctrl_core::dictation::{Ending, Refused};
use openctrl_core::hold::{Cancel, Change, End, LONGEST};
use openctrl_core::name::without_name;
use openctrl_core::sentence::Sentences;
use openctrl_core::spoken::with_usual_sites;
use openctrl_core::{App, Part, Wish};
use openctrl_desktop::microphone::{Event, Trouble};
use openctrl_speech::{Heard, Lost, SAMPLES_A_SECOND};
use openctrl_ui::{Aim, AtWork, Listening, Moment, RunningFilm};
pub use own_sound::without_own_sound;
pub use reach::Reach;
use reach::no_service;
pub use recognizing::Tell;
use recognizing::{Recognizing, is_surely_meant};
use std::any::Any;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};
pub use wake::{Carried, Place, Waits, next_or_name};

/// What listening needs from this computer. Tests bring their own.
pub trait Body {
    type Field;

    /// Why nobody can listen now, such as without a model or a permission.
    fn problem(&mut self) -> Option<Moment>;
    /// Where the words will go.
    fn field(&mut self) -> Result<Self::Field, Refused>;
    /// Why nobody may listen any more.
    fn forbidden(&mut self) -> Option<String>;
    fn write(&mut self, field: Self::Field, words: &str) -> Ending;
    fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble>;
    /// Whether one was on since the bar was opened. If it goes away, that very one is waited for.
    fn had_microphone(&self) -> bool;
    /// Whether somebody called openctrl by its name, and not with a hand. That may have been a mistake.
    fn was_called(&self) -> bool;
    /// The recording that runs, or the last one until the next begins, if the voice of the person is in it. Then what they say is for that,
    /// see `filming`. Returns at once.
    fn recording(&self) -> Option<Arc<dyn RunningFilm>>;
    /// The words come to `tell`, on another thread.
    fn recognize(&mut self, tell: Tell) -> Option<Box<dyn Recognizer>>;
    /// The same, but never by a service. For what somebody says in a call, and for everything while the service does not work.
    fn recognize_here(&mut self, tell: Tell) -> Option<Box<dyn Recognizer>>;
    /// The service that recognizes what they say, if the person chose one. Nothing if this computer does.
    fn service(&self) -> Option<Reach>;
    /// Whether this computer knows the language that they speak most, so that it can do without the service.
    fn knows_here(&self) -> bool;
    /// The apps that are here, as far as they are known by now.
    fn apps(&self) -> Vec<App>;
    /// By host, as the person has set them.
    fn usual_sites(&self) -> Vec<String>;
    /// Whether this computer plays sound right now. The microphone would take a video for the person.
    fn plays(&mut self) -> bool;
    /// The same about the player in the window for cutting, see `player`.
    fn own_plays(&self) -> bool;
    /// Whether another program uses a microphone right now, such as for a call. Then the person talks to somebody else.
    fn in_a_call(&mut self) -> bool;
    /// What openctrl does right now that a word could stop.
    fn at_work(&self) -> AtWork;
    fn works(&self) -> bool {
        self.at_work().is_any()
    }
    /// Whoever speaks into the room then may be anybody. Asked all the time.
    fn is_locked(&mut self) -> bool;
    /// Keeps the display on until this is dropped, because speech is no input for the system.
    fn stay_awake(&mut self) -> Box<dyn Any>;
}

/// One that is on.
pub trait Microphone {
    fn next(&mut self, limit: Duration) -> Option<Event>;
    fn hears(&self) -> bool;
    /// Whether the first sentence is one in which somebody has heard the name of openctrl.
    fn begins_with_name(&self) -> bool {
        false
    }
    /// Whether that sentence began while openctrl's own player played, see `player`.
    fn begins_beside_player(&self) -> bool {
        false
    }
    /// Turns it off and gives the rest.
    fn finish(self: Box<Self>) -> Vec<f32>;
}

pub trait Recognizer {
    fn hear(&self, sound: &[f32]);
    fn finish(&self);
}

/// The longest wait for sound, so that a key that goes up is noticed soon.
const STEP: Duration = Duration::from_millis(30);
/// After so much sound it looks again whether it may listen. That asks the app in front, which takes a moment.
const LOOK_AGAIN: usize = SAMPLES_A_SECOND / 2;

/// The keys say themselves when it is too long. This is for the day when they do not, so that nobody is recorded for hours.
const MOST: usize = (LONGEST.as_secs() as usize + 5) * SAMPLES_A_SECOND;

/// Whether nobody says anything for a moment, and all of it is recognized. The recognition is a little behind the voice, so with
/// `without_news` samples since the last new word.
fn rests(quiet: Duration, without_news: usize) -> bool {
    quiet >= Duration::from_millis(250) && without_news >= SAMPLES_A_SECOND * 15 / 100
}

/// One time of holding the key, from its `Change::Begin` to the end. `changes` are the ones of this key only.
pub fn listen<B: Body>(
    body: &mut B,
    aim: Aim,
    changes: &Receiver<Change>,
    show: &mut dyn FnMut(Moment),
) {
    let (began, mut is_up) = (Instant::now(), None);
    let moment = attend(body, aim, changes, &mut |moment| {
        if matches!(moment, Moment::Finishing { .. }) {
            is_up = Some(Instant::now());
        }
        show(moment);
    });
    // Whoever holds the key for the bar means openctrl. What goes into a field is what they show in their video. Recognizing the words
    // takes a moment, and meanwhile they speak on for the video.
    if let Some(film) = body.recording().filter(|_| aim == Aim::Bar) {
        film.own_command(began, is_up.unwrap_or_else(Instant::now));
        if !filming::runs(&film) {
            film.set_unnoticed(None); // they speak to openctrl, and no longer to their video
        }
    }
    let is_over = matches!(moment, Ok(Moment::Over(_)));
    show(moment.unwrap_or_else(|problem| problem));
    // Whatever else it says has the reason in it, or words that the person needs.
    let why = body.service().filter(|_| is_over);
    if let Some(why) = why.and_then(|it| it.tells(|| body.knows_here())) {
        show(Moment::Instead(why));
    }
}

/// Hands on what openctrl is told: without its own name before it, and with the sites that the person says often as they are
/// written.
fn tells_the_bar(sites: Vec<String>, tell: Sender<Heard>) -> Tell {
    tells(without_name, sites, tell)
}

/// Into a field goes what was said.
fn tells_as_it_is(_: Vec<String>, tell: Sender<Heard>) -> Tell {
    Box::new(move |heard| {
        let _ = tell.send(heard); // nobody waits for them any more
    })
}

/// The same with its name. Whoever listens without a key has to know whether it was said.
fn tells_with_the_name(sites: Vec<String>, tell: Sender<Heard>) -> Tell {
    tells(|words| words, sites, tell)
}

fn tells(what: fn(&str) -> &str, sites: Vec<String>, tell: Sender<Heard>) -> Tell {
    let known = move |words: String| with_usual_sites(what(&words), &sites);
    Box::new(move |heard| {
        let heard = match heard {
            Heard::SoFar(words) => Heard::SoFar(known(words)),
            Heard::English(words) => Heard::English(known(words)),
            Heard::Final(words) => Heard::Final(known(words)),
            other => other,
        };
        let _ = tell.send(heard); // nobody waits for them any more
    })
}

/// The last moment, or the problem that ended it.
fn attend<B: Body>(
    body: &mut B,
    aim: Aim,
    changes: &Receiver<Change>,
    show: &mut dyn FnMut(Moment),
) -> Result<Moment, Moment> {
    if let Some(over) = over_already(changes) {
        return over;
    }
    if let Some(problem) = body.problem() {
        return Err(problem);
    }
    show(Moment::Starting);
    let field = match aim {
        Aim::Field => Some(body.field().map_err(|why| not_here(&why))?),
        Aim::Bar => None,
    };
    // Finding the field takes a moment, and nobody may be heard who let go meanwhile.
    if let Some(over) = over_already(changes) {
        return over;
    }
    let mut microphone = body.microphone().map_err(|trouble| no_sound(&trouble))?;
    let mut held = Held::begin(body, aim)?;
    let end = match held.listens(body, &mut *microphone, changes, show) {
        ControlFlow::Continue(stop) => stop,
        ControlFlow::Break(over) => return over,
    };
    show(Moment::Finishing {
        words: held.now.words.clone(),
    });
    let rest = microphone.finish();
    let wish = match held.ends(body, &rest) {
        Ok(wish) => wish,
        Err(why) => return Ok(rescued(held.now.words, why)),
    };
    let why = match end {
        Stop::Microphone(trouble) if wish.is_empty() => return Err(no_sound(&trouble)),
        _ if wish.is_empty() => return Ok(Moment::Over(wish)),
        Stop::Microphone(_) => "The microphone was disconnected while you spoke.",
        Stop::Key(End::Lost) => "I did not see you let go of the key.",
        Stop::Key(End::TooLong) => "Two minutes are the most for one time.",
        Stop::Key(End::Released) => "",
    };
    Ok(match field {
        // Perhaps not all that the person wanted to say. Nothing may happen with it until they have seen it.
        _ if !why.is_empty() => kept(wish.words, why),
        None => Moment::Over(wish),
        Some(field) => match body.write(field, &wish.words) {
            Ending::Typed => Moment::Over(wish),
            Ending::Nothing => Moment::Over(Wish::default()),
            Ending::Kept { words, why } => Moment::Kept { words, why },
        },
    })
}

/// What is heard while the key is down.
struct Held {
    aim: Aim,
    recognizing: Recognizing,
    now: Listening,
    shown: Option<Listening>,
    /// Samples since it looked whether it may listen here.
    since_look: usize,
    /// All of them so far, and how many there were when the last new word came.
    length: usize,
    new_since: usize,
    sentences: Sentences,
}

impl Held {
    fn begin(body: &mut impl Body, aim: Aim) -> Result<Held, Moment> {
        let through = match aim {
            Aim::Bar => tells_the_bar,
            Aim::Field => tells_as_it_is,
        };
        let recognizing = Recognizing::begin(body, through, Instant::now());
        Ok(Held {
            aim,
            recognizing: recognizing.map_err(lost)?,
            now: Listening {
                loading: true,
                ..Listening::default()
            },
            shown: None,
            since_look: 0,
            length: 0,
            new_since: 0,
            sentences: Sentences::default(),
        })
    }

    /// Until the key is up. It breaks off with the last moment if nothing more is to be done with the words.
    fn listens(
        &mut self,
        body: &mut impl Body,
        microphone: &mut dyn Microphone,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> ControlFlow<Result<Moment, Moment>, Stop> {
        loop {
            if let Some(stop) = self.sees_the_key(changes)? {
                return ControlFlow::Continue(stop);
            }
            self.catches_up(body)?;
            if let Some(stop) = self.hears(microphone) {
                return ControlFlow::Continue(stop);
            }
            if self.aim == Aim::Field && self.since_look >= LOOK_AGAIN {
                self.since_look = 0;
                if let Some(why) = body.forbidden() {
                    return ControlFlow::Break(Err(never(&why)));
                }
            }
            // Before the first sound nobody should think that they can speak.
            let hears = microphone.hears() || self.now.muted;
            if hears && self.shown.as_ref() != Some(&self.now) {
                show(Moment::Listening(self.now.clone()));
                self.shown = Some(self.now.clone());
            }
        }
    }

    fn sees_the_key(
        &mut self,
        changes: &Receiver<Change>,
    ) -> ControlFlow<Result<Moment, Moment>, Option<Stop>> {
        ControlFlow::Continue(match changes.try_recv() {
            Ok(Change::End(end)) => Some(Stop::Key(end)),
            Ok(Change::Cancel(Cancel::OtherKey)) => {
                return ControlFlow::Break(Ok(Moment::Over(Wish::default())));
            }
            Ok(Change::Cancel(Cancel::Password)) => return ControlFlow::Break(Err(password())),
            Ok(Change::SoonOver) => {
                self.now.soon_over = true;
                None
            }
            Ok(Change::Begin) | Err(TryRecvError::Empty) => None,
            // Nobody would tell that the key is up.
            Err(TryRecvError::Disconnected) => Some(Stop::Key(End::Lost)),
        })
    }

    /// Takes the words that were recognized meanwhile.
    fn catches_up(&mut self, body: &mut impl Body) -> ControlFlow<Result<Moment, Moment>> {
        match self.recognizing.next(body, Duration::ZERO) {
            Some(Heard::Ready) => self.now.loading = false,
            Some(Heard::SoFar(words)) => {
                if self.now.words != words {
                    self.new_since = self.length;
                }
                self.now.words = words;
            }
            // Only the key ends it.
            Some(Heard::Pause { .. } | Heard::English(_) | Heard::Translated(_)) => {}
            Some(Heard::Final(words)) => return ControlFlow::Break(Ok(kept(words, STOPPED))),
            // This computer may make something of it, but only of all of it.
            Some(Heard::Lost(_)) if self.aim == Aim::Bar && body.service().is_some() => {}
            Some(Heard::Lost(why)) => {
                let words = std::mem::take(&mut self.now.words);
                return ControlFlow::Break(Ok(rescued(words, why)));
            }
            None => {}
        }
        ControlFlow::Continue(())
    }

    fn hears(&mut self, microphone: &mut dyn Microphone) -> Option<Stop> {
        match microphone.next(STEP)? {
            Event::Sound { samples, level, .. } => {
                self.recognizing.hear(&samples);
                self.since_look += samples.len();
                self.length += samples.len();
                if self.length > MOST {
                    return Some(Stop::Key(End::TooLong));
                }
                self.now.level = level;
                // Only the key ends it.
                self.sentences.hear(&samples, LONGEST * 2);
                let without_news = self.length - self.new_since;
                self.now.rests = rests(self.sentences.quiet_for(), without_news);
                self.now.muted &= !microphone.hears(); // plain silence arrives, too
            }
            Event::OnlySilence => self.now.muted = true,
            Event::Ended(trouble) => return Some(Stop::Microphone(trouble)),
        }
        None
    }

    /// All that was said, with the last bit of sound. The recognizer has its own limits, so an answer always comes.
    fn ends(&mut self, body: &mut impl Body, rest: &[f32]) -> Result<Wish, Lost> {
        self.recognizing.hear(rest);
        self.recognizing.finish();
        let (mut english, mut translated_from) = (None, None);
        let words = loop {
            match self.recognizing.next(body, STEP) {
                Some(Heard::Final(words)) => break words,
                Some(Heard::Lost(why)) => return self.guesses(body).ok_or(why),
                Some(Heard::SoFar(words)) => self.now.words = words,
                Some(Heard::English(text)) => english = Some(text),
                Some(Heard::Translated(language)) => translated_from = Some(language),
                Some(Heard::Ready | Heard::Pause { .. }) | None => {}
            }
        };
        Ok(match self.aim {
            Aim::Bar => Wish::spoken(&words, english.as_deref()).translated_from(translated_from),
            Aim::Field => words.into(),
        })
    }

    /// What this computer makes of an order if it does not know the language. Dictated words are never guessed.
    fn guesses(&self, body: &mut impl Body) -> Option<Wish> {
        let sound = self.recognizing.sound();
        if self.aim == Aim::Field || sound.is_empty() || sound.len() > aside::LONGEST {
            return None;
        }
        let mut here = Recognizing::begin_here(body, tells_the_bar, Instant::now()).ok()?;
        here.hear(sound);
        here.finish();
        loop {
            match here.next(body, STEP) {
                Some(Heard::Final(words)) => {
                    let wish = Wish::spoken(&words, None);
                    let counts = unheard::ends_what_goes_on(&wish, body).is_some()
                        || is_surely_meant(&wish, body);
                    return counts.then_some(wish);
                }
                Some(Heard::Lost(_)) => return None,
                _ => {}
            }
        }
    }
}

/// What to show if the key is up before anything was turned on.
fn over_already(changes: &Receiver<Change>) -> Option<Result<Moment, Moment>> {
    match changes.try_recv() {
        Ok(Change::Cancel(Cancel::Password)) => Some(Err(password())),
        Ok(Change::End(_) | Change::Cancel(Cancel::OtherKey)) | Err(TryRecvError::Disconnected) => {
            Some(Ok(Moment::Over(Wish::default())))
        }
        Ok(Change::Begin | Change::SoonOver) | Err(TryRecvError::Empty) => None,
    }
}

/// Why it does not listen any more.
enum Stop {
    Key(End),
    Microphone(Trouble),
}

const STOPPED: &str = "I stopped listening too early.";

fn kept(words: String, why: &str) -> Moment {
    Moment::Kept {
        words,
        why: why.into(),
    }
}

/// The words so far, or only the reason if there are none.
fn rescued(words: String, why: Lost) -> Moment {
    if words.trim().is_empty() {
        return lost(why);
    }
    let why = match no_service(why) {
        Some(_) => format!("The rest got lost. {}", reason(why)),
        None => "The rest got lost, because recognizing them stopped.".into(),
    };
    Moment::Kept { words, why }
}

pub fn problem(title: &str, text: &str, fix: Option<&str>) -> Moment {
    Moment::Problem {
        title: title.into(),
        text: text.into(),
        fix: fix.map(|label| (label.into(), Part::Speech)),
    }
}

/// What the person can do about it.
fn reason(why: Lost) -> &'static str {
    match why {
        Lost::CannotLoad => {
            "There may be too little memory free. If it happens again, delete what openctrl loaded for speech in its \
             settings. If nothing was loaded, install openctrl again."
        }
        Lost::Crashed => "Recognizing your words stopped by itself. Please try again.",
        Lost::NoAnswer => "This computer is too busy at the moment. Please try again.",
        Lost::KeyRefused => "Sarvam does not take your key any more. Please enter a new one.",
        Lost::NoCredit => "Your credit at Sarvam is used up. You can buy more on its website.",
        Lost::TooMany => {
            "Sarvam gets too many requests from your account at the moment. Please try again in a minute."
        }
        Lost::Broken => "Sarvam has a problem at the moment. Please try again.",
        Lost::Offline => "I can’t reach Sarvam. Please check your internet connection.",
        Lost::NoKey => "You chose Sarvam, and I have no key for it yet. Please enter it.",
        Lost::KeyLocked => {
            "Your computer does not give me your key for Sarvam. Allow it when it asks."
        }
    }
}

fn lost(why: Lost) -> Moment {
    let fix = matches!(why, Lost::CannotLoad | Lost::KeyRefused | Lost::NoKey);
    let fix = fix.then_some("Open the settings");
    problem("I could not understand you", reason(why), fix)
}

pub fn no_sound(trouble: &Trouble) -> Moment {
    let title = "I can’t hear you";
    let fix = Some("Open the settings");
    match trouble {
        Trouble::NotAllowed => problem(title, "openctrl may not use the microphone yet.", fix),
        Trouble::Gone => problem(title, "No microphone is connected.", fix),
        Trouble::Busy => problem(title, "Another app keeps the microphone for itself.", None),
        Trouble::Broken(why) => problem(title, why, fix),
    }
}

/// For whoever held the key while the words from before were still on their way.
pub fn missed() -> Moment {
    let text = "I was still busy with your last words, so I did not hear you.";
    problem("Please say that again", text, None)
}

pub fn password() -> Moment {
    never("A password is being typed somewhere.")
}

fn never(why: &str) -> Moment {
    problem("I don’t listen here", why, None)
}

fn not_here(why: &Refused) -> Moment {
    match why {
        Refused::Never(why) => never(why),
        Refused::NoField(why) => problem("Your words have nowhere to go", why, None),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::films::tests::Running;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex};

    type Tells = Arc<Mutex<Option<Tell>>>;

    /// What happens next in the pretend world, one after the other.
    pub enum Next {
        Sound,
        /// Only the room.
        Room,
        /// What a muted microphone delivers.
        Nothing,
        Silence,
        Unplugged,
        Key(Change),
        Hears(Heard),
        /// A bank came to the front.
        Bank,
        /// The computer begins or stops to play something.
        Plays(bool),
        /// The same in the window for cutting.
        OwnPlays(bool),
        /// Another program begins or stops to record.
        Call(bool),
        /// The person locks the computer.
        Locked,
        /// From now on every recording gets lost for this reason, or none.
        Loses(Option<Lost>),
        /// Something happens that has nothing to do with the sound, such as the end of a recording.
        Does(Box<dyn FnOnce()>),
    }

    /// What was done, in order. Shared by all pretend parts.
    type Did = Rc<RefCell<Vec<String>>>;

    pub struct World {
        did: Did,
        pub next: Rc<RefCell<VecDeque<Next>>>,
        keys: Option<Sender<Change>>,
        tell: Tells,
        pub problem: Option<Moment>,
        refused: Option<Refused>,
        pub no_microphone: Option<Trouble>,
        pub no_recognizer: bool,
        pub had_microphone: bool,
        pub was_called: bool,
        pub recording: Option<Arc<dyn RunningFilm>>,
        /// One that begins while somebody speaks.
        pub begins_later: Rc<RefCell<Option<Arc<dyn RunningFilm>>>>,
        pub begins_with_name: bool,
        pub begins_beside_player: bool,
        bank: Rc<RefCell<bool>>,
        plays: Rc<RefCell<bool>>,
        own_plays: Rc<RefCell<bool>>,
        call: Rc<RefCell<bool>>,
        /// A task does.
        pub works: bool,
        /// Something else does, such as the recording.
        pub other_works: bool,
        pub asks: Option<openctrl_ui::Asks>,
        pub locked: Rc<RefCell<bool>>,
        /// What the display was told, after how many steps were left to come.
        pub display: Rc<RefCell<Vec<(&'static str, usize)>>>,
        ending: Ending,
        pub loses: Rc<RefCell<Option<Lost>>>,
        pub final_words: &'static str,
        /// The same for a test in which they change.
        pub says: Option<Rc<Cell<&'static str>>>,
        pub final_english: Option<&'static str>,
        /// A service recognizes the words, and this is what the model on this computer hears in the same sound. Or there is none.
        pub here: Option<Result<&'static str, ()>>,
        /// The service takes everything and never says a word.
        pub is_silent: bool,
        /// That model knows the language of the person.
        pub knows_here: bool,
        pub reach: Reach,
        pub translated_from: Option<&'static str>,
        pub sites: Vec<String>,
        /// How many samples come at once.
        pub piece: usize,
        /// When the microphone goes on. In the time of a test, each piece of sound takes as long as it would in a real one.
        pub goes_on: Instant,
    }

    impl World {
        pub fn new(next: impl IntoIterator<Item = Next>) -> World {
            World {
                did: Rc::default(),
                next: Rc::new(RefCell::new(next.into_iter().collect())),
                keys: None,
                tell: Tells::default(),
                problem: None,
                refused: None,
                no_microphone: None,
                no_recognizer: false,
                had_microphone: false,
                was_called: false,
                recording: None,
                begins_later: Rc::default(),
                begins_with_name: false,
                begins_beside_player: false,
                bank: Rc::default(),
                plays: Rc::default(),
                own_plays: Rc::default(),
                call: Rc::default(),
                works: false,
                other_works: false,
                asks: None,
                locked: Rc::default(),
                display: Rc::default(),
                ending: Ending::Typed,
                loses: Rc::default(),
                final_words: "see you at five",
                says: None,
                final_english: None,
                here: None,
                is_silent: false,
                knows_here: false,
                reach: Reach::default(),
                translated_from: None,
                sites: Vec::new(),
                piece: 160,
                goes_on: Instant::now(),
            }
        }

        /// Before something other than [`World::run`] listens.
        pub fn has_keys(&mut self) {
            self.keys = Some(channel().0);
        }

        pub fn does(&self, what: &str) {
            self.did.borrow_mut().push(what.into());
        }

        /// What [`World::did`] gives, for something that looks at it in between.
        pub fn did_so_far(&self) -> Rc<RefCell<Vec<String>>> {
            self.did.clone()
        }

        pub fn did(&self) -> Vec<String> {
            self.did.borrow().clone()
        }

        /// Everything that was shown, and what was done.
        pub fn run(mut self, aim: Aim) -> (Vec<Moment>, Vec<String>) {
            let (keys, changes) = channel();
            self.keys = Some(keys);
            let mut shown = Vec::new();
            listen(&mut self, aim, &changes, &mut |moment| shown.push(moment));
            let did = self.did.borrow().clone();
            (shown, did)
        }

        /// What has ended the listening without a key, and whether the bar hears that it goes on.
        pub fn ends_hands_free(mut self) -> (Ended, bool) {
            let (keys, changes) = channel();
            self.keys = Some(keys);
            let mut waits = false;
            let mut show = |moment| waits = matches!(moment, Moment::Closed { pauses: true, .. });
            let ended = listen_on(&mut self, &changes, Duration::ZERO, &mut show);
            (ended, waits)
        }

        /// The same without a key being held.
        pub fn run_hands_free(mut self) -> (Vec<Moment>, Vec<String>) {
            let (keys, changes) = channel();
            self.keys = Some(keys);
            let mut shown = Vec::new();
            let mut show = |moment| shown.push(moment);
            listen_on(&mut self, &changes, Duration::ZERO, &mut show);
            let did = self.did.borrow().clone();
            (shown, did)
        }
    }

    struct Sound {
        begins_beside_player: bool,
        begins_with_name: bool,
        did: Did,
        next: Rc<RefCell<VecDeque<Next>>>,
        keys: Sender<Change>,
        tell: Tells,
        bank: Rc<RefCell<bool>>,
        plays: Rc<RefCell<bool>>,
        own_plays: Rc<RefCell<bool>>,
        call: Rc<RefCell<bool>>,
        locked: Rc<RefCell<bool>>,
        loses: Rc<RefCell<Option<Lost>>>,
        piece: usize,
        heard: bool,
        until: Instant,
    }

    impl Sound {
        fn piece(&mut self, value: f32) -> Option<Event> {
            self.until += Duration::from_secs(1) * self.piece as u32 / SAMPLES_A_SECOND as u32;
            Some(Event::Sound {
                samples: vec![value; self.piece],
                level: value,
                until: self.until,
            })
        }
    }

    /// Lets the display go dark again when nobody holds it any more.
    struct Awake {
        display: Rc<RefCell<Vec<(&'static str, usize)>>>,
        next: Rc<RefCell<VecDeque<Next>>>,
    }

    impl Drop for Awake {
        fn drop(&mut self) {
            let left = self.next.borrow().len();
            self.display.borrow_mut().push(("may sleep", left));
        }
    }

    struct Words {
        did: Did,
        tell: Tells,
        last: &'static str,
        is_silent: bool,
        loses: Rc<RefCell<Option<Lost>>>,
        english: Option<&'static str>,
        translated_from: Option<&'static str>,
    }

    impl World {
        fn words(&self, tell: Tell) -> Option<Words> {
            if self.no_recognizer {
                return None;
            }
            *self.tell.lock().unwrap() = Some(tell);
            Some(Words {
                did: self.did.clone(),
                tell: self.tell.clone(),
                last: self.says.as_ref().map_or(self.final_words, |it| it.get()),
                is_silent: false,
                loses: self.loses.clone(),
                english: self.final_english,
                translated_from: self.translated_from,
            })
        }
    }

    impl Body for World {
        type Field = &'static str;

        fn problem(&mut self) -> Option<Moment> {
            self.problem.clone()
        }

        fn field(&mut self) -> Result<&'static str, Refused> {
            self.did.borrow_mut().push("field".into());
            self.refused.clone().map_or(Ok("the message"), Err)
        }

        fn forbidden(&mut self) -> Option<String> {
            self.bank
                .borrow()
                .then(|| "openctrl stays out of banks.".into())
        }

        fn write(&mut self, field: &'static str, words: &str) -> Ending {
            self.did
                .borrow_mut()
                .push(format!("write {words:?} into {field}"));
            self.ending.clone()
        }

        fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
            if let Some(trouble) = self.no_microphone.clone() {
                return Err(trouble);
            }
            self.had_microphone = true;
            self.did.borrow_mut().push("microphone on".into());
            Ok(Box::new(Sound {
                did: self.did.clone(),
                next: self.next.clone(),
                keys: self.keys.clone().unwrap(),
                tell: self.tell.clone(),
                bank: self.bank.clone(),
                plays: self.plays.clone(),
                own_plays: self.own_plays.clone(),
                call: self.call.clone(),
                locked: self.locked.clone(),
                loses: self.loses.clone(),
                piece: self.piece,
                heard: false,
                until: self.goes_on,
                begins_with_name: self.begins_with_name,
                begins_beside_player: self.begins_beside_player,
            }))
        }

        fn had_microphone(&self) -> bool {
            self.had_microphone
        }

        fn was_called(&self) -> bool {
            self.was_called
        }

        fn recording(&self) -> Option<Arc<dyn RunningFilm>> {
            let later = || self.begins_later.borrow().clone();
            self.recording.clone().or_else(later)
        }

        fn recognize(&mut self, tell: Tell) -> Option<Box<dyn Recognizer>> {
            if self.here.is_some() {
                self.did.borrow_mut().push("asks the service".into());
            }
            let words = self.words(tell)?;
            Some(Box::new(Words {
                is_silent: self.is_silent,
                ..words
            }))
        }

        fn recognize_here(&mut self, tell: Tell) -> Option<Box<dyn Recognizer>> {
            self.did.borrow_mut().push("only here".into());
            let words = self.words(tell)?;
            let Some(here) = self.here else {
                return Some(Box::new(words));
            };
            Some(Box::new(Words {
                last: here.ok()?,
                loses: Rc::default(),
                english: None,
                translated_from: None,
                ..words
            }))
        }

        fn service(&self) -> Option<Reach> {
            self.here.is_some().then(|| self.reach.clone())
        }

        fn knows_here(&self) -> bool {
            self.knows_here
        }

        fn apps(&self) -> Vec<App> {
            vec![App {
                name: "Calculator".into(),
                path: "/Applications/Calculator.app".into(),
            }]
        }

        fn usual_sites(&self) -> Vec<String> {
            self.sites.clone()
        }

        fn plays(&mut self) -> bool {
            *self.plays.borrow()
        }

        fn own_plays(&self) -> bool {
            *self.own_plays.borrow()
        }

        fn in_a_call(&mut self) -> bool {
            *self.call.borrow()
        }

        fn at_work(&self) -> AtWork {
            AtWork {
                task: self.works,
                other: self.other_works,
                asks: self.asks.clone(),
            }
        }

        fn is_locked(&mut self) -> bool {
            *self.locked.borrow()
        }

        fn stay_awake(&mut self) -> Box<dyn Any> {
            let next = self.next.clone();
            let left = next.borrow().len();
            self.display.borrow_mut().push(("stays awake", left));
            let display = self.display.clone();
            Box::new(Awake { display, next })
        }
    }

    impl Microphone for Sound {
        fn next(&mut self, _: Duration) -> Option<Event> {
            let next = self.next.borrow_mut().pop_front();
            match next.expect("it listens for ever") {
                Next::Sound => {
                    self.heard = true;
                    return self.piece(0.5);
                }
                Next::Room => {
                    self.heard = true;
                    return self.piece(0.0);
                }
                Next::Nothing => return self.piece(0.0),
                Next::Silence => return Some(Event::OnlySilence),
                Next::Unplugged => return Some(Event::Ended(Trouble::Gone)),
                Next::Key(change) => self.keys.send(change).unwrap(),
                // Without a recording nobody recognizes anything.
                Next::Hears(heard) => {
                    if let Some(tell) = self.tell.lock().unwrap().as_mut() {
                        tell(heard);
                    }
                }
                Next::Bank => *self.bank.borrow_mut() = true,
                Next::Plays(plays) => *self.plays.borrow_mut() = plays,
                Next::OwnPlays(plays) => *self.own_plays.borrow_mut() = plays,
                Next::Call(call) => *self.call.borrow_mut() = call,
                Next::Locked => *self.locked.borrow_mut() = true,
                Next::Loses(why) => *self.loses.borrow_mut() = why,
                Next::Does(something) => something(),
            }
            None
        }

        fn hears(&self) -> bool {
            self.heard
        }

        fn begins_with_name(&self) -> bool {
            self.begins_with_name
        }

        fn begins_beside_player(&self) -> bool {
            self.begins_beside_player
        }

        fn finish(self: Box<Self>) -> Vec<f32> {
            vec![0.25; 40]
        }
    }

    impl Drop for Sound {
        fn drop(&mut self) {
            self.did.borrow_mut().push("microphone off".into());
        }
    }

    impl Recognizer for Words {
        fn hear(&self, sound: &[f32]) {
            self.did.borrow_mut().push(format!("hear {}", sound.len()));
        }

        fn finish(&self) {
            self.did.borrow_mut().push("finish".into());
            let mut tell = self.tell.lock().unwrap();
            let tell = tell.as_mut().unwrap();
            if self.is_silent {
                return;
            }
            if let Some(why) = *self.loses.borrow() {
                return tell(Heard::Lost(why));
            }
            if let Some(english) = self.english {
                tell(Heard::English(english.into()));
            }
            if let Some(language) = self.translated_from {
                tell(Heard::Translated(language.into()));
            }
            tell(Heard::Final(self.last.into()));
        }
    }

    const RELEASED: Next = Next::Key(Change::End(End::Released));

    pub fn so_far(words: &str) -> Next {
        Next::Hears(Heard::SoFar(words.into()))
    }

    pub fn over(words: &str) -> Moment {
        Moment::Over(words.into())
    }

    /// The same as a command. The AI hears that somebody said it.
    pub fn asked(words: &str) -> Moment {
        Moment::Over(Wish::spoken(words, None))
    }

    fn listening(moment: &Moment) -> Option<&Listening> {
        match moment {
            Moment::Listening(now) => Some(now),
            _ => None,
        }
    }

    #[test]
    fn words_go_into_the_field_once_and_after_the_key_is_up() {
        let world = World::new([
            Next::Sound,
            Next::Hears(Heard::Ready),
            so_far("see you"),
            Next::Sound,
            RELEASED,
        ]);
        let (shown, did) = world.run(Aim::Field);
        assert_eq!(
            did,
            [
                "field",
                "microphone on",
                "hear 160",
                "hear 160",
                "microphone off",
                "hear 40",
                "finish",
                "write \"see you at five\" into the message",
            ]
        );
        assert_eq!(shown[0], Moment::Starting, "nobody should speak yet");
        let now: Vec<_> = shown.iter().filter_map(listening).collect();
        assert!(now[0].loading && now[0].words.is_empty() && now[0].level > 0.0);
        let last = now.last().unwrap();
        assert!(!last.loading && last.words == "see you");
        let end = [
            Moment::Finishing {
                words: "see you".into(),
            },
            over("see you at five"),
        ];
        assert_eq!(shown[shown.len() - 2..], end);
    }

    #[test]
    fn words_for_the_bar_go_nowhere_else() {
        let (shown, did) = World::new([Next::Sound, RELEASED]).run(Aim::Bar);
        assert_eq!(shown.last(), Some(&asked("see you at five")));
        assert!(!did.iter().any(|it| it == "field" || it.contains("write")));
    }

    #[test]
    fn an_address_in_a_command_is_written_as_one_but_not_in_a_text() {
        for (aim, expected) in [
            (Aim::Bar, asked("open example.com")),
            (Aim::Field, over("open example dot com")),
        ] {
            let mut world = World::new([Next::Sound, RELEASED]);
            world.final_words = "open example dot com";
            assert_eq!(world.run(aim).0.last(), Some(&expected));
        }
    }

    #[test]
    fn a_command_in_another_language_brings_its_meaning_along() {
        let mut world = World::new([Next::Sound, RELEASED]);
        world.final_words = "example dot com திற";
        world.final_english = Some("Open example dot com.");
        let expected = Wish {
            words: "example.com திற".into(),
            english: Some("Open example.com.".into()),
            spoken: true,
            translated_from: None,
        };
        assert_eq!(world.run(Aim::Bar).0.last(), Some(&Moment::Over(expected)));
    }

    #[test]
    fn what_is_said_with_the_key_for_the_bar_is_not_in_the_video() {
        for (aim, told) in [(Aim::Bar, &["openctrl was meant"][..]), (Aim::Field, &[])] {
            let film = Arc::new(Running::with_my_voice());
            let mut world = World::new([Next::Sound, RELEASED]);
            world.recording = Some(film.clone());
            let (shown, _) = world.run(aim);
            println!("{shown:?}");
            assert_eq!(film.told(), told);
        }
    }

    /// Whoever holds the key does not explain anything any more.
    #[test]
    fn whoever_holds_the_key_knows_that_the_recording_is_over() {
        for (aim, knows) in [(Aim::Bar, true), (Aim::Field, false)] {
            let film = Arc::new(Running::with_my_voice());
            film.ends_by_itself(Instant::now());
            let mut world = World::new([Next::Sound, RELEASED]);
            world.recording = Some(film.clone());
            world.run(aim);
            assert_eq!(film.unnoticed().is_none(), knows, "{aim:?}");
        }
    }

    /// The bar shows the right one while the person still speaks, because their site may open before the end.
    #[test]
    fn a_site_that_they_say_often_is_understood_from_the_first_word_to_the_last() {
        let world = |aim| {
            let mut world = World::new([
                Next::Sound,
                so_far("go to open cattle.in"),
                Next::Sound,
                RELEASED,
            ]);
            world.sites = vec!["openkettle.in".into()];
            world.final_words = "open cattle dot in போ";
            world.final_english = Some("Go to the Open Cattle website.");
            world.run(aim)
        };
        let shown = world(Aim::Bar).0;
        let words = |moment: &Moment| match moment {
            Moment::Listening(now) => Some(now.words.clone()),
            _ => None,
        };
        let last = shown.iter().filter_map(words).next_back();
        assert_eq!(last.as_deref(), Some("go to openkettle.in"));
        let expected = Wish {
            words: "open openkettle.in போ".into(),
            english: Some("Go to the openkettle.in website.".into()),
            spoken: true,
            translated_from: None,
        };
        assert_eq!(shown.last(), Some(&Moment::Over(expected)));
        // A letter gets what was said.
        let expected = over("open cattle dot in போ");
        assert_eq!(world(Aim::Field).0.last(), Some(&expected));
    }

    #[test]
    fn a_letter_may_hold_its_name_but_a_command_does_not_begin_with_it() {
        let world = |aim| {
            let mut world = World::new([Next::Sound, RELEASED]);
            world.final_words = "Hey openctrl, stop";
            world.final_english = Some("Hey Open Control, stop!");
            world.run(aim).0.pop()
        };
        let command = Wish::spoken("stop", Some("stop!"));
        assert_eq!(world(Aim::Bar), Some(Moment::Over(command)));
        assert_eq!(world(Aim::Field), Some(over("Hey openctrl, stop")));
    }

    #[test]
    fn a_command_of_which_only_a_translation_is_left_says_so() {
        let mut world = World::new([Next::Sound, RELEASED]);
        world.final_words = "Write to Sam.";
        world.translated_from = Some("Hindi");
        let expected = Wish::spoken("Write to Sam.", None).translated_from(Some("Hindi".into()));
        assert_eq!(world.run(Aim::Bar).0.last(), Some(&Moment::Over(expected)));
    }

    #[test]
    fn nothing_is_typed_after_another_key_or_near_a_password() {
        for (why, problem) in [(Cancel::OtherKey, false), (Cancel::Password, true)] {
            let world = World::new([
                Next::Sound,
                so_far("my secret"),
                Next::Key(Change::Cancel(why)),
            ]);
            let (shown, did) = world.run(Aim::Field);
            assert_eq!(did.last().unwrap(), "microphone off", "{why:?}: {did:?}");
            let end = shown.last().unwrap();
            assert_eq!(matches!(end, Moment::Problem { .. }), problem, "{end:?}");
            assert!(problem || *end == over(""));
        }
    }

    /// Whoever holds the key speaks to openctrl, and it is the way out if some program always records.
    #[test]
    fn a_key_that_is_held_counts_also_during_a_call_and_music() {
        let sounds = [Next::Call(true), Next::Plays(true), Next::Sound, RELEASED];
        let (shown, _) = World::new(sounds).run(Aim::Bar);
        assert_eq!(shown.last(), Some(&asked("see you at five")));
    }

    /// The microphone goes off, and the words are gone too.
    #[test]
    fn nobody_listens_any_more_when_a_forbidden_place_comes_to_the_front() {
        let mut next = vec![Next::Sound, Next::Bank];
        next.extend((0..200).map(|_| Next::Sound));
        let world = World::new(next);
        let left = world.next.clone();
        let (shown, did) = world.run(Aim::Field);
        assert!(!left.borrow().is_empty(), "it went on for too long");
        assert_eq!(did.last().unwrap(), "microphone off");
        let Moment::Problem { text, .. } = shown.last().unwrap() else {
            panic!("{shown:?}");
        };
        assert!(text.contains("stays out of banks"));
    }

    #[test]
    fn the_microphone_stays_off_if_the_words_have_nowhere_to_go() {
        for refused in [
            Refused::Never("openctrl stays out of password managers.".into()),
            Refused::NoField("Click into a text field first.".into()),
        ] {
            let mut world = World::new([]);
            world.refused = Some(refused);
            let (shown, did) = world.run(Aim::Field);
            assert_eq!(did, ["field"]);
            assert!(matches!(shown.last(), Some(Moment::Problem { .. })));
        }
        let mut world = World::new([]);
        world.problem = Some(over("the model is missing"));
        let (shown, did) = world.run(Aim::Field);
        assert_eq!(did, [""; 0]);
        assert_eq!(shown, [over("the model is missing")]);
    }

    /// The screen may have been locked meanwhile, or the key is still down and letters would be shortcuts.
    #[test]
    fn words_wait_for_the_person_if_nobody_saw_the_key_go_up() {
        let all = [End::Lost, End::TooLong].into_iter();
        for (end, aim) in all.flat_map(|end| [(end, Aim::Field), (end, Aim::Bar)]) {
            let world = World::new([Next::Sound, Next::Key(Change::End(end))]);
            let (shown, did) = world.run(aim);
            assert!(!did.iter().any(|it| it.contains("write")), "{did:?}");
            let Some(Moment::Kept { words, why }) = shown.last() else {
                panic!("{shown:?}");
            };
            assert_eq!(words, "see you at five");
            assert!(!why.is_empty());
        }
    }

    #[test]
    fn words_that_did_not_arrive_are_not_lost() {
        let mut world = World::new([Next::Sound, RELEASED]);
        let kept = Moment::Kept {
            words: "see you at five".into(),
            why: "Something else came to the front.".into(),
        };
        world.ending = Ending::Kept {
            words: "see you at five".into(),
            why: "Something else came to the front.".into(),
        };
        assert_eq!(world.run(Aim::Field).0.last(), Some(&kept));
    }

    #[test]
    fn a_microphone_that_disappears_does_not_take_the_words_with_it() {
        let world = World::new([Next::Sound, Next::Unplugged]);
        let (shown, did) = world.run(Aim::Field);
        assert!(did.contains(&"finish".to_string()));
        let Some(Moment::Kept { words, why }) = shown.last() else {
            panic!("{shown:?}");
        };
        assert_eq!(words, "see you at five");
        assert!(why.contains("microphone"), "{why}");
        // Without any words there is nothing to keep, only the reason to tell.
        let mut world = World::new([Next::Unplugged]);
        world.final_words = "";
        let (shown, _) = world.run(Aim::Bar);
        assert!(matches!(shown.last(), Some(Moment::Problem { .. })));
    }

    #[test]
    fn a_microphone_that_does_not_open_says_why() {
        for (trouble, leads_on) in [
            (Trouble::NotAllowed, true),
            (Trouble::Gone, true),
            (Trouble::Busy, false),
        ] {
            let mut world = World::new([]);
            world.no_microphone = Some(trouble);
            let (shown, _) = world.run(Aim::Bar);
            let Some(Moment::Problem { fix, .. }) = shown.last() else {
                panic!("{shown:?}");
            };
            assert_eq!(fix.is_some(), leads_on);
        }
    }

    #[test]
    fn a_muted_microphone_is_noticed_and_forgiven() {
        let still_muted = World::new([Next::Silence, Next::Nothing, RELEASED]);
        let (shown, _) = still_muted.run(Aim::Bar);
        let last = shown.iter().filter_map(listening).next_back().unwrap();
        assert!(last.muted, "the reason vanished");
        let (shown, _) =
            World::new([Next::Silence, Next::Nothing, Next::Sound, RELEASED]).run(Aim::Bar);
        let now = shown.iter().filter_map(listening);
        let muted: Vec<_> = now.map(|now| now.muted).collect();
        assert_eq!(muted, [true, false]);
    }

    #[test]
    fn a_helper_that_ends_leaves_the_words_so_far() {
        for lost in [Lost::CannotLoad, Lost::Crashed, Lost::NoAnswer] {
            let world = World::new([
                Next::Sound,
                so_far("see you"),
                Next::Hears(Heard::Lost(lost)),
            ]);
            let (shown, did) = world.run(Aim::Field);
            let Some(Moment::Kept { words, .. }) = shown.last() else {
                panic!("{shown:?}");
            };
            assert_eq!(words, "see you");
            assert_eq!(did.last().unwrap(), "microphone off");
            let world = World::new([Next::Sound, Next::Hears(Heard::Lost(lost))]);
            let (shown, _) = world.run(Aim::Field);
            assert!(matches!(shown.last(), Some(Moment::Problem { .. })));
        }
    }

    #[test]
    fn the_last_ten_seconds_are_announced() {
        let world = World::new([
            Next::Sound,
            Next::Key(Change::SoonOver),
            Next::Sound,
            RELEASED,
        ]);
        let (shown, _) = world.run(Aim::Bar);
        let last = shown.iter().filter_map(listening).next_back().unwrap();
        assert!(last.soon_over);
    }

    /// The keys can say so before anybody had the time to listen.
    #[test]
    fn a_key_that_is_up_already_turns_nothing_on() {
        let password = Change::Cancel(Cancel::Password);
        for (change, says_why) in [
            (Change::End(End::Released), false),
            (Change::Cancel(Cancel::OtherKey), false),
            (password, true),
        ] {
            let mut world = World::new([Next::Sound, RELEASED]);
            let (keys, changes) = channel();
            keys.send(change).unwrap();
            let mut shown = Vec::new();
            listen(&mut world, Aim::Field, &changes, &mut |now| shown.push(now));
            assert!(world.did.borrow().is_empty(), "{:?}", world.did);
            let [last] = shown.as_slice() else {
                panic!("{shown:?}");
            };
            assert_eq!(matches!(last, Moment::Problem { .. }), says_why);
        }
    }

    /// The watcher of the keys can end without a word, and nobody may be recorded for hours.
    #[test]
    fn nobody_is_heard_for_longer_than_the_limit() {
        let mut world = World::new([]);
        let limit = LONGEST.as_secs() as usize * SAMPLES_A_SECOND;
        world.piece = limit / 10;
        for _ in 0..30 {
            world.next.borrow_mut().push_back(Next::Sound);
        }
        let next = world.next.clone();
        let (shown, _) = world.run(Aim::Field);
        assert!(
            matches!(shown.last(), Some(Moment::Kept { .. })),
            "{shown:?}"
        );
        assert!(next.borrow().len() > 15, "{} are left", next.borrow().len());
    }
}
