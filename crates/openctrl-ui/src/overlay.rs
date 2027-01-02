//! Shows and hides the one window, and decides who has the keyboard.

mod studio;
mod visits;

use crate::bar::{Bar, BarEvent};
use crate::engine::Engine;
use crate::events::Events;
use crate::home::Preferences;
use crate::note::{self, Notes, Words};
use crate::numbers::{self, Numbers, TheBar};
use crate::own;
use crate::panel::{self, Panel};
use crate::place::{self, Display, Edge, Moved, Over, SMALLEST, SentOver};
use crate::shortcut::ShortcutError;
use crate::sketch::{self, Sketches};
use crate::studio::Studio;
use crate::updates::{News, Updater};
use crate::voice::Moment;
use gpui::{
    App, AppContext, Bounds, Context, Entity, EventEmitter, Pixels, Point, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
};
use openctrl_core::sketch::OnScreen;
use openctrl_core::{Part, Scene};
use std::rc::Rc;
use std::time::Duration;

/// How long a person can read what was done, and undo it.
const DONE_STAYS: Duration = Duration::from_secs(6);
/// So many characters are read by then, and so many more in every second after that.
const READ_AT_ONCE: usize = 40;
const READ_IN_A_SECOND: usize = 15;
/// Nobody waits longer than that, also for a whole page.
const LONGEST_STAY: Duration = Duration::from_secs(60);
/// Nobody had to say anything before, so the time without a word begins here.
const STILL_READS: Duration = Duration::from_secs(60);
/// The same after somebody has said its name. They can say it again, and it may have been a television.
const STILL_CALLED: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Reports what happens as JSON lines on standard output, for tests. Never what was typed.
    pub events: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Hidden,
    /// Shown, with the keyboard.
    Typing,
    /// Shown, while the person's own app has the keyboard.
    Watching,
}

enum Slot {
    Empty,
    /// The system is creating the window. Whatever is pressed meanwhile counts once it is there.
    Opening,
    Open {
        window: WindowHandle<Bar>,
        now: State,
    },
}

enum Step {
    Open,
    Show(WindowHandle<Bar>, State),
    TakeKeyboard(WindowHandle<Bar>),
    GiveKeyboardBack(WindowHandle<Bar>),
    Hide(WindowHandle<Bar>),
}

/// The window is built once, hidden, and stays in memory. A new one each time would open slower and save next to nothing, see
/// `docs/benchmarks/step-1-memory.md`.
pub struct Overlay {
    events: Events,
    engine: Rc<dyn Engine>,
    preferences: Entity<Preferences>,
    shortcut: Result<(), ShortcutError>,
    /// What it should be. `slot` follows it.
    wanted: State,
    slot: Slot,
    /// The top left corner that the bar keeps, whatever it shows.
    corner: Point<Pixels>,
    /// Where the window was put last. If it is somewhere else now, the person dragged it.
    placed: Point<Pixels>,
    moved: Moved,
    /// The same before the person sent it elsewhere.
    was_at: Option<(Point<Pixels>, Moved, Option<SentOver>)>,
    /// An answer about something on the screen stands next to that, and not in the bar.
    notes: Entity<Notes>,
    numbers: Entity<Numbers>,
    sketches: Entity<Sketches>,
    studio: Option<Entity<Studio>>,
    /// Counts down until a finished task goes away.
    leaving: Option<Task<()>>,
    /// Stands in the bar when it opens next.
    first_words: Option<String>,
    asked_for_settings: bool,
    /// For a bar that is not there yet.
    news: Option<News>,
    /// The microphone was on for the bar, and nobody has turned it off.
    listened: bool,
    /// It listens only because of its name.
    was_called: bool,
    /// It listens only for a yes or a no of the person, with the words that the bar followed when openctrl asked.
    listens_for_answer: Option<String>,
    /// Another openctrl is about to run in place of this one.
    has_let_go: bool,
    /// With whether it listens again.
    comes_back: Option<(Back, bool)>,
}

/// Why the bar comes back by itself.
pub enum Back {
    /// To this version.
    Updated(String),
    /// The news say why.
    NotUpdated,
    AfterAFault,
    /// The same in the middle of a task.
    BrokeOff,
    /// The person knows why.
    OpenedAgain,
}

impl Back {
    /// Nothing if nobody has to see the bar now.
    pub fn after(updater: &dyn Updater) -> Option<Back> {
        if updater.broke_off() {
            return Some(Back::BrokeOff);
        }
        if !updater.comes_back() {
            return None;
        }
        Some(if updater.had_a_fault() {
            Back::AfterAFault
        } else if updater.was_opened_again() {
            Back::OpenedAgain
        } else if updater.failed().is_some() {
            Back::NotUpdated
        } else {
            Back::Updated(updater.version())
        })
    }

    fn says(self) -> Option<String> {
        match self {
            Back::Updated(version) => Some(format!("openctrl was updated to {version}")),
            Back::AfterAFault => Some(HAD_A_FAULT.into()),
            Back::BrokeOff => Some(format!("{HAD_A_FAULT} {NOT_FINISHED}")),
            Back::NotUpdated | Back::OpenedAgain => None,
        }
    }
}

const HAD_A_FAULT: &str = "openctrl had a fault and started again.";
const NOT_FINISHED: &str =
    "What it was doing is not finished. Look at what is done already before you say it again.";

/// The person wants to change something, perhaps something certain. Whoever shows it calls `settings_are_in_front` then.
pub struct WantsSettings(pub Option<Part>);

impl EventEmitter<WantsSettings> for Overlay {}

/// Whether to listen hands-free from now on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listens {
    /// The bar has opened. Whoever cannot listen yet says nothing about it, because the person may only want to type.
    WithTheBar,
    /// The person clicked on the microphone.
    Asked,
    /// Somebody said its name. If nobody goes on, that was a mistake, so it ends soon.
    Called,
    Not,
}

impl EventEmitter<Listens> for Overlay {}

/// The person's answer to the news: whether to install the new version now.
pub struct Update(pub bool);

impl EventEmitter<Update> for Overlay {}

impl Overlay {
    pub fn new(
        options: &Options,
        engine: Rc<dyn Engine>,
        preferences: Entity<Preferences>,
        shortcut: Result<(), ShortcutError>,
        cx: &mut Context<Self>,
    ) -> Self {
        let wanted = match shortcut {
            Ok(()) => State::Hidden,
            Err(_) => State::Watching, // or nobody would ever learn why nothing opens
        };
        let for_notes = preferences.clone();
        let overlay = Overlay {
            notes: cx.new(|_| Notes::new(for_notes.clone())),
            numbers: cx.new(|_| Numbers::new(for_notes.clone())),
            sketches: cx.new(|_| Sketches::new(for_notes)),
            studio: None,
            events: Events::new(options.events),
            engine,
            preferences,
            shortcut,
            wanted,
            slot: Slot::Empty,
            corner: Point::default(),
            placed: Point::default(),
            moved: None,
            was_at: None,
            leaving: None,
            first_words: None,
            asked_for_settings: false,
            news: None,
            listened: false,
            was_called: false,
            listens_for_answer: None,
            has_let_go: false,
            comes_back: None,
        };
        overlay.follow(cx);
        cx.subscribe_self(|this, wish: &Listens, _| {
            this.listened &= *wish != Listens::Not;
            this.listens_for_answer.take_if(|_| *wish == Listens::Not);
            this.was_called = *wish == Listens::Called;
        })
        .detach();
        cx.subscribe(&overlay.numbers, |this, _, _: &numbers::Left, cx| {
            this.numbers_left(cx);
        })
        .detach();
        cx.subscribe(&overlay.sketches, |this, _, _: &sketch::Left, cx| {
            this.sketch_left(cx);
        })
        .detach();
        cx.subscribe(&overlay.notes, |this, _, _: &note::Left, cx| {
            this.note_left(cx);
        })
        .detach();
        overlay
    }

    /// The shortcut.
    pub fn press(&mut self, cx: &mut Context<Self>) {
        match self.wanted {
            State::Typing if self.asks(cx) => self.want(State::Watching, cx),
            State::Typing => self.want(State::Hidden, cx),
            // The bar stays for the task, so the same keys end the listening.
            _ if self.is_busy(cx) && self.is_open(cx) => cx.emit(Listens::Not),
            State::Hidden | State::Watching => self.open(cx),
        }
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.come(cx);
        self.listens_for_answer = None; // from now on it is for them
        if self.preferences.read(cx).settings().speech.hands_free {
            cx.emit(Listens::WithTheBar);
        }
    }

    fn come(&mut self, cx: &mut Context<Self>) {
        // A running task keeps its place, with its Stop button.
        if !self.is_busy(cx) {
            self.want(State::Typing, cx);
        }
    }

    /// If the bar asked for them, it leaves only now. Otherwise the app from before would come back in front of them. Whoever
    /// speaks without a key is still heard, or they would need a hand from now on.
    pub fn settings_are_in_front(&mut self, cx: &mut Context<Self>) {
        if self.scene(cx, |scene| matches!(scene, Scene::Numbers(_))) {
            self.numbers.update(cx, |numbers, cx| numbers.leave(cx));
            self.numbers_left(cx);
        }
        self.sketches.update(cx, |it, cx| it.marks_leave(cx)); // they would lie over the settings
        if !std::mem::take(&mut self.asked_for_settings) || self.is_busy(cx) || self.asks(cx) {
            return;
        }
        let Slot::Open { window, .. } = self.slot else {
            return;
        };
        if !window.read(cx).is_ok_and(Bar::is_open_soon) {
            return self.want(State::Hidden, cx);
        }
        let _ = window.update(cx, |bar, _, cx| bar.answered_elsewhere(cx));
        self.want(State::Watching, cx);
        let keep = self.preferences.read(cx).settings().keep_visible;
        self.leaving = (!keep).then(|| self.leave_after(DONE_STAYS, cx));
        // They open in the middle.
        let below = |this: &mut Overlay, displays: &[Display], _: &mut Context<Overlay>| {
            this.corner = place::sent(displays, this.corner, &[Edge::Bottom]).0;
        };
        self.place_after(below, cx);
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if !self.is_busy(cx) && !self.asks(cx) {
            self.want(State::Hidden, cx);
        }
    }

    /// Whether the person speaks to the bar without a key, also if a minute of silence has ended that by itself.
    pub fn listened(&self) -> bool {
        self.listened
    }

    /// Whether another openctrl is about to run in place of this one. Or both would hear the next command and carry it out.
    pub fn lets_go(&mut self, lets_go: bool, cx: &mut Context<Self>) {
        self.has_let_go = lets_go;
        if lets_go {
            cx.emit(Listens::Not);
        }
    }

    /// Call it before the window is there, after something that has ended the listening. The keyboard stays where it is: loading
    /// took a while, and the person may be writing somewhere else by now.
    pub fn come_back(&mut self, back: Back, listens: bool) {
        self.comes_back = Some((back, listens));
    }

    /// The person speaks to the bar. Returns whether they can see that.
    pub fn hear(&mut self, moment: Moment, cx: &mut Context<Self>) -> bool {
        if matches!(moment, Moment::Called) {
            return self.is_called(cx);
        }
        if matches!(moment, Moment::Starting) {
            // The keys that they hold have closed the bar if it was open.
            self.come(cx);
        }
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        let is_visible = match moment {
            // It is over, and there is nothing to stop. Someone may hold a key by now.
            Moment::Closed { .. } => {
                let _ = window.update(cx, |bar, window, cx| bar.hear(moment, window, cx));
                return true;
            }
            // During a long task the person may still want to say something, and after it they read first.
            Moment::Quiet => {
                let still = match self.was_called {
                    true => STILL_CALLED,
                    false => STILL_READS,
                };
                let is_new = |bar: &Bar| bar.shown_for(cx) < still;
                return self.is_working() || window.read(cx).is_ok_and(is_new);
            }
            Moment::Open(_) => {
                self.listened |= self.wanted != State::Hidden && !self.was_called;
                self.wanted != State::Hidden
            }
            _ => self.wanted != State::Hidden,
        };
        // As with `Closed`: these words are over, and by now the keys may be held for the next ones.
        let is_over = matches!(
            moment,
            Moment::Over(_) | Moment::Kept { .. } | Moment::Problem { .. }
        );
        let hears = |bar: &mut Bar, window: &mut Window, cx: &mut Context<Bar>| {
            bar.hear(moment, window, cx);
        };
        let is_seen = is_visible && window.update(cx, hears).is_ok();
        is_seen || is_over
    }

    /// Somebody said its name, or something that sounds like it. The person may be typing somewhere else right now, so the keyboard
    /// stays where it is.
    fn is_called(&mut self, cx: &mut Context<Self>) -> bool {
        if self.has_let_go {
            return false;
        }
        if self.wanted == State::Hidden {
            self.want(State::Watching, cx);
            // It waits for as long as it listens.
            self.leaving = Some(self.leave_after(DONE_STAYS, cx));
        }
        cx.emit(Listens::Called);
        true
    }

