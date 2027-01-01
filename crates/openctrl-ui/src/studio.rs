//! Everything with pictures that a person sees besides the bar: the editor, the dark screen on which an area is chosen, and the
//! library. One [`Studio`] belongs to the app, and owns the windows.
//!
//! How a sentence finds its way:
//!
//! 1. While one of its windows is in use, the bar gives every sentence to [`Studio::hear`] first, before it takes it for something
//!    about openctrl itself, for "undo", or for a command. Typed words come the same way, and so do numbers. While the bar shows a
//!    task that runs, [`Studio::hear_beside_task`] takes only what the window can do alone. The rest is for the task.
//! 2. All others go to the engine. What was about pictures comes back as [`Scene::Studio`] and arrives here in [`Studio::opens`].
//! 3. A picture is always taken by the engine. Buttons ask it with [`Studio::takes`].
//!
//! Who does what:
//!
//! - `editor.rs` and its folder open `PhotoWindow`, are its `Host`, keep every picture, and give the sentences to the editor.
//! - `area.rs` lets the person choose an area, and has the bar with the ways to take a picture.
//! - `library.rs` shows all pictures.
//! - `pictures.rs` is what the app does for them: files, clipboard, printer. It blocks, so ask it only through [`Studio::ask`].
//! - `sending.rs` understands who should get a picture, for the editor and for the library.
//! - `stopping.rs` holds back what is on its way out of openctrl.
//! - `as_left.rs` is for a picture that is used without the editor, and lets both windows know what has changed.
//!
//! Each of the three is a part of [`Studio`] with an `impl` of its own and a struct for what it remembers. They call each other only
//! through the functions of this file and those that their comments name. What is said back is one short line: [`Studio::says`],
//! [`Studio::offers`] if it can be taken back, [`Studio::regrets`] if it did not work. The bar shows it, also if it was closed.
//!
//! Pictures need memory only while somebody looks at them. So a part calls [`Studio::window_left`] when its window is gone.

mod area;
mod as_left;
mod editor;
mod library;
mod pictures;
mod sending;
mod stopping;
#[cfg(test)]
pub mod tests;

pub use area::AreaWindow;
pub use library::LibraryWindow;
pub use pictures::{
    Back, Card, Counts, Deletion, Finished, Left, NEWER_STYLES, Pictures, SaveAs, Told,
};

use crate::engine::{Engine, Show};
use crate::home::Preferences;
use crate::on_its_way::Leaving;
use crate::{bar, own, panel, place};
use as_left::AsLeft;
use futures::FutureExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::future::Shared;
use gpui::{App, AppContext, Context, DisplayId, Entity, EventEmitter, PathPromptOptions, Task};
use openctrl_core::album::Id;
use openctrl_core::taking::Take;
use openctrl_core::{Action, ForStudio, Progress, Scene, Wish};
use openctrl_picture::Letters;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How often to look whether the task is over that the bar belongs to.
const LOOK_AGAIN: Duration = Duration::from_millis(500);
const NOT_KNOWN: &str = "The picture is not open any more. Open it, and say “insert it” there.";
const A_FAULT: &str = "This is a fault in openctrl. Say it once more.";

/// Each entry holds the scenes of one thing that the bar shows.
pub type Lines = UnboundedReceiver<UnboundedReceiver<Scene>>;

pub struct Studio {
    pictures: Arc<dyn Pictures>,
    engine: Rc<dyn Engine>,
    preferences: Entity<Preferences>,
    /// As long as somebody needs them. Nothing came of it if there was a fault.
    letters: Option<Shared<Task<Option<Letters>>>>,
    editor: editor::Editing,
    area: area::Choosing,
    library: library::Looking,
    lines: UnboundedSender<UnboundedReceiver<Scene>>,
    /// The other end, until the bar takes it.
    shown: Option<Lines>,
    /// What goes to somebody, into another app, or to the printer.
    leaving: Leaving,
    /// The picture that went to another app last, if the library has it.
    inserted: Option<Id>,
    /// Which part has offered to take back what it did last, and when.
    offered: Option<(Part, SystemTime)>,
    /// Since when the last thing that can be taken back is one of the engine, which the studio did not ask for.
    engine_did: Option<SystemTime>,
    /// openctrl is on its way out.
    has_ended: bool,
}

/// One of its windows is in front now, so the bar makes room for it.
pub struct InFront;

impl EventEmitter<InFront> for Studio {}

/// The three parts, for what only one of them can answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Editor,
    Area,
    Library,
}

