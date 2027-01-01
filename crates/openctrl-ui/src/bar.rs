//! The bar: a line to type into, and in its place whatever a task has to show.

mod asked;
mod drag;

use crate::engine::{Engine, Show, Suggestion};
use crate::events::Events;
use crate::home::{Changed, Preferences};
use crate::icon::{self, Icon};
use crate::own::{self, Own};
use crate::parts::{Button, Kind, SEMIBOLD, pressable, surface};
use crate::place::{Edge, Over, SMALLEST};
use crate::scene_view::{Pressed, SceneView, with_finished_steps};
use crate::shortcut::{self, ShortcutError};
use crate::text_input::{TextEvent, TextInput};
use crate::theme::Theme;
use crate::updates::News;
use crate::voice::{
    Aside, HEARS_NOTHING, LOST, Listening, Moment, NOTHING_HEARD, Open, PLAYS, PLAYS_AT_WORK,
    PLAYS_BUT_STOP, SOON_OVER, SPEAK_NOW, TAKEN, TAKEN_BUT_STOP, THE_KEYS, meter,
};
use asked::Asked;
use drag::Drag;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Point, Render, ScrollHandle, SharedString, Size, StatefulInteractiveElement, Styled,
    Task, Window, div, point, px,
};
use openctrl_core::local::without_amount;
use openctrl_core::short::Short;
use openctrl_core::sketch::OnScreen;
use openctrl_core::touch::{says_no_thanks, says_thanks, takes_back};
use openctrl_core::{Action, Fix, It, Part, Progress, Scene, Way, Weight, Wish, bare};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};
use unicode_segmentation::UnicodeSegmentation;

const ICON_PLACE: &str = if cfg!(target_os = "macos") {
    "from the menu bar"
} else {
    "with its icon next to the clock"
};

/// Whoever gets the keyboard writes the first letter within this time.
const BEGINS_TO_TYPE: Duration = Duration::from_secs(5);
/// An answer this soon was meant for something else: the key or click was already on its way.
const TOO_SOON: Duration = Duration::from_secs(1);

const WHAT_TO_DO: &str = "What should I do?";
const ONE_MOMENT: &str = "One moment";
const LISTENS: &str = "I’m listening. What should I do?";

/// What the window around the bar has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum BarEvent {
    /// Escape, or the person is done with it.
    Dismissed,
    /// A task has something new to show.
    SceneChanged,
    /// The person wants to type.
    WantsKeyboard,
    WantsSettings(Option<Part>),
    /// The answer to the news: whether to install the new version now.
    Update(bool),
    /// A click on the microphone: whether to listen from now on, without a key.
    Listen(bool),
    /// The person writes. What they say meanwhile is not for openctrl, and it would replace their text.
    Typed,
    /// Another window took the keyboard.
    KeyboardLost,
    /// The person has read the note, and goes on speaking.
    NoteRead,
    /// What stands on the screen besides the bar from now on.
    Draws(OnScreen),
    /// To these edges of the display, or back to where it was at first.
    Move(Vec<Edge>),
    /// To another display.
    Over(Over),
    /// To where it was before that.
    MoveBack,
    /// The person pulls it with the mouse, and has taken hold of it here: in points from its top left corner.
    Dragged(Point<Pixels>),
    /// What is shown got higher or lower.
    Resized,
}

pub struct Bar {
    engine: Rc<dyn Engine>,
    preferences: Entity<Preferences>,
    /// What the keys are called that they can hold to speak.
    keys: &'static str,
    events: Events,
    theme: Theme,
    input: Entity<TextInput>,
    suggestions: Vec<Suggestion>,
    selected: Option<usize>,
    /// The command that runs or ran last, for another try. Forgotten when the bar goes away.
    submitted: String,
    /// Nothing while the person types.
    scene: Option<Scene>,
    /// The person pressed Return and there is no scene yet.
    starting: bool,
    shown_since: Instant,
    steps_open: bool,
    /// Has the keyboard while a scene is shown.
    focus: FocusHandle,
    /// Receives the scenes of the last command. A new command ends it.
    task: Option<Task<()>>,
    size: Size<Pixels>,
    drag: Drag,
    /// Shown, but not yet reported as ready.
    getting_ready: bool,
    /// Below the empty line. Never in the way of what the person wants to do.
    news: Option<News>,
    /// The person holds the key and speaks, or the last words are on their way.
    listening: Option<Listening>,
    /// It listens without a key.
    open: Option<Open>,
    /// Since when it only waits to listen again, such as for the microphone. By the clock, because a computer can sleep.
    pauses: Option<SystemTime>,
    /// What the person said last, if that was about openctrl itself.
    own: Option<(Own, SystemTime)>,
    /// What the bar itself put into the line last. Anything else there was typed.
    wrote: String,
    /// What those words mean, if they were spoken in another language.
    english: Option<String>,
    /// The language, if the words are only a translation of what was spoken.
    translated_from: Option<String>,
    /// Whether they were spoken, in any language.
    spoken: bool,
    /// Why the words may not be all.
    about_words: Option<String>,
    /// Those words say why it does not listen, and the settings can change that.
    needs_settings: bool,
    /// The person clicked on the microphone, and it is not on yet.
    asked_to_listen: bool,
    /// Whom the person speaks to. It is certain from the moment when they begin.
    speaks_to: Option<To>,
    /// The same without a key, before the first word is known. It may also be only a noise.
    begins_to_speak: Option<To>,
    /// What stands above Resume, if it is not only that the person took the mouse.
    your_turn: Option<String>,
    /// They said only this to the task, and what they want instead comes next.
    no: Option<Wish>,
    /// For the question that is shown.
    asked: Asked,
    /// The person went to the settings to repair what had ended the task.
    repairs: bool,
    /// They said that this is all, while a task ran. It may still have a question, so listening ends with the task.
    leaves: bool,
    /// What was shown just before the person spoke, and until when. They may say what stands on its button.
    was_shown: Option<(Scene, Instant)>,
    /// The answer that stands beside what it is about, and not in the bar.
    noted: Option<Scene>,
    /// Something is drawn on the screen.
    has_drawn: bool,
    /// How far the person has read a long answer.
    read: ScrollHandle,
    /// Ends a moment after the bar got the keyboard.
    begins_to_type: Option<Task<()>>,
    /// What the engine heard last about whether the person uses the bar.
    is_used: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum To {
    /// It is a new command.
    Bar,
    Question,
    Task {
        /// The person had the mouse before.
        paused: bool,
    },
    /// What they spoke to is gone, and something else is there that they did not mean.
    Nobody,
}

/// Between a card that leaves because the person begins to speak, and their first word. The key has to be held for a moment.
const STILL_KNOWN: Duration = Duration::from_secs(2);

/// For how long the bar stays while it only waits to listen again.
const PAUSES: Duration = Duration::from_secs(5 * 60);
/// As long as for everything else that openctrl did.
const STILL_MEANT: Duration = Duration::from_secs(5 * 60);

/// What can be said to a card that is only there to be read. A question has rules of its own, see [`asked`].
fn buttons(scene: &Scene) -> Vec<(&str, Pressed)> {
    match scene {
        Scene::Problem { fix: Some(fix), .. } => {
            vec![(&fix.label, Pressed::Action(Action::Fix))]
        }
        Scene::Answer { .. } => vec![("Copy", Pressed::Copy), ("Close", Pressed::Close)],
        Scene::Numbers(_) => vec![("Hide", Pressed::Close)],
        _ => vec![],
    }
}

/// Whether somebody says what stands on this button, and nothing else.
fn says_button(wish: &Wish, label: &str) -> bool {
    let label = without_fillers(label);
    says(wish, |words| *words == label)
}

fn says(wish: &Wish, are_meant: impl Fn(&[String]) -> bool) -> bool {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.any(|text| ways(text).iter().any(|words| are_meant(words)))
}

/// As it was said, and then without what is only polite: "Could you copy that?"
fn ways(text: &str) -> [Vec<String>; 2] {
    [without_fillers(text), without_fillers(&bare(text))]
}

fn without_fillers(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.filter(|word| !["", "please", "the"].contains(word));
    words.map(String::from).collect()
}

/// What "copy that" and "close it" press on an answer. An app behind it could only copy something else.
fn meant_for_an_answer(wish: &Wish) -> Option<Pressed> {
    const IT: [&str; 7] = [
        "it",
        "that",
        "this",
        "answer",
        "text",
        "translation",
        "summary",
    ];
    let is = |does: &str| {
        says(wish, |words| {
            let (first, rest) = words.split_first().unzip();
            let is_it = |words: &[String]| words.iter().all(|word| IT.contains(&word.as_str()));
            first.is_some_and(|first| first == does) && rest.is_some_and(is_it)
        })
    };
    match () {
        () if is("copy") => Some(Pressed::Copy),
        () if is("close") => Some(Pressed::Close),
        () => None,
    }
}

fn leaves(wish: &Wish) -> bool {
    wish.short() == Some(Short::Leave)
}

/// Half a sentence can mean the opposite, so the task gets nothing of it.
const SAY_AGAIN: &str = "Please say that again";

impl EventEmitter<BarEvent> for Bar {}

impl Bar {
    pub fn new(
        engine: Rc<dyn Engine>,
        preferences: Entity<Preferences>,
        shortcut: Result<(), ShortcutError>,
        events: Events,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme = preferences.read(cx).theme(window);
        let input = cx.new(|cx| TextInput::new(WHAT_TO_DO, &theme, cx));
        cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            TextEvent::Changed => this.text_changed(cx),
            TextEvent::Submitted(text) if this.scene.is_some() => {
                this.answer(&this.wish(text), window, cx);
            }
            TextEvent::Submitted(text) => this.submit(this.wish(text), window, cx),
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| this.renew_theme(window, cx))
            .detach();
        let keys = shortcut::name(preferences.read(cx).settings().shortcut);
        cx.subscribe_in(
            &preferences,
            window,
            |this, all, _: &Changed, window, cx| {
                this.keys = shortcut::name(all.read(cx).settings().shortcut);
                this.renew_theme(window, cx);
            },
        )
        .detach();
        cx.observe_window_activation(window, |_, window, cx| {
            if !window.is_window_active() {
                cx.emit(BarEvent::KeyboardLost);
            }
            cx.notify();
        })
        .detach();
        cx.observe_self(Self::tell_whether_used).detach();
        let scene = shortcut
            .err()
            .map(|ShortcutError::Refused(_)| Scene::Problem {
                title: format!("{keys} is taken"),
                text: format!(
                    "Another app uses this shortcut. You can open openctrl {ICON_PLACE}."
                ),
                fix: Some(Fix {
                    label: "Choose different keys".into(),
                    way: Way::Settings(Part::Shortcut),
                }),
            });
        Bar {
            engine,
            preferences,
            keys,
            events,
            theme,
            input,
            suggestions: Vec::new(),
            selected: None,
            submitted: String::new(),
            scene,
            starting: false,
            shown_since: cx.background_executor().now(),
            steps_open: false,
            focus: cx.focus_handle(),
            task: None,
            size: SMALLEST,
            drag: Drag::default(),
            getting_ready: false,
            news: None,
            listening: None,
            open: None,
            pauses: None,
            own: None,
            wrote: String::new(),
            english: None,
            translated_from: None,
            spoken: false,
            about_words: None,
            needs_settings: false,
            asked_to_listen: false,
            speaks_to: None,
            begins_to_speak: None,
            your_turn: None,
            no: None,
            asked: Asked::new(),
            repairs: false,
            leaves: false,
            was_shown: None,
            has_drawn: false,
            noted: None,
            read: ScrollHandle::new(),
            begins_to_type: None,
            is_used: false,
        }
    }

    /// Whether somebody else would interrupt the person here. Not if it is only open, because it can listen for hours.
    pub fn uses(&self, cx: &App) -> bool {
        let has_words = self.scene.is_none() && !self.input.read(cx).text().trim().is_empty();
        let may_be_music = self.open.is_some_and(|open| open.plays || open.taken);
        has_words
            || self.begins_to_type.is_some()
            || self.listening.is_some()
            || self.speaks_to.is_some()
            || self.begins_to_speak.is_some() && !may_be_music
    }

    fn tell_whether_used(&mut self, cx: &mut Context<Self>) {
        let is_used = self.uses(cx);
        if std::mem::replace(&mut self.is_used, is_used) != is_used {
            self.engine.is_used(is_used);
        }
    }

    /// What was said stands in the line, and Return starts it, as if the person had typed it. During a task it is for that task.
    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
    pub fn hear(&mut self, moment: Moment, window: &mut Window, cx: &mut Context<Self>) {
        self.asked_to_listen = false;
        match moment {
            Moment::Open(now) => return self.keep_open(Some(now), window, cx),
            Moment::Closed { why, pauses } => {
                self.keep_open(None, window, cx);
                self.pauses = pauses.then(SystemTime::now);
                if !why.is_empty() {
                    self.about_words = Some(why);
                    self.needs_settings = true;
                }
                return;
            }
            Moment::Quiet | Moment::Called => return,
            Moment::Aside(aside) => return self.hears_beside(aside, window, cx),
            Moment::Starting => self.forget_what_was_shown(cx),
            _ => {}
        }
        self.about_words = None;
        self.needs_settings = false;
        let began = self.begins_to_speak.take();
        let to = match self.speaks_to.or(began) {
            Some(to) if !matches!(moment, Moment::Starting) => to,
            _ => self.who_listens(),
        };
        let is_first = self.speaks_to.is_none();
        let is_last = matches!(
            moment,
            Moment::Over(_) | Moment::Kept { .. } | Moment::Problem { .. }
        );
        self.speaks_to = (!is_last).then_some(to);
        match to {
            To::Nobody => {
                if let Moment::Over(wish) = &moment
                    && !wish.is_empty()
                    && !self.goes_on_dictating(wish, window, cx)
                {
                    self.asked.say_again();
                }
                return cx.notify();
            }
            To::Task { paused } if is_last => return self.task_hears(moment, paused, window, cx),
            To::Task { .. } => {
                self.engine.wait();
            }
            To::Question if !matches!(self.scene, Some(Scene::Question { write: true, .. })) => {
                return self.question_hears(moment, window, cx);
            }
            // What was done before is over. With a key, opening the bar does this.
            To::Bar if self.open.is_some() && is_first => self.put_away(cx),
            To::Bar if self.open.is_some() => self.scene = None,
            To::Bar | To::Question => {}
        }
        if to == To::Bar {
            self.tells_so_far(is_first, &moment);
        }
        let is_all = matches!(moment, Moment::Over(_));
        let (mut english, mut translated_from) = (None, None);
        let is_kept = matches!(moment, Moment::Kept { .. });
        let words = match moment {
            Moment::Starting => {
                self.listening = Some(Listening::default());
                self.ask_for(ONE_MOMENT, cx);
                String::new()
            }
            Moment::Listening(now) => {
                self.ask_for(SPEAK_NOW, cx);
                let words = now.words.clone();
                self.listening = Some(now);
                words
            }
            Moment::Finishing { words } => {
                self.ask_for(ONE_MOMENT, cx);
                self.listening = Some(Listening::default());
                words
            }
            Moment::Over(wish) => {
                self.done_listening(cx);
                (english, translated_from) = (wish.english, wish.translated_from);
                wish.words
            }
            Moment::Kept { words, why } => {
                self.done_listening(cx);
                self.about_words = Some(why);
                words
            }
            Moment::Problem { title, text, fix } => {
                self.done_listening(cx);
                self.write("", cx);
                let way = |(label, part)| Fix {
                    label,
                    way: Way::Settings(part),
                };
                let fix = fix.map(way);
                return self.show(Scene::Problem { title, text, fix }, window, cx);
            }
            Moment::Called
            | Moment::Open(_)
            | Moment::Aside(_)
            | Moment::Quiet
            | Moment::Closed { .. } => return,
        };
        if self.input.read(cx).text() != words || english.is_some() {
            self.write(&words, cx);
            self.english = english;
        }
        self.translated_from = translated_from;
        self.spoken = (is_all || is_kept) && !words.is_empty();
        let at_once = self.preferences.read(cx).settings().speech.start_at_once;
        if is_all && (at_once || self.open.is_some()) {
            // Like Return, so after the suggestions for these words are there.
            cx.defer_in(window, move |this, window, cx| match (to, &this.scene) {
                (To::Question, _) => this.answer(&this.wish(&words), window, cx),
                // Without the suggestions: they come from the beginning of a name, which only counts if someone sees them.
                (_, None) if !this.hears_for_task() => {
                    let wish = this.wish(this.input.read(cx).text());
                    if !wish.is_empty() {
                        this.submit(wish, window, cx);
                    }
                }
                _ => {}
            });
        }
        cx.notify();
    }