    /// The person sees it when the bar opens the next time.
    pub fn tell(&mut self, news: Option<News>, cx: &mut Context<Self>) {
        self.news = news.clone();
        if let Slot::Open { window, .. } = self.slot {
            let _ = window.update(cx, |bar, _, cx| bar.set_news(news, cx));
        }
    }

    pub fn open_with(&mut self, words: String, cx: &mut Context<Self>) {
        if self.is_busy(cx) {
            return;
        }
        self.first_words = Some(words);
        self.type_again(cx);
    }

    /// A task runs or is paused.
    fn is_busy(&self, cx: &App) -> bool {
        self.scene(cx, |scene| {
            matches!(scene, Scene::Working(_) | Scene::Paused(_))
        })
    }

    /// It listens hands-free.
    fn is_open(&self, cx: &App) -> bool {
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        window.read(cx).is_ok_and(Bar::is_open)
    }

    /// A task waits for an answer. The bar may give the keyboard back, but not leave.
    fn asks(&self, cx: &App) -> bool {
        self.engine.is_working() && self.scene(cx, |scene| matches!(scene, Scene::Question { .. }))
    }

    /// Whether a task runs or waits, also one that shows nothing yet.
    pub fn is_working(&self) -> bool {
        self.engine.is_working()
    }

    /// Whether the person types or speaks into the bar.
    pub fn is_used(&self, cx: &App) -> bool {
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        window.read(cx).is_ok_and(|bar| bar.uses(cx))
    }

    /// Whether a "stop" would mean something. The question which app to open comes before any task.
    pub fn can_stop(&self, cx: &App) -> bool {
        let studio = self.studio.as_ref();
        self.is_working()
            || self.scene(cx, |scene| matches!(scene, Scene::Question { .. }))
            || studio.is_some_and(|studio| studio.read(cx).can_stop(cx))
    }

    /// Whether the bar shows a scene like that.
    fn scene(&self, cx: &App, like: impl Fn(&Scene) -> bool) -> bool {
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        window
            .read(cx)
            .is_ok_and(|bar| bar.scene().is_some_and(like))
    }

    fn want(&mut self, state: State, cx: &mut Context<Self>) {
        self.wanted = state;
        self.leaving = None;
        self.numbers.update(cx, |numbers, _| {
            numbers.bar_is(match state {
                State::Typing => TheBar::Used,
                State::Watching => TheBar::Shown,
                State::Hidden => TheBar::Left,
            });
        });
        self.follow(cx);
    }

    fn bar_says(&mut self, event: &BarEvent, cx: &mut Context<Self>) {
        match event {
            BarEvent::Dismissed => {
                self.notes.update(cx, |notes, cx| notes.leave(cx));
                self.note_left(cx);
                self.sketches.update(cx, |sketches, cx| sketches.leave(cx));
                self.sketch_left(cx);
                if self.scene(cx, |scene| matches!(scene, Scene::Numbers(_))) {
                    self.numbers.update(cx, |numbers, cx| numbers.leave(cx));
                    self.engine.numbers_left();
                }
                self.leave(cx);
            }
            BarEvent::Update(now) => cx.emit(Update(*now)),
            BarEvent::SceneChanged if self.refuses_numbers(cx) => {}
            BarEvent::SceneChanged if self.puts_numbers(cx) => {
                self.notes.update(cx, |notes, cx| notes.leave(cx));
                self.want(State::Watching, cx);
            }
            BarEvent::SceneChanged if self.puts_note(cx) => {}
            BarEvent::SceneChanged => {
                // Such as "use" and the name of an AI, while the settings are open.
                if self.scene(cx, |it| {
                    matches!(it, Scene::Answer { .. } | Scene::Done { .. })
                }) {
                    self.preferences.update(cx, Preferences::catch_up);
                }
                let needs_answer = self.scene(cx, |scene| {
                    matches!(scene, Scene::Question { .. } | Scene::Problem { .. })
                });
                // The keyboard is never taken for it, only kept.
                if !needs_answer || self.wanted == State::Hidden {
                    self.want(State::Watching, cx);
                }
                self.listens_for_a_yes(cx);
                let stays = self.stays(cx);
                let stays = stays.filter(|_| !self.preferences.read(cx).settings().keep_visible);
                self.leaving = stays.map(|time| self.leave_after(time, cx));
            }
            BarEvent::WantsKeyboard => self.type_again(cx),
            BarEvent::WantsSettings(part) => {
                self.asked_for_settings = true;
                cx.emit(WantsSettings(*part));
            }
            BarEvent::KeyboardLost => {
                if let Slot::Open { now, .. } = &mut self.slot
                    && (*now, self.wanted) == (State::Typing, State::Typing)
                {
                    *now = State::Watching;
                    self.wanted = State::Watching;
                    self.numbers
                        .update(cx, |numbers, _| numbers.bar_is(TheBar::Left));
                }
            }
            BarEvent::Resized => self.place_again(cx),
            BarEvent::NoteRead => {
                self.notes.update(cx, |notes, cx| notes.leave(cx));
                self.note_left(cx);
            }
            BarEvent::Move(edges) => {
                let edges = edges.clone();
                self.place_after(
                    move |this, displays, cx| {
                        this.send_to(&edges, displays, panel::pointer(), cx);
                    },
                    cx,
                );
            }
            BarEvent::Over(over) => {
                let over = *over;
                if over == Over::Next && panel::displays().len() < 2 {
                    return self.says_that_there_is_one_display(cx);
                }
                self.place_after(
                    move |this, displays, cx| {
                        this.send_over(over, displays, panel::pointer(), cx);
                    },
                    cx,
                );
            }
            BarEvent::Draws(what) => {
                self.sketches.update(cx, |sketches, cx| match what {
                    OnScreen::Draw(drawn) => sketches.show((**drawn).clone(), cx),
                    OnScreen::WithoutMarks => sketches.marks_leave(cx),
                    OnScreen::Nothing => sketches.leave(cx),
                });
            }
            BarEvent::Studio(what) => self.opens_in_studio(what.clone(), cx),
            BarEvent::MoveBack => self.place_after(|this, _, cx| this.send_back(cx), cx),
            BarEvent::Dragged(grip) => {
                // Not later: if openctrl is busy, the person may have let go and moved on by then.
                let (grip, pointer) = (*grip, panel::pointer_then());
                self.place_after(
                    move |this, displays, cx| this.pulled(grip, displays, pointer, cx),
                    cx,
                );
            }
            BarEvent::Listen(true) => {
                self.numbers
                    .update(cx, |numbers, _| numbers.bar_was_clicked());
                cx.emit(Listens::Asked);
            }
            BarEvent::Listen(false) | BarEvent::Typed => cx.emit(Listens::Not),
        }
    }

    /// They would stand on a window of openctrl, and belong to an app that nobody sees.
    fn refuses_numbers(&mut self, cx: &mut Context<Self>) -> bool {
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        let comes = self.scene(cx, |scene| matches!(scene, Scene::Numbers(_)));
        if !comes || own::in_front(cx).is_none() {
            return false;
        }
        self.engine.numbers_left();
        let _ = window.update(cx, Bar::refuses_numbers);
        true
    }

    /// Whether numbers now stand on the screen. With anything else that the bar shows, the last ones leave.
    fn puts_numbers(&mut self, cx: &mut Context<Self>) -> bool {
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        let places = window.read(cx).ok().and_then(|bar| match bar.scene() {
            Some(Scene::Numbers(places)) => Some(places.clone()),
            _ => None,
        });
        self.numbers.update(cx, |numbers, cx| match &places {
            Some(places) => numbers.show(places, cx),
            None => numbers.leave(cx),
        });
        places.is_some()
    }

    /// The person clicked themselves, or has not said a number for long.
    fn numbers_left(&mut self, cx: &mut Context<Self>) {
        self.engine.numbers_left();
        let Slot::Open { window, .. } = self.slot else {
            return;
        };
        let _ = window.update(cx, |bar, _, cx| {
            if let Some(Scene::Numbers(_)) = bar.scene() {
                bar.answered_elsewhere(cx);
            }
        });
        if self.wanted == State::Watching {
            self.leaving = Some(self.leave_after(DONE_STAYS, cx));
        }
    }

    fn sketch_left(&mut self, cx: &mut Context<Self>) {
        if let Slot::Open { window, .. } = self.slot {
            let _ = window.update(cx, |bar, _, _| bar.sketch_left());
        }
    }

    fn note_left(&mut self, cx: &mut Context<Self>) {
        if let Slot::Open { window, .. } = self.slot {
            let _ = window.update(cx, |bar, _, _| bar.note_left());
        }
    }

    /// Whether the answer now stands next to what it is about. Then the bar only stays to listen.
    fn puts_note(&mut self, cx: &mut Context<Self>) -> bool {
        // Whatever is new, the last answer is not about it.
        self.notes.update(cx, |notes, cx| notes.leave(cx));
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        let answer = window.read(cx).ok().and_then(|bar| match bar.scene() {
            Some(Scene::Answer {
                title, text, about, ..
            }) => {
                let words = Words {
                    title: title.clone(),
                    text: text.clone(),
                };
                Some((words, (*about)?))
            }
            _ => None,
        });
        let Some((words, about)) = answer else {
            return false;
        };
        let keep = self.preferences.read(cx).settings().keep_visible;
        let stays = self.stays(cx).filter(|_| !keep);
        let show = |notes: &mut Notes, cx: &mut Context<Notes>| notes.show(words, about, stays, cx);
        if !self.notes.update(cx, show) {
            return false;
        }
        let listens = window.update(cx, |bar, _, cx| {
            bar.answered_elsewhere(cx);
            bar.is_open_soon() || bar.is_listening()
        });
        if listens.unwrap_or(false) || keep {
            self.want(State::Watching, cx);
            self.leaving = (!keep).then(|| self.leave_after(DONE_STAYS, cx));
        } else {
            self.want(State::Hidden, cx);
        }
        true
    }

    /// Takes the keyboard, also if the bar believes that it has it.
    fn type_again(&mut self, cx: &mut Context<Self>) {
        if let Slot::Open { now, .. } = &mut self.slot
            && *now == State::Typing
        {
            *now = State::Watching;
        }
        self.want(State::Typing, cx);
    }

    /// For how long the person needs what is shown, if it only wants to be read.
    fn stays(&self, cx: &App) -> Option<Duration> {
        let Slot::Open { window, .. } = self.slot else {
            return None;
        };
        let length = match window.read(cx).ok()?.scene()? {
            Scene::Done { text, .. } => text.chars().count(),
            Scene::Answer { title, text, .. } => title.chars().count() + text.chars().count(),
            Scene::Offer { text, buttons } => {
                text.chars().count() + buttons.iter().map(|it| it.chars().count()).sum::<usize>()
            }
            _ => return None,
        };
        let more = length.saturating_sub(READ_AT_ONCE) / READ_IN_A_SECOND;
        Some(LONGEST_STAY.min(DONE_STAYS + Duration::from_secs(more as u64)))
    }