/// For the bar. The rest of openctrl needs no more than this.
impl Studio {
    pub fn new(
        pictures: Arc<dyn Pictures>,
        engine: Rc<dyn Engine>,
        preferences: Entity<Preferences>,
    ) -> Studio {
        let (lines, shown) = unbounded();
        Studio {
            pictures,
            engine,
            preferences,
            letters: None,
            editor: editor::Editing::default(),
            area: area::Choosing::default(),
            library: library::Looking::default(),
            lines,
            shown: Some(shown),
            leaving: Leaving::default(),
            inserted: None,
            offered: None,
            engine_did: None,
            has_ended: false,
        }
    }

    /// What the bar shows for the studio. Asked for once, at the start.
    pub fn lines(&mut self) -> Option<Lines> {
        self.shown.take()
    }

    /// What the engine has for it. The bar leaves as soon as it hears that a window is [`InFront`], or shows what the studio says.
    pub fn opens(&mut self, what: ForStudio, cx: &mut Context<Self>) {
        match what {
            ForStudio::Picture { taken, more } => self.edits(taken, more, cx),
            ForStudio::ChooseArea { take, more } => self.chooses_area(take, more, cx),
            ForStudio::Find(find) => self.finds(find, cx),
            ForStudio::Orders(answer) => self.editor_gets(&answer, cx),
            ForStudio::InsertAgain => self.inserts_again(cx),
        }
    }

    /// Whether it was for the window in use, and then it is done or under way. Otherwise the words go on as always: "open the
    /// calculator" means the same everywhere.
    pub fn hear(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        if self.is_stopped(wish, cx) {
            return true;
        }
        match self.in_use(cx) {
            Some(Part::Editor) => self.editor_hears(wish, cx),
            Some(Part::Area) => self.area_hears(wish, cx),
            Some(Part::Library) => self.library_hears(wish, cx),
            None => false,
        }
    }

    /// The same while a task runs, which goes on meanwhile. So nothing is for a window that needs the engine, because that would end
    /// the task. "Stop" and the other short words are for the task, too.
    pub fn hear_beside_task(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let needs_engine = match self.in_use(cx) {
            _ if wish.short().is_some() => true,
            Some(Part::Editor) => self.editor_needs_engine(wish, cx),
            Some(Part::Library) => self.library_needs_engine(wish),
            // The engine takes the picture.
            Some(Part::Area) | None => true,
        };
        !needs_engine && self.hear(wish, cx)
    }

    /// Whether a sentence would be for one of its windows. Then nothing begins before it is over.
    pub fn is_in_use(&self, cx: &mut App) -> bool {
        self.in_use(cx).is_some()
    }

    /// The person pressed a button below something that the studio said. Returns whether it was for the studio, and not for a task
    /// of the engine.
    pub fn press(&mut self, action: Action, cx: &mut Context<Self>) -> bool {
        let Some((part, _)) = self.offered.take_if(|_| action == Action::Undo) else {
            return false;
        };
        match part {
            Part::Editor => self.editor_takes_back(cx),
            Part::Area => self.area_leaves(cx), // the button says "Stop"
            Part::Library => self.library_takes_back(cx),
        }
        true
    }

    /// The engine has done something that can be taken back, such as saving a picture, and "undo that" is about the last thing.
    pub fn engine_did(&mut self) {
        self.engine_did = Some(SystemTime::now());
    }

    /// Everything that is open, as it is now. What comes back is over when it is done, or cannot be done.
    pub fn keeps(&mut self, cx: &mut Context<Self>) -> Task<()> {
        self.editor_keeps(cx)
    }

    /// openctrl is about to end. Nothing that the person did may be lost, and nobody is asked. GPUI waits for 200 milliseconds.
    pub fn ends(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let kept = self.keeps(cx);
        // Whoever quits comes by here twice: first with time enough, and then when the app really ends.
        let is_first = !std::mem::replace(&mut self.has_ended, true);
        let pictures = self.pictures.clone();
        cx.background_spawn(async move {
            if is_first {
                pictures.ends(); // the quick one first
            }
            kept.await;
        })
    }

    /// Whether "undo that" is about the engine, whichever window is in front.
    fn engine_was_last(&self) -> bool {
        self.engine_did.as_ref().is_some_and(bar::is_still_meant)
    }

    fn in_use(&self, cx: &mut App) -> Option<Part> {
        // It lies above everything else.
        if self.area.is_open() {
            return Some(Part::Area);
        }
        let front = own::in_front(cx)?;
        match () {
            () if self.editor.has(front) => Some(Part::Editor),
            () if self.library.has(front) => Some(Part::Library),
            () => None,
        }
    }
}

/// For its three parts.
impl Studio {
    /// Takes a picture, as if the person had said it. `more` is what they have said for the editor already, from
    /// [`ForStudio::ChooseArea`]. A button has nothing of that.
    pub(crate) fn takes(&mut self, take: &Take, more: &str) {
        let show = self.show();
        self.engine.take(take, more, show);
    }

