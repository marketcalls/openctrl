//! Everything with pictures and videos that a person sees besides the bar: the editor, the window for cutting, the sign of a recording,
//! the dark screen on which an area is chosen, and the library. One [`Studio`] belongs to the app, and owns the windows.
//!
//! How a sentence finds its way:
//!
//! 1. While one of its windows is in use, the bar gives every sentence to [`Studio::hear`] first, before it takes it for something
//!    about openctrl itself, for "undo", or for a command. Typed words come the same way, and so do numbers. While the bar shows a
//!    task that runs, [`Studio::hear_beside_task`] takes only what the window can do alone. The rest is for the task.
//! 2. All others go to the engine. What was about pictures comes back as [`Scene::Studio`] and arrives here in [`Studio::opens`].
//! 3. A picture is always taken by the engine, and a recording always begins there. Buttons ask it with [`Studio::takes`] and
//!    [`Studio::records`].
//! 4. While it records, the few words for that count whatever is in front, see `filming.rs`.
//!
//! Who does what:
//!
//! - `editor.rs` and its folder open `PhotoWindow`, are its `Host`, keep every picture, and give the sentences to the editor.
//! - `area.rs` lets the person choose what is taken or recorded, and has the bar for both.
//! - `library.rs` shows all pictures.
//! - `filming.rs` has the sign of a recording, and offers what came of it.
//! - `cutting.rs` opens `FilmWindow`, is its `Host`, and gives the sentences to it.
//! - `pictures.rs` is what the app does for them: files, clipboard, printer. It blocks, so ask it only through [`Studio::ask`].
//! - `films.rs` is the same for videos: the recorder, the files of a recording, the player. Ask it through [`Studio::ask_films`].
//! - `saving.rs` follows a file that is made of a video, whoever wanted it.
//! - `sending.rs` understands who should get a picture, for the editor and for the library.
//! - `stopping.rs` holds back what is on its way out of openctrl.
//! - `engine_did.rs` knows whether "undo that" is about something of the engine, although a window is in front.
//! - `behind.rs` brings a window back for words that only it can mean, if another app is in front of it by now.
//! - `as_left.rs` is for a picture that is used without the editor, and lets both windows know what has changed.
//!
//! Each of the five is a part of [`Studio`] with an `impl` of its own and a struct for what it remembers. They call each other only
//! through the functions of this file and those that their comments name. What is said back is one short line: [`Studio::says`],
//! [`Studio::offers`] if it can be taken back, [`Studio::offers_one_of`] if something can be done with it, [`Studio::regrets`] if it did
//! not work. The bar shows it, also if it was closed.
//!
//! Pictures need memory only while somebody looks at them. So a part calls [`Studio::window_left`] when its window is gone.

mod area;
mod as_left;
mod behind;
mod beside;
mod cutting;
mod editor;
mod engine_did;
mod filming;
mod films;
mod last;
mod library;
mod pictures;
mod saving;
mod sending;
mod stopping;
#[cfg(test)]
pub mod tests;
mod waiting;

pub use cutting::{Beside, Plays, SAY_AGAIN};
pub use engine_did::Did;
pub use waiting::Shows;
pub(crate) use waiting::Turn;

pub use area::AreaWindow;
#[cfg(feature = "test-support")]
pub use filming::Sign;
pub use films::{Became, Films, Made, May, RunningFilm, SaveFilm, Saving, There, Unfinished};
pub use library::LibraryWindow;
pub use pictures::{
    Back, Card, Counts, Deletion, Finished, Left, NEWER_STYLES, Pictures, SaveAs, Told,
};

use crate::engine::{AboutVideo, Engine, Show};
use crate::home::Preferences;
use crate::on_its_way::Leaving;
use crate::{own, panel, place};
use as_left::AsLeft;
use futures::FutureExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::future::Shared;
use gpui::{App, AppContext, Context, DisplayId, Entity, EventEmitter, PathPromptOptions, Task};
use openctrl_core::album::{Id, Kind};
use openctrl_core::film::Record;
use openctrl_core::preset;
use openctrl_core::short::Short;
use openctrl_core::taking::Take;
use openctrl_core::{Action, ForStudio, Progress, Scene, Wish, about_deciding};
use openctrl_picture::Letters;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