    fn leave_after(&self, time: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut wait = time;
            loop {
                cx.background_executor().timer(wait).await;
                wait = Duration::from_secs(1);
                let left = this.update(cx, |this, cx| {
                    let Slot::Open { window, .. } = this.slot else {
                        return true;
                    };
                    // The system knows where the pointer is now. The window only knows where it saw it last.
                    let in_use = window.update(cx, |bar, window, _| {
                        if bar.is_listening() || bar.is_open_soon() || bar.is_held() {
                            return Some(true);
                        }
                        let corner = Panel::of(window)?.corner()?;
                        let (displays, pointer) = (panel::displays(), panel::pointer());
                        Some(place::is_over(&displays, corner, bar.size(), pointer))
                    });
                    if in_use.ok().flatten().unwrap_or(false) {
                        return false;
                    }
                    this.wanted = State::Hidden;
                    this.follow(cx);
                    true
                });
                if left.unwrap_or(true) {
                    return;
                }
            }
        })
    }

    /// Brings the window to what is wanted.
    fn follow(&self, cx: &mut Context<Self>) {
        // Not at once: showing and hiding makes the system call back into GPUI, which must not be busy with an update then.
        cx.spawn(async move |this, cx| {
            while let Ok(Some(step)) = this.update(cx, |this, _| this.next_step()) {
                match step {
                    Step::Open => {
                        let opened = this.update(cx, |this, cx| {
                            let (engine, events) = (this.engine.clone(), this.events);
                            let shortcut = this.shortcut.clone();
                            let preferences = this.preferences.clone();
                            cx.open_window(hidden_window(), move |window, cx| {
                                cx.new(|cx| {
                                    Bar::new(engine, preferences, shortcut, events, window, cx)
                                })
                            })
                        });
                        let Ok(opened) = opened else { return };
                        let opened = opened.await;
                        if let Ok(window) = &opened {
                            let panel = window.update(cx, |_, window, _| Panel::of(window));
                            if let Ok(Some(panel)) = panel {
                                panel.prepare();
                            }
                        }
                        let _ = this.update(cx, |this, cx| this.opened(opened, cx));
                    }
                    Step::Show(window, state) => {
                        let keyboard = state == State::Typing;
                        let words = this.update(cx, |this, _| this.first_words.take());
                        let panel = window.update(cx, |bar, window, cx| {
                            if keyboard {
                                bar.type_now(window, cx);
                            }
                            if let Ok(Some(words)) = words {
                                bar.write(&words, cx);
                            }
                            (Panel::of(window), bar.size())
                        });
                        if let Ok((Some(panel), size)) = panel {
                            let displays = panel::displays();
                            let place = this.update(cx, |this, cx| {
                                let pointer = place::pointer(&displays, panel::pointer(), cx);
                                this.corner = this.opens_at(&displays, pointer, cx);
                                let place = place::fit(&displays, this.corner, size);
                                this.placed = place.origin;
                                place
                            });
                            let Ok(place) = place else { return };
                            panel.show(place, keyboard);
                        }
                    }
                    Step::TakeKeyboard(window) => {
                        let words = this.update(cx, |this, _| this.first_words.take());
                        let panel = window.update(cx, |bar, window, cx| {
                            bar.take_keyboard(window, cx);
                            if let Ok(Some(words)) = words {
                                bar.write(&words, cx);
                            }
                            Panel::of(window)
                        });
                        if let Ok(Some(panel)) = panel {
                            panel.take_keyboard();
                        }
                    }
                    Step::GiveKeyboardBack(window) => {
                        let panel = window.update(cx, |_, window, _| Panel::of(window));
                        if let Ok(Some(panel)) = panel {
                            panel.give_keyboard_back();
                        }
                    }
                    Step::Hide(window) => {
                        let panel = window.update(cx, |bar, window, cx| {
                            bar.hidden(cx);
                            Panel::of(window)
                        });
                        if let Ok(Some(panel)) = panel {
                            let _ = this.update(cx, |this, cx| this.notice_drag(&panel, cx));
                            panel.hide();
                        }
                        let _ = this.update(cx, |this, cx| {
                            this.events.send("hidden");
                            cx.emit(Listens::Not);
                        });
                    }
                }
            }
        })
        .detach();
    }

    fn next_step(&mut self) -> Option<Step> {
        match &mut self.slot {
            Slot::Opening => None,
            Slot::Empty => {
                self.slot = Slot::Opening;
                Some(Step::Open)
            }
            Slot::Open { window, now } => {
                let (window, before) = (*window, *now);
                *now = self.wanted;
                match (before, self.wanted) {
                    (before, wanted) if before == wanted => None,
                    (_, State::Hidden) => Some(Step::Hide(window)),
                    (State::Hidden, shown) => Some(Step::Show(window, shown)),
                    (_, State::Typing) => Some(Step::TakeKeyboard(window)),
                    (_, State::Watching) => Some(Step::GiveKeyboardBack(window)),
                }
            }
        }
    }

    fn opened(&mut self, window: gpui::Result<WindowHandle<Bar>>, cx: &mut Context<Self>) {
        match window {
            Ok(window) => {
                self.slot = Slot::Open {
                    window,
                    now: State::Hidden,
                };
                self.tell_bar_about_studio(cx);
                let news = self.news.clone();
                let _ = window.update(cx, |bar, _, cx| bar.set_news(news, cx));
                if let Ok(bar) = window.entity(cx) {
                    cx.subscribe(&bar, |this, _, event, cx| this.bar_says(event, cx))
                        .detach();
                }
                // Not before, or the first one would find nobody who looks.
                if let Some(visits) = self.engine.visits() {
                    visits::show_visits(visits, cx).detach();
                }
                if let Some((back, listens)) = self.comes_back.take() {
                    self.want(State::Watching, cx);
                    let _ = window.update(cx, |bar, window, cx| {
                        if let Some(text) = back.says() {
                            bar.says(text, window, cx);
                        }
                    });
                    if listens {
                        cx.emit(Listens::WithTheBar);
                    }
                }
            }
            Err(error) => {
                eprintln!("openctrl could not open its window: {error}");
                self.slot = Slot::Empty;
                self.wanted = State::Hidden;
            }
        }
    }

    /// The bar keeps its corner while what is below it grows and shrinks.
    fn place_again(&self, cx: &mut Context<Self>) {
        self.place_after(|_, _, _| {}, cx);
    }

    /// `change` gets the displays and says where the corner is from now on.
    fn place_after(
        &self,
        change: impl FnOnce(&mut Overlay, &[Display], &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let window = this.update(cx, |this, _| match this.slot {
                Slot::Open { window, .. } => Some(window),
                _ => None,
            });
            let Ok(Some(window)) = window else { return };
            let panel = window.update(cx, |bar, window, _| (Panel::of(window), bar.size()));
            // Without a panel, as in tests, its place is worked out all the same.
            let Ok((panel, size)) = panel else { return };
            let place = this.update(cx, |this, cx| {
                if let Some(panel) = &panel {
                    this.notice_drag(panel, cx);
                }
                let displays = panel::displays();
                change(this, &displays, cx);
                let place = place::fit(&displays, this.corner, size);
                this.placed = place.origin;
                place
            });
            if let (Ok(place), Some(panel)) = (place, panel) {
                panel.place(place);
                panel.renew_shadow();
            }
        })
        .detach();
    }

    fn send_to(
        &mut self,
        edges: &[Edge],
        displays: &[Display],
        pointer: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let sent = SentOver::now(cx);
        self.was_at = Some((self.corner, self.moved, sent));
        // Its first place is on the display with the pointer.
        if edges.is_empty() && sent.is_some() {
            SentOver::set(None, cx);
            (self.corner, self.moved) = (place::open_at(displays, pointer, None), None);
            return;
        }
        (self.corner, self.moved) = place::sent(displays, self.corner, edges);
    }

    fn send_over(
        &mut self,
        over: Over,
        displays: &[Display],
        pointer: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(sent) = SentOver::to(displays, self.corner, over, pointer) else {
            if let Some(edge) = over.edge() {
                self.send_to(&[edge], displays, pointer, cx);
            }
            return;
        };
        self.was_at = Some((self.corner, self.moved, SentOver::now(cx)));
        SentOver::set(Some(sent), cx);
        self.corner = place::open_at(displays, sent.pointer(displays, pointer), self.moved);
    }

    fn send_back(&mut self, cx: &mut Context<Self>) {
        if let Some((corner, moved, sent)) = self.was_at.take() {
            (self.corner, self.moved) = (corner, moved);
            SentOver::set(sent, cx);
        }
    }

    fn says_that_there_is_one_display(&self, cx: &mut Context<Self>) {
        let Slot::Open { window, .. } = self.slot else {
            return;
        };
        cx.spawn(async move |_, cx| {
            let _ = window.update(cx, |bar, window, cx| bar.has_one_display(window, cx));
        })
        .detach();
    }

    /// Where the system does not move the bar with the mouse, it goes there step by step.
    fn pulled(
        &mut self,
        grip: Point<Pixels>,
        displays: &[Display],
        pointer: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let corner = place::under_pointer(displays, pointer, grip);
        self.was_dragged(corner, displays, cx);
    }

    fn notice_drag(&mut self, panel: &Panel, cx: &mut Context<Self>) {
        if let Some(corner) = panel.corner()
            && place::is_elsewhere(corner, self.placed)
        {
            self.was_dragged(corner, &panel::displays(), cx);
        }
    }

    fn was_dragged(&mut self, corner: Point<Pixels>, displays: &[Display], cx: &mut Context<Self>) {
        (self.corner, self.placed) = (corner, corner);
        self.moved = place::moved(displays, corner);
        // Now the pointer is where they want it.
        SentOver::set(None, cx);
    }
}