    /// One of the few words that count although a film may have said them. Each does what is safe if nobody meant it.
    fn hears_beside(&mut self, aside: Aside, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.begins_to_speak.take();
        let to = to.unwrap_or_else(|| self.who_listens());
        let asks = matches!(self.scene, Some(Scene::Question { .. }));
        match (aside, to) {
            // Whatever is there by now.
            (Aside::Stop, _) if asks || self.engine.is_working() => {
                self.engine.add(&Wish::spoken("stop", None));
            }
            (Aside::Stop, To::Bar) if self.engine.has_agent() => {
                self.submit(Wish::spoken("stop", None), window, cx);
            }
            (Aside::Yes(wish), To::Question) => self.answered_beside(&wish),
            (Aside::Wait | Aside::Pause, To::Task { paused: false }) => {
                // "Go on" could come from the film as well.
                if !self.waits("Click Resume to go on") {
                    self.submit(Wish::spoken("wait", None), window, cx);
                }
            }
            (Aside::Sound(words), To::Task { paused: false }) => {
                self.engine.add(&Wish::spoken(words, None));
            }
            // A new command would end what works there.
            (_, To::Bar) if self.engine.is_working() => {}
            (Aside::Pause, To::Bar) => {
                self.submit(Wish::spoken("pause the music", None), window, cx);
            }
            (Aside::Sound(words), To::Bar) => self.submit(Wish::spoken(words, None), window, cx),
            _ => {}
        }
        cx.notify();
    }

    /// What does no harm begins before the sentence is over.
    fn tells_so_far(&self, is_first: bool, moment: &Moment) {
        if is_first {
            self.engine.hears("", false);
        }
        let Moment::Listening(now) = moment else {
            return;
        };
        let before = self.listening.as_ref().filter(|_| !is_first);
        let is_new =
            before.is_none_or(|before| (&before.words, before.rests) != (&now.words, now.rests));
        if is_new && !now.words.is_empty() {
            self.engine.hears(&now.words, now.rests);
        }
    }

    fn who_listens(&self) -> To {
        match self.scene {
            Some(Scene::Question { .. }) => To::Question,
            Some(Scene::Working(_)) => To::Task { paused: false },
            Some(Scene::Paused(_)) => To::Task { paused: true },
            _ if self.starting => To::Task { paused: false },
            _ => To::Bar,
        }
    }

    /// Nobody speaks now, whether it goes on listening or not.
    fn keep_open(&mut self, now: Option<Open>, window: &mut Window, cx: &mut Context<Self>) {
        if self.listening.is_some() {
            self.hear(Moment::Over(Wish::default()), window, cx); // the end of the sentence got lost
        }
        self.speaks_to = None;
        if now.is_some_and(|open| open.level > 0.0) {
            let to = self.begins_to_speak.unwrap_or_else(|| self.who_listens());
            self.begins_to_speak = Some(to);
        } else {
            self.begins_to_speak = None;
        }
        if now.is_some() && self.needs_settings {
            self.about_words = None;
            self.needs_settings = false;
        }
        self.open = now;
        if !matches!(self.scene, Some(Scene::Question { .. })) {
            self.ask_for(self.invites(), cx);
        }
        cx.notify();
    }