const NOT_KNOWN: &str = "The picture is not open any more. Open it, and say “insert it” there.";
const STOPPED: &str = "Stopped";
const A_FAULT: &str = "This is a fault in openctrl. Say it once more.";

/// Each entry holds the scenes of one thing that the bar shows.
pub type Lines = UnboundedReceiver<UnboundedReceiver<Scene>>;

pub struct Studio {
    pictures: Arc<dyn Pictures>,
    films: Arc<dyn Films>,
    engine: Rc<dyn Engine>,
    preferences: Entity<Preferences>,
    /// As long as somebody needs them. Nothing came of it if there was a fault.
    letters: Option<Shared<Task<Option<Letters>>>>,
    editor: editor::Editing,
    last: last::Row,
    area: area::Choosing,
    library: library::Looking,
    filming: filming::Filming,
    cutting: cutting::Cutting,
    savings: saving::Savings,
    lines: UnboundedSender<UnboundedReceiver<Scene>>,
    /// The other end, until the bar takes it.
    shown: Option<Lines>,
    /// What goes to somebody, into another app, or to the printer.
    leaving: Leaving,
    /// The picture or the video that went to another app last, if the library has it.
    inserted: Option<(Id, Kind)>,
    /// What it has to say as soon as the bar is free.
    waiting: waiting::Waiting,
    /// Which part has offered to take back what it did last, and when.
    offered: Option<(Part, SystemTime)>,
    /// Which part gets the button that the person presses below [`Scene::Offer`].
    chooses: Option<Part>,
    /// Where the person worked last, if it was the editor or the window for cutting.
    worked_in: Option<behind::WorkedIn>,
    /// The last thing that can be taken back, if it is one of the engine, which the studio did not ask for.
    engine_did: Option<engine_did::EngineDid>,
    /// openctrl is on its way out.
    has_ended: bool,
}

/// For the line below what a task shows.
pub struct SaysBeside(pub String);

impl EventEmitter<SaysBeside> for Studio {}

/// One of its windows is in front now, so the bar makes room for it.
pub struct InFront;

impl EventEmitter<InFront> for Studio {}

/// For what only one of them can answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Editor,
    Area,
    Library,
    Filming,
    Cutting,
    Saving,
}

/// For the bar. The rest of openctrl needs no more than this.
impl Studio {
    pub fn new(
        pictures: Arc<dyn Pictures>,
        films: Arc<dyn Films>,
        engine: Rc<dyn Engine>,
        preferences: Entity<Preferences>,
    ) -> Studio {
        let (lines, shown) = unbounded();
        Studio {
            pictures,
            films,
            engine,
            preferences,
            letters: None,
            editor: editor::Editing::default(),
            last: last::Row::default(),
            area: area::Choosing::default(),
            library: library::Looking::default(),
            filming: filming::Filming::default(),
            cutting: cutting::Cutting::default(),
            savings: saving::Savings::default(),
            lines,
            shown: Some(shown),
            leaving: Leaving::default(),
            inserted: None,
            waiting: waiting::Waiting::default(),
            offered: None,
            chooses: None,
            worked_in: None,
            engine_did: None,
            has_ended: false,
        }
    }