/// A panel that takes the keyboard while the person's app stays the active one. It starts hidden and is placed when it is shown.
fn hidden_window() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::default(),
            SMALLEST,
        ))),
        window_background: WindowBackgroundAppearance::Transparent,
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::tests::FakeEngine;
    use crate::home::tests::{FakeHome, preferences};
    use crate::updates::tests::FakeUpdater;
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
    use openctrl_core::answer::ByVoice;
    use openctrl_core::settings::{Keys, Settings};
    use openctrl_core::{
        Action, Choice, It, Progress, State as StepState, Step as TaskStep, Weight, Wish,
    };

    struct Desk {
        overlay: Entity<Overlay>,
        engine: Rc<FakeEngine>,
    }

    impl Desk {
        fn new(shortcut: Result<(), ShortcutError>, cx: &mut TestAppContext) -> Desk {
            Desk::with(Settings::default(), shortcut, cx)
        }

        fn with(
            first: Settings,
            shortcut: Result<(), ShortcutError>,
            cx: &mut TestAppContext,
        ) -> Desk {
            Desk::around(Rc::new(FakeEngine::default()), first, shortcut, cx)
        }

        fn around(
            engine: Rc<FakeEngine>,
            first: Settings,
            shortcut: Result<(), ShortcutError>,
            cx: &mut TestAppContext,
        ) -> Desk {
            let options = Options { events: false };
            let home = Rc::new(FakeHome {
                first,
                ..FakeHome::default()
            });
            let for_overlay = engine.clone();
            let overlay = cx.update(|cx| {
                let preferences = preferences(home, cx);
                cx.new(|cx| Overlay::new(&options, for_overlay, preferences, shortcut, cx))
            });
            Desk { overlay, engine }
        }

        fn press(&self, times: usize, cx: &mut TestAppContext) {
            self.overlay.update(cx, |overlay, cx| {
                for _ in 0..times {
                    overlay.press(cx);
                }
            });
            cx.run_until_parked();
        }

        fn window(&self, cx: &TestAppContext) -> WindowHandle<Bar> {
            let bars = cx.windows().into_iter();
            assert_eq!(bars.filter_map(|w| w.downcast::<Bar>()).count(), 1);
            self.overlay.read_with(cx, |overlay, _| match overlay.slot {
                Slot::Open { window, .. } => window,
                _ => panic!("the window is not there"),
            })
        }

        /// What is wanted and what the one window does, which has to be the same by now.
        fn state(&self, cx: &TestAppContext) -> State {
            self.window(cx);
            self.overlay.read_with(cx, |overlay, _| match overlay.slot {
                Slot::Open { now, .. } => {
                    assert_eq!(now, overlay.wanted);
                    now
                }
                _ => unreachable!(),
            })
        }

        fn keys(&self, keys: &str, cx: &mut TestAppContext) {
            cx.simulate_keystrokes(self.window(cx).into(), keys);
        }

        fn show(&self, scene: Scene, cx: &mut TestAppContext) {
            assert!(self.engine.show.borrow().as_ref().unwrap().scene(scene));
            cx.run_until_parked();
        }

        fn submit(&self, cx: &mut TestAppContext) {
            self.press(1, cx);
            self.keys("o p e n enter", cx);
        }
    }

    fn working() -> Scene {
        Scene::Working(Progress {
            title: "Open mail".into(),
            steps: vec![TaskStep {
                text: "Opening Mail".into(),
                state: StepState::Now,
            }],
            ..Progress::default()
        })
    }

    fn question() -> Scene {
        Scene::Question {
            progress: Progress::default(),
            title: "Which one?".into(),
            about: String::new(),
            choices: vec![Choice {
                label: "Skip".into(),
                weight: Weight::No,
            }],
            write: false,
            by_voice: Default::default(),
        }
    }

    fn done() -> Scene {
        Scene::Done {
            progress: Progress::default(),
            text: "Mail is open".into(),
            undo: None,
        }
    }

    fn problem() -> Scene {
        Scene::Problem {
            title: "I can’t do that yet".into(),
            text: String::new(),
            fix: None,
        }
    }

    /// "Move the bar down." It hides something else there. "Undo that."
    #[gpui::test]
    fn the_bar_goes_back_to_where_it_was(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let display = display(0.0);
        let first = point(px(700.0), px(300.0));
        desk.overlay.update(cx, |it, cx| {
            (it.corner, it.moved) = (first, Some(first));
            it.send_to(&[Edge::Bottom], &[display], first, cx);
            assert!(it.corner.y > first.y && it.moved != Some(first));
            it.send_back(cx);
            assert_eq!((it.corner, it.moved), (first, Some(first)));
            // Said twice, or after the person has dragged it.
            it.corner = point(px(20.0), px(20.0));
            it.send_back(cx);
            assert_eq!(it.corner, point(px(20.0), px(20.0)));
        });
    }

    fn display(left: f32) -> Display {
        let corner = point(px(left), px(0.0));
        let area = Bounds::new(corner, size(px(1920.0), px(1080.0)));
        let (all, scale) = (area, 1.0);
        Display { area, all, scale }
    }

    #[gpui::test]
    fn the_bar_stays_on_the_display_that_they_sent_it_to(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let displays = [display(0.0), display(1920.0)];
        let pointer = point(px(50.0), px(50.0));
        let first = place::open_at(&displays, pointer, None);
        let beside = first + point(px(1920.0), px(0.0));
        desk.overlay.update(cx, |it, cx| {
            (it.corner, it.moved) = (first, None);
            it.send_over(Over::Next, &displays, pointer, cx);
            assert_eq!((it.corner, it.moved), (beside, None));
            // The next time, and the bubble: the pointer is still where it was.
            let counts = place::pointer(&displays, pointer, cx);
            assert_eq!(place::open_at(&displays, counts, it.moved), beside);
            it.send_back(cx);
            assert_eq!(it.corner, first);
            assert_eq!(place::pointer(&displays, pointer, cx), pointer);
            // "Move the bar up" is said about the display that it is on.
            it.send_over(Over::Next, &displays, pointer, cx);
            it.send_to(&[Edge::Top], &displays, pointer, cx);
            let counts = place::pointer(&displays, pointer, cx);
            assert!(displays[1].all.contains(&counts) && displays[1].all.contains(&it.corner));
            // "Put the bar back" means its first place.
            it.send_over(Over::Right, &displays, pointer, cx);
            it.send_to(&[], &displays, pointer, cx);
            assert_eq!(it.corner, first);
            assert_eq!(place::pointer(&displays, pointer, cx), pointer);
            // Whoever takes the mouse to the other one is there. Back on the first, the bar is there again.
            it.send_over(Over::Next, &displays, pointer, cx);
            let there = point(px(2000.0), px(50.0));
            assert_eq!(place::pointer(&displays, there, cx), there);
            assert_eq!(place::pointer(&displays, pointer, cx), pointer);
            // Whoever drags it back has said where they want it.
            it.corner = first;
            it.send_over(Over::Next, &displays, pointer, cx);
            it.was_dragged(point(px(80.0), px(90.0)), &displays, cx);
            assert_eq!(place::pointer(&displays, pointer, cx), pointer);
            // With one display, the right screen is the right side.
            it.corner = first;
            it.send_over(Over::Right, &displays[..1], pointer, cx);
            assert_eq!(it.corner.x, px(1920.0 - 24.0 - 433.0));
        });
    }

    #[gpui::test]
    fn the_bar_opens_again_where_the_person_pulled_it(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let displays = [display(0.0), display(1920.0)];
        let first = point(px(50.0), px(50.0));
        let (there, grip) = (point(px(2500.0), px(700.0)), point(px(20.0), px(30.0)));
        desk.overlay.update(cx, |it, cx| {
            it.corner = first;
            it.send_over(Over::Next, &displays, first, cx);
            it.pulled(grip, &displays, there, cx);
            assert_eq!(it.corner, there - grip);
            let opens = place::open_at(&displays, there, it.moved);
            assert_eq!(opens, there - grip);
            assert_eq!(
                place::pointer(&displays, first, cx),
                first,
                "not where it was sent before"
            );
        });
    }

    /// From the hand to the place that the window gets. The pointer and the displays are those of the computer that runs this.
    #[gpui::test]
    fn a_pull_with_the_mouse_gives_the_window_another_place(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        let window = desk.window(cx);
        let as_on_windows = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| {
            bar.moves_itself(|| true);
        };
        window.update(cx, as_on_windows).unwrap();
        // No pointer can be there.
        let far = point(px(-90000.0), px(-90000.0));
        desk.overlay
            .update(cx, |it, _| (it.corner, it.placed) = (far, far));
        let place = |cx: &TestAppContext| {
            let place = |it: &Overlay, _: &App| (it.corner, it.placed);
            desk.overlay.read_with(cx, place)
        };
        let view = &mut VisualTestContext::from_window(window.into(), cx);
        let (left, none) = (MouseButton::Left, Modifiers::none());
        let edge = point(px(17.0), px(24.0));
        view.simulate_mouse_down(edge, left, none);
        view.run_until_parked();
        assert_eq!(place(view), (far, far), "it is only held");
        view.simulate_mouse_move(edge + point(px(30.0), px(0.0)), left, none);
        view.run_until_parked();
        let (corner, placed) = place(view);
        assert!(corner != far && placed != far, "{corner:?} {placed:?}");
    }

    /// At the edge of a display the bar stops and the pointer goes on, so it need not be over the bar.
    #[gpui::test]
    fn the_bar_does_not_leave_out_of_the_hand_of_the_person(cx: &mut TestAppContext) {
        let (left, none) = (MouseButton::Left, Modifiers::none());
        let edge = point(px(17.0), px(24.0));
        // Let go where nobody heard of it, the bar does not stay for ever.
        let cases: [(fn() -> bool, State); 2] =
            [(|| true, State::Watching), (|| false, State::Hidden)];
        for (is_pressed, expected) in cases {
            let desk = Desk::new(Ok(()), cx);
            desk.submit(cx);
            desk.show(done(), cx);
            let window = desk.window(cx);
            window
                .update(cx, |bar, _, _| bar.moves_itself(is_pressed))
                .unwrap();
            let view = &mut VisualTestContext::from_window(window.into(), cx);
            view.simulate_mouse_down(edge, left, none);
            view.executor().advance_clock(Duration::from_secs(60));
            view.run_until_parked();
            assert_eq!(desk.state(view), expected);
            view.simulate_mouse_up(edge, left, none);
            view.executor().advance_clock(Duration::from_secs(2));
            view.run_until_parked();
            assert_eq!(desk.state(view), State::Hidden);
            view.update(|window, _| window.remove_window());
        }
    }

    #[gpui::test]
    fn whoever_has_one_display_hears_that_there_is_no_other(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        let window = desk.window(cx);
        let _ = window.update(cx, |_, _, cx| cx.emit(BarEvent::Over(Over::Next)));
        cx.run_until_parked();
        let shown = window.read_with(cx, |bar, _| bar.scene().cloned());
        let Ok(Some(Scene::Answer { title, .. })) = shown else {
            panic!("{shown:?}")
        };
        assert_eq!(title, "I see only one screen");
    }

    #[gpui::test]
    fn two_quick_presses_open_and_close_one_window(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
        desk.press(2, cx);
        assert_eq!(desk.state(cx), State::Hidden);
        desk.press(3, cx);
        assert_eq!(desk.state(cx), State::Typing);
    }

    #[gpui::test]
    fn presses_before_the_window_is_there_count_later(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(3, cx);
        assert_eq!(desk.state(cx), State::Typing);
    }

    #[gpui::test]
    fn escape_closes_and_the_next_press_opens_again(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        desk.keys("escape", cx);
        assert_eq!(desk.state(cx), State::Hidden);
        desk.press(1, cx);
        assert_eq!(desk.state(cx), State::Typing);
    }

    #[gpui::test]
    fn holding_the_keys_opens_the_bar_to_listen(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        cx.run_until_parked();
        let hear = |moment, cx: &mut TestAppContext| {
            let seen = desk
                .overlay
                .update(cx, |overlay, cx| overlay.hear(moment, cx));
            cx.run_until_parked();
            seen
        };
        for open in [false, true] {
            if open {
                desk.press(1, cx);
            }
            desk.press(1, cx); // the same keys, going down
            assert!(hear(Moment::Starting, cx));
            assert_eq!(desk.state(cx), State::Typing);
            let words = "open calculator".to_string();
            assert!(hear(Moment::Over(words.into()), cx));
            assert_eq!(
                desk.engine.submitted.borrow().last().unwrap(),
                "open calculator"
            );
            desk.show(done(), cx);
            desk.press(2, cx);
        }
    }

    /// The last words are over only now, and whoever is not seen gets the microphone taken away.
    #[gpui::test]
    fn the_end_of_the_last_words_leaves_the_next_ones_alone(cx: &mut TestAppContext) {
        let kept = Moment::Kept {
            words: "open".into(),
            why: "It broke off.".into(),
        };
        let problem = Moment::Problem {
            title: "I could not understand you".into(),
            text: String::new(),
            fix: None,
        };
        for last in [Moment::Over("open mail".into()), kept, problem] {
            let desk = Desk::new(Ok(()), cx);
            desk.press(1, cx);
            assert!(hear(&desk, Moment::Starting, cx));
            desk.press(1, cx); // they hold the same keys again, and that closes the bar
            assert_eq!(desk.state(cx), State::Hidden);
            assert!(hear(&desk, last, cx));
            assert_eq!(desk.state(cx), State::Hidden);
            assert!(desk.engine.submitted.borrow().is_empty());
            assert!(hear(&desk, Moment::Starting, cx));
            assert_eq!(desk.state(cx), State::Typing);
            cx.update(|cx| {
                let all = cx.windows().into_iter();
                all.for_each(|it| {
                    it.update(cx, |_, window, _| window.remove_window())
                        .unwrap()
                });
            });
        }
    }

    #[gpui::test]
    fn nobody_listens_after_the_bar_was_closed_but_a_running_task_does(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let hear = |moment, cx: &mut TestAppContext| {
            let seen = desk
                .overlay
                .update(cx, |overlay, cx| overlay.hear(moment, cx));
            cx.run_until_parked();
            seen
        };
        desk.press(1, cx);
        assert!(hear(Moment::Starting, cx));
        desk.keys("escape", cx);
        assert!(!hear(Moment::Listening(Default::default()), cx));
        desk.submit(cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        assert!(hear(Moment::Starting, cx));
        assert_eq!(
            desk.state(cx),
            State::Watching,
            "the app keeps the keyboard"
        );
        // The person still speaks when it is done, so the bar stays.
        desk.engine.works.set(false);
        desk.show(done(), cx);
        cx.executor().advance_clock(Duration::from_secs(20));
        cx.run_until_parked();
        assert!(hear(Moment::Listening(Default::default()), cx));
        let words = "now the attic".to_string();
        assert!(hear(Moment::Over(words.into()), cx));
        let submitted = desk.engine.submitted.borrow();
        assert_eq!(submitted.last().unwrap(), "now the attic");
    }

    const ON: Listens = Listens::WithTheBar;
    const OFF: Listens = Listens::Not;

    /// What the overlay wanted from the ears.
    fn wishes(desk: &Desk, cx: &mut TestAppContext) -> Rc<std::cell::RefCell<Vec<Listens>>> {
        let wishes = Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = wishes.clone();
        cx.update(|cx| {
            cx.subscribe(&desk.overlay, move |_, wish: &Listens, _| {
                seen.borrow_mut().push(*wish);
            })
            .detach();
        });
        wishes
    }

    /// Listens only after a click on the microphone.
    fn by_click() -> Settings {
        let mut settings = Settings::default();
        settings.speech.hands_free = false;
        settings
    }

    fn hear(desk: &Desk, moment: Moment, cx: &mut TestAppContext) -> bool {
        let hear = |overlay: &mut Overlay, cx: &mut Context<Overlay>| overlay.hear(moment, cx);
        let seen = desk.overlay.update(cx, hear);
        cx.run_until_parked();
        seen
    }

    fn open() -> Moment {
        Moment::Open(Default::default())
    }

    fn says(words: &str) -> Moment {
        Moment::Listening(crate::voice::Listening {
            words: words.into(),
            ..Default::default()
        })
    }

    #[gpui::test]
    fn nobody_listens_if_the_person_turned_that_off(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        let wanted = wishes(&desk, cx);
        desk.press(1, cx);
        desk.press(1, cx);
        assert_eq!(*wanted.borrow(), [Listens::Not]);
    }

    /// The settings may be open beside the bar.
    #[gpui::test]
    fn what_a_command_has_changed_is_known_as_soon_as_it_ends(cx: &mut TestAppContext) {
        let home = Rc::new(FakeHome::default());
        let known = cx.update(|cx| preferences(home.clone(), cx));
        let engine = Rc::new(FakeEngine::default());
        let (for_overlay, options) = (engine.clone(), Options { events: false });
        let seen = known.clone();
        let overlay = cx.new(|cx| Overlay::new(&options, for_overlay, known, Ok(()), cx));
        let desk = Desk { overlay, engine };
        desk.submit(cx);
        *home.changed.borrow_mut() = Some(Settings {
            asks: true,
            ..Settings::default()
        });
        desk.show(working(), cx);
        let asks = |cx: &TestAppContext| seen.read_with(cx, |it, _| it.settings().asks);
        assert!(!asks(cx), "the file is not read at every step");
        let answer = Scene::Answer {
            title: "Changed it".into(),
            text: String::new(),
            about: None,
            it: It::Hint,
        };
        desk.show(answer, cx);
        assert!(asks(cx));
    }

    /// An answer is there to be read. It must not stand in the way of the next command.
    fn an_answer_leaves(words: usize, stays: u64, leaves: u64, cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let scene = Scene::Answer {
            title: "It is on".into(),
            text: "word ".repeat(words),
            about: None,
            it: It::Answer,
        };
        desk.show(scene, cx);
        let state = desk.state(cx);
        assert_eq!(state, State::Watching, "the app has its keyboard back");
        cx.executor().advance_clock(Duration::from_secs(stays));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Watching);
        let rest = Duration::from_secs(leaves - stays);
        cx.executor().advance_clock(rest);
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
    }

    /// Which of both windows of a note are there.
    fn note(desk: &Desk, cx: &TestAppContext) -> (bool, bool) {
        let notes = desk
            .overlay
            .read_with(cx, |overlay, _| overlay.notes.clone());
        notes.read_with(cx, |notes, _| notes.shown())
    }

    fn answer_about_something(desk: &Desk, cx: &mut TestAppContext) {
        desk.overlay.update(cx, |overlay, cx| {
            let system = crate::note::tests::system();
            overlay.notes.update(cx, |notes, _| notes.system = system);
        });
        let scene = Scene::Answer {
            title: "Here".into(),
            text: String::new(),
            about: Some(crate::note::tests::ABOUT),
            it: It::Answer,
        };
        desk.show(scene, cx);
    }

    #[gpui::test]
    fn an_answer_about_something_on_the_screen_stands_next_to_it(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        answer_about_something(&desk, cx);
        assert_eq!(note(&desk, cx), (true, true));
        assert_eq!(desk.state(cx), State::Hidden, "it would only say it twice");
        cx.executor().advance_clock(Duration::from_secs(8));
        cx.run_until_parked();
        assert_eq!(note(&desk, cx), (false, false));
    }

    /// Marks and a board, whatever of them stands on the screen.
    fn sketch(desk: &Desk, cx: &TestAppContext) -> (bool, bool) {
        let sketches = desk
            .overlay
            .read_with(cx, |overlay, _| overlay.sketches.clone());
        sketches.read_with(cx, |it, cx| it.shown(cx))
    }

    /// Both of them, in the task that was submitted last.
    fn draws(desk: &Desk, cx: &mut TestAppContext) {
        desk.overlay.update(cx, |overlay, cx| {
            overlay.sketches.update(cx, |sketches, _| {
                sketches.system = crate::note::tests::system();
                sketches.front = crate::sketch::tests::front;
            });
        });
        let drawn = crate::sketch::tests::drawn(true, true);
        desk.show(Scene::Sketch(OnScreen::Draw(Box::new(drawn))), cx);
    }

    #[gpui::test]
    fn a_sketch_stands_there_while_the_bar_goes_on(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.show(working(), cx);
        draws(&desk, cx);
        assert_eq!(sketch(&desk, cx), (true, true));
        let scene = desk.window(cx).read_with(cx, |bar, _| bar.scene().cloned());
        assert_eq!(scene.unwrap(), Some(working()));
        desk.show(done(), cx);
        after(20_000, cx);
        assert_eq!(desk.state(cx), State::Hidden);
        assert_eq!(sketch(&desk, cx), (true, true), "they are still reading");
        // The next task is about something else.
        desk.press(1, cx);
        assert_eq!(sketch(&desk, cx), (true, true));
        desk.submit(cx);
        assert_eq!(sketch(&desk, cx), (false, false));
    }

    #[gpui::test]
    fn the_task_says_when_a_sketch_leaves(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        draws(&desk, cx);
        desk.show(Scene::Sketch(OnScreen::WithoutMarks), cx);
        assert_eq!(sketch(&desk, cx), (false, true));
        desk.show(Scene::Sketch(OnScreen::Nothing), cx);
        assert_eq!(sketch(&desk, cx), (false, false));
    }

    #[gpui::test]
    fn escape_takes_a_sketch_away_and_the_settings_only_its_marks(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        draws(&desk, cx);
        desk.overlay.update(cx, Overlay::settings_are_in_front);
        cx.run_until_parked();
        assert_eq!(sketch(&desk, cx), (false, true));
        desk.show(done(), cx);
        after(20_000, cx);
        desk.press(1, cx);
        desk.keys("escape", cx);
        assert_eq!(sketch(&desk, cx), (false, false));
    }

    /// No AI has to hear that.
    #[gpui::test]
    fn whoever_wants_the_sketch_gone_only_has_to_say_so(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let submitted = || desk.engine.submitted.borrow().len();
        desk.submit(cx);
        draws(&desk, cx);
        desk.show(done(), cx);
        desk.press(1, cx);
        hear(&desk, open(), cx);
        let say = |words: Wish, cx: &mut TestAppContext| {
            hear(&desk, says(&words.words), cx);
            hear(&desk, Moment::Over(words), cx);
            hear(&desk, open(), cx);
        };
        let before = submitted();
        say(Wish::spoken("Please clear that.", None), cx);
        assert_eq!(sketch(&desk, cx), (false, false));
        assert_eq!(submitted(), before);
        // Now the words are for the app.
        say(Wish::spoken("Clear that.", None), cx);
        assert_eq!(submitted(), before + 1);
        // In their own language, too, and while a task runs.
        draws(&desk, cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        let own = Wish::spoken("அதை அழி", Some("Remove the drawing"));
        say(own, cx);
        assert_eq!(sketch(&desk, cx), (false, false));
        assert_eq!(*desk.engine.added.borrow(), [""; 0]);
        assert_eq!(submitted(), before + 1);
    }

    /// It means everything that openctrl does. The engine hears it as well, because a coding agent can be at work.
    #[gpui::test]
    fn stop_takes_away_what_is_left_of_a_task(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        draws(&desk, cx);
        desk.show(done(), cx);
        after(20_000, cx);
        desk.press(1, cx);
        hear(&desk, open(), cx);
        let before = desk.engine.submitted.borrow().len();
        hear(&desk, says("stop"), cx);
        hear(&desk, Moment::Over(Wish::spoken("Stop.", None)), cx);
        assert_eq!(sketch(&desk, cx), (false, false));
        assert_eq!(desk.engine.submitted.borrow().len(), before + 1);
        // The task that runs hears it as always.
        desk.submit(cx);
        draws(&desk, cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        hear(&desk, open(), cx);
        hear(&desk, Moment::Over(Wish::spoken("Stop.", None)), cx);
        let heard = [&desk.engine.answered, &desk.engine.added].map(|it| it.borrow().clone());
        assert!(heard.concat().contains(&"Stop.".to_string()), "{heard:?}");
    }

    #[gpui::test]
    fn after_a_sketch_has_left_by_itself_the_words_are_for_the_app(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        draws(&desk, cx);
        desk.show(done(), cx);
        cx.executor().advance_clock(crate::sketch::STAY);
        after(1000, cx);
        assert_eq!(sketch(&desk, cx), (false, false));
        desk.press(1, cx);
        let before = desk.engine.submitted.borrow().len();
        cx.simulate_input(desk.window(cx).into(), "clear that");
        desk.keys("enter", cx);
        assert_eq!(desk.engine.submitted.borrow().len(), before + 1);
    }

    #[gpui::test]
    fn next_to_a_note_the_bar_goes_on_listening(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        hear(&desk, open(), cx);
        hear(&desk, says("where"), cx);
        hear(&desk, Moment::Over("where is it".to_string().into()), cx);
        assert!(hear(&desk, open(), cx));
        answer_about_something(&desk, cx);
        assert_eq!(note(&desk, cx), (true, true));
        assert_eq!(desk.state(cx), State::Watching);
        let bar = desk.window(cx);
        let is_empty = bar.read_with(cx, |bar, _| bar.scene().is_none());
        assert!(is_empty.unwrap());
        // The next task begins, and the note is about the one before.
        hear(&desk, says("open it"), cx);
        hear(&desk, Moment::Over("open it".to_string().into()), cx);
        desk.show(working(), cx);
        assert_eq!(note(&desk, cx), (false, false));
        assert_eq!(desk.state(cx), State::Watching);
    }

    /// The answer stands beside a control, and not in the bar that hears them.
    #[gpui::test]
    fn a_note_can_be_copied_and_closed_by_voice(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        hear(&desk, open(), cx);
        let say = |words: &str, cx: &mut TestAppContext| {
            hear(&desk, says(words), cx);
            hear(&desk, Moment::Over(words.to_string().into()), cx);
            hear(&desk, open(), cx);
        };
        let submitted = || desk.engine.submitted.borrow().last().cloned().unwrap();
        say("where is it", cx);
        answer_about_something(&desk, cx);
        after(4000, cx);
        say("copy that", cx);
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("Here"));
        assert!(note(&desk, cx).0);
        assert_eq!(submitted(), "where is it");
        let wanted = wishes(&desk, cx);
        for words in ["close it", "Close."] {
            say(words, cx);
            assert_eq!(note(&desk, cx), (false, false), "{words}");
            assert_eq!(submitted(), "where is it", "{words}");
            assert_eq!(desk.state(cx), State::Watching, "{words}");
            assert!(wanted.borrow().is_empty(), "it still listens");
            say("where is it", cx);
            answer_about_something(&desk, cx);
        }
    }

    #[gpui::test]
    fn what_a_note_said_leaves_with_it(cx: &mut TestAppContext) {
        let ways: [fn(&Desk, &mut TestAppContext); 3] = [
            |_, cx| after(8000, cx),
            |desk, cx| desk.show(working(), cx),
            |desk, cx| {
                let bar = desk.window(cx);
                bar.update(cx, |_, _, cx| cx.emit(BarEvent::Dismissed))
                    .unwrap();
                cx.run_until_parked();
                desk.press(1, cx);
            },
        ];
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        for (at, way) in ways.into_iter().enumerate() {
            hear(&desk, open(), cx);
            hear(&desk, says("where"), cx);
            hear(&desk, Moment::Over("where is it".to_string().into()), cx);
            hear(&desk, open(), cx);
            answer_about_something(&desk, cx);
            way(&desk, cx);
            assert_eq!(note(&desk, cx), (false, false), "{at}");
            hear(&desk, open(), cx);
            hear(&desk, says("copy that"), cx);
            hear(&desk, Moment::Over("copy that".to_string().into()), cx);
            let last = desk.engine.submitted.borrow().last().cloned();
            assert_eq!(last.as_deref(), Some("copy that"), "{at}");
        }
    }

    fn numbers(desk: &Desk, cx: &mut TestAppContext) -> Entity<Numbers> {
        let numbers = |overlay: &Overlay, _: &App| overlay.numbers.clone();
        let numbers = desk.overlay.read_with(cx, numbers);
        numbers.update(cx, |it, _| it.system = crate::note::tests::system());
        numbers
    }

    fn numbered() -> Scene {
        Scene::Numbers(vec![crate::note::tests::ABOUT; 3])
    }

    #[gpui::test]
    fn numbers_stay_until_the_next_command_and_the_bar_with_them(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let numbers = numbers(&desk, cx);
        let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx));
        desk.show(numbered(), cx);
        assert_eq!(shown(cx), [1, 2, 3]);
        assert_eq!(
            desk.state(cx),
            State::Watching,
            "the app keeps its keyboard"
        );
        cx.executor().advance_clock(Duration::from_secs(50));
        cx.run_until_parked();
        assert_eq!(shown(cx).len(), 3);
        assert_eq!(desk.state(cx), State::Watching);
        desk.show(working(), cx);
        assert!(shown(cx).is_empty());
    }

    #[gpui::test]
    fn numbers_leave_by_themselves_with_a_click_and_with_the_bar(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let numbers = numbers(&desk, cx);
        let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx).len());
        desk.show(numbered(), cx);
        cx.executor()
            .advance_clock(numbers::STAY + Duration::from_secs(1));
        cx.run_until_parked();
        assert_eq!(shown(cx), 0);
        cx.executor().advance_clock(DONE_STAYS);
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
        assert_eq!(desk.engine.forgotten.get(), 1);

        desk.show(numbered(), cx);
        assert_eq!(shown(cx), 3);
        crate::note::tests::touch();
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert_eq!(shown(cx), 0, "they would stand on something else");
        assert_eq!(desk.engine.forgotten.get(), 2);
        let is_empty = desk
            .window(cx)
            .read_with(cx, |bar, _| bar.scene().is_none());
        assert!(is_empty.unwrap());

        desk.show(numbered(), cx);
        assert_eq!(shown(cx), 3);
        let bar = desk.window(cx);
        bar.update(cx, |_, _, cx| cx.emit(BarEvent::Dismissed))
            .unwrap();
        cx.run_until_parked();
        assert_eq!((shown(cx), desk.state(cx)), (0, State::Hidden));
        assert_eq!(desk.engine.forgotten.get(), 3);
    }

    fn after(milliseconds: u64, cx: &mut TestAppContext) {
        cx.executor()
            .advance_clock(Duration::from_millis(milliseconds));
        cx.run_until_parked();
    }

    /// The keys of the bar are the way to say a number for whoever does not listen all the time. The first of them goes down
    /// before the bar hears of it.
    #[gpui::test]
    fn numbers_stay_while_the_keys_are_held_to_say_one(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let numbers = numbers(&desk, cx);
        let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx).len());
        desk.show(numbered(), cx);
        crate::note::tests::touch();
        after(200, cx);
        crate::note::tests::touch();
        desk.press(1, cx);
        after(250, cx);
        assert!(hear(&desk, Moment::Starting, cx));
        after(3000, cx);
        assert!(hear(&desk, says("click"), cx));
        // They let go.
        crate::note::tests::touch();
        after(2000, cx);
        assert_eq!((shown(cx), desk.engine.forgotten.get()), (3, 0));
        assert!(hear(&desk, Moment::Over("click 7".to_string().into()), cx));
        let submitted = desk.engine.submitted.borrow().last().cloned();
        assert_eq!(submitted.as_deref(), Some("click 7"));
        assert_eq!(desk.engine.forgotten.get(), 0);
    }

    #[gpui::test]
    fn numbers_stay_while_one_is_typed(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let numbers = numbers(&desk, cx);
        let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx).len());
        desk.show(numbered(), cx);
        // The minute begins again with every key for the bar.
        after(50_000, cx);
        desk.press(1, cx);
        crate::note::tests::touch();
        after(50_000, cx);
        desk.keys("7", cx);
        crate::note::tests::touch();
        after(2000, cx);
        assert_eq!((shown(cx), desk.engine.forgotten.get()), (3, 0));
        desk.keys("enter", cx);
        assert_eq!(desk.engine.submitted.borrow().last().unwrap(), "7");
        assert_eq!(desk.engine.forgotten.get(), 0);
    }

    /// Where the system tells the wheel from the keys. What the numbers stood on is somewhere else then.
    #[gpui::test]
    fn numbers_leave_when_somebody_scrolls_with_the_bar_in_use(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let numbers = numbers(&desk, cx);
        desk.show(numbered(), cx);
        desk.press(1, cx);
        after(1000, cx);
        let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx).len());
        assert_eq!((shown(cx), desk.engine.forgotten.get()), (3, 0));
        crate::note::tests::scroll();
        after(200, cx);
        assert_eq!((shown(cx), desk.engine.forgotten.get()), (0, 1));
    }

    /// A minute is long enough for that as well, and nothing keeps numbers on the screen for ever.
    #[gpui::test]
    fn numbers_leave_when_the_bar_is_left_alone_or_closed(cx: &mut TestAppContext) {
        let ways: [fn(&Desk, &mut TestAppContext); 4] = [
            |_, cx| after(61_000, cx),
            |desk, cx| {
                desk.press(1, cx);
                after(1000, cx);
            },
            // They click somewhere else.
            |desk, cx| {
                let bar = desk.window(cx);
                bar.update(cx, |_, _, cx| cx.emit(BarEvent::KeyboardLost))
                    .unwrap();
                after(1000, cx);
            },
            |desk, cx| {
                desk.keys("escape", cx);
                after(1000, cx);
            },
        ];
        for (way, leaves) in ways.into_iter().enumerate() {
            let desk = Desk::new(Ok(()), cx);
            desk.submit(cx);
            let numbers = numbers(&desk, cx);
            let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx).len());
            desk.show(numbered(), cx);
            desk.press(1, cx);
            after(3000, cx);
            assert_eq!(shown(cx), 3, "{way}");
            leaves(&desk, cx);
            assert_eq!((shown(cx), desk.engine.forgotten.get()), (0, 1), "{way}");
            cx.update(|cx| {
                let all = cx.windows().into_iter();
                all.for_each(|it| {
                    it.update(cx, |_, window, _| window.remove_window())
                        .unwrap()
                });
            });
        }
    }

    /// What the person does in between is over, and only the next touch counts.
    #[gpui::test]
    fn after_a_click_on_the_microphone_the_numbers_are_still_there(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let numbers = numbers(&desk, cx);
        let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx).len());
        desk.show(numbered(), cx);
        crate::note::tests::touch();
        after(450, cx);
        let bar = desk.window(cx);
        bar.update(cx, |_, _, cx| cx.emit(BarEvent::Listen(true)))
            .unwrap();
        after(5000, cx);
        assert_eq!((shown(cx), desk.engine.forgotten.get()), (3, 0));
        // This one could be for the bar again.
        crate::note::tests::touch();
        after(350, cx);
        assert_eq!((shown(cx), desk.engine.forgotten.get()), (3, 0));
        after(1000, cx);
        assert_eq!((shown(cx), desk.engine.forgotten.get()), (0, 1));
    }

    #[gpui::test]
    fn without_room_for_a_note_the_bar_says_it(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.overlay.update(cx, |overlay, cx| {
            overlay
                .notes
                .update(cx, |notes, _| notes.system.displays = Vec::new);
        });
        let about = Some(crate::note::tests::ABOUT);
        let scene = Scene::Answer {
            title: "Here".into(),
            text: String::new(),
            about,
            it: It::Answer,
        };
        desk.show(scene, cx);
        assert_eq!(note(&desk, cx), (false, false));
        assert_eq!(desk.state(cx), State::Watching);
    }

    #[gpui::test]
    fn a_short_answer_leaves_soon(cx: &mut TestAppContext) {
        an_answer_leaves(5, 5, 10, cx);
    }

    #[gpui::test]
    fn a_long_answer_stays_until_it_can_have_been_read(cx: &mut TestAppContext) {
        an_answer_leaves(100, 30, 60, cx);
    }

    /// Nobody waits an hour for the text of a whole page.
    #[gpui::test]
    fn no_answer_stays_for_longer_than_a_minute(cx: &mut TestAppContext) {
        an_answer_leaves(3000, 55, 65, cx);
    }

    /// The switch in the settings is only about listening from the start.
    #[gpui::test]
    fn a_click_on_the_microphone_needs_no_switch(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        let wanted = wishes(&desk, cx);
        desk.press(1, cx);
        wanted.borrow_mut().clear();
        let click = |on| {
            move |_: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                cx.emit(BarEvent::Listen(on));
            }
        };
        desk.window(cx).update(cx, click(true)).unwrap();
        cx.run_until_parked();
        assert_eq!(*wanted.borrow(), [Listens::Asked]);
        assert!(hear(&desk, open(), cx));
        desk.window(cx).update(cx, click(false)).unwrap();
        cx.run_until_parked();
        assert_eq!(*wanted.borrow(), [Listens::Asked, Listens::Not]);
        assert_eq!(desk.state(cx), State::Typing, "they can go on typing");
    }

    /// Nothing but the name is needed, also for whoever does not want the bar to listen each time that it opens.
    #[gpui::test]
    fn its_name_opens_the_bar_and_it_listens(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        let wanted = wishes(&desk, cx);
        assert!(hear(&desk, Moment::Called, cx), "it goes on");
        assert_eq!(*wanted.borrow(), [Listens::Called]);
        assert!(hear(&desk, open(), cx));
        assert!(hear(&desk, says("open the browser"), cx));
    }

    /// It may be a mistake, and the person may be typing a password into another app right now.
    #[gpui::test]
    fn its_name_never_takes_the_keyboard(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        hear(&desk, Moment::Called, cx);
        assert_eq!(desk.state(cx), State::Watching);
    }

    #[gpui::test]
    fn its_name_leaves_the_keyboard_with_whoever_types_in_the_bar(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        desk.press(1, cx);
        hear(&desk, Moment::Called, cx);
        assert_eq!(desk.state(cx), State::Typing);
    }

    #[gpui::test]
    fn a_bar_that_was_called_by_mistake_leaves_again(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        hear(&desk, Moment::Called, cx);
        hear(&desk, open(), cx);
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Watching, "it still listens");
        assert!(!hear(&desk, Moment::Quiet, cx));
        let why = String::new();
        hear(&desk, Moment::Closed { why, pauses: false }, cx);
        cx.executor().advance_clock(Duration::from_secs(10));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
    }

    /// Or a television would always be listened to for a whole minute.
    #[gpui::test]
    fn after_a_call_it_only_goes_on_for_a_task(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        hear(&desk, Moment::Called, cx);
        hear(&desk, open(), cx);
        hear(&desk, says("open"), cx);
        let words = "open the attic".to_string();
        hear(&desk, Moment::Over(words.into()), cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        cx.executor().advance_clock(Duration::from_secs(300));
        assert!(hear(&desk, Moment::Quiet, cx));
        desk.engine.works.set(false);
        desk.show(done(), cx);
        assert!(hear(&desk, Moment::Quiet, cx), "they may go on after it");
        cx.executor().advance_clock(Duration::from_secs(10));
        assert!(!hear(&desk, Moment::Quiet, cx));
        assert!(!desk.overlay.read_with(cx, |it, _| it.listened()));
        // Whoever clicks on the microphone is there.
        desk.overlay.update(cx, |_, cx| cx.emit(Listens::Asked));
        hear(&desk, open(), cx);
        assert!(hear(&desk, Moment::Quiet, cx));
        assert!(desk.overlay.read_with(cx, |it, _| it.listened()));
    }

    #[gpui::test]
    fn while_another_openctrl_starts_this_one_has_no_name(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        let wanted = wishes(&desk, cx);
        let lets_go = |lets_go, cx: &mut TestAppContext| {
            desk.overlay
                .update(cx, |overlay, cx| overlay.lets_go(lets_go, cx));
        };
        lets_go(true, cx);
        assert!(!hear(&desk, Moment::Called, cx));
        assert_eq!(*wanted.borrow(), [Listens::Not]);
        lets_go(false, cx);
        assert!(hear(&desk, Moment::Called, cx));
    }

    /// It stays where it is, with its Stop button, and hears "stop".
    #[gpui::test]
    fn its_name_during_a_task_only_makes_it_listen(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        let wanted = wishes(&desk, cx);
        desk.submit(cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        let before = desk.state(cx);
        wanted.borrow_mut().clear();
        assert!(hear(&desk, Moment::Called, cx));
        assert_eq!(desk.state(cx), before);
        assert_eq!(*wanted.borrow(), [Listens::Called]);
        assert!(hear(&desk, open(), cx));
    }

    /// During a call nothing is even recognized if there is nothing to stop.
    #[gpui::test]
    fn a_stop_means_something_during_a_task_and_a_question(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let can_stop = |cx: &mut TestAppContext| desk.overlay.read_with(cx, Overlay::can_stop);
        assert!(!can_stop(cx));
        desk.submit(cx);
        desk.show(question(), cx);
        assert!(
            can_stop(cx),
            "the question which app to open comes before any task"
        );
        desk.show(done(), cx);
        assert!(!can_stop(cx));
        desk.engine.works.set(true);
        assert!(can_stop(cx));
    }

    /// The question that follows can be answered.
    #[gpui::test]
    fn that_is_all_ends_the_listening_with_the_task(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let wanted = wishes(&desk, cx);
        desk.submit(cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        wanted.borrow_mut().clear(); // the first command was typed
        let over = Moment::Over("That's all.".into());
        for moment in [open(), says("That's"), over, open()] {
            assert!(hear(&desk, moment, cx));
        }
        desk.show(question(), cx);
        assert!(!wanted.borrow().contains(&Listens::Not));
        assert!(hear(&desk, open(), cx));
        desk.engine.works.set(false);
        desk.show(done(), cx);
        assert_eq!(wanted.borrow().last(), Some(&Listens::Not));
    }

    #[gpui::test]
    fn the_bar_listens_from_opening_to_closing(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let wanted = wishes(&desk, cx);
        desk.press(1, cx);
        assert_eq!(*wanted.borrow(), [ON]);
        assert!(hear(&desk, open(), cx));
        desk.press(1, cx);
        assert_eq!(*wanted.borrow(), [ON, OFF]);
        assert!(!hear(&desk, open(), cx), "nobody can see it");
        desk.press(1, cx);
        desk.keys("escape", cx);
        assert_eq!(*wanted.borrow(), [ON, OFF, ON, OFF]);
        // Holding the keys is something else, and needs the microphone for itself.
        assert!(hear(&desk, Moment::Starting, cx));
        assert_eq!(wanted.borrow().len(), 4);
    }

    #[gpui::test]
    fn the_bar_stays_for_the_next_sentence_until_it_is_quiet(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        hear(&desk, open(), cx);
        hear(&desk, says("open"), cx);
        let words = "open the attic".to_string();
        hear(&desk, Moment::Over(words.into()), cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        assert!(hear(&desk, open(), cx));
        assert!(
            hear(&desk, Moment::Quiet, cx),
            "a long task may need a word"
        );
        desk.engine.works.set(false);
        desk.show(done(), cx);
        cx.executor().advance_clock(Duration::from_secs(30));
        cx.run_until_parked();
        assert_ne!(desk.state(cx), State::Hidden);
        assert!(
            hear(&desk, Moment::Quiet, cx),
            "nobody spoke while the task ran, and they are still reading"
        );
        cx.executor().advance_clock(Duration::from_secs(60));
        assert!(!hear(&desk, Moment::Quiet, cx));
        let why = String::new();
        assert!(hear(&desk, Moment::Closed { why, pauses: false }, cx));
        cx.executor().advance_clock(Duration::from_secs(10));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
    }

    /// A headset that drops out for a moment, just after something was done.
    #[gpui::test]
    fn the_bar_waits_together_with_the_listening(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let wanted = wishes(&desk, cx);
        let closed = |pauses| Moment::Closed {
            why: "The microphone is gone.".into(),
            pauses,
        };
        desk.submit(cx);
        wanted.borrow_mut().clear();
        hear(&desk, open(), cx);
        desk.show(done(), cx);
        hear(&desk, closed(true), cx);
        after(30_000, cx);
        assert_eq!(desk.state(cx), State::Watching);
        assert!(wanted.borrow().is_empty());
        hear(&desk, closed(false), cx);
        after(2_000, cx);
        assert_eq!(desk.state(cx), State::Hidden);
        assert_eq!(*wanted.borrow(), [OFF]);
    }

    /// The bar stays below a note only to listen, and that goes on in a moment.
    #[gpui::test]
    fn the_bar_waits_beside_a_note_as_well(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        for (pauses, state) in [(true, State::Watching), (false, State::Hidden)] {
            desk.press(1, cx);
            hear(&desk, open(), cx);
            hear(&desk, says("where"), cx);
            hear(&desk, Moment::Over("where is it".to_string().into()), cx);
            let why = String::new();
            hear(&desk, Moment::Closed { why, pauses }, cx);
            answer_about_something(&desk, cx);
            assert!(note(&desk, cx).0, "{pauses}");
            assert_eq!(desk.state(cx), state, "{pauses}");
            desk.press(1, cx);
        }
    }

    /// The computer locks itself in the evening. Nobody expects a microphone that is on as soon as they unlock it the next day.
    #[gpui::test]
    fn the_bar_does_not_wait_all_night(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        hear(&desk, open(), cx);
        desk.show(done(), cx);
        let why = String::new();
        hear(&desk, Moment::Closed { why, pauses: true }, cx);
        let bar = desk.window(cx);
        bar.update(cx, |bar, _, _| bar.waits_since(Duration::from_secs(290)))
            .unwrap();
        after(10_000, cx);
        assert_eq!(desk.state(cx), State::Watching);
        bar.update(cx, |bar, _, _| bar.waits_since(Duration::from_secs(301)))
            .unwrap();
        after(2_000, cx);
        assert_eq!(desk.state(cx), State::Hidden);
    }

    #[gpui::test]
    fn the_keys_turn_listening_on_and_off_while_a_task_runs(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let wanted = wishes(&desk, cx);
        desk.press(1, cx);
        desk.submit(cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        wanted.borrow_mut().clear();
        desk.press(1, cx);
        assert_eq!(*wanted.borrow(), [ON]);
        hear(&desk, open(), cx);
        desk.press(1, cx);
        assert_eq!(*wanted.borrow(), [ON, OFF]);
        assert_eq!(desk.state(cx), State::Watching, "the task keeps its place");
    }

    /// It goes on listening while a question waits, and other words than an answer reach the task.
    #[gpui::test]
    fn what_is_said_to_a_question_is_heard(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        desk.submit(cx);
        desk.engine.works.set(true);
        desk.show(working(), cx);
        hear(&desk, open(), cx);
        desk.show(question(), cx);
        assert!(hear(&desk, Moment::Starting, cx));
        assert!(hear(&desk, says("no"), cx));
        assert!(hear(&desk, Moment::Over("no".into()), cx));
        assert!(hear(&desk, open(), cx));
        let engine = &desk.engine;
        assert_eq!(*engine.pressed.borrow(), [Action::Choose(0)]);
        assert!(engine.answered.borrow().is_empty() && engine.added.borrow().is_empty());
        assert_eq!(engine.submitted.borrow().len(), 1);
        desk.show(question(), cx);
        assert!(hear(&desk, Moment::Starting, cx));
        assert!(hear(&desk, says("no, the attic"), cx));
        let words = "no, the attic".to_string();
        assert!(hear(&desk, Moment::Over(words.into()), cx));
        assert_eq!(*engine.added.borrow(), ["no, the attic"]);
    }

    #[gpui::test]
    fn typing_turns_listening_off(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let wanted = wishes(&desk, cx);
        desk.press(1, cx);
        hear(&desk, open(), cx);
        desk.keys("x", cx);
        assert_eq!(*wanted.borrow(), [ON, OFF]);
        assert_eq!(desk.state(cx), State::Typing);
    }

    /// From the first start. Return is left to the person.
    #[gpui::test]
    fn the_bar_can_open_with_words_to_try(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.overlay.update(cx, |overlay, cx| {
            overlay.open_with("open calculator".into(), cx);
        });
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Typing);
        assert!(desk.engine.submitted.borrow().is_empty());
        desk.keys("up enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open calculator"]);
        desk.press(1, cx);
        desk.press(1, cx);
        desk.keys("x enter", cx);
        assert_eq!(desk.engine.submitted.borrow()[1..], ["x"], "only once");
    }

    #[gpui::test]
    fn news_reach_the_bar_whether_it_is_there_yet_or_not(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let news = |version: &str| Some(News::Ready(version.into()));
        desk.overlay
            .update(cx, |overlay, cx| overlay.tell(news("0.1.1"), cx));
        cx.run_until_parked();
        let shown = |cx: &mut TestAppContext| {
            let window = desk.window(cx);
            window.update(cx, |bar, _, _| bar.news().cloned()).unwrap()
        };
        assert_eq!(shown(cx), news("0.1.1"));
        desk.overlay
            .update(cx, |overlay, cx| overlay.tell(news("0.1.2"), cx));
        assert_eq!(shown(cx), news("0.1.2"));
        assert_eq!(
            desk.state(cx),
            State::Hidden,
            "nobody is interrupted for it"
        );
    }

    /// They may have no hand to open it with.
    #[gpui::test]
    fn after_an_update_the_bar_comes_back_to_whoever_spoke_to_it(cx: &mut TestAppContext) {
        for (back, expected) in [
            (Back::Updated("0.1.1".into()), Some("0.1.1")),
            (Back::NotUpdated, None),
            (Back::AfterAFault, Some("started again.")),
            (Back::BrokeOff, Some("not finished")),
        ] {
            let desk = Desk::with(by_click(), Ok(()), cx);
            let wanted = wishes(&desk, cx);
            let news = Some(News::Failed("It did not start.".into()));
            desk.overlay.update(cx, |overlay, cx| {
                overlay.come_back(back, true);
                overlay.tell(news.clone().filter(|_| expected.is_none()), cx);
            });
            assert!(
                wanted.borrow().is_empty(),
                "nobody could see yet that it listens"
            );
            cx.run_until_parked();
            assert_eq!(
                desk.state(cx),
                State::Watching,
                "they may be writing elsewhere"
            );
            assert_eq!(*wanted.borrow(), [ON]);
            let bar = desk.window(cx);
            let (scene, card) = bar
                .read_with(cx, |bar, _| (bar.scene().cloned(), bar.news().cloned()))
                .unwrap();
            match expected {
                Some(expected) => assert!(
                    matches!(&scene, Some(Scene::Done { text, .. }) if text.contains(expected)),
                    "{scene:?}"
                ),
                None => assert_eq!((scene, card), (None, news)),
            }
            // It waits for the next words as before.
            assert!(hear(&desk, open(), cx));
            cx.executor().advance_clock(Duration::from_secs(30));
            cx.run_until_parked();
            assert_eq!(desk.state(cx), State::Watching);
            assert!(hear(&desk, says("open"), cx));
            assert!(hear(&desk, Moment::Over("open mail".into()), cx));
            assert_eq!(*desk.engine.submitted.borrow(), ["open mail"]);
            cx.update(|cx| {
                let all = cx.windows().into_iter();
                all.for_each(|it| {
                    it.update(cx, |_, window, _| window.remove_window())
                        .unwrap()
                });
            });
        }
    }

    /// Whoever holds the keys to speak, or types, waits for what they wanted. Their microphone stays off.
    #[gpui::test]
    fn after_a_fault_everybody_hears_that_their_task_broke_off(cx: &mut TestAppContext) {
        let desk = Desk::with(by_click(), Ok(()), cx);
        let wanted = wishes(&desk, cx);
        let come_back = |overlay: &mut Overlay, _: &mut Context<Overlay>| {
            overlay.come_back(Back::BrokeOff, false);
        };
        desk.overlay.update(cx, come_back);
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Watching);
        let bar = desk.window(cx);
        let scene = bar.read_with(cx, |bar, _| bar.scene().cloned()).unwrap();
        let Some(Scene::Done { text, .. }) = scene else {
            panic!("{scene:?}")
        };
        assert!(text.contains("not finished"), "{text}");
        assert!(text.contains("what is done already"), "{text}");
        assert!(
            wanted.borrow().is_empty(),
            "nobody asked for the microphone"
        );
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
    }

    #[test]
    fn the_bar_comes_back_only_to_somebody_who_misses_it() {
        let says = |change: fn(&mut FakeUpdater)| {
            let mut updater = FakeUpdater::default();
            change(&mut updater);
            Back::after(&updater).map(|back| back.says().unwrap_or_default())
        };
        assert_eq!(says(|_| {}), None);
        assert_eq!(says(|it| it.had_a_fault = true), None, "nothing is missing");
        let broke_off = says(|it| (it.had_a_fault, it.broke_off) = (true, true));
        assert!(broke_off.unwrap().contains("not finished"));
        let idle = says(|it| (it.had_a_fault, it.comes_back) = (true, true)).unwrap();
        assert!(
            idle.contains("fault") && !idle.contains("finished"),
            "{idle}"
        );
        let updated = says(|it| it.comes_back = true);
        assert_eq!(updated.unwrap(), "openctrl was updated to 0.1.0");
        let again = says(|it| (it.comes_back, it.was_opened_again) = (true, true));
        assert_eq!(again.unwrap(), "");
    }

    #[gpui::test]
    fn it_is_known_whether_the_person_speaks_to_the_bar(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let listened = |cx: &mut TestAppContext| {
            let read = |overlay: &Overlay, _: &App| overlay.listened();
            desk.overlay.read_with(cx, read)
        };
        desk.press(1, cx);
        assert!(!listened(cx), "speech may not be set up");
        hear(&desk, open(), cx);
        assert!(listened(cx));
        // Nothing was said for a minute, because a new version is loading.
        let why = String::new();
        hear(&desk, Moment::Closed { why, pauses: false }, cx);
        assert!(listened(cx));
        desk.keys("x", cx);
        assert!(!listened(cx), "now they type");
        hear(&desk, open(), cx);
        assert!(listened(cx));
        desk.press(1, cx);
        assert!(!listened(cx), "they have closed the bar");
    }

    #[gpui::test]
    fn settings_from_the_menu_leave_a_question_where_it_is(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.show(question(), cx);
        desk.overlay.update(cx, Overlay::settings_are_in_front);
        cx.run_until_parked();
        assert_ne!(desk.state(cx), State::Hidden);
    }

    /// The voice is needed most where something has to be repaired.
    #[gpui::test]
    fn whoever_asks_for_the_settings_by_voice_is_still_heard(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let wanted = wishes(&desk, cx);
        hear(&desk, open(), cx);
        let refused = Scene::Problem {
            title: "I cannot use the AI that you chose".into(),
            text: String::new(),
            fix: Some(openctrl_core::Fix {
                label: "Open the settings".into(),
                way: openctrl_core::Way::Settings(Part::Ai),
            }),
        };
        desk.show(refused, cx);
        hear(&desk, says("open"), cx);
        let words = "open the settings".to_string();
        hear(&desk, Moment::Over(words.into()), cx);
        desk.overlay.update(cx, Overlay::settings_are_in_front);
        hear(&desk, open(), cx);
        after(30_000, cx);
        assert_eq!(
            desk.state(cx),
            State::Watching,
            "the settings keep the keyboard"
        );
        let is_empty = desk
            .window(cx)
            .read_with(cx, |bar, _| bar.scene().is_none());
        assert!(is_empty.unwrap(), "it would stand in front of them");
        assert!(wanted.borrow().is_empty());
        let why = String::new();
        hear(&desk, Moment::Closed { why, pauses: false }, cx);
        after(2_000, cx);
        assert_eq!(desk.state(cx), State::Hidden);
    }

    /// They come up over the app that the numbers belong to, and nobody has asked the bar for them.
    #[gpui::test]
    fn no_numbers_stay_when_the_settings_come(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        hear(&desk, open(), cx);
        let numbers = numbers(&desk, cx);
        let shown = |cx: &TestAppContext| numbers.read_with(cx, |it, cx| it.shown(cx).len());
        desk.show(numbered(), cx);
        assert_eq!(shown(cx), 3);
        let before = desk.engine.forgotten.get();
        desk.overlay.update(cx, Overlay::settings_are_in_front);
        cx.run_until_parked();
        assert_eq!(shown(cx), 0);
        assert!(desk.engine.forgotten.get() > before);
    }

    /// Nobody could stop it any more.
    #[gpui::test]
    fn a_task_stays_in_the_bar_when_the_settings_come(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.show(working(), cx);
        hear(&desk, open(), cx);
        let words = "open your settings".to_string();
        hear(&desk, Moment::Over(words.into()), cx);
        desk.overlay.update(cx, Overlay::settings_are_in_front);
        cx.run_until_parked();
        let works = |bar: &Bar, _: &gpui::App| matches!(bar.scene(), Some(Scene::Working(_)));
        assert!(desk.window(cx).read_with(cx, works).unwrap());
        after(30_000, cx);
        assert_eq!(desk.state(cx), State::Watching);
    }

    /// Goes to the settings from a problem, comes back and presses Return.
    fn after_a_repair(unfinished: bool, cx: &mut TestAppContext) -> Vec<Action> {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.engine.unfinished.set(unfinished);
        let refused = Scene::Problem {
            title: "Your AI service did not accept the key".into(),
            text: String::new(),
            fix: Some(openctrl_core::Fix {
                label: "Open the settings".into(),
                way: openctrl_core::Way::Settings(Part::Ai),
            }),
        };
        desk.show(refused, cx);
        desk.keys("enter", cx);
        desk.overlay.update(cx, Overlay::settings_are_in_front);
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
        desk.press(1, cx);
        desk.keys("enter", cx);
        desk.engine.pressed.borrow().clone()
    }

    /// Or they would have to say everything again.
    #[gpui::test]
    fn who_repaired_something_finds_the_task_again(cx: &mut TestAppContext) {
        assert_eq!(after_a_repair(true, cx), [Action::Fix]);
    }

    #[gpui::test]
    fn nothing_is_offered_where_no_task_waits(cx: &mut TestAppContext) {
        assert_eq!(after_a_repair(false, cx), []);
    }

    #[gpui::test]
    fn words_to_try_never_come_later_as_a_surprise(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        let try_out = |cx: &mut TestAppContext| {
            desk.overlay.update(cx, |overlay, cx| {
                overlay.open_with("open calculator".into(), cx);
            });
            cx.run_until_parked();
        };
        // The bar is open already.
        desk.press(1, cx);
        try_out(cx);
        desk.keys("up enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open calculator"]);
        // A task runs, so the bar does not open.
        desk.show(working(), cx);
        try_out(cx);
        desk.show(done(), cx);
        desk.press(1, cx);
        desk.keys("x enter", cx);
        assert_eq!(desk.engine.submitted.borrow()[1..], ["x"]);
    }

    #[gpui::test]
    fn a_refused_shortcut_is_shown_and_the_menu_still_opens_the_bar(cx: &mut TestAppContext) {
        let refused = ShortcutError::Refused("in use".into());
        let desk = Desk::new(Err(refused), cx);
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Watching);
        let title = desk
            .window(cx)
            .update(cx, |bar, _, _| match bar.scene() {
                Some(Scene::Problem { title, .. }) => title.clone(),
                _ => String::new(),
            })
            .unwrap();
        assert_eq!(
            title,
            format!("{} is taken", crate::shortcut::name(Keys::AltSpace))
        );

        desk.overlay.update(cx, |overlay, cx| overlay.open(cx));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Typing);
    }

    #[gpui::test]
    fn the_keyboard_goes_back_as_soon_as_a_task_runs(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        assert_eq!(desk.state(cx), State::Typing);
        desk.show(working(), cx);
        assert_eq!(desk.state(cx), State::Watching);
    }

    #[gpui::test]
    fn a_running_task_cannot_be_hidden_with_its_stop_button(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.show(working(), cx);
        desk.press(1, cx);
        desk.keys("escape", cx);
        assert_eq!(desk.state(cx), State::Watching);
    }

    /// Otherwise the task would wait for ten minutes, without a word and without its Stop button.
    #[gpui::test]
    fn a_question_of_a_running_task_cannot_be_hidden(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.engine.works.set(true);
        desk.show(question(), cx);
        let hear = |moment, cx: &mut TestAppContext| {
            let hear = |overlay: &mut Overlay, cx: &mut Context<Overlay>| overlay.hear(moment, cx);
            let seen = desk.overlay.update(cx, hear);
            cx.run_until_parked();
            seen
        };
        for _ in 0..3 {
            desk.press(1, cx);
            assert_ne!(desk.state(cx), State::Hidden);
            desk.overlay.update(cx, Overlay::leave);
            cx.run_until_parked();
            assert_ne!(desk.state(cx), State::Hidden);
        }
        assert!(hear(Moment::Starting, cx), "words can answer it");
        desk.engine.works.set(false);
        desk.show(done(), cx);
        desk.press(2, cx);
        assert_eq!(desk.state(cx), State::Hidden);
    }

    #[gpui::test]
    fn done_goes_away_by_itself_but_a_problem_stays(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.show(done(), cx);
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Watching);
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);

        desk.submit(cx);
        desk.show(problem(), cx);
        cx.executor().advance_clock(Duration::from_secs(600));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Typing);
    }

    /// A coding agent works while the person writes in their own app.
    #[gpui::test]
    fn work_for_others_is_shown_without_taking_the_keyboard(cx: &mut TestAppContext) {
        let (send, visits) = futures::channel::mpsc::unbounded();
        let engine = Rc::new(FakeEngine::default());
        *engine.visits.borrow_mut() = Some(visits);
        let desk = Desk::around(engine, Settings::default(), Ok(()), cx);
        cx.run_until_parked();
        let (show, scenes) = crate::Show::new();
        send.unbounded_send(scenes).unwrap();
        assert!(show.scene(working()));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Watching);
        let shown = |cx: &mut TestAppContext| {
            let scene =
                |bar: &mut Bar, _: &mut gpui::Window, _: &mut Context<Bar>| bar.scene().cloned();
            desk.window(cx).update(cx, scene).unwrap()
        };
        assert_eq!(shown(cx), Some(working()));
        assert!(show.scene(done()));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(6));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);

        // The next one takes its place, also if the first still says something.
        let (second, scenes) = crate::Show::new();
        send.unbounded_send(scenes).unwrap();
        second.scene(working());
        cx.run_until_parked();
        assert!(!show.scene(problem()), "nobody looks at the first any more");
        assert_eq!(shown(cx), Some(working()));
    }

    /// With what a coding agent shows.
    fn around_an_agent(settings: Settings, cx: &mut TestAppContext) -> (Desk, crate::Show) {
        let (send, visits) = futures::channel::mpsc::unbounded();
        let engine = Rc::new(FakeEngine::default());
        *engine.visits.borrow_mut() = Some(visits);
        let (show, scenes) = crate::Show::new();
        send.unbounded_send(scenes).unwrap();
        let desk = Desk::around(engine, settings, Ok(()), cx);
        // Without a window nobody could see it, and the agent would hear that somebody stopped it.
        assert!(desk.engine.visits.borrow().is_some());
        cx.run_until_parked();
        assert!(desk.engine.visits.borrow().is_none());
        (desk, show)
    }

    fn may_it_go_on(by_voice: ByVoice) -> Scene {
        let choice = |label: &str, weight| Choice {
            label: label.into(),
            weight,
        };
        Scene::Question {
            progress: Progress::default(),
            title: "Let “A coding agent” go on?".into(),
            about: String::new(),
            choices: vec![
                choice("Go on", Weight::Main),
                choice("Don’t go on", Weight::No),
            ],
            write: false,
            by_voice,
        }
    }

    /// Nobody has opened the bar for it, and a person who works without their hands cannot click on the microphone.
    #[gpui::test]
    fn whether_an_agent_may_go_on_can_be_answered_without_a_hand(cx: &mut TestAppContext) {
        let (desk, show) = around_an_agent(Settings::default(), cx);
        let wanted = wishes(&desk, cx);
        let shows = |scene: Scene, cx: &mut TestAppContext| {
            assert!(show.scene(scene));
            cx.run_until_parked();
        };
        // An agent must not turn on the microphone with a question of its own, and here only a hand can say yes.
        for other in [question(), may_it_go_on(ByVoice::Never)] {
            shows(other, cx);
            assert!(wanted.borrow().is_empty());
        }
        // The second one is asked in safe mode, before the agent deletes something.
        for (times, asks) in [ByVoice::Plainly, ByVoice::Clearly].into_iter().enumerate() {
            shows(may_it_go_on(asks), cx);
            assert_eq!(wanted.borrow().len(), 2 * times + 1);
            assert_eq!(wanted.borrow().last(), Some(&Listens::WithTheBar));
            assert!(hear(&desk, open(), cx));
            // What they say from now on may be for somebody else.
            shows(working(), cx);
            assert_eq!(wanted.borrow().last(), Some(&Listens::Not));
            hear(
                &desk,
                Moment::Closed {
                    why: String::new(),
                    pauses: false,
                },
                cx,
            );
            shows(working(), cx);
            assert_eq!(wanted.borrow().len(), 2 * times + 2);
        }
    }

    /// Whoever typed the order has no open microphone either.
    #[gpui::test]
    fn what_safe_mode_asks_about_ones_own_task_is_answered_without_a_hand(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        let wanted = wishes(&desk, cx);
        desk.show(may_it_go_on(ByVoice::Clearly), cx);
        assert_eq!(*wanted.borrow(), [Listens::WithTheBar]);
        hear(&desk, open(), cx);
        desk.show(working(), cx);
        assert_eq!(*wanted.borrow(), [Listens::WithTheBar, Listens::Not]);
    }

    /// In safe mode it is asked before the last step, whoever works. "Delete" is a yes, too.
    #[gpui::test]
    fn the_question_before_the_last_step_can_be_answered_without_a_hand(cx: &mut TestAppContext) {
        for (yes, by_voice) in [
            (Weight::Main, ByVoice::Plainly),
            (Weight::Danger, ByVoice::Plainly),
            (Weight::Danger, ByVoice::WithNumber),
        ] {
            let (desk, show) = around_an_agent(Settings::default(), cx);
            let wanted = wishes(&desk, cx);
            let mut scene = may_it_go_on(by_voice);
            if let Scene::Question { choices, .. } = &mut scene {
                choices[0].weight = yes;
            }
            assert!(show.scene(scene));
            cx.run_until_parked();
            assert_eq!(*wanted.borrow(), [Listens::WithTheBar], "{yes:?}");
        }
    }

    #[gpui::test]
    fn the_question_about_an_agent_changes_nothing_for_who_listens_as_they_want(
        cx: &mut TestAppContext,
    ) {
        let (desk, show) = around_an_agent(by_click(), cx);
        let wanted = wishes(&desk, cx);
        for scene in [may_it_go_on(ByVoice::Plainly), working()] {
            assert!(show.scene(scene));
            cx.run_until_parked();
        }
        assert!(wanted.borrow().is_empty(), "they listen only after a click");

        let (desk, show) = around_an_agent(Settings::default(), cx);
        desk.press(1, cx);
        hear(&desk, open(), cx);
        let wanted = wishes(&desk, cx);
        for scene in [may_it_go_on(ByVoice::Plainly), working()] {
            assert!(show.scene(scene));
            cx.run_until_parked();
        }
        assert!(wanted.borrow().is_empty(), "it listened before");
    }

    /// They said something else instead, and go on speaking to openctrl.
    #[gpui::test]
    fn who_gives_an_order_at_the_question_about_an_agent_is_still_heard(cx: &mut TestAppContext) {
        let (desk, show) = around_an_agent(Settings::default(), cx);
        let wanted = wishes(&desk, cx);
        assert!(show.scene(may_it_go_on(ByVoice::Plainly)));
        cx.run_until_parked();
        hear(&desk, open(), cx);
        hear(&desk, says("open mail"), cx);
        hear(&desk, Moment::Over(Wish::spoken("open mail", None)), cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open mail"]);
        desk.show(working(), cx);
        assert_eq!(*wanted.borrow(), [Listens::WithTheBar]);
    }

    #[gpui::test]
    fn the_bar_stays_if_the_person_wants_that(cx: &mut TestAppContext) {
        let settings = Settings {
            keep_visible: true,
            ..Settings::default()
        };
        let desk = Desk::with(settings, Ok(()), cx);
        desk.submit(cx);
        desk.show(done(), cx);
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Watching);
    }

    #[gpui::test]
    fn a_refused_shortcut_leads_to_the_settings(cx: &mut TestAppContext) {
        let desk = Desk::new(Err(ShortcutError::Refused("in use".into())), cx);
        cx.run_until_parked();
        let asked = Rc::new(std::cell::Cell::new(false));
        let seen = asked.clone();
        cx.update(|cx| {
            cx.subscribe(&desk.overlay, move |_, _: &WantsSettings, _| seen.set(true))
                .detach();
        });
        let mut view = gpui::VisualTestContext::from_window(desk.window(cx).into(), cx);
        view.simulate_resize(gpui::size(gpui::px(500.0), gpui::px(400.0))); // the real one grows by itself
        view.run_until_parked();
        let button = view.debug_bounds("Choose different keys").unwrap();
        view.simulate_click(button.center(), gpui::Modifiers::none());
        view.run_until_parked();
        assert!(asked.get());
        // If the bar left first, the app from before would get in front of the settings.
        assert_eq!(desk.state(cx), State::Watching);
        desk.overlay.update(cx, Overlay::settings_are_in_front);
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Hidden);
    }

    #[gpui::test]
    fn typing_again_stops_the_countdown(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.show(done(), cx);
        desk.press(1, cx);
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        assert_eq!(desk.state(cx), State::Typing);
    }

    #[gpui::test]
    fn after_a_problem_return_leads_back_to_the_words(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.submit(cx);
        desk.show(problem(), cx);
        desk.keys("enter", cx);
        assert_eq!(desk.state(cx), State::Typing);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["open", "open"]);
    }

    #[gpui::test]
    fn a_window_that_lost_the_keyboard_takes_it_back_with_the_words(cx: &mut TestAppContext) {
        let desk = Desk::new(Ok(()), cx);
        desk.press(1, cx);
        desk.keys("a b", cx);
        desk.overlay.update(cx, |overlay, cx| {
            overlay.bar_says(&BarEvent::KeyboardLost, cx);
        });
        assert_eq!(desk.state(cx), State::Watching);
        desk.press(1, cx);
        assert_eq!(desk.state(cx), State::Typing);
        desk.keys("c enter", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["abc"]);
    }
}