    /// The app in front had no place for it, and by now the person has found one. It goes there as it looks now, because something may
    /// have been hidden in it meanwhile.
    fn inserts_again(&mut self, cx: &mut Context<Self>) {
        if self.editor_inserts_again(cx) {
            return;
        }
        match self.inserted.clone() {
            Some(id) => self.library_inserts(id, cx),
            None => self.regrets("I could not insert it", NOT_KNOWN.into(), cx),
        }
    }

    /// Runs this in the background. A fault in it becomes an error like any other.
    pub(crate) fn ask<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn Pictures) -> Result<T, String> + Send + 'static,
        cx: &App,
    ) -> Task<Result<T, String>> {
        in_background(&self.pictures, work, cx)
    }

    /// The fonts. They are there at once if somebody needed them before, and stay until the last window is closed.
    pub(crate) fn letters(&mut self, cx: &App) -> Shared<Task<Option<Letters>>> {
        if let Some(letters) = &self.letters {
            return letters.clone();
        }
        let loaded = self.ask(|pictures| Ok(pictures.letters()), cx);
        let letters = cx.background_spawn(async move { loaded.await.ok() });
        let letters = letters.shared();
        self.letters = Some(letters.clone());
        letters
    }

    /// The person chooses a file in the window of the system. Nothing if they want none.
    pub(crate) fn chooses_file(button: &'static str, cx: &App) -> Task<Option<PathBuf>> {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(button.into()),
        });
        cx.background_spawn(async move {
            let Ok(Ok(Some(files))) = files.await else {
                return None;
            };
            files.into_iter().next()
        })
    }

    /// Where something goes that the bar shows, also several scenes one after the other: give it to the engine. What was offered before
    /// is no more to be seen, and "undo" is about what comes now.
    pub(crate) fn show(&mut self) -> Show {
        (self.offered, self.engine_did) = (None, None);
        let (show, scenes) = Show::new();
        let _ = self.lines.unbounded_send(scenes); // without a bar, nobody looks any more
        show
    }

    /// One short line, such as "Copied". While a task runs, the bar belongs to that, and this is not worth more than being left out.
    pub(crate) fn says(&mut self, text: impl Into<String>) {
        self.line(text.into(), None);
    }

    /// The same with a button that takes it back. Then `press` comes to this part.
    pub(crate) fn offers(&mut self, text: impl Into<String>, undo: &str, part: Part) {
        self.line(text.into(), Some(undo.into()));
        self.offered = Some((part, SystemTime::now()));
    }

    fn line(&mut self, text: String, undo: Option<String>) {
        self.offered = None; // also if it is not shown
        if !self.engine.is_working() {
            self.show().scene(Scene::Done {
                progress: Progress::default(),
                text,
                undo,
            });
        }
    }

    /// Something did not work. The person has to know that, so it waits until no task needs the bar. `why` says what they can do.
    pub(crate) fn regrets(&mut self, title: &str, why: String, cx: &mut Context<Self>) {
        let problem = Scene::Problem {
            title: title.into(),
            text: why,
            fix: None,
        };
        self.offered = None;
        if !self.engine.is_working() {
            self.show().scene(problem);
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let works = this.read_with(cx, |this, _| this.engine.is_working());
                match works {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(_) => return,
                }
            }
            let _ = this.update(cx, |this, _| this.show().scene(problem));
        })
        .detach();
    }

    /// The window of a part is gone. With the last one, the memory goes.
    pub(crate) fn window_left(&mut self, cx: &App) {
        if self.editor.is_open() || self.area.is_open() || self.library.is_open() {
            return;
        }
        self.letters = None;
        let rests = self.ask(
            |pictures| {
                pictures.rests();
                Ok(())
            },
            cx,
        );
        rests.detach();
    }
}

/// Where a window comes that is about no place on the screen. The bar opens there, too.
fn with_pointer() -> Option<DisplayId> {
    let displays = panel::numbered_displays();
    place::display_at(&displays, panel::pointer()).map(DisplayId::new)
}

/// What [`Studio::ask`] does, for a window: it cannot call the studio while that does something with it.
fn in_background<T: Send + 'static>(
    pictures: &Arc<dyn Pictures>,
    work: impl FnOnce(&dyn Pictures) -> Result<T, String> + Send + 'static,
    cx: &App,
) -> Task<Result<T, String>> {
    let pictures = pictures.clone();
    cx.background_spawn(async move {
        let done = catch_unwind(AssertUnwindSafe(|| work(&*pictures)));
        done.unwrap_or_else(|_| Err(A_FAULT.into()))
    })
}