    /// Once, as soon as the bar shows what it says: from now on recordings can begin, and the person hears what openctrl did not finish
    /// the last time.
    pub fn starts(&mut self, cx: &mut Context<Self>) {
        self.watches_recordings(cx);
        self.tells_what_is_unfinished(cx);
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
            // The sign is there already, and the app from before comes back in front of it.
            ForStudio::Records => cx.emit(InFront),
            ForStudio::ChooseAreaOfVideo(record) => self.chooses_area_of_video(record, cx),
            ForStudio::Cut(id) => self.cuts(id, cx),
            ForStudio::OrdersForVideo(answer) => self.cutting_gets(&answer, cx),
        }
    }

    /// Whether it was for the window in use, and then it is done or under way. Otherwise the words go on as always: "open the
    /// calculator" means the same everywhere.
    pub fn hear(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        // "Stop" is for all that goes on, so one does not keep it from the other.
        let is_stopped = self.is_stopped(wish, cx);
        if self.filming_hears(wish, cx) || is_stopped || self.last_video_hears(wish, cx) {
            return true;
        }
        if !self.engine.is_working() {
            self.filming.last.is_alone();
        }
        let is_heard = match self.window_for(wish, cx) {
            _ if self.is_about_the_engine(wish, cx) => false,
            Some(Part::Editor | Part::Cutting) if self.is_for_openctrl_itself(wish, cx) => false,
            Some(Part::Editor) => self.editor_hears(wish, cx),
            Some(Part::Area) => self.area_hears(wish, cx),
            Some(Part::Library) => self.library_hears(wish, cx),
            Some(Part::Cutting) => self.cutting_hears(wish, cx),
            Some(Part::Filming | Part::Saving) | None => false,
        };
        let is_heard = is_heard || self.savings_hear(wish);
        if !is_heard {
            self.is_for_the_engine(cx);
        }
        is_heard
    }

    /// How openctrl decides, and the names that the person gave to ways of taking a picture. The engine knows both, and an AI that only
    /// knows the picture or the video can do nothing with them. The library leaves them alone by itself.
    fn is_for_openctrl_itself(&self, wish: &Wish, cx: &App) -> bool {
        let presets = &self.preferences.read(cx).settings().presets;
        let names_a_way = |text: &String| match preset::read(text, presets) {
            // Otherwise it is the name of a look: "keep this as my soft style".
            Some(preset::Said::Keep(name)) => {
                preset::names_one(&name) || preset::names_a_sound(&name)
            }
            said => said.is_some() || preset::forgets_an_unknown_one(text, presets).is_some(),
        };
        about_deciding(wish).is_some_and(|about| !about.is_a_guess())
            || std::iter::once(&wish.words)
                .chain(&wish.english)
                .any(names_a_way)
    }

    /// It may put the last picture on a slide, and would wait for the next pause of the person.
    fn is_for_the_engine(&mut self, cx: &mut Context<Self>) {
        self.editor_keeps_first(cx).detach();
    }

    /// The person began to speak then. What plays here becomes silent, so that they are heard, and "here" is where they were at that
    /// moment. It may be called more than once for the same words.
    ///
    /// Whoever calls it has to know that it was the person, such as by a key. For what the microphone heard while it played there is
    /// [`Studio::speaks_beside`].
    pub fn speaks_since(&mut self, began: Instant, cx: &mut Context<Self>) {
        self.cutting_listens(began, cx);
    }

    /// What they said has found its way, or it was nothing but a noise. Whoever speaks beside the video only takes a breath.
    pub fn speaks_no_more(&mut self, cx: &mut Context<Self>) {
        if !self.waits_for_the_rest() {
            self.cutting_listens_no_more(cx);
        }
    }

    /// The microphone is off, or belongs to a call. So nobody tells any more what they wanted to say.
    pub fn hears_no_more(&mut self, cx: &mut Context<Self>) {
        self.forgets_who_speaks();
        self.cutting_listens_no_more(cx);
    }

    /// The same while a task runs, which goes on meanwhile. So nothing is for a window that needs the engine, because that would end
    /// the task. The short words are for the task as well, and "stop recording" is not.
    pub fn hear_beside_task(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        if self.is_pause_of_video(wish, cx) {
            return self.cutting_hears(wish, cx);
        }
        if self.recording_hears_beside_task(wish, cx) || wish.short().is_some() {
            return wish.short().is_none();
        }
        if self.last_video_hears(wish, cx) {
            return true;
        }
        let needs_engine = match self.window_for(wish, cx) {
            Some(Part::Editor) => self.editor_needs_engine(wish, cx),
            Some(Part::Library) => self.library_needs_engine(wish),
            Some(Part::Cutting) => self.cutting_needs_engine(wish, cx),
            // The engine takes the picture.
            Some(Part::Area | Part::Filming | Part::Saving) | None => true,
        };
        let is_heard = !needs_engine && self.hear(wish, cx) || self.begins_beside_task(wish, cx);
        if !is_heard {
            self.is_for_the_engine(cx);
        }
        is_heard
    }

    /// Whether it was only for the recording. "Stop", "pause" and "go on" do not say what they are for. So they are for all that goes on,
    /// and nobody has to say them twice.
    pub fn recording_hears_beside_task(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        if wish.short().is_none() {
            return self.filming_hears(wish, cx);
        }
        if !self.engine.is_working() {
            return false; // it is over by now, and then the same words come to `hear`
        }
        if wish.short() == Some(Short::Stop) {
            self.is_stopped(wish, cx);
        }
        self.recording_hears_short(wish, cx);
        false
    }

    /// Whether a sentence would be for one of its windows. Then nothing begins before it is over.
    pub fn is_in_use(&self, cx: &mut App) -> bool {
        self.in_use(cx).is_some()
    }

    /// The person pressed a button below something that the studio said. Returns whether it was for the studio, and not for a task
    /// of the engine.
    pub fn press(&mut self, action: Action, cx: &mut Context<Self>) -> bool {
        if let Action::Choose(button) = action
            && let Some(part) = self.chooses.take()
        {
            if part == Part::Filming {
                self.filming_presses(button, cx);
            }
            return true;
        }
        let Some((part, _)) = self.offered.take_if(|_| action == Action::Undo) else {
            return false;
        };
        match part {
            Part::Editor => self.editor_takes_back(cx),
            Part::Area => self.area_leaves(cx), // the button says "Stop"
            Part::Library => self.library_takes_back(cx),
            Part::Filming => self.filming_takes_back(cx),
            Part::Cutting => self.cutting_takes_back(cx),
            Part::Saving => self.savings_stop(), // the button says "Stop", too
        }
        true
    }

    /// Whether the button of the last line still does something.
    pub fn can_take_back(&self) -> bool {
        self.offered.is_some()
    }

    /// The screen of a test, whatever this computer has.
    #[cfg(feature = "test-support")]
    pub fn stands_on(
        &mut self,
        displays: fn() -> Vec<crate::place::Display>,
        pointer: fn() -> gpui::Point<gpui::Pixels>,
    ) {
        self.area.stands_on(displays, pointer);
        self.filming.stands_on(displays, pointer);
    }

    /// Whether something goes on that would be lost or cut short if openctrl ended now: a recording, or a file that is made of one.
    pub fn is_at_work(&self) -> bool {
        self.is_recording() || self.savings.is_any()
    }

    /// Everything that is open, as it is now. What comes back is over when it is done, or cannot be done. A recording ends and is kept,
    /// and what is half saved stops.
    pub fn keeps(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let kept = self.editor_keeps(cx);
        let videos = self.videos_keep_first(cx);
        let films = self.films.clone();
        cx.background_spawn(async move {
            kept.await;
            videos.await;
            let _ = caught(|| {
                films.ends();
                Ok(())
            });
        })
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

    fn in_use(&self, cx: &mut App) -> Option<Part> {
        // It lies above everything else.
        if self.area.is_open() {
            return Some(Part::Area);
        }
        let front = own::in_front(cx)?;
        match () {
            () if self.editor.has(front) => Some(Part::Editor),
            () if self.library.has(front) => Some(Part::Library),
            () if self.cutting.has(front) => Some(Part::Cutting),
            () => None,
        }
    }
}