    fn invites(&self) -> &'static str {
        match self.open {
            Some(open) if open.taken => WHAT_TO_DO,
            Some(_) => LISTENS,
            None if self.asked_to_listen => ONE_MOMENT,
            None => WHAT_TO_DO,
        }
    }

    fn is_beside_sound(&self) -> bool {
        self.open.is_some_and(|open| open.plays || open.taken)
    }

    /// The same for the person, who may not know which keys these are.
    fn trouble_in_words(&self) -> Option<String> {
        Some(self.trouble()?.replace(THE_KEYS, self.keys))
    }

    /// Why it does not hear everything now.
    fn trouble(&self) -> Option<&'static str> {
        match (self.open?, self.who_listens()) {
            (Open { taken: true, .. }, To::Bar | To::Nobody) => Some(TAKEN),
            (Open { lost: true, .. }, _) if self.is_beside_sound() => Some(HEARS_NOTHING),
            (Open { taken: true, .. }, _) => Some(TAKEN_BUT_STOP),
            (Open { plays: true, .. }, To::Bar | To::Nobody) => Some(PLAYS),
            (Open { plays: true, .. }, To::Task { paused: true }) => Some(PLAYS_BUT_STOP),
            (Open { plays: true, .. }, To::Task { .. }) => Some(PLAYS_AT_WORK),
            // The question says itself what counts then.
            (Open { plays: true, .. }, To::Question) => None,
            (Open { muted: true, .. }, _) => Some(NOTHING_HEARD),
            (Open { lost: true, .. }, _) => Some(LOST),
            _ => None,
        }
    }

    /// The click on the microphone.
    fn turn_listening(&mut self, cx: &mut Context<Self>) {
        let on = !(self.asked_to_listen || self.is_open());
        self.asked_to_listen = on;
        if !self.is_open() {
            self.ask_for(self.invites(), cx);
        }
        cx.emit(BarEvent::Listen(on));
        cx.notify();
    }

    /// The last of what the person said while a task runs. It waited for that.
    fn task_hears(
        &mut self,
        moment: Moment,
        paused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.done_listening(cx);
        let still = match self.starting {
            true => self.submitted.clone(), // an empty line would look as if it was lost
            false => String::new(),
        };
        self.write(&still, cx);
        let goes_on = match moment {
            Moment::Over(wish) if wish.is_empty() => {
                if !paused {
                    self.engine.press(Action::Resume);
                }
                !paused
            }
            Moment::Over(wish) if self.is_about_openctrl(&wish, cx) => {
                if !paused {
                    self.engine.press(Action::Resume);
                }
                !paused
            }
            Moment::Over(wish) => match self.short_for_task(&wish) {
                // A row of keys cannot wait, so for that it is a new command.
                Some(Short::Wait) if self.waits("Say “go on” when I should continue") => false,
                Some(Short::No) if self.waits("What should I do instead?") => {
                    self.no = Some(wish);
                    false
                }
                Some(short @ (Short::GoOn | Short::Yes | Short::Kind | Short::Leave)) => {
                    if short == Short::Leave && wish.in_english().contains("listen") {
                        cx.emit(BarEvent::Listen(false));
                    } else if short == Short::Leave {
                        self.leaves = true;
                    }
                    let goes_on = !paused || matches!(short, Short::GoOn | Short::Yes);
                    if goes_on {
                        self.no = None;
                        self.engine.press(Action::Resume);
                    }
                    goes_on
                }
                _ if self.adds(&wish) => {
                    self.own = None;
                    true
                }
                // It has ended meanwhile.
                _ => {
                    if matches!(self.scene, Some(Scene::Answer { .. })) {
                        // It came after they began to speak, so these words say nothing about it.
                        let halts = matches!(wish.short(), Some(Short::Wait | Short::No));
                        if halts && !self.engine.asked_back() {
                            return cx.notify();
                        }
                        self.put_away(cx);
                    }
                    return self.submit(wish, window, cx);
                }
            },
            Moment::Problem { title, .. } => {
                self.engine.wait(); // perhaps nobody has listened at all
                self.your_turn = Some(title);
                false
            }
            _ => {
                self.your_turn = Some(SAY_AGAIN.into());
                false
            }
        };
        // At once, or the bar would say for a moment that it is the person's turn.
        if goes_on && let Some(Scene::Paused(progress)) = &self.scene {
            self.scene = Some(Scene::Working(progress.clone()));
        }
        cx.notify();
    }

    /// Whoever says more than such a word wants to be heard again after it.
    fn short_for_task(&mut self, wish: &Wish) -> Option<Short> {
        let short = wish.short().filter(|_| self.engine.is_working());
        self.leaves &= short.is_some();
        short
    }

    /// Until the person says more. Returns whether the task can do that.
    fn waits(&mut self, why: &str) -> bool {
        let waits = self.engine.wait();
        if waits {
            self.your_turn = Some(why.into());
        }
        waits
    }

    /// If they said only "no" before, the task hears both, or it would not know that it did something wrong.
    fn adds(&mut self, wish: &Wish) -> bool {
        let no = self.no.take().filter(|_| wish.short().is_none());
        match no {
            Some(mut all) => {
                all.add(wish);
                self.engine.add(&all)
            }
            None => self.engine.add(wish),
        }
    }

    /// Whether the words of the person stand where a task would be.
    fn hears_for_task(&self) -> bool {
        self.listening.is_some() && matches!(self.speaks_to, Some(To::Task { .. }))
    }

    /// It listens hands-free, whether someone speaks or not.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The same, or it will in a moment, such as when the microphone is back. Nobody expects that the next day.
    pub fn is_open_soon(&self) -> bool {
        let is_soon = |since: SystemTime| since.elapsed().is_ok_and(|time| time < PAUSES);
        self.is_open() || self.pauses.is_some_and(is_soon)
    }

    #[cfg(test)]
    pub fn waits_since(&mut self, time: Duration) {
        self.pauses = Some(SystemTime::now() - time);
    }

    /// The person speaks right now.
    pub fn is_listening(&self) -> bool {
        self.listening.is_some()
    }

    fn done_listening(&mut self, cx: &mut Context<Self>) {
        self.listening = None;
        self.ask_for(self.invites(), cx);
    }

    pub fn set_news(&mut self, news: Option<News>, cx: &mut Context<Self>) {
        self.news = news;
        cx.notify();
    }

    #[cfg(test)]
    pub fn news(&self) -> Option<&News> {
        self.news.as_ref()
    }

    /// Something short that nobody asked for. It does not take the place of anything.
    pub fn says(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.scene.is_none() {
            let done = Scene::Done {
                progress: Progress::default(),
                text,
                undo: None,
            };
            self.show(done, window, cx);
        }
    }

    pub fn scene(&self) -> Option<&Scene> {
        self.scene.as_ref()
    }

    /// For how long the scene has been there, if there is one.
    pub fn shown_for(&self, cx: &App) -> Duration {
        match self.scene {
            Some(_) => cx.background_executor().now() - self.shown_since,
            None => Duration::MAX,
        }
    }

    pub fn size(&self) -> Size<Pixels> {
        self.size
    }

    /// Call it just before the window gets the keyboard. Words that are already there stay.
    pub fn type_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.renew_theme(window, cx);
        self.put_away(cx);
        self.starting = false;
        if self.listening.is_none() {
            self.ask_for(self.invites(), cx);
        }
        let focus = self.input.read(cx).focus().clone();
        window.focus(&focus, cx);
        self.begins_to_type = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BEGINS_TO_TYPE).await;
            let _ = this.update(cx, |this, cx| {
                this.begins_to_type = None;
                cx.notify();
            });
        }));
        self.getting_ready = true;
        if std::mem::take(&mut self.repairs) && self.engine.is_unfinished() {
            cx.defer_in(window, |this, window, cx| {
                let keep_going = Fix {
                    label: "Keep going".into(),
                    way: Way::GoOn,
                };
                let offer = Scene::Problem {
                    title: "Your last task is not finished".into(),
                    text: "What is done so far stays done. I can go on from there.".into(),
                    fix: Some(keep_going),
                };
                this.show(offer, window, cx);
            });
        }
        cx.notify();
    }

    /// The scene leaves the bar, because the person begins with something new.
    fn put_away(&mut self, cx: &mut Context<Self>) {
        match self.scene.take() {
            Some(scene) => {
                let until = cx.background_executor().now() + STILL_KNOWN;
                self.was_shown = Some((scene, until));
            }
            None => self.forget_what_was_shown(cx),
        }
    }

    /// Unless it was there a moment ago.
    fn forget_what_was_shown(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.was_shown = self.was_shown.take().filter(|(_, until)| now <= *until);
    }

    /// Whether they only said what stands on a button. Then it is pressed.
    fn says_what_is_shown(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some((scene, _)) = self.was_shown.take().filter(|_| wish.spoken) else {
            let is_free = wish.spoken && self.scene.is_none();
            return is_free && (self.is_about_the_note(wish, cx) || self.answers_news(wish, cx));
        };
        let it = match scene {
            Scene::Answer { it, .. } => Some(it),
            _ => None,
        };
        let is_answer = it.is_some();
        let is_read = is_answer || matches!(scene, Scene::Done { .. });
        // Whoever thanks has read it.
        let goes_on_reading =
            || is_answer && self.asks_for_nothing(wish) && !says_thanks(wish) && !leaves(wish);
        if is_read && self.reads_on(wish) || goes_on_reading() {
            self.scene = Some(scene);
            return true;
        }
        let mut buttons = buttons(&scene).into_iter();
        let said = buttons.find(|(label, _)| says_button(wish, label));
        drop(buttons);
        let said = said.map(|(_, pressed)| pressed);
        let pressed = match (said, meant_for_an_answer(wish), it) {
            (Some(pressed), ..) => pressed,
            // It has gone already. Only the word on the button closes everything, because no word brings the bar back.
            (_, Some(Pressed::Close), Some(It::Answer | It::Hint)) if self.is_open() => {
                return true;
            }
            (_, Some(pressed), Some(It::Answer)) => pressed,
            (_, Some(Pressed::Close), Some(It::Hint)) => Pressed::Close,
            _ => return false,
        };
        self.scene = Some(scene);
        self.press(pressed, cx);
        true
    }

    /// The same for an answer that stands beside what it is about.
    fn is_about_the_note(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some(pressed) = meant_for_an_answer(wish).filter(|_| self.noted.is_some()) else {
            return false;
        };
        if matches!(pressed, Pressed::Close) && self.is_open() {
            cx.emit(BarEvent::NoteRead);
        } else {
            self.press(pressed, cx);
        }
        true
    }

    /// Whether it was about openctrl itself. That is done here, because the engine only knows the windows of other apps.
    fn is_about_openctrl(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        if texts.clone().any(|text| takes_back(text)) {
            return self.takes_own_back(cx);
        }
        let clears = |text: &String| ways(text).iter().any(|words| own::clears_the_sketch(words));
        if self.has_drawn && texts.clone().any(clears) {
            self.draws(OnScreen::Nothing, cx);
            return true;
        }
        let about = texts.find_map(|text| ways(text).iter().find_map(|words| own::read(words)));
        match about.clone() {
            Some(Own::Settings) => cx.emit(BarEvent::WantsSettings(None)),
            Some(Own::Move(edges)) => cx.emit(BarEvent::Move(edges)),
            Some(Own::Over(over)) => cx.emit(BarEvent::Over(over)),
            Some(does @ (Own::Close | Own::Minimize)) => {
                let Some(window) = own::in_front(cx) else {
                    return false;
                };
                let _ = window.update(cx, |_, window, _| match does {
                    Own::Close => window.remove_window(),
                    _ => window.minimize_window(),
                });
            }
            None => return false,
        }
        self.own = about.map(|own| (own, SystemTime::now()));
        true
    }

    /// Whether they mean what they said about openctrl a moment ago. Said twice, it still means the same.
    fn takes_own_back(&self, cx: &mut Context<Self>) -> bool {
        let is_new = |since: &SystemTime| since.elapsed().is_ok_and(|time| time < STILL_MEANT);
        let Some((own, _)) = self.own.as_ref().filter(|(_, since)| is_new(since)) else {
            return false;
        };
        match own {
            Own::Move(_) | Own::Over(_) => cx.emit(BarEvent::MoveBack),
            Own::Settings => {
                if let Some(window) = own::in_front(cx) {
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                }
            }
            Own::Close | Own::Minimize => cx.emit(BarEvent::WantsSettings(None)),
        }
        true
    }

    /// Instead of the numbers that have just come.
    pub fn refuses_numbers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let why = Scene::Answer {
            title: "This is my own window".into(),
            text: "I press nothing in it. Say \u{201c}close this window\u{201d} to go on.".into(),
            about: None,
            it: It::Window,
        };
        self.show(why, window, cx);
    }

    /// They want the bar on another display.
    pub fn has_one_display(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let why = Scene::Answer {
            title: "I see only one screen".into(),
            text: "Say \u{201c}move the bar down\u{201d} if it is in the way here.".into(),
            about: None,
            it: It::Hint,
        };
        self.show(why, window, cx);
    }

    /// It stands on the screen, whatever the bar shows.
    fn draws(&mut self, what: OnScreen, cx: &mut Context<Self>) {
        self.has_drawn = what != OnScreen::Nothing;
        cx.emit(BarEvent::Draws(what));
    }

    /// Call it when nothing is drawn on the screen any more.
    pub fn sketch_left(&mut self) {
        self.has_drawn = false;
    }

    /// Call it when the note is gone.
    pub fn note_left(&mut self) {
        self.noted = None;
    }

    /// Whether the words change nothing, as far as openctrl is concerned.
    fn asks_for_nothing(&self, wish: &Wish) -> bool {
        match wish.short() {
            // The engine says once more how to answer the app.
            Some(Short::Yes) => !self.engine.asked_back() && !self.engine.app_asks(),
            Some(Short::Kind) if says_no_thanks(wish) => !self.engine.app_asks(),
            // It can be the end of a message.
            Some(Short::Kind) if says_thanks(wish) => !self.engine.has_typed(),
            Some(Short::Kind | Short::Leave) => true,
            _ => false,
        }
    }

    /// Whether they want to see the rest of an answer that is longer than its card. Then it moves by most of what is shown.
    fn reads_on(&self, wish: &Wish) -> bool {
        const DOWN: [&str; 11] = [
            "more",
            "show more",
            "scroll down",
            "scroll further",
            "scroll on",
            "go on reading",
            "keep reading",
            "continue reading",
            "read on",
            "page down",
            "next page",
        ];
        const UP: [&str; 5] = [
            "scroll up",
            "scroll back",
            "back up",
            "page up",
            "previous page",
        ];
        const STAYS: Pixels = px(42.0); // two lines, to find the place again
        let says = |list: &[&str]| {
            says(wish, |words| {
                let words: Vec<_> = words.iter().map(String::as_str).collect();
                let shorter = without_amount(&words).unwrap_or_default().join(" ");
                list.contains(&words.join(" ").as_str()) || list.contains(&shorter.as_str())
            })
        };
        let most = self.read.max_offset().y;
        let is_down = says(&DOWN);
        if most <= px(0.0) || !is_down && !says(&UP) {
            return false;
        }
        let page = self.read.bounds().size.height - STAYS;
        let now = -self.read.offset().y;
        let then = if is_down { now + page } else { now - page };
        self.read.set_offset(point(px(0.0), -then));
        true
    }

    fn answers_news(&self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let answers: &[_] = match self.news {
            Some(News::Ready(_)) => &[("Update and reopen", true), ("Not now", false)],
            Some(News::Failed(_)) => &[("OK", false)],
            _ => &[],
        };
        let answer = answers.iter().find(|(label, _)| says_button(wish, label));
        if let Some((_, now)) = answer {
            cx.emit(BarEvent::Update(*now));
        }
        answer.is_some()
    }

    /// Puts words into the line that the person can change or send.
    pub fn write(&mut self, words: &str, cx: &mut Context<Self>) {
        self.wrote = words.into();
        self.english = None;
        self.translated_from = None;
        self.spoken = false;
        self.input.update(cx, |input, cx| input.set_text(words, cx));
    }

    /// Call it just before a window that is already shown gets the keyboard. A question stays, so that keys can answer it.
    pub fn take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.scene {
            Some(Scene::Question { write: true, .. }) => {
                let focus = self.input.read(cx).focus().clone();
                window.focus(&focus, cx);
                cx.notify();
            }
            Some(Scene::Question { .. }) => {
                window.focus(&self.focus, cx);
                cx.notify();
            }
            _ => self.type_now(window, cx),
        }
    }

    fn ask_for(&mut self, what: &'static str, cx: &mut Context<Self>) {
        self.input
            .update(cx, |input, _| input.set_placeholder(what));
    }

    /// To the question that is shown.
    fn answer(&mut self, wish: &Wish, window: &mut Window, cx: &mut Context<Self>) {
        let asked = matches!(self.scene, Some(Scene::Question { write: true, .. }));
        if asked && !wish.is_empty() {
            self.engine.answer(wish);
            self.input.update(cx, |input, cx| input.clear(cx));
            window.focus(&self.focus, cx);
        }
    }

    /// The answer stands somewhere else, so there is room for the next words.
    pub fn answered_elsewhere(&mut self, cx: &mut Context<Self>) {
        let scene = self.scene.take();
        self.noted = scene.filter(|scene| matches!(scene, Scene::Answer { .. }));
        self.steps_open = false;
        self.submitted.clear();
        self.ask_for(self.invites(), cx);
        cx.notify();
    }

    /// Call it when the window is gone. Nothing that was typed stays.
    pub fn hidden(&mut self, cx: &mut Context<Self>) {
        self.put_away(cx);
        self.drag.let_go();
        self.leaves = false;
        self.starting = false;
        self.begins_to_type = None;
        self.submitted.clear();
        self.steps_open = false;
        self.getting_ready = false;
        self.listening = None;
        self.open = None;
        self.pauses = None;
        self.about_words = None;
        self.needs_settings = false;
        self.asked_to_listen = false;
        self.speaks_to = None;
        self.begins_to_speak = None;
        self.your_turn = None;
        self.no = None;
        self.input.update(cx, |input, cx| input.clear(cx));
        cx.notify();
    }

    fn renew_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.preferences.read(cx).theme(window);
        self.theme = theme;
        self.input
            .update(cx, |input, cx| input.set_theme(&theme, cx));
        cx.notify();
    }

    fn text_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text();
        let is_typed = !text.is_empty() && text != self.wrote;
        let nothing = text.trim().is_empty() || self.starting || self.listening.is_some();
        self.suggestions = if nothing {
            Vec::new()
        } else {
            let english = self.english.as_deref().filter(|_| !is_typed);
            self.engine.suggest(english.unwrap_or(text))
        };
        let likely = self.suggestions.first().is_some_and(|first| first.likely);
        self.selected = likely.then_some(0);
        if is_typed {
            cx.emit(BarEvent::Typed);
        }
        cx.notify();
    }

    /// Whoever changes spoken words means the new ones.
    fn wish(&self, text: &str) -> Wish {
        Wish {
            words: text.into(),
            english: self.english.clone().filter(|_| text == self.wrote),
            spoken: self.spoken && text == self.wrote,
            translated_from: self.translated_from.clone().filter(|_| text == self.wrote),
        }
    }

    fn submit(&mut self, wish: Wish, window: &mut Window, cx: &mut Context<Self>) {
        self.leaves = false;
        if self.says_what_is_shown(&wish, cx) || self.is_about_openctrl(&wish, cx) {
            self.input.update(cx, |input, cx| input.clear(cx));
            self.ask_for(self.invites(), cx);
            return cx.notify();
        }
        if self.asks_for_nothing(&wish) {
            if leaves(&wish) {
                cx.emit(BarEvent::Dismissed);
            }
            self.scene = None;
            self.input.update(cx, |input, cx| input.clear(cx));
            self.ask_for(self.invites(), cx);
            return cx.notify();
        }
        self.start(wish, window, cx);
    }

    fn start(&mut self, wish: Wish, window: &mut Window, cx: &mut Context<Self>) {
        self.events
            .send_chars("submitted", wish.words.graphemes(true).count());
        self.input.update(cx, |input, cx| input.clear(cx));
        window.focus(&self.focus, cx);
        let (show, scenes) = Show::new();
        self.engine.submit(&wish, show);
        self.own = None;
        self.starting = true;
        let text = wish.words;
        self.follow(text.clone(), scenes, window, cx);
        if self.starting {
            // An empty line would look as if the words were lost.
            self.write(&text, cx);
        }
    }

    /// Shows these scenes from now on, and none of any task before.
    pub fn follow(
        &mut self,
        submitted: String,
        mut scenes: UnboundedReceiver<Scene>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submitted = submitted;
        self.steps_open = false;
        if self.has_drawn {
            self.draws(OnScreen::Nothing, cx); // it was about the last one
        }
        // What is there already is shown at once, without a picture of the empty line in between.
        while let Ok(scene) = scenes.try_recv() {
            self.show(scene, window, cx);
        }
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            while let Some(scene) = scenes.next().await {
                let shown = this.update_in(cx, |this, window, cx| this.show(scene, window, cx));
                if shown.is_err() {
                    return;
                }
            }
        }));
    }

    fn show(&mut self, scene: Scene, window: &mut Window, cx: &mut Context<Self>) {
        let scene = match scene {
            Scene::Sketch(it) => return self.draws(it, cx),
            scene => scene,
        };
        let write = matches!(scene, Scene::Question { write: true, .. });
        if matches!(scene, Scene::Question { .. }) {
            // What they are saying was meant for something else.
            if self.listening.is_some() {
                self.speaks_to = Some(To::Nobody);
                self.done_listening(cx);
                self.write("", cx);
            }
            if self.begins_to_speak.is_some() {
                self.begins_to_speak = Some(To::Nobody);
            }
            self.asked = Asked::new();
        }
        if !matches!(scene, Scene::Paused(_)) {
            self.your_turn = None;
            self.no = None;
        }
        let is_over = match scene {
            Scene::Problem { .. } => !self.engine.is_unfinished(),
            _ => matches!(scene, Scene::Done { .. } | Scene::Answer { .. }),
        };
        if is_over && std::mem::take(&mut self.leaves) && self.listening.is_none() {
            cx.emit(BarEvent::Listen(false));
        }
        if matches!(scene, Scene::Answer { .. } | Scene::Done { .. }) {
            self.read = ScrollHandle::new(); // from the top
        }
        self.scene = Some(scene);
        self.noted = None;
        if std::mem::take(&mut self.starting) {
            self.input.update(cx, |input, cx| input.clear(cx));
        }
        if write {
            self.ask_for("Type your answer", cx);
            let focus = self.input.read(cx).focus().clone();
            window.focus(&focus, cx);
        } else {
            window.focus(&self.focus, cx);
        }
        self.shown_since = cx.background_executor().now();
        cx.emit(BarEvent::SceneChanged);
        cx.notify();
    }

    fn submit_suggestion(&mut self, place: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(suggestion) = self.suggestions.get(place) {
            self.submit(suggestion.text.clone().into(), window, cx);
        }
    }

    fn submit_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hears_for_task() {
            return; // they are not finished
        }
        if let Some(place) = self.selected {
            return self.submit_suggestion(place, window, cx);
        }
        let wish = self.wish(self.input.read(cx).text());
        if !wish.is_empty() {
            self.submit(wish, window, cx);
        }
    }

    fn press(&mut self, pressed: Pressed, cx: &mut Context<Self>) {
        match pressed {
            Pressed::Action(Action::Choose(choice)) => {
                let now = cx.background_executor().now();
                if now.duration_since(self.shown_since) >= TOO_SOON {
                    self.engine.press(Action::Choose(choice));
                }
            }
            Pressed::Action(Action::Fix) => {
                if let Some(Scene::Problem { fix: Some(fix), .. }) = &self.scene {
                    match fix.way {
                        Way::Settings(part) => {
                            self.repairs = self.engine.is_unfinished();
                            cx.emit(BarEvent::WantsSettings(Some(part)));
                        }
                        Way::GoOn => self.engine.press(Action::Fix),
                    }
                }
            }
            Pressed::Action(action) => self.engine.press(action),
            Pressed::Copy => {
                let words = match self.scene.as_ref().or(self.noted.as_ref()) {
                    Some(Scene::Answer { title, text, .. }) => format!("{title}\n{text}"),
                    Some(Scene::Done { text, .. }) => text.clone(),
                    _ => return,
                };
                cx.write_to_clipboard(ClipboardItem::new_string(words.trim().into()));
            }
            Pressed::Close if !matches!(self.scene, Some(Scene::Problem { .. })) => {
                cx.emit(BarEvent::Dismissed);
            }
            Pressed::Close => {
                // Back to the words, so that a typing mistake is easy to correct.
                let text = std::mem::take(&mut self.submitted);
                if text.is_empty() {
                    cx.emit(BarEvent::Dismissed);
                } else {
                    self.input.update(cx, |input, cx| input.set_text(&text, cx));
                    cx.emit(BarEvent::WantsKeyboard);
                }
            }
            Pressed::Steps => self.steps_open = !self.steps_open,
        }
        cx.notify();
    }

    /// The keys for the suggestions, before the text field gets them.
    fn key_before_input(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        let last = self.suggestions.len().checked_sub(1);
        let Some(last) = last.filter(|_| self.scene.is_none() && !keys.modifiers.modified()) else {
            return;
        };
        if self.input.read(cx).is_composing() {
            return;
        }
        match (keys.key.as_str(), self.selected) {
            ("down", None) => self.selected = Some(0),
            ("down", Some(place)) => self.selected = Some((place + 1).min(last)),
            ("up", Some(place)) => self.selected = place.checked_sub(1),
            ("enter", Some(place)) => self.submit_suggestion(place, window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = event.keystroke.modifiers;
        let main = if cfg!(target_os = "macos") {
            keys.platform
        } else {
            keys.control
        };
        if main && event.keystroke.key == "," {
            return cx.emit(BarEvent::WantsSettings(None));
        }
        // A key that is held down was pressed for something before.
        if event.keystroke.modifiers.modified() || event.is_held {
            return;
        }
        let pressed = match event.keystroke.key.as_str() {
            "escape" => self.choice(Weight::No),
            "enter" => self.main_button(),
            _ => return,
        };
        cx.stop_propagation();
        match pressed {
            Some(pressed) => self.press(pressed, cx),
            None if event.keystroke.key == "escape" => cx.emit(BarEvent::Dismissed),
            None => {}
        }
    }

    /// The answer in a question that a key stands for.
    fn choice(&self, weight: Weight) -> Option<Pressed> {
        let Some(Scene::Question { choices, .. }) = &self.scene else {
            return None;
        };
        let place = choices.iter().position(|c| c.weight == weight)?;
        Some(Pressed::Action(Action::Choose(place)))
    }

    fn main_button(&self) -> Option<Pressed> {
        match self.scene.as_ref()? {
            Scene::Question { .. } => self.choice(Weight::Main),
            Scene::Problem { fix: Some(_), .. } => Some(Pressed::Action(Action::Fix)),
            Scene::Problem { fix: None, .. } => Some(Pressed::Close),
            _ => None,
        }
    }

    /// Reports `ready` once a picture is on the screen and the window has the keyboard. Only then can a person type.
    fn report_ready(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.getting_ready {
            return;
        }
        if window.is_window_active() {
            self.getting_ready = false;
            self.events.send("ready");
        } else {
            self.look_again_after_this_frame(window, cx);
        }
    }

    fn look_again_after_this_frame(&self, window: &Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = this.update(cx, |this, cx| this.report_ready(window, cx));
        });
    }

    fn typing(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let has_text = !self.input.read(cx).text().trim().is_empty();
        let (ground, arrow) = if has_text {
            (theme.action, theme.on_action)
        } else {
            (theme.quiet, theme.muted)
        };
        let go = pressable("go", "Do it")
            .debug_selector(|| "Do it".into())
            .size(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(ground)
            .on_click(cx.listener(|this, _, window, cx| this.submit_typed(window, cx)))
            .child(Icon::Return.draw(icon::SIZE, arrow));
        let pointer = div()
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .self_start()
            .child(match &self.listening {
                Some(now) => meter(now.level, theme).into_any_element(),
                None => self.ear().unwrap_or_else(|| {
                    Icon::Pointer
                        .draw(icon::SIZE, theme.pointer)
                        .into_any_element()
                }),
            });
        let line = div()
            .flex()
            .items_end()
            .gap(px(8.0))
            .pl(px(15.0))
            .pr(px(7.0))
            .py(px(7.0))
            .child(pointer)
            .child(
                div()
                    .debug_selector(|| "the text".into())
                    .flex_1()
                    .min_w_0()
                    .pl(px(4.0))
                    .py(px(5.0))
                    .text_size(px(17.0))
                    .line_height(px(24.0))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::click_into_text))
                    .child(self.input.clone()),
            )
            .children(self.microphone(has_text, cx))
            .child(go);
        let rows = self.suggestions.iter().enumerate();
        let rows: Vec<_> = rows
            .map(|(place, suggestion)| self.suggestion(place, suggestion, cx))
            .collect();
        let list = (!rows.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .px(px(6.0))
                .pt(px(6.0))
                .pb(px(6.0))
                .border_t_1()
                .border_color(theme.line)
                .children(rows)
        });
        let news = self.news.as_ref().filter(|_| !has_text);
        let news = news.map(|news| self.card(news, cx));
        let about = self.about_words.clone();
        let about = about.or_else(|| match (&self.listening, self.open) {
            (Some(now), _) if now.muted => Some(NOTHING_HEARD.into()),
            (Some(now), _) if now.soon_over => Some(SOON_OVER.into()),
            (None, Some(_)) => self.trouble_in_words(),
            _ => None,
        });
        let about = about.map(|about| {
            div()
                .debug_selector(|| "about the words".into())
                .pl(px(15.0))
                .pr(px(if self.needs_settings { 7.0 } else { 15.0 }))
                .pb(px(if self.needs_settings { 7.0 } else { 10.0 }))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(theme.muted)
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(div().flex_1().min_w_0().child(about))
                .children(self.needs_settings.then(|| self.speech_settings(cx)))
        });
        surface(theme)
            .child(line)
            .children(about)
            .children(list)
            .children(news)
    }

    /// Not beside words that were typed, because what is said would replace them.
    fn microphone(&self, has_text: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = &self.theme;
        let is_on = self.is_open() || self.asked_to_listen;
        if !is_on && (has_text || self.listening.is_some()) {
            return None;
        }
        let (label, ground, color) = match is_on {
            true => ("Stop listening", theme.pointer, theme.surface),
            false => ("Listen", theme.quiet, theme.text),
        };
        let button = pressable("microphone", label)
            .debug_selector(|| "microphone".into())
            .size(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(ground)
            .active(|style| style.opacity(0.85))
            .on_click(cx.listener(|this, _, _, cx| this.turn_listening(cx)))
            .child(Icon::Microphone.draw(icon::SIZE, color));
        Some(button.into_any_element())
    }

    fn speech_settings(&self, cx: &mut Context<Self>) -> Button {
        let this = cx.weak_entity();
        Button::new(
            "Speech settings",
            Kind::Quiet,
            &self.theme,
            move |_, _, cx| {
                let _ = this.update(cx, |_, cx| {
                    cx.emit(BarEvent::WantsSettings(Some(Part::Speech)));
                });
            },
        )
    }

    /// The sign that it listens without a key.
    fn ear(&self) -> Option<AnyElement> {
        let open = self.open?;
        let meter = meter(open.level, &self.theme).debug_selector(|| "it listens".into());
        Some(meter.into_any_element())
    }

    /// Below what a task shows: whom the words would go to.
    fn listens_below(
        &self,
        scene: &Scene,
        has_keys: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let says: SharedString = match scene {
            Scene::Working(_) | Scene::Paused(_) => "Say “stop”, or what to change".into(),
            Scene::Question { .. } => self.can_be_said(has_keys).unwrap_or_default().into(),
            Scene::Numbers(_) => "Say a number, such as “7” or “right click 7”".into(),
            _ => "What should I do next?".into(),
        };
        let says = match self.open {
            Some(_) => self.trouble_in_words().map_or(says, Into::into),
            // With the key that they hold.
            None if matches!(scene, Scene::Question { .. }) && self.is_listening() => says,
            None => self.about_words.clone()?.into(),
        };
        let name = match self.open {
            None if self.about_words.is_some() => "why it does not listen".into(),
            _ => says.to_string(),
        };
        let theme = &self.theme;
        let line = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .pl(px(15.0))
            .pr(px(7.0))
            .pb(px(7.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(theme.muted)
            .children(self.ear())
            .child(
                div()
                    .debug_selector(move || name)
                    .flex_1()
                    .min_w_0()
                    .child(says),
            )
            .children(self.microphone(false, cx));
        Some(line.into_any_element())
    }

    /// No key presses its buttons, because Return and Escape belong to the line above.
    fn card(&self, news: &News, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let button = |label: &'static str, kind, now| {
            let this = cx.weak_entity();
            Button::new(label, kind, theme, move |_, _, cx| {
                let _ = this.update(cx, |_, cx| cx.emit(BarEvent::Update(now)));
            })
        };
        let (icon, color) = match news {
            News::Failed(_) => (Icon::Warning, theme.warning),
            _ => (Icon::Download, theme.text),
        };
        let (title, text, buttons) = match news {
            News::Ready(version) => (
                format!("openctrl {version} is ready"),
                "Takes a moment. Nothing you have set changes.".into(),
                vec![
                    button("Update and reopen", Kind::Main, true),
                    button("Not now", Kind::Quiet, false),
                ],
            ),
            News::Loading(version, percent) => (
                format!("openctrl {version} is loading"),
                format!("{percent} % is here. openctrl reopens by itself."),
                vec![],
            ),
            News::Waiting(version) => (
                format!("openctrl {version} is here"),
                "It starts as soon as the task that runs now has ended.".into(),
                vec![],
            ),
            News::Failed(why) => (
                "openctrl was not updated".into(),
                why.clone(),
                vec![button("OK", Kind::Quiet, false)],
            ),
        };
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .font_weight(SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(theme.muted)
                    .child(text),
            );
        let words = if buttons.is_empty() {
            words
        } else {
            words.child(div().pt(px(8.0)).flex().gap(px(8.0)).children(buttons))
        };
        div()
            .flex()
            .items_start()
            .gap(px(12.0))
            .px(px(15.0))
            .py(px(12.0))
            .border_t_1()
            .border_color(theme.line)
            .child(div().pt(px(2.0)).child(icon.draw(icon::SIZE, color)))
            .child(words)
    }

    /// This is the click that asks for the keyboard.
    fn click_into_text(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !window.is_window_active() {
            cx.emit(BarEvent::WantsKeyboard);
        }
    }

    fn answer_field(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        div()
            .min_h(px(36.0))
            .flex()
            .items_center()
            .px(px(11.0))
            .py(px(7.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(theme.edge)
            .text_size(px(15.0))
            .line_height(px(20.0))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::click_into_text))
            .child(div().flex_1().min_w_0().child(self.input.clone()))
    }

    fn suggestion(
        &self,
        place: usize,
        suggestion: &Suggestion,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let selected = self.selected == Some(place);
        let row = pressable(format!("suggestion {place}"), suggestion.label.clone())
            .debug_selector(|| format!("suggestion {place}"))
            .aria_selected(selected)
            .h(px(30.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(10.0))
            .rounded(px(5.0))
            .text_size(px(14.0))
            .line_height(px(20.0));
        let row = if selected { row.bg(theme.quiet) } else { row };
        row.on_hover(cx.listener(move |this, over: &bool, _, cx| {
            if *over {
                this.selected = Some(place);
                cx.notify();
            }
        }))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.submit_suggestion(place, window, cx);
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(suggestion.label.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(13.0))
                .text_color(theme.muted)
                .child(suggestion.note.clone()),
        )
    }
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.getting_ready {
            self.look_again_after_this_frame(window, cx);
        }
        let content = match &self.scene {
            None => with_finished_steps(0, self.typing(cx), &self.theme),
            Some(scene) if self.hears_for_task() => {
                let finished = match scene {
                    Scene::Working(progress) | Scene::Paused(progress) => progress.finished(),
                    _ => 0,
                };
                with_finished_steps(finished, self.typing(cx), &self.theme)
            }
            Some(scene) => {
                let this = cx.weak_entity();
                let view = SceneView::new(scene, &self.theme, move |pressed, _, cx| {
                    let _ = this.update(cx, |this, cx| this.press(pressed, cx));
                });
                let write = matches!(scene, Scene::Question { write: true, .. });
                let field = write.then(|| self.answer_field(cx).into_any_element());
                let view = view
                    .field(field)
                    .your_turn(self.your_turn.clone())
                    .read(&self.read)
                    .foot(self.listens_below(scene, window.is_window_active(), cx))
                    .steps_open(self.steps_open)
                    .has_keyboard(window.is_window_active());
                div().child(view)
            }
        };
        let this = cx.weak_entity();
        let content = content
            .id("bar")
            .w(SMALLEST.width)
            .flex_none()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key_before_input))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::drag));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .on_children_prepainted(move |children, _, cx| {
                let size = children.first().map(|bounds| bounds.size);
                let _ = this.update(cx, |this, cx| {
                    if let Some(size) = size.filter(|size| *size != this.size) {
                        this.size = size;
                        cx.emit(BarEvent::Resized);
                    }
                });
            })
            .child(content)
            .child(drag::follow_the_mouse(cx.entity()))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::home::tests::preferences;
    use gpui::{AnyWindowHandle, TestAppContext, WindowHandle};
    use openctrl_core::answer::ByVoice;
    use openctrl_core::{Choice, State, Step};
    use std::cell::RefCell;

    /// Knows two apps, and keeps what the bar told it.
    #[derive(Default)]
    pub struct FakeEngine {
        pub submitted: RefCell<Vec<String>>,
        pub pressed: RefCell<Vec<Action>>,
        pub answered: RefCell<Vec<String>>,
        pub added: RefCell<Vec<String>>,
        /// What the last words mean.
        pub english: RefCell<Option<String>>,
        pub spoken: std::cell::Cell<bool>,
        pub translated_from: RefCell<Option<String>>,
        pub waits: std::cell::Cell<bool>,
        pub show: RefCell<Option<Show>>,
        pub visits: RefCell<Option<UnboundedReceiver<UnboundedReceiver<Scene>>>>,
        pub works: std::cell::Cell<bool>,
        /// Whatever runs takes in no words, such as a row of keys or an app that opens.
        pub is_deaf: std::cell::Cell<bool>,
        pub asked_back: std::cell::Cell<bool>,
        pub app_asks: std::cell::Cell<bool>,
        pub has_typed: std::cell::Cell<bool>,
        pub unfinished: std::cell::Cell<bool>,
        pub has_agent: std::cell::Cell<bool>,
        /// How often numbers have left.
        pub forgotten: std::cell::Cell<u32>,
        /// The person types or speaks.
        pub used: std::cell::Cell<bool>,
        /// What it heard before the end of a sentence, and whether they rested then.
        pub so_far: RefCell<Vec<(String, bool)>>,
    }

    impl Engine for FakeEngine {
        fn suggest(&self, text: &str) -> Vec<Suggestion> {
            let apps = ["Calculator", "Calendar"];
            let begun = apps
                .iter()
                .filter(|app| app.to_lowercase().starts_with(text));
            let suggestion = |app: &&str| Suggestion {
                label: format!("Open {app}"),
                note: "Instant".into(),
                text: format!("open {app}"),
                likely: true,
            };
            begun.map(suggestion).collect()
        }

        fn submit(&self, wish: &Wish, show: Show) {
            self.submitted.borrow_mut().push(wish.words.clone());
            *self.english.borrow_mut() = wish.english.clone();
            self.spoken.set(wish.spoken);
            *self.translated_from.borrow_mut() = wish.translated_from.clone();
            *self.show.borrow_mut() = Some(show);
        }

        fn press(&self, action: Action) {
            self.pressed.borrow_mut().push(action);
        }

        fn is_working(&self) -> bool {
            self.works.get()
        }

        fn has_agent(&self) -> bool {
            self.has_agent.get()
        }

        fn answer(&self, wish: &Wish) {
            self.answered.borrow_mut().push(wish.words.clone());
            *self.english.borrow_mut() = wish.english.clone();
        }

        fn is_used(&self, used: bool) {
            self.used.set(used);
        }

        fn hears(&self, words: &str, rests: bool) {
            self.so_far.borrow_mut().push((words.into(), rests));
        }

        fn is_unfinished(&self) -> bool {
            self.unfinished.get()
        }

        fn asked_back(&self) -> bool {
            self.asked_back.get()
        }

        fn app_asks(&self) -> bool {
            self.app_asks.get()
        }

        fn has_typed(&self) -> bool {
            self.has_typed.get()
        }

        fn numbers_left(&self) {
            self.forgotten.set(self.forgotten.get() + 1);
        }

        fn wait(&self) -> bool {
            self.waits.set(!self.is_deaf.get());
            !self.is_deaf.get()
        }

        fn add(&self, wish: &Wish) -> bool {
            if self.is_deaf.get() {
                return false;
            }
            if self.works.get() {
                self.waits.set(false);
                self.added.borrow_mut().push(wish.words.clone());
                *self.english.borrow_mut() = wish.english.clone();
                self.spoken.set(wish.spoken);
            }
            self.works.get()
        }

        fn visits(&self) -> Option<UnboundedReceiver<UnboundedReceiver<Scene>>> {
            self.visits.take()
        }
    }

    pub struct Desk {
        pub engine: Rc<FakeEngine>,
        pub window: WindowHandle<Bar>,
        events: Rc<RefCell<Vec<BarEvent>>>,
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Desk {
            let engine = Rc::new(FakeEngine::default());
            let for_bar = engine.clone();
            let home = cx.update(|cx| preferences(Rc::default(), cx));
            let window = cx.add_window(|window, cx| {
                let mut bar = Bar::new(for_bar, home, Ok(()), Events::new(false), window, cx);
                bar.type_now(window, cx);
                bar
            });
            let events = Rc::new(RefCell::new(Vec::new()));
            let (seen, bar) = (events.clone(), window.root(cx).unwrap());
            cx.update(|cx| {
                cx.subscribe(&bar, move |_, event: &BarEvent, _| {
                    seen.borrow_mut().push(event.clone());
                })
                .detach();
            });
            cx.run_until_parked();
            Desk {
                engine,
                window,
                events,
            }
        }

        fn any(&self) -> AnyWindowHandle {
            self.window.into()
        }

        fn write(&self, text: &str, cx: &mut TestAppContext) {
            cx.simulate_input(self.any(), text);
        }

        fn keys(&self, keys: &str, cx: &mut TestAppContext) {
            cx.simulate_keystrokes(self.any(), keys);
        }

        pub fn show(&self, scene: Scene, cx: &mut TestAppContext) {
            assert!(self.engine.show.borrow().as_ref().unwrap().scene(scene));
            cx.run_until_parked();
        }

        fn text(&self, cx: &mut TestAppContext) -> String {
            let read = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.input.read(cx).text().to_string()
            };
            self.window.update(cx, read).unwrap()
        }

        fn has_said(&self, event: BarEvent) -> bool {
            self.events.borrow().contains(&event)
        }
    }

    fn question() -> Scene {
        let choice = |label: &str, weight| Choice {
            label: label.into(),
            weight,
        };
        Scene::Question {
            progress: Progress::default(),
            title: "Send this to Sam?".into(),
            about: "Thursday at 3 works.".into(),
            choices: vec![
                choice("Send", Weight::Main),
                choice("Change it", Weight::Quiet),
                choice("Don’t send", Weight::No),
            ],
            write: false,
            by_voice: ByVoice::WithNumber,
        }
    }

    #[gpui::test]
    fn spoken_words_stand_in_the_line_and_wait_for_return_if_the_person_wants_that(
        cx: &mut TestAppContext,
    ) {
        let desk = Desk::new(cx);
        let wait = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
            bar.preferences.update(cx, |preferences, cx| {
                preferences.change(|settings| settings.speech.start_at_once = false, cx);
            });
        };
        desk.window.update(cx, wait).unwrap();
        let hear = |moment, cx: &mut TestAppContext| {
            let hear = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
                bar.hear(moment, window, cx);
            };
            desk.window.update(cx, hear).unwrap();
            cx.run_until_parked();
        };
        let words = |words: &str| words.to_string();
        hear(Moment::Starting, cx);
        hear(
            Moment::Listening(Listening {
                level: 0.4,
                words: words("cal"),
                ..Listening::default()
            }),
            cx,
        );
        assert_eq!(desk.text(cx), "cal");
        let suggestions = |cx: &mut TestAppContext| {
            let count = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.suggestions.len();
            desk.window.update(cx, count).unwrap()
        };
        assert_eq!(suggestions(cx), 0, "they would jump with every word");
        hear(
            Moment::Finishing {
                words: words("cal"),
            },
            cx,
        );
        assert_eq!(desk.text(cx), "cal");
        hear(Moment::Over(words("calc").into()), cx);
        assert_eq!(desk.text(cx), "calc");
        assert_eq!(suggestions(cx), 1);
        assert!(desk.engine.submitted.borrow().is_empty());
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open Calculator"]);
    }

    /// Only what they said to the end.
    #[gpui::test]
    fn spoken_words_start_when_the_keys_go_up(cx: &mut TestAppContext) {
        let over = |words: &str| Moment::Over(words.into());
        let kept = Moment::Kept {
            words: "calc".into(),
            why: "The microphone was disconnected while you spoke.".into(),
        };
        for (moment, started) in [
            // Only a whole name counts, and the engine knows those. "No" is not the beginning of "Notes".
            (over("calc"), vec!["calc"]),
            (
                over("tell sam that i am late"),
                vec!["tell sam that i am late"],
            ),
            (over(""), vec![]),
            (kept, vec![]),
        ] {
            let desk = Desk::new(cx);
            let hear = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
                bar.hear(Moment::Starting, window, cx);
                bar.hear(moment, window, cx);
            };
            desk.window.update(cx, hear).unwrap();
            cx.run_until_parked();
            assert_eq!(*desk.engine.submitted.borrow(), started);
        }
    }

    /// They see what they said, and what it means in English is for the commands.
    #[gpui::test]
    fn spoken_words_keep_their_meaning_until_someone_changes_them(cx: &mut TestAppContext) {
        let said = |words| Moment::Over(Wish::spoken(words, Some("open the attic")));
        for (key, words, english) in [
            ("enter", "Attic திற", Some("open the attic")),
            ("backspace enter", "Attic தி", None),
        ] {
            let desk = Desk::new(cx);
            let wait = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.preferences.update(cx, |preferences, cx| {
                    preferences.change(|settings| settings.speech.start_at_once = false, cx);
                });
            };
            desk.window.update(cx, wait).unwrap();
            // The live letters are often there in full already.
            hear(
                &desk,
                [Moment::Starting, says("Attic திற"), said("Attic திற")],
                cx,
            );
            assert_eq!(desk.text(cx), "Attic திற");
            desk.keys(key, cx);
            assert_eq!(submitted(&desk), [words]);
            assert_eq!(desk.engine.english.borrow().as_deref(), english);
            assert_eq!(desk.engine.spoken.get(), english.is_some(), "{key}");
        }
        let desk = Desk::new(cx);
        let calculator = Moment::Over(Wish::spoken("கால்குலேட்டர்", Some("calculator")));
        hear(&desk, [Moment::Starting, calculator], cx);
        assert_eq!(submitted(&desk), ["கால்குலேட்டர்"]);
        let english = desk.engine.english.borrow().clone();
        assert_eq!(english.as_deref(), Some("calculator"));
        let desk = at_work(cx);
        hear(&desk, [Moment::Starting, said("Attic")], cx);
        assert_eq!(*desk.engine.added.borrow(), ["Attic"]);
        assert_eq!(
            desk.engine.english.borrow().as_deref(),
            Some("open the attic")
        );
    }

    #[gpui::test]
    fn a_translation_is_known_as_one_until_someone_changes_it(cx: &mut TestAppContext) {
        for (key, from) in [("enter", Some("Hindi")), ("backspace enter", None)] {
            let desk = Desk::new(cx);
            let wait = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.preferences.update(cx, |preferences, cx| {
                    preferences.change(|settings| settings.speech.start_at_once = false, cx);
                });
            };
            desk.window.update(cx, wait).unwrap();
            let wish = Wish::spoken("Write to Sam", None).translated_from(Some("Hindi".into()));
            let all = [Moment::Starting, says("Write to Sam"), Moment::Over(wish)];
            hear(&desk, all, cx);
            desk.keys(key, cx);
            assert_eq!(
                desk.engine.translated_from.borrow().as_deref(),
                from,
                "{key}"
            );
        }
    }

    /// A new command would end the task that asks.
    #[gpui::test]
    fn spoken_words_answer_a_question_and_never_replace_it(cx: &mut TestAppContext) {
        for (write, answered) in [(true, vec!["in the afternoon"]), (false, vec![])] {
            let desk = Desk::new(cx);
            desk.write("plan it", cx);
            desk.keys("enter", cx);
            desk.engine.works.set(true);
            let asked = Scene::Question {
                progress: Progress::default(),
                title: "When?".into(),
                about: String::new(),
                choices: vec![],
                write,
                by_voice: ByVoice::Plainly,
            };
            desk.show(asked.clone(), cx);
            let words = "in the afternoon".into();
            let hear = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
                bar.hear(Moment::Starting, window, cx);
                bar.hear(Moment::Over(words), window, cx);
            };
            desk.window.update(cx, hear).unwrap();
            cx.run_until_parked();
            assert_eq!(*desk.engine.submitted.borrow(), ["plan it"]);
            assert_eq!(*desk.engine.answered.borrow(), answered);
        }
    }

    pub fn hear(desk: &Desk, moments: impl IntoIterator<Item = Moment>, cx: &mut TestAppContext) {
        for moment in moments {
            let hear = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
                bar.hear(moment, window, cx);
            };
            desk.window.update(cx, hear).unwrap();
            cx.run_until_parked();
        }
    }

    pub fn over(words: &str) -> Moment {
        Moment::Over(words.into())
    }

    /// A task that runs, and what the person sees of it.
    pub fn at_work(cx: &mut TestAppContext) -> Desk {
        let desk = Desk::new(cx);
        desk.write("plan it", cx);
        desk.keys("enter", cx);
        desk.engine.works.set(true);
        desk.show(Scene::Working(Progress::default()), cx);
        desk
    }

    fn shows(desk: &Desk, name: &'static str, cx: &mut TestAppContext) -> bool {
        let mut view = gpui::VisualTestContext::from_window(desk.any(), cx);
        view.simulate_resize(gpui::size(px(500.0), px(400.0)));
        view.run_until_parked();
        view.debug_bounds(name).is_some()
    }

    #[gpui::test]
    fn spoken_words_correct_the_task_that_runs(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        assert!(shows(&desk, "Stop", cx));
        let now = Listening {
            words: "no, the".into(),
            ..Listening::default()
        };
        hear(&desk, [Moment::Starting, Moment::Listening(now)], cx);
        assert!(desk.engine.waits.get(), "nothing happens while they speak");
        desk.show(Scene::Paused(Progress::default()), cx);
        assert_eq!(desk.text(cx), "no, the");
        assert!(!shows(&desk, "Resume", cx), "they see their words instead");
        hear(&desk, [over("no, the attic")], cx);
        assert_eq!(*desk.engine.added.borrow(), ["no, the attic"]);
        assert_eq!(*desk.engine.submitted.borrow(), ["plan it"]);
        assert_eq!(desk.text(cx), "", "or it would stand in the next question");
        assert!(shows(&desk, "Stop", cx) && !shows(&desk, "Resume", cx));
    }

    /// So that it can begin before the sentence is over.
    #[gpui::test]
    fn each_new_word_for_the_bar_is_told_at_once(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let now = |words: &str, level, rests| {
            Moment::Listening(Listening {
                words: words.into(),
                level,
                rests,
                ..Listening::default()
            })
        };
        let sentence = || {
            [
                Moment::Starting,
                now("open", 0.2, false),
                now("open", 0.4, false),
                now("open the", 0.4, false),
                now("open the", 0.0, true),
            ]
        };
        hear(&desk, sentence(), cx);
        let told = desk.engine.so_far.borrow().clone();
        let told: Vec<_> = told.iter().map(|it| (it.0.as_str(), it.1)).collect();
        let all = [
            ("", false),
            ("open", false),
            ("open the", false),
            ("open the", true),
        ];
        assert_eq!(told, all);
        // The next one begins with nothing again, also without a word about its start.
        hear(&desk, [over("open the page")], cx);
        desk.engine.so_far.borrow_mut().clear();
        desk.show(
            Scene::Answer {
                title: "Yes".into(),
                text: String::new(),
                about: None,
                it: It::Answer,
            },
            cx,
        );
        hear(&desk, [open(), now("close", 0.4, false)], cx);
        let told = desk.engine.so_far.borrow().clone();
        assert_eq!(told, [(String::new(), false), ("close".into(), false)]);
    }

    /// What they say to a task or to a question begins nothing new.
    #[gpui::test]
    fn words_for_a_task_or_a_question_are_not_told_early(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        hear(&desk, [Moment::Starting, says("open the")], cx);
        assert!(desk.engine.so_far.borrow().is_empty());
    }

    #[gpui::test]
    fn after_a_silence_the_task_goes_on_unless_the_person_had_stopped_it_before(
        cx: &mut TestAppContext,
    ) {
        for (paused, pressed) in [(false, vec![Action::Resume]), (true, vec![])] {
            let desk = at_work(cx);
            if paused {
                desk.show(Scene::Paused(Progress::default()), cx);
            }
            hear(&desk, [Moment::Starting, over("")], cx);
            assert_eq!(*desk.engine.pressed.borrow(), pressed);
            assert_eq!(shows(&desk, "Resume", cx), paused);
            assert!(desk.engine.added.borrow().is_empty());
        }
    }

    fn open() -> Moment {
        Moment::Open(Open::default())
    }

    fn says(words: &str) -> Moment {
        Moment::Listening(Listening {
            words: words.into(),
            ..Listening::default()
        })
    }

    fn closed(why: &str) -> Moment {
        Moment::Closed {
            why: why.into(),
            pauses: false,
        }
    }

    pub fn submitted(desk: &Desk) -> Vec<String> {
        desk.engine.submitted.borrow().clone()
    }

    /// Whoever talks without a key has no Return either, whatever they chose for the keys.
    #[gpui::test]
    fn hands_free_each_sentence_is_the_next_command(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let wait = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
            bar.preferences.update(cx, |preferences, cx| {
                preferences.change(|settings| settings.speech.start_at_once = false, cx);
            });
        };
        desk.window.update(cx, wait).unwrap();
        hear(
            &desk,
            [open(), says("open the"), over("open the attic")],
            cx,
        );
        assert_eq!(submitted(&desk), ["open the attic"]);
        for scene in [
            Scene::Done {
                progress: Progress::default(),
                text: "It is open".into(),
                undo: None,
            },
            Scene::Problem {
                title: "I can’t do that".into(),
                text: String::new(),
                fix: None,
            },
        ] {
            desk.show(scene, cx);
            hear(&desk, [open(), says("now the")], cx);
            assert_eq!(desk.text(cx), "now the", "they see their words");
            hear(&desk, [over("now the cellar")], cx);
            assert_eq!(submitted(&desk).last().unwrap(), "now the cellar");
        }
        assert_eq!(submitted(&desk).len(), 3);
        assert!(!desk.has_said(BarEvent::Typed));
    }

    fn is_shown(desk: &Desk, cx: &mut TestAppContext) -> bool {
        let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.scene.is_some();
        desk.window.update(cx, read).unwrap()
    }

    #[gpui::test]
    fn kind_words_begin_nothing_and_a_goodbye_closes_the_bar(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        desk.engine.works.set(false);
        let done = Scene::Done {
            progress: Progress::default(),
            text: "It is open".into(),
            undo: None,
        };
        for words in ["Thank you.", "Okay.", "Hmm."] {
            desk.show(done.clone(), cx);
            hear(&desk, [open(), says(words), over(words)], cx);
            assert!(!is_shown(&desk, cx) && desk.text(cx).is_empty(), "{words}");
        }
        assert!(!desk.has_said(BarEvent::Dismissed), "it goes on listening");
        hear(&desk, [open(), over("Thanks, that's all.")], cx);
        assert_eq!(submitted(&desk), ["plan it"]);
        assert!(desk.has_said(BarEvent::Dismissed));
    }

    #[gpui::test]
    fn thanks_can_be_the_end_of_a_message(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.engine.has_typed.set(true);
        hear(&desk, [open(), over("Thank you so much.")], cx);
        assert_eq!(submitted(&desk), ["Thank you so much."]);
        hear(&desk, [open(), over("Okay."), over("Great.")], cx);
        assert_eq!(submitted(&desk).len(), 1, "that is for openctrl");
        hear(&desk, [open(), over("Good night.")], cx);
        assert_eq!(submitted(&desk).len(), 1);
        assert!(desk.has_said(BarEvent::Dismissed));
    }

    #[gpui::test]
    fn a_yes_counts_if_the_last_words_were_a_question(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.engine.asked_back.set(true);
        hear(&desk, [open(), over("Yes.")], cx);
        assert_eq!(submitted(&desk), ["Yes."]);
    }

    /// An AI would only guess what they mean, and the task would go on meanwhile.
    #[gpui::test]
    fn a_task_waits_for_whoever_says_no_or_wait(cx: &mut TestAppContext) {
        for words in [
            "No.",
            "Wait a second",
            "Wait, wait!",
            "No, wait",
            "One sec",
            "एक सेकंड",
            "ஒரு நிமிஷம் இருங்க",
        ] {
            let desk = at_work(cx);
            hear(&desk, [open(), over(words)], cx);
            desk.show(Scene::Paused(Progress::default()), cx);
            assert!(desk.engine.waits.get(), "{words}");
            assert!(desk.engine.added.borrow().is_empty(), "{words}");
            assert!(shows(&desk, "Resume", cx), "{words}");
            hear(&desk, [open(), says("the blue"), over("the blue one")], cx);
            // Without the "no" it would not know that it did something wrong.
            let expected = match words {
                "No." => "No.\nthe blue one",
                _ => "the blue one",
            };
            assert_eq!(*desk.engine.added.borrow(), [expected]);
        }
        // They have changed their mind in between.
        for in_between in [Scene::Working(Progress::default()), done()] {
            let desk = at_work(cx);
            hear(&desk, [open(), over("No.")], cx);
            desk.show(Scene::Paused(Progress::default()), cx);
            hear(&desk, [open(), over("Go on.")], cx);
            desk.show(in_between, cx);
            desk.show(Scene::Working(Progress::default()), cx);
            hear(&desk, [open(), over("the blue one")], cx);
            assert_eq!(*desk.engine.added.borrow(), ["the blue one"]);
        }
    }

    #[gpui::test]
    fn a_task_goes_on_when_someone_says_so(cx: &mut TestAppContext) {
        for (words, is_paused, resumes) in [
            ("Go on.", true, true),
            ("Okay.", true, true),
            ("Go on.", false, true),
            ("Thanks.", false, true),
            ("Thanks.", true, false),
            ("That's all.", false, true),
        ] {
            let desk = at_work(cx);
            if is_paused {
                desk.show(Scene::Paused(Progress::default()), cx);
            }
            hear(&desk, [open(), says(words), over(words)], cx);
            let expected = if resumes {
                vec![Action::Resume]
            } else {
                vec![]
            };
            assert_eq!(*desk.engine.pressed.borrow(), expected, "{words}");
            assert_eq!(shows(&desk, "Resume", cx), !resumes, "{words}");
            assert!(desk.engine.added.borrow().is_empty(), "{words}");
            assert_eq!(submitted(&desk), ["plan it"]);
            assert!(!desk.has_said(BarEvent::Listen(false)), "{words}");
        }
    }

    fn done() -> Scene {
        Scene::Done {
            progress: Progress::default(),
            text: "It is sent".into(),
            undo: None,
        }
    }

    /// The task may still have a question.
    #[gpui::test]
    fn whoever_says_that_is_all_is_heard_until_the_task_is_over(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        hear(&desk, [open(), over("That's all."), open()], cx);
        desk.show(question(), cx);
        assert!(
            !desk.has_said(BarEvent::Listen(false)),
            "nobody could answer"
        );
        desk.show(Scene::Working(Progress::default()), cx);
        desk.show(done(), cx);
        assert!(desk.has_said(BarEvent::Listen(false)));
        // It is about one task, and new words take it back.
        let desk = at_work(cx);
        desk.show(done(), cx);
        assert!(!desk.has_said(BarEvent::Listen(false)));
        let desk = at_work(cx);
        hear(&desk, [open(), over("That's all."), open()], cx);
        hear(&desk, [says("no, the"), over("no, the attic"), open()], cx);
        desk.show(done(), cx);
        assert!(!desk.has_said(BarEvent::Listen(false)));
    }

    #[gpui::test]
    fn a_task_that_could_go_on_is_not_over(cx: &mut TestAppContext) {
        let problem = |fix| Scene::Problem {
            title: "No answer".into(),
            text: "Your AI does not answer.".into(),
            fix,
        };
        let go_on = Fix {
            label: "Keep going".into(),
            way: Way::GoOn,
        };
        for (fix, is_over) in [(Some(go_on), false), (None, true)] {
            let desk = at_work(cx);
            hear(&desk, [open(), over("That's all."), open()], cx);
            desk.engine.unfinished.set(!is_over);
            desk.show(problem(fix), cx);
            assert_eq!(desk.has_said(BarEvent::Listen(false)), is_over);
        }
    }

    /// That is about the microphone, and not about the task.
    #[gpui::test]
    fn whoever_wants_no_listening_gets_none_at_once(cx: &mut TestAppContext) {
        for words in ["Stop listening.", "Don't listen."] {
            let desk = at_work(cx);
            hear(&desk, [open(), over(words)], cx);
            assert!(desk.has_said(BarEvent::Listen(false)), "{words}");
            assert_eq!(*desk.engine.pressed.borrow(), [Action::Resume], "{words}");
        }
    }

    /// A coding agent would take the bar away in the middle of a word.
    #[gpui::test]
    fn the_bar_is_theirs_while_they_type_or_speak(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let used = || desk.engine.used.get();
        assert!(used(), "they have just opened it to type");
        cx.executor().advance_clock(Duration::from_secs(10));
        cx.run_until_parked();
        assert!(!used());
        desk.write("cal", cx);
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        assert!(used(), "they look for the next word");
        desk.keys("backspace backspace backspace", cx);
        assert!(!used());

        let loud = |open| Moment::Open(Open { level: 0.5, ..open });
        hear(&desk, [open()], cx);
        assert!(!used(), "it can listen for hours");
        hear(&desk, [loud(Open::default())], cx);
        assert!(used(), "the first word is not known yet");
        hear(&desk, [says("what time")], cx);
        assert!(used());
        hear(&desk, [over(""), open()], cx);
        assert!(!used());
        for besides in [
            Open {
                plays: true,
                ..Open::default()
            },
            Open {
                taken: true,
                ..Open::default()
            },
        ] {
            hear(&desk, [loud(besides)], cx);
            assert!(!used(), "music plays for hours, too");
        }
        hear(&desk, [closed(""), Moment::Starting], cx);
        assert!(used(), "with the key");
        let hide = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| bar.hidden(cx);
        desk.window.update(cx, hide).unwrap();
        assert!(!used());
    }

    /// Words that wait for Return are theirs too, but not a finished task.
    #[gpui::test]
    fn only_words_that_can_still_be_sent_keep_the_bar(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let kept = Moment::Kept {
            words: "open the".into(),
            why: "It broke off.".into(),
        };
        hear(&desk, [Moment::Starting, says("open the"), kept], cx);
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        assert!(desk.engine.used.get());
        desk.keys("enter", cx);
        desk.show(done(), cx);
        assert!(!desk.engine.used.get());
    }

    fn repair(label: &str, way: Way) -> Scene {
        Scene::Problem {
            title: "Your AI service did not accept the key".into(),
            text: String::new(),
            fix: Some(Fix {
                label: label.into(),
                way,
            }),
        }
    }

    fn at_the_end(scene: Scene, cx: &mut TestAppContext) -> Desk {
        let desk = at_work(cx);
        desk.engine.works.set(false);
        desk.show(scene, cx);
        desk
    }

    /// "Open the settings" would open those of the computer.
    #[gpui::test]
    fn the_words_on_a_button_press_it(cx: &mut TestAppContext) {
        for (label, words) in [
            ("Open the settings", "Open the settings."),
            ("Open the settings", "Please open settings"),
            ("Choose an AI", "choose an AI"),
        ] {
            let wants = BarEvent::WantsSettings(Some(Part::Ai));
            let card = || repair(label, Way::Settings(Part::Ai));
            let desk = at_the_end(card(), cx);
            hear(&desk, [open(), says("open"), says(words), over(words)], cx);
            assert!(desk.has_said(wants.clone()), "{words}");
            assert_eq!(submitted(&desk), ["plan it"], "{words}");
            assert_eq!(desk.text(cx), "");
            // The keys that they hold have closed the bar a moment before.
            for (seconds, counts) in [(1, true), (5, false)] {
                let desk = at_the_end(card(), cx);
                let hide = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| bar.hidden(cx);
                desk.window.update(cx, hide).unwrap();
                cx.executor().advance_clock(Duration::from_secs(seconds));
                let come = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
                    bar.type_now(window, cx);
                };
                desk.window.update(cx, come).unwrap();
                hear(&desk, [Moment::Starting, says("open"), over(words)], cx);
                assert_eq!(desk.has_said(wants.clone()), counts, "{words}");
                assert_eq!(submitted(&desk).len(), if counts { 1 } else { 2 });
            }
        }
    }

    #[gpui::test]
    fn only_the_whole_words_on_a_button_press_it(cx: &mut TestAppContext) {
        let card = || repair("Open the settings", Way::Settings(Part::Ai));
        let is_command = |desk: &Desk, words: &str| {
            assert!(
                !desk.has_said(BarEvent::WantsSettings(Some(Part::Ai))),
                "{words}"
            );
            assert_eq!(submitted(desk), ["plan it", words]);
        };
        for words in ["Open the settings of my browser", "settings", "Open Mail"] {
            let desk = at_the_end(card(), cx);
            hear(&desk, [open(), says("open"), over(words)], cx);
            is_command(&desk, words);
        }
        // Whoever types sees what it means, and the next card has other buttons.
        let desk = at_the_end(card(), cx);
        desk.window
            .update(cx, |bar, window, cx| bar.type_now(window, cx))
            .unwrap();
        desk.write("open the settings", cx);
        desk.keys("enter", cx);
        is_command(&desk, "open the settings");
        let desk = at_the_end(card(), cx);
        desk.show(done(), cx);
        hear(&desk, [open(), says("open"), over("open the settings")], cx);
        is_command(&desk, "open the settings");
    }

    #[gpui::test]
    fn an_answer_can_be_copied_and_closed_by_voice(cx: &mut TestAppContext) {
        let answer = || Scene::Answer {
            title: "Friday".into(),
            text: "at three".into(),
            about: None,
            it: It::Answer,
        };
        let desk = at_the_end(answer(), cx);
        hear(&desk, [open(), says("copy"), over("Copy.")], cx);
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("Friday\nat three"));
        assert!(shows(&desk, "Copy", cx), "it is still there to be read");
        hear(&desk, [says("close"), over("Close.")], cx);
        assert!(desk.has_said(BarEvent::Dismissed));
        assert_eq!(submitted(&desk), ["plan it"]);
    }

    /// Nobody says only "copy". The app behind may have something selected, and that would be copied instead.
    #[gpui::test]
    fn it_and_that_mean_the_answer_that_is_shown(cx: &mut TestAppContext) {
        let answer = || Scene::Answer {
            title: "Friday".into(),
            text: "at three".into(),
            about: None,
            it: It::Answer,
        };
        for words in [
            "Copy that.",
            "copy it",
            "Copy the answer please",
            "copy this text",
            "copy the translation",
            "Could you copy that?",
            "Okay, copy it for me",
        ] {
            cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
            let desk = at_the_end(answer(), cx);
            hear(&desk, [open(), says("copy"), over(words)], cx);
            let copied = cx.read_from_clipboard().and_then(|item| item.text());
            assert_eq!(copied.as_deref(), Some("Friday\nat three"), "{words}");
            assert!(shows(&desk, "Copy", cx), "{words}");
            assert_eq!(submitted(&desk), ["plan it"], "{words}");
        }
        // It is only the answer that goes. Without a hand, nobody could make it listen again.
        for words in ["Close it.", "close that", "close the answer"] {
            let desk = at_the_end(answer(), cx);
            hear(&desk, [open(), says("close"), over(words)], cx);
            assert!(!is_shown(&desk, cx), "{words}");
            assert!(!desk.has_said(BarEvent::Dismissed), "{words}");
            assert_eq!(submitted(&desk), ["plan it"], "{words}");
        }
        // With a held key it listens again whenever they want.
        let desk = at_the_end(answer(), cx);
        let come = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
            bar.type_now(window, cx);
        };
        desk.window.update(cx, come).unwrap();
        hear(&desk, [Moment::Starting, over("close it")], cx);
        assert!(desk.has_said(BarEvent::Dismissed));
        for words in [
            "copy that file",
            "copy the link",
            "close the window",
            "copy it and close it",
        ] {
            let desk = at_the_end(answer(), cx);
            hear(&desk, [open(), says("c"), over(words)], cx);
            assert_eq!(submitted(&desk), ["plan it", words]);
        }
        let done = Scene::Done {
            progress: Progress::default(),
            text: "It is open".into(),
            undo: None,
        };
        let desk = at_the_end(done, cx);
        hear(&desk, [open(), says("copy"), over("copy it")], cx);
        assert_eq!(submitted(&desk), ["plan it", "copy it"]);
    }

    /// "Notes shows a new window." "Close it." Nobody means the card that says so.
    #[gpui::test]
    fn it_is_the_window_that_a_hint_tells_about(cx: &mut TestAppContext) {
        let hint = |it| Scene::Answer {
            title: "Notes shows a new window.".into(),
            text: String::new(),
            about: None,
            it,
        };
        for (it, words, goes_on) in [
            (It::Window, "Close it.", true),
            (It::Window, "close this", true),
            (It::Window, "copy this", true),
            (It::Hint, "copy that", true),
            (It::Hint, "Close it.", false),
        ] {
            cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
            let desk = at_the_end(hint(it), cx);
            hear(&desk, [open(), says("c"), over(words)], cx);
            let is_last = submitted(&desk).last().is_some_and(|last| last == words);
            assert_eq!(is_last, goes_on, "{it:?} {words}");
            assert!(!desk.has_said(BarEvent::Dismissed), "{it:?} {words}");
            let copied = cx.read_from_clipboard().and_then(|item| item.text());
            assert_eq!(copied.as_deref(), Some("before"), "{it:?} {words}");
        }
        // Whoever holds a key can always come back.
        let desk = at_the_end(hint(It::Hint), cx);
        let come = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
            bar.type_now(window, cx);
        };
        desk.window.update(cx, come).unwrap();
        hear(&desk, [Moment::Starting, over("close it")], cx);
        assert!(desk.has_said(BarEvent::Dismissed));
        // The word on the button is the button.
        let desk = at_the_end(hint(It::Window), cx);
        hear(&desk, [open(), says("close"), over("Close.")], cx);
        assert!(desk.has_said(BarEvent::Dismissed));
    }

    #[gpui::test]
    fn what_is_about_openctrl_itself_begins_no_task(cx: &mut TestAppContext) {
        for (words, event) in [
            ("Open your settings.", BarEvent::WantsSettings(None)),
            ("Move the bar down.", BarEvent::Move(vec![Edge::Bottom])),
            ("Can you open your settings?", BarEvent::WantsSettings(None)),
            ("openctrl settings", BarEvent::WantsSettings(None)),
            (
                "Okay, can you move the bar down?",
                BarEvent::Move(vec![Edge::Bottom]),
            ),
            (
                "Move the bar to the other screen.",
                BarEvent::Over(Over::Next),
            ),
        ] {
            let desk = Desk::new(cx);
            hear(&desk, [open(), says("o"), over(words)], cx);
            assert!(desk.has_said(event.clone()), "{words}");
            assert!(submitted(&desk).is_empty() && desk.text(cx).is_empty());
            // The bar stands in the way of what the task does, and the task goes on.
            let desk = at_work(cx);
            hear(&desk, [open(), says("o"), over(words)], cx);
            assert!(desk.has_said(event), "{words}");
            assert!(desk.engine.added.borrow().is_empty(), "{words}");
            assert_eq!(*desk.engine.pressed.borrow(), [Action::Resume], "{words}");
        }
        // In their own language, with what it means in English.
        let desk = Desk::new(cx);
        let wish = Wish::spoken("உன் settings திற", Some("Open your settings."));
        hear(&desk, [open(), says("உன்"), Moment::Over(wish)], cx);
        assert!(desk.has_said(BarEvent::WantsSettings(None)));
    }

    /// The engine never hears of it, and would take back something older in another app.
    #[gpui::test]
    fn what_was_said_about_openctrl_can_be_taken_back(cx: &mut TestAppContext) {
        let that = |desk: &Desk, cx: &mut TestAppContext| {
            hear(desk, [says("undo"), over("Undo that.")], cx);
        };
        let desk = Desk::new(cx);
        hear(&desk, [open(), says("m"), over("Move the bar down.")], cx);
        that(&desk, cx);
        assert!(desk.has_said(BarEvent::MoveBack));
        that(&desk, cx);
        assert!(submitted(&desk).is_empty(), "said twice");
        let other = Desk::new(cx);
        let words = "Put the bar on the other screen.";
        hear(&other, [open(), says("p"), over(words)], cx);
        that(&other, cx);
        assert!(other.has_said(BarEvent::MoveBack));
        // In the bar's own words of another language.
        let wish = Wish::spoken("அதை undo பண்ணு", Some("Undo that."));
        hear(&desk, [says("அதை"), Moment::Over(wish)], cx);
        assert!(submitted(&desk).is_empty());
        // Nobody has closed anything, so there is nothing to open.
        assert!(!desk.has_said(BarEvent::WantsSettings(None)));
        let age = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| {
            bar.own.as_mut().unwrap().1 -= Duration::from_secs(5 * 60);
        };
        desk.window.update(cx, age).unwrap();
        that(&desk, cx);
        assert_eq!(submitted(&desk), ["Undo that."], "that was long ago");

        let desk = Desk::new(cx);
        hear(&desk, [open(), says("m"), over("Move the bar down.")], cx);
        hear(&desk, [says("m"), over("Open the calculator.")], cx);
        that(&desk, cx);
        assert!(!desk.has_said(BarEvent::MoveBack), "the app came later");

        // While a task runs, the same.
        let desk = at_work(cx);
        hear(&desk, [open(), says("m"), over("Move the bar down.")], cx);
        that(&desk, cx);
        assert!(desk.has_said(BarEvent::MoveBack));
        assert!(desk.engine.added.borrow().is_empty());
        let desk = at_work(cx);
        hear(&desk, [open(), says("m"), over("Move the bar down.")], cx);
        hear(&desk, [says("a"), over("Also the second one.")], cx);
        that(&desk, cx);
        assert!(!desk.has_said(BarEvent::MoveBack));
        assert_eq!(desk.engine.added.borrow().len(), 2);
    }

    /// Whoever closes it does not wait for a microphone any more.
    #[gpui::test]
    fn a_closed_bar_waits_for_nothing(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let why = String::new();
        hear(&desk, [open(), Moment::Closed { why, pauses: true }], cx);
        let waits = |cx: &TestAppContext| desk.window.read_with(cx, |bar, _| bar.is_open_soon());
        assert!(waits(cx).unwrap());
        let hide = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| bar.hidden(cx);
        desk.window.update(cx, hide).unwrap();
        assert!(!waits(cx).unwrap());
    }

    /// Somebody who reads says "hmm", and not because they have read it to the end.
    #[gpui::test]
    fn a_word_that_asks_for_nothing_leaves_an_answer_there(cx: &mut TestAppContext) {
        let answer = Scene::Answer {
            title: "The printer".into(),
            text: "Hold both buttons.\nThen wait.".into(),
            about: None,
            it: It::Answer,
        };
        let desk = at_the_end(answer.clone(), cx);
        for words in ["Hmm.", "Okay.", "I see."] {
            hear(&desk, [open(), says(words), over(words)], cx);
            assert!(shows(&desk, "Copy", cx), "{words}");
            assert!(desk.text(cx).is_empty(), "{words}");
        }
        hear(&desk, [says("thanks"), over("Thank you.")], cx);
        assert!(!is_shown(&desk, cx), "they have read it");
        assert_eq!(submitted(&desk), ["plan it"]);
        desk.engine.asked_back.set(true);
        desk.show(answer, cx);
        hear(&desk, [says("okay"), over("Okay.")], cx);
        assert_eq!(submitted(&desk), ["plan it", "Okay."]);
    }

    /// "It asks something first." "OK." The engine says once more what counts.
    #[gpui::test]
    fn an_answer_to_an_app_gets_a_word_back(cx: &mut TestAppContext) {
        let hint = || Scene::Answer {
            title: "It asks something first.".into(),
            text: String::new(),
            about: None,
            it: It::Answer,
        };
        let answers = ["Okay.", "Yes.", "No.", "No thanks."];
        for is_shown in [true, false] {
            let desk = at_the_end(hint(), cx);
            for (at, words) in answers.into_iter().enumerate() {
                desk.engine.app_asks.set(true);
                if is_shown && at > 0 {
                    desk.show(hint(), cx);
                }
                hear(&desk, [open(), says(words), over(words)], cx);
                assert_eq!(submitted(&desk).last().unwrap(), words);
            }
            hear(&desk, [says("hmm"), over("Hmm.")], cx);
            hear(&desk, [says("thanks"), over("Thanks.")], cx);
            assert_eq!(submitted(&desk).len(), 5);
        }
    }

    fn read_to(desk: &Desk, cx: &mut TestAppContext) -> Pixels {
        cx.run_until_parked();
        let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| -bar.read.offset().y;
        desk.window.update(cx, read).unwrap()
    }

    #[gpui::test]
    fn a_long_answer_can_be_read_to_the_end_by_voice(cx: &mut TestAppContext) {
        let answer = |lines| Scene::Answer {
            title: "The page".into(),
            text: "One more line.\n".repeat(lines),
            about: None,
            it: It::Answer,
        };
        let desk = at_the_end(answer(200), cx);
        hear(&desk, [open(), says("scroll"), over("Scroll down.")], cx);
        let first = read_to(&desk, cx);
        assert!(first > px(200.0), "{first}");
        assert!(shows(&desk, "Copy", cx));
        for words in [
            "More",
            "go on reading",
            "Scroll down please",
            "Next page",
            "Scroll down a bit",
            "Can you scroll down a little more?",
        ] {
            let before = read_to(&desk, cx);
            hear(&desk, [says("m"), over(words)], cx);
            assert!(read_to(&desk, cx) > before, "{words}");
        }
        for _ in 0..20 {
            hear(&desk, [says("more"), over("More.")], cx);
        }
        let end = read_to(&desk, cx);
        assert!(
            end > px(200.0 * 21.0 - 900.0) && end < px(200.0 * 21.0),
            "{end}"
        );
        hear(&desk, [says("scroll"), over("Scroll up.")], cx);
        assert!(read_to(&desk, cx) < end);
        assert_eq!(submitted(&desk), ["plan it"]);
        // The next one begins at its top.
        desk.show(answer(200), cx);
        assert_eq!(read_to(&desk, cx), px(0.0));

        let done = Scene::Done {
            progress: Progress::default(),
            text: "One more line.\n".repeat(200),
            undo: None,
        };
        let desk = at_the_end(done, cx);
        hear(&desk, [open(), says("more"), over("More.")], cx);
        assert!(read_to(&desk, cx) > px(200.0));

        // All of it is there, so the page behind it is meant.
        let desk = at_the_end(answer(2), cx);
        hear(&desk, [open(), says("scroll"), over("Scroll down.")], cx);
        assert_eq!(submitted(&desk), ["plan it", "Scroll down."]);
    }

    #[gpui::test]
    fn the_news_of_a_version_can_be_answered_by_voice(cx: &mut TestAppContext) {
        let ready = || News::Ready("2.0.0".into());
        for (news, words, now) in [
            (ready(), "Update and reopen.", Some(true)),
            (ready(), "Not now.", Some(false)),
            (News::Failed("No room".into()), "OK", Some(false)),
            (ready(), "Update", None),
            (News::Failed("No room".into()), "Update and reopen", None),
        ] {
            let desk = Desk::new(cx);
            let tell = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.set_news(Some(news.clone()), cx);
            };
            desk.window.update(cx, tell).unwrap();
            hear(&desk, [open(), says("up"), over(words)], cx);
            for answer in [true, false] {
                let expected = now == Some(answer);
                assert_eq!(desk.has_said(BarEvent::Update(answer)), expected, "{words}");
            }
            assert_eq!(submitted(&desk).is_empty(), now.is_some(), "{words}");
        }
    }

    fn plays() -> Moment {
        Moment::Open(Open {
            plays: true,
            ..Open::default()
        })
    }

    fn taken() -> Moment {
        Moment::Open(Open {
            taken: true,
            ..Open::default()
        })
    }

    /// A film may have said it as well.
    #[gpui::test]
    fn beside_a_film_a_few_words_count_for_the_task(cx: &mut TestAppContext) {
        let sound = "turn down the volume";
        for (aside, added, waits) in [
            (Aside::Stop, vec!["stop"], false),
            (Aside::Wait, vec![], true),
            (Aside::Pause, vec![], true),
            (Aside::Sound(sound), vec![sound], false),
            (Aside::Yes("yes 47".into()), vec![], false),
        ] {
            let what = format!("{aside:?}");
            let desk = at_work(cx);
            hear(&desk, [plays(), Moment::Aside(aside), plays()], cx);
            assert_eq!(*desk.engine.added.borrow(), added, "{what}");
            assert_eq!(desk.engine.waits.get(), waits, "{what}");
            assert!(desk.engine.pressed.borrow().is_empty(), "{what}");
            assert_eq!(submitted(&desk), ["plan it"], "{what}");
        }
    }

    /// Nobody wants a film to go on with a task that they have halted.
    #[gpui::test]
    fn beside_a_film_a_task_that_waits_only_takes_a_stop(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        desk.show(Scene::Paused(Progress::default()), cx);
        for aside in [
            Aside::Wait,
            Aside::Pause,
            Aside::Sound("next song"),
            Aside::Yes("yes 47".into()),
        ] {
            hear(&desk, [plays(), Moment::Aside(aside)], cx);
        }
        assert!(desk.engine.added.borrow().is_empty());
        assert!(desk.engine.pressed.borrow().is_empty());
        hear(&desk, [Moment::Aside(Aside::Stop)], cx);
        assert_eq!(*desk.engine.added.borrow(), ["stop"]);
        assert_eq!(submitted(&desk), ["plan it"]);
    }

    #[gpui::test]
    fn beside_a_film_and_without_a_task_the_words_are_for_the_sound(cx: &mut TestAppContext) {
        for (aside, expected) in [
            (Aside::Pause, vec!["pause the music"]),
            (Aside::Sound("next song"), vec!["next song"]),
            (Aside::Stop, vec![]),
            (Aside::Wait, vec![]),
            (Aside::Yes("yes 47".into()), vec![]),
        ] {
            let what = format!("{aside:?}");
            let desk = Desk::new(cx);
            hear(&desk, [plays(), Moment::Aside(aside)], cx);
            assert_eq!(submitted(&desk), expected, "{what}");
            assert!(desk.engine.added.borrow().is_empty());
            assert!(!desk.has_said(BarEvent::Dismissed));
        }
        // A coding agent thinks between two calls.
        let desk = Desk::new(cx);
        desk.engine.has_agent.set(true);
        hear(&desk, [plays(), Moment::Aside(Aside::Wait)], cx);
        assert!(submitted(&desk).is_empty());
        hear(&desk, [Moment::Aside(Aside::Stop)], cx);
        assert_eq!(submitted(&desk), ["stop"]);
        // Something works that the bar does not show. A new command would end it.
        let desk = Desk::new(cx);
        desk.engine.works.set(true);
        let next = Moment::Aside(Aside::Sound("next song"));
        hear(&desk, [plays(), Moment::Aside(Aside::Pause), next], cx);
        assert!(submitted(&desk).is_empty());
        hear(&desk, [Moment::Aside(Aside::Stop)], cx);
        assert_eq!(*desk.engine.added.borrow(), ["stop"]);
    }

    #[gpui::test]
    fn the_bar_says_which_words_count(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let trouble = |desk: &Desk, cx: &mut TestAppContext| {
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.trouble();
            desk.window.update(cx, read).unwrap()
        };
        hear(&desk, [plays()], cx);
        assert_eq!(trouble(&desk, cx), Some(PLAYS));
        hear(&desk, [taken()], cx);
        assert_eq!(trouble(&desk, cx), Some(TAKEN));
        let desk = at_work(cx);
        hear(&desk, [plays()], cx);
        let named = |text: &str| -> &'static str {
            let keys = shortcut::name(openctrl_core::settings::Settings::default().shortcut);
            let named = text.replace("the keys", keys);
            assert!(named.contains(&format!("old {keys} while")), "{named}");
            named.leak()
        };
        assert!(shows(&desk, named(PLAYS_AT_WORK), cx));
        hear(&desk, [taken()], cx);
        assert!(shows(&desk, named(TAKEN_BUT_STOP), cx));
        desk.show(Scene::Paused(Progress::default()), cx);
        assert_eq!(trouble(&desk, cx), Some(TAKEN_BUT_STOP));
        hear(&desk, [plays()], cx);
        assert_eq!(trouble(&desk, cx), Some(PLAYS_BUT_STOP));
        // Beside sound nobody can simply say it again, and "stop" would get lost as well.
        let lost = |plays, taken| {
            Moment::Open(Open {
                lost: true,
                plays,
                taken,
                ..Open::default()
            })
        };
        hear(&desk, [lost(true, false)], cx);
        assert_eq!(trouble(&desk, cx), Some(HEARS_NOTHING));
        hear(&desk, [lost(false, true)], cx);
        assert_eq!(trouble(&desk, cx), Some(HEARS_NOTHING));
        hear(&desk, [lost(false, false)], cx);
        assert_eq!(trouble(&desk, cx), Some(LOST));
        hear(&desk, [open()], cx);
        assert_eq!(trouble(&desk, cx), None);
        for text in [TAKEN, PLAYS, PLAYS_AT_WORK, PLAYS_BUT_STOP, TAKEN_BUT_STOP] {
            assert!(
                text.contains("old the keys while you speak"),
                "the way out: {text}"
            );
        }
        // Loud sound covers the words, and then nothing seems to happen.
        for text in [PLAYS, PLAYS_AT_WORK, PLAYS_BUT_STOP] {
            assert!(text.contains("in a quiet moment"), "{text}");
        }
    }

    /// Without a key, the words come long after the moment when the person began to speak.
    #[gpui::test]
    fn what_someone_began_to_say_before_a_question_is_no_answer_to_it(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        let loud = || {
            Moment::Open(Open {
                level: 0.6,
                ..Open::default()
            })
        };
        let mut wants_name = question();
        if let Scene::Question { write, choices, .. } = &mut wants_name {
            (*write, *choices) = (true, vec![]);
        }
        hear(&desk, [open(), loud()], cx);
        desk.show(wants_name, cx);
        let sentence = "and then open the calendar";
        hear(&desk, [loud(), says("and then"), over(sentence)], cx);
        assert!(desk.engine.answered.borrow().is_empty());
        assert!(shows(&desk, "Please say that again", cx));
        hear(&desk, [open(), loud(), says("Plan"), over("Plan")], cx);
        assert_eq!(*desk.engine.answered.borrow(), ["Plan"]);
    }

    #[gpui::test]
    fn during_a_task_everyone_learns_why_it_does_not_listen_any_more(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        hear(&desk, [open(), closed("No microphone is connected.")], cx);
        assert!(shows(&desk, "why it does not listen", cx));
        click(&desk, "microphone", cx);
        assert!(desk.has_said(BarEvent::Listen(true)));
        hear(&desk, [open()], cx);
        assert!(!shows(&desk, "why it does not listen", cx));
        let desk = at_work(cx);
        hear(&desk, [open(), closed("")], cx);
        assert!(!shows(&desk, "why it does not listen", cx));
        // In the middle of a sentence the task waits, and they have to know how to go on.
        let desk = at_work(cx);
        hear(&desk, [open(), says("no, the")], cx);
        desk.show(Scene::Paused(Progress::default()), cx);
        let kept = Moment::Kept {
            words: "no, the".into(),
            why: "The microphone was disconnected while you spoke.".into(),
        };
        hear(&desk, [kept, closed("No microphone is connected.")], cx);
        assert!(shows(&desk, "why it does not listen", cx));
        assert!(shows(&desk, "microphone", cx) && shows(&desk, "Resume", cx));
    }

    #[gpui::test]
    fn hands_free_a_task_stops_for_words_but_not_for_a_noise(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        let loud = Moment::Open(Open {
            level: 0.8,
            ..Open::default()
        });
        hear(&desk, [open(), loud], cx);
        assert!(!desk.engine.waits.get());
        assert!(shows(&desk, "Stop", cx));
        hear(&desk, [says("no, the")], cx);
        assert!(desk.engine.waits.get());
        hear(&desk, [over("no, the attic"), open()], cx);
        assert_eq!(*desk.engine.added.borrow(), ["no, the attic"]);
        assert_eq!(submitted(&desk), ["plan it"]);
    }

    /// The first command has begun, but nothing of it can be seen yet.
    #[gpui::test]
    fn words_right_after_a_command_belong_to_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        hear(&desk, [open(), says("plan it"), over("plan it")], cx);
        desk.engine.works.set(true);
        hear(&desk, [open(), says("for"), over("for Friday")], cx);
        assert_eq!(submitted(&desk), ["plan it"]);
        assert_eq!(*desk.engine.added.borrow(), ["for Friday"]);
        assert_eq!(desk.text(cx), "plan it", "it still runs");
    }

    /// Or the task would wait for the rest of a sentence that never comes.
    #[gpui::test]
    fn a_task_goes_on_if_listening_ends_in_the_middle_of_a_sentence(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        hear(&desk, [open(), says("no, the"), closed("")], cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Resume]);
        assert!(desk.engine.added.borrow().is_empty());
        assert!(shows(&desk, "Stop", cx) && !shows(&desk, "Resume", cx));
    }

    #[gpui::test]
    fn everyone_can_see_whether_it_listens(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let is_open = |cx: &mut TestAppContext| {
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.is_open();
            desk.window.update(cx, read).unwrap()
        };
        let line = |cx: &mut TestAppContext| {
            let read = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.input.read(cx).placeholder().to_string()
            };
            desk.window.update(cx, read).unwrap()
        };
        assert!(!is_open(cx) && !shows(&desk, "it listens", cx));
        hear(&desk, [open()], cx);
        assert!(is_open(cx) && shows(&desk, "it listens", cx));
        assert_eq!(line(cx), LISTENS);
        hear(&desk, [taken()], cx);
        assert_eq!(line(cx), WHAT_TO_DO, "it says that it does not");
        hear(&desk, [open()], cx);
        assert_eq!(line(cx), LISTENS);
        let plays = Moment::Open(Open {
            plays: true,
            ..Open::default()
        });
        assert!(!shows(&desk, "about the words", cx));
        hear(&desk, [plays], cx);
        assert!(shows(&desk, "about the words", cx), "nobody would know why");
        hear(&desk, [open(), closed("")], cx);
        assert!(!is_open(cx) && !shows(&desk, "it listens", cx));
        assert!(!shows(&desk, "about the words", cx));
        assert_eq!(line(cx), WHAT_TO_DO);
        hear(&desk, [closed("No microphone is connected.")], cx);
        assert!(shows(&desk, "about the words", cx));
        assert_eq!(desk.text(cx), "");
    }

    fn click(desk: &Desk, name: &'static str, cx: &mut TestAppContext) {
        let mut view = gpui::VisualTestContext::from_window(desk.any(), cx);
        view.simulate_resize(gpui::size(px(500.0), px(400.0)));
        view.run_until_parked();
        let place = view.debug_bounds(name).expect(name).center();
        view.simulate_click(place, gpui::Modifiers::none());
        view.run_until_parked();
    }

    /// Nobody has to know a key, or hold one.
    #[gpui::test]
    fn a_click_on_the_microphone_listens_until_the_next_click(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let line = |cx: &mut TestAppContext| {
            let read = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.input.read(cx).placeholder().to_string()
            };
            desk.window.update(cx, read).unwrap()
        };
        let wishes = || {
            let events = desk.events.borrow();
            let wishes = events.iter().filter_map(|event| match event {
                BarEvent::Listen(on) => Some(*on),
                _ => None,
            });
            wishes.collect::<Vec<_>>()
        };
        click(&desk, "microphone", cx);
        assert_eq!(wishes(), [true]);
        assert_eq!(line(cx), ONE_MOMENT, "the microphone is not on yet");
        hear(&desk, [open()], cx);
        assert_eq!(line(cx), LISTENS);
        hear(&desk, [says("open the")], cx);
        assert!(shows(&desk, "microphone", cx), "also between the words");
        click(&desk, "microphone", cx);
        assert_eq!(wishes(), [true, false]);
        hear(&desk, [closed("")], cx);
        assert_eq!(line(cx), WHAT_TO_DO);
        // Whoever changes their mind at once.
        click(&desk, "microphone", cx);
        click(&desk, "microphone", cx);
        assert_eq!(wishes(), [true, false, true, false]);
        assert_eq!(line(cx), WHAT_TO_DO);
    }

    /// What is said replaces what stands there, and a held key has the microphone already.
    #[gpui::test]
    fn the_microphone_is_offered_only_where_it_can_be_used(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        assert!(shows(&desk, "microphone", cx));
        desk.write("cal", cx);
        assert!(!shows(&desk, "microphone", cx));
        let desk = Desk::new(cx);
        hear(&desk, [Moment::Starting], cx);
        assert!(!shows(&desk, "microphone", cx));
    }

    #[gpui::test]
    fn whoever_cannot_be_heard_gets_to_the_place_that_repairs_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        click(&desk, "microphone", cx);
        hear(&desk, [closed("Speech has to be loaded first.")], cx);
        click(&desk, "Speech settings", cx);
        assert!(desk.has_said(BarEvent::WantsSettings(Some(Part::Speech))));
        hear(&desk, [open()], cx);
        assert!(!shows(&desk, "Speech settings", cx));
    }

    #[gpui::test]
    fn listening_can_be_turned_off_while_a_task_runs(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        hear(&desk, [open()], cx);
        click(&desk, "microphone", cx);
        assert!(desk.has_said(BarEvent::Listen(false)));
        assert!(desk.engine.pressed.borrow().is_empty(), "the task goes on");
    }

    /// Also while a task shows something.
    #[gpui::test]
    fn a_task_shows_that_it_can_be_spoken_to(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        assert!(!shows(&desk, "it listens", cx));
        hear(&desk, [open()], cx);
        assert!(shows(&desk, "it listens", cx) && shows(&desk, "Stop", cx));
        desk.show(question(), cx);
        assert!(shows(&desk, "it listens", cx) && shows(&desk, "Send", cx));
    }

    #[gpui::test]
    fn whoever_types_does_not_want_to_be_heard(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        hear(&desk, [open(), says("open the"), over("")], cx);
        assert!(!desk.has_said(BarEvent::Typed));
        desk.write("c", cx);
        assert!(desk.has_said(BarEvent::Typed));
    }

    /// Half a sentence can mean the opposite.
    #[gpui::test]
    fn a_task_waits_if_nobody_knows_what_the_person_said(cx: &mut TestAppContext) {
        let kept = Moment::Kept {
            words: "delete all of".into(),
            why: "The rest got lost.".into(),
        };
        let problem = Moment::Problem {
            title: "I can’t hear you".into(),
            text: "No microphone is connected.".into(),
            fix: None,
        };
        for (moments, says) in [
            (vec![Moment::Starting, kept], SAY_AGAIN),
            (vec![Moment::Starting, problem.clone()], "I can’t hear you"),
            (vec![problem], "I can’t hear you"),
        ] {
            let desk = at_work(cx);
            hear(&desk, moments, cx);
            desk.show(Scene::Paused(Progress::default()), cx);
            assert!(desk.engine.waits.get());
            assert!(desk.engine.added.borrow().is_empty());
            assert!(desk.engine.pressed.borrow().is_empty());
            assert!(shows(&desk, "Resume", cx));
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.your_turn.clone();
            let title = desk.window.update(cx, read).unwrap();
            assert_eq!(title.as_deref(), Some(says));
            // It is about this one time.
            desk.show(Scene::Working(Progress::default()), cx);
            assert_eq!(desk.window.update(cx, read).unwrap(), None);
        }
    }

    /// The words were meant for something else.
    #[gpui::test]
    fn a_question_that_comes_while_the_person_speaks_is_not_answered_by_it(
        cx: &mut TestAppContext,
    ) {
        let desk = at_work(cx);
        hear(&desk, [Moment::Starting], cx);
        let asked = Scene::Question {
            progress: Progress::default(),
            title: "What should it be called?".into(),
            about: String::new(),
            choices: vec![],
            write: true,
            by_voice: ByVoice::Plainly,
        };
        desk.show(asked, cx);
        let now = Listening {
            words: "yes".into(),
            ..Listening::default()
        };
        hear(&desk, [Moment::Listening(now), over("yes, the first")], cx);
        assert_eq!(desk.text(cx), "");
        assert!(desk.engine.answered.borrow().is_empty());
        assert!(desk.engine.added.borrow().is_empty());
        // The next time they know what they are asked.
        hear(&desk, [Moment::Starting, over("Shopping")], cx);
        assert_eq!(*desk.engine.answered.borrow(), ["Shopping"]);
    }

    /// The question about the second sentence comes while they say the third one.
    #[gpui::test]
    fn who_goes_on_dictating_loses_no_sentence(cx: &mut TestAppContext) {
        let asked = || Scene::Question {
            progress: Progress::default(),
            title: "Write this, or do it?".into(),
            about: "I need the new one.".into(),
            choices: ["Write it", "Do it"]
                .map(|label| Choice {
                    label: label.into(),
                    weight: Weight::Quiet,
                })
                .into(),
            write: false,
            by_voice: ByVoice::WhileDictating,
        };
        for (words, is_kept) in [
            ("Please send it to Kim.", true),
            ("Thank you.", true),
            ("Write it", true),
            // They answer nothing that the person has seen.
            ("Yes.", false),
            ("Good night.", false),
        ] {
            let desk = Desk::new(cx);
            hear(&desk, [open(), over("I need the new one.")], cx);
            hear(&desk, [Moment::Starting], cx);
            desk.show(asked(), cx);
            hear(&desk, [says(words), over(words)], cx);
            assert_eq!(
                submitted(&desk).len(),
                if is_kept { 2 } else { 1 },
                "{words}"
            );
            assert!(desk.engine.pressed.borrow().is_empty(), "{words}");
            assert!(!desk.has_said(BarEvent::Dismissed), "{words}");
            // From now on they have seen it.
            desk.show(asked(), cx);
            hear(&desk, [over("Thank you very much.")], cx);
            assert_eq!(submitted(&desk).last().unwrap(), "Thank you very much.");
            hear(&desk, [], cx);
            desk.show(asked(), cx);
            hear(&desk, [over("Write it.")], cx);
            assert_eq!(
                *desk.engine.pressed.borrow(),
                [Action::Choose(0)],
                "{words}"
            );
        }
    }

    #[gpui::test]
    fn words_for_a_task_that_has_just_ended_are_the_next_command(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        hear(&desk, [Moment::Starting], cx);
        desk.engine.works.set(false);
        let done = Scene::Done {
            progress: Progress::default(),
            text: "Planned".into(),
            undo: None,
        };
        desk.show(done, cx);
        hear(&desk, [over("now the attic")], cx);
        assert_eq!(
            *desk.engine.submitted.borrow(),
            ["plan it", "now the attic"]
        );
    }

    /// "What should I do instead?" would be no help while the keys go on.
    #[gpui::test]
    fn a_no_reaches_also_what_takes_in_no_words(cx: &mut TestAppContext) {
        for words in ["No.", "Wait."] {
            let desk = at_work(cx);
            desk.engine.is_deaf.set(true);
            hear(&desk, [Moment::Starting], cx);
            let said = openctrl_core::Wish::spoken(words, None);
            hear(&desk, [Moment::Over(said)], cx);
            assert_eq!(submitted(&desk), ["plan it", words]);
        }
        for aside in [Aside::Wait, Aside::Pause] {
            let desk = at_work(cx);
            desk.engine.is_deaf.set(true);
            hear(&desk, [plays(), Moment::Aside(aside)], cx);
            assert_eq!(submitted(&desk), ["plan it", "wait"]);
        }
    }

    /// Nobody can have read it by then.
    #[gpui::test]
    fn a_word_that_was_said_before_the_answer_came_leaves_it_there(cx: &mut TestAppContext) {
        let answers = |words: &str, asks: bool, cx: &mut TestAppContext| {
            let desk = at_work(cx);
            hear(&desk, [Moment::Starting], cx);
            desk.engine.works.set(false);
            desk.engine.asked_back.set(asks);
            let answer = Scene::Answer {
                title: "The printer".into(),
                text: "Hold both buttons.\nThen wait.".into(),
                about: None,
                it: It::Answer,
            };
            desk.show(answer, cx);
            let said = openctrl_core::Wish::spoken(words, None);
            hear(&desk, [Moment::Over(said)], cx);
            let submitted = submitted(&desk);
            // A command stays in the line until it begins.
            assert_eq!(desk.text(cx).is_empty(), submitted.len() == 1, "{words}");
            (submitted, shows(&desk, "Copy", cx))
        };
        for words in ["Hmm.", "Okay.", "Wait.", "No."] {
            let nothing_new = vec!["plan it".to_string()];
            assert_eq!(answers(words, false, cx), (nothing_new, true), "{words}");
        }
        // To a question, that is the answer.
        for words in ["Okay.", "No."] {
            assert_eq!(answers(words, true, cx).0, ["plan it", words]);
        }
        assert_eq!(
            answers("now the attic", false, cx).0,
            ["plan it", "now the attic"]
        );
        // They saw it being done, so that is what they do not want.
        let desk = at_work(cx);
        hear(&desk, [Moment::Starting], cx);
        desk.engine.works.set(false);
        desk.show(done(), cx);
        let said = openctrl_core::Wish::spoken("No.", None);
        hear(&desk, [Moment::Over(said)], cx);
        assert_eq!(submitted(&desk), ["plan it", "No."]);
    }

    #[gpui::test]
    fn why_nobody_listens_is_shown_with_a_way_to_change_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let problem = Moment::Problem {
            title: "I can’t hear you".into(),
            text: "No microphone is connected.".into(),
            fix: Some(("Open the settings".into(), Part::Speech)),
        };
        desk.window
            .update(cx, |bar, window, cx| bar.hear(problem, window, cx))
            .unwrap();
        cx.run_until_parked();
        desk.keys("enter", cx);
        assert!(desk.has_said(BarEvent::WantsSettings(Some(Part::Speech))));
    }

    #[gpui::test]
    fn return_takes_the_marked_suggestion(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("cal", cx);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open Calculator"]);
    }

    #[gpui::test]
    fn news_stand_below_the_empty_line_and_only_a_click_answers_them(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let bounds = |cx: &mut TestAppContext, name: &'static str| {
            let mut view = gpui::VisualTestContext::from_window(desk.any(), cx);
            view.simulate_resize(gpui::size(px(500.0), px(400.0))); // the real one grows by itself
            view.run_until_parked();
            view.debug_bounds(name)
        };
        assert!(bounds(cx, "Update and reopen").is_none());
        let tell = |news, cx: &mut TestAppContext| {
            let tell = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.set_news(Some(news), cx);
            };
            desk.window.update(cx, tell).unwrap();
        };
        tell(News::Ready("0.1.1".into()), cx);
        assert!(bounds(cx, "Update and reopen").is_some());
        // Return belongs to the line.
        desk.keys("enter", cx);
        assert!(!desk.has_said(BarEvent::Update(true)));
        desk.write("cal", cx);
        assert!(bounds(cx, "Update and reopen").is_none());
        desk.keys("backspace backspace backspace", cx);

        let click = |name, cx: &mut TestAppContext| {
            let button = bounds(cx, name).expect(name);
            let mut view = gpui::VisualTestContext::from_window(desk.any(), cx);
            view.simulate_click(button.center(), gpui::Modifiers::none());
        };
        click("Not now", cx);
        assert!(desk.has_said(BarEvent::Update(false)));
        click("Update and reopen", cx);
        assert!(desk.has_said(BarEvent::Update(true)));
        tell(News::Loading("0.1.1".into(), 40), cx);
        assert!(bounds(cx, "Update and reopen").is_none());
        tell(News::Failed("It did not start.".into()), cx);
        assert!(bounds(cx, "OK").is_some());
    }

    /// An empty line in between would look as if the words were lost.
    #[gpui::test]
    fn the_words_stay_until_something_happens(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("Tell Sam I am late", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.text(cx), "Tell Sam I am late");
        desk.write("!", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.text(cx), "Tell Sam I am late");
        assert_eq!(desk.engine.submitted.borrow().len(), 1, "once is enough");
        desk.show(Scene::Working(Progress::default()), cx);
        assert_eq!(desk.text(cx), "");
    }

    #[gpui::test]
    fn arrows_choose_a_suggestion_or_the_words_themselves(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("cal", cx);
        desk.keys("down down enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open Calendar"]);

        let desk = Desk::new(cx);
        desk.write("cal", cx);
        desk.keys("up enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["cal"]);
    }

    #[gpui::test]
    fn words_without_a_suggestion_are_submitted_as_they_are(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("Tell Sam I am late", cx);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["Tell Sam I am late"]);
    }

    #[gpui::test]
    fn an_answer_that_comes_too_soon_does_not_count(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("tell sam", cx);
        desk.keys("enter", cx);
        desk.show(question(), cx);
        desk.keys("enter", cx);
        desk.keys("escape", cx);
        assert!(desk.engine.pressed.borrow().is_empty());
        cx.executor().advance_clock(TOO_SOON);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
    }

    #[gpui::test]
    fn escape_says_no_to_a_question_and_does_not_hide_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("tell sam", cx);
        desk.keys("enter", cx);
        desk.show(question(), cx);
        cx.executor().advance_clock(TOO_SOON);
        desk.keys("escape", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(2)]);
        assert!(!desk.has_said(BarEvent::Dismissed));
    }

    #[gpui::test]
    fn return_never_answers_a_question_without_a_main_button(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("empty it", cx);
        desk.keys("enter", cx);
        let mut scene = question();
        if let Scene::Question { choices, .. } = &mut scene {
            choices[0].weight = Weight::Danger;
        }
        desk.show(scene, cx);
        cx.executor().advance_clock(TOO_SOON);
        desk.keys("enter", cx);
        assert!(desk.engine.pressed.borrow().is_empty());
    }

    #[gpui::test]
    fn a_question_can_be_answered_in_ones_own_words(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("rename it", cx);
        desk.keys("enter", cx);
        let scene = Scene::Question {
            progress: Progress::default(),
            title: "What should it be called?".into(),
            about: String::new(),
            choices: vec![Choice {
                label: "Skip".into(),
                weight: Weight::No,
            }],
            write: true,
            by_voice: ByVoice::Plainly,
        };
        desk.show(scene.clone(), cx);
        desk.keys("enter", cx);
        assert!(
            desk.engine.answered.borrow().is_empty(),
            "nothing is no answer"
        );
        // Names of apps are no help here.
        desk.write("cal", cx);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.answered.borrow(), ["cal"]);
        assert_eq!(desk.engine.submitted.borrow().len(), 1);
        assert_eq!(desk.text(cx), "");

        desk.show(scene, cx);
        cx.executor().advance_clock(TOO_SOON);
        desk.keys("escape", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
    }

    #[gpui::test]
    fn the_button_of_a_problem_leads_to_its_place(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("tell sam", cx);
        desk.keys("enter", cx);
        let problem = |way| Scene::Problem {
            title: "That did not work".into(),
            text: String::new(),
            fix: Some(Fix {
                label: "Fix it".into(),
                way,
            }),
        };
        desk.show(problem(Way::Settings(Part::Ai)), cx);
        desk.keys("enter", cx);
        assert!(desk.has_said(BarEvent::WantsSettings(Some(Part::Ai))));
        assert!(desk.engine.pressed.borrow().is_empty());
        desk.show(problem(Way::GoOn), cx);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Fix]);
    }

    #[gpui::test]
    fn a_long_text_does_not_grow_out_of_the_screen(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("tell sam", cx);
        desk.keys("enter", cx);
        let mut scene = question();
        if let Scene::Question { about, .. } = &mut scene {
            *about = "A long line for Sam.\n".repeat(200);
        }
        let answer = Scene::Answer {
            title: "The page".into(),
            text: "One more line.\n".repeat(200),
            about: None,
            it: It::Answer,
        };
        // An answer is all that the person wanted, so it may take more room than a question.
        for (scene, least, most) in [(scene, 200.0, 420.0), (answer, 500.0, 720.0)] {
            desk.show(scene, cx);
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.size().height;
            let height = desk.window.update(cx, read).unwrap();
            assert!(height > px(least) && height < px(most), "{height}");
        }
    }

    #[gpui::test]
    fn after_a_problem_the_words_are_there_again(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("open calcultor", cx);
        desk.keys("enter", cx);
        desk.show(
            Scene::Problem {
                title: "I can’t do that yet".into(),
                text: String::new(),
                fix: None,
            },
            cx,
        );
        desk.keys("enter", cx);
        assert_eq!(desk.text(cx), "open calcultor");
        assert!(desk.has_said(BarEvent::WantsKeyboard));
    }

    #[gpui::test]
    fn the_usual_keys_open_the_settings(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("half a thought", cx);
        desk.keys(
            if cfg!(target_os = "macos") {
                "cmd-,"
            } else {
                "ctrl-,"
            },
            cx,
        );
        assert!(desk.has_said(BarEvent::WantsSettings(None)));
        assert!(desk.engine.submitted.borrow().is_empty());
    }

    #[gpui::test]
    fn nothing_typed_stays_after_it_was_hidden(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("delete the draft", cx);
        desk.keys("escape", cx);
        assert!(desk.has_said(BarEvent::Dismissed));
        let hide = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
            bar.hidden(cx);
            bar.type_now(window, cx);
        };
        desk.window.update(cx, hide).unwrap();
        desk.write("open mail", cx);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open mail"]);
    }

    #[gpui::test]
    fn a_new_command_ends_the_one_before(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("one", cx);
        desk.keys("enter", cx);
        let first = desk.engine.show.borrow().clone().unwrap();
        desk.window
            .update(cx, |bar, window, cx| bar.type_now(window, cx))
            .unwrap();
        desk.write("two", cx);
        desk.keys("enter", cx);
        cx.run_until_parked();
        assert!(!first.scene(question()), "the first command goes on");
    }

    #[gpui::test]
    fn grows_with_what_it_shows_and_stop_never_moves(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let size = |cx: &mut TestAppContext| {
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.size();
            desk.window.update(cx, read).unwrap()
        };
        assert_eq!(size(cx), SMALLEST);
        desk.write("cal", cx);
        cx.run_until_parked();
        assert_eq!(size(cx).height, SMALLEST.height + px(1.0 + 12.0 + 60.0));
        assert!(desk.has_said(BarEvent::Resized));

        desk.write("l the office", cx);
        desk.keys("enter", cx);
        let step = |text: &str, state| Step {
            text: text.into(),
            state,
        };
        let progress = Progress {
            title: "Call the office".into(),
            steps: vec![step("Pressing Call", State::Now), step("Wait", State::Next)],
            said: None,
        };
        desk.show(Scene::Working(progress), cx);
        assert_eq!(size(cx), SMALLEST);
        let mut view = gpui::VisualTestContext::from_window(desk.any(), cx);
        let closed = view.debug_bounds("Stop").unwrap();
        // At the right end of the bar, 8 px from its edge.
        assert_eq!(closed.right(), SMALLEST.width - px(8.0));
        desk.window
            .update(&mut view, |bar, _, cx| bar.press(Pressed::Steps, cx))
            .unwrap();
        view.run_until_parked();
        assert_eq!(view.debug_bounds("Stop").unwrap(), closed);
        let open = desk
            .window
            .update(&mut view, |bar, _, _| bar.size())
            .unwrap();
        assert!(open.height > SMALLEST.height);
    }

    /// The person asked something in between, and the task goes on.
    #[gpui::test]
    fn an_answer_stands_below_the_step_under_way(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.write("sort the letters", cx);
        desk.keys("enter", cx);
        let working = |said: Option<&str>| {
            Scene::Working(Progress {
                title: "Sort the letters".into(),
                steps: vec![Step {
                    text: "Pressing Move".into(),
                    state: State::Now,
                }],
                said: said.map(String::from),
            })
        };
        let mut view = gpui::VisualTestContext::from_window(desk.any(), cx);
        let mut bounds = |scene: Scene| {
            desk.show(scene, &mut view);
            let stop = view.debug_bounds("Stop").unwrap();
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.size().height;
            (stop, desk.window.update(&mut view, read).unwrap())
        };
        let (stop, small) = bounds(working(None));
        let (same, one) = bounds(working(Some("384,400 kilometres.")));
        let (_, many) = bounds(working(Some(&"One more line.\n".repeat(200))));
        assert_eq!(stop, same);
        assert!(one > small + px(20.0), "{one}");
        assert!(many > one && many < px(420.0), "{many}");
    }
}