/// For its five parts.
impl Studio {
    /// Takes a picture, as if the person had said it. `more` is what they have said for the editor already, from
    /// [`ForStudio::ChooseArea`]. A button has nothing of that.
    pub(crate) fn takes(&mut self, take: &Take, more: &str) {
        let show = self.show();
        self.engine.take(take, more, show);
    }

    /// Records, as if the person had said it. Only for a click or a word of theirs.
    pub(crate) fn records(&mut self, record: Record) {
        let show = self.show();
        self.engine.video(AboutVideo::Record(record), show);
    }

    /// The app in front had no place for it, and by now the person has found one. It goes there as it looks now, because something may
    /// have been hidden in it meanwhile.
    fn inserts_again(&mut self, cx: &mut Context<Self>) {
        if self.editor_inserts_again(cx) {
            return;
        }
        match self.inserted.clone() {
            Some((id, Kind::Video)) => self.hands_over_video(None, id, cx),
            Some((id, _)) => self.library_inserts(id, cx),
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

    /// The same for videos.
    pub(crate) fn ask_films<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn Films) -> Result<T, String> + Send + 'static,
        cx: &App,
    ) -> Task<Result<T, String>> {
        let films = self.films.clone();
        runs(move || work(&*films), cx)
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
        (self.offered, self.chooses, self.engine_did) = (None, None, None);
        let (show, scenes) = Show::new();
        let _ = self.lines.unbounded_send(scenes); // without a bar, nobody looks any more
        show
    }

    /// One short line, such as "Copied". While a task runs, the bar belongs to that, and this stands below it.
    pub(crate) fn says(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.line(text.into(), None, cx);
    }

    /// The same with a button that takes it back. Then `press` comes to this part.
    pub(crate) fn offers(
        &mut self,
        text: impl Into<String>,
        undo: &str,
        part: Part,
        cx: &mut Context<Self>,
    ) {
        self.line(text.into(), Some(undo.into()), cx);
        self.offered = Some((part, SystemTime::now()));
    }

    /// Something is there now, and these can be done with it. Then `press` comes to this part with the place of the button. Nothing
    /// waits for an answer.
    pub(crate) fn offers_one_of(
        &mut self,
        text: impl Into<String>,
        buttons: &[&str],
        part: Part,
        cx: &mut Context<Self>,
    ) {
        (self.offered, self.chooses) = (None, None);
        if self.engine.is_working() {
            return self.says_beside_task(&text.into(), cx);
        }
        self.show().scene(Scene::Offer {
            text: text.into(),
            buttons: buttons.iter().map(|&label| label.into()).collect(),
        });
        self.chooses = Some(part);
    }

    fn line(&mut self, text: String, undo: Option<String>, cx: &mut Context<Self>) {
        (self.offered, self.chooses) = (None, None); // also if its button is not shown
        if self.engine.is_working() {
            return self.says_beside_task(&text, cx);
        }
        self.show().scene(Scene::Done {
            progress: Progress::default(),
            text,
            undo,
        });
    }

    /// Something that the person waits for, such as a file that is there now. It waits until no task needs the bar.
    pub(crate) fn says_surely(&mut self, text: String, cx: &mut Context<Self>) -> Option<Turn> {
        let done = Scene::Done {
            progress: Progress::default(),
            text,
            undo: None,
        };
        self.as_soon_as_free(done, cx)
    }

    /// Below what the task shows, because it is about what they have just said.
    pub(crate) fn says_beside_task(&self, text: &str, cx: &mut Context<Self>) {
        cx.emit(SaysBeside(text.into()));
    }

    /// Something did not work, and the person has to know that, too. `why` says what they can do.
    pub(crate) fn regrets(&mut self, title: &str, why: String, cx: &mut Context<Self>) {
        let problem = Scene::Problem {
            title: title.into(),
            text: why,
            fix: None,
        };
        self.as_soon_as_free(problem, cx);
    }

    /// The window of a part is gone. With the last one, the memory goes.
    pub(crate) fn window_left(&mut self, cx: &App) {
        self.forgets_last();
        let are_open = [
            self.editor.is_open(),
            self.area.is_open(),
            self.library.is_open(),
            self.cutting.is_open(),
        ];
        if are_open.contains(&true) {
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
    runs(move || work(&*pictures), cx)
}

fn runs<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
    cx: &App,
) -> Task<Result<T, String>> {
    cx.background_spawn(async move { caught(work) })
}

/// For the background: a fault is an error like any other.
fn caught<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let done = catch_unwind(AssertUnwindSafe(work));
    done.unwrap_or_else(|_| Err(A_FAULT.into()))
}
