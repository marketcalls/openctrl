//! What stands behind the bar. The bar itself only shows and asks.

use crate::studio::Finished;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use openctrl_core::album::Id;
use openctrl_core::film::{self, Record};
use openctrl_core::taking::Take;
use openctrl_core::{Action, Scene, Wish, editor};

pub trait Engine {
    /// What the person may be about to ask for, best in English. Called with every letter, so it has to be quick.
    fn suggest(&self, text: &str) -> Vec<Suggestion>;

    /// Carries it out, and shows what happens. Returns at once.
    fn submit(&self, wish: &Wish, show: Show);

    /// The person pressed a button of the scene that is shown.
    fn press(&self, action: Action);

    /// Whether the window in which the last order ended can be brought to the front with [`Action::Show`]. Asked for with every
    /// picture of the bar, so it has to be quick.
    fn can_show(&self) -> bool {
        false
    }

    /// The person said aloud which answer of the question they take. Any program can press a button, so a question can count this
    /// where a press would need a hand.
    fn choose_aloud(&self, choice: usize);

    /// Whether a task runs or waits for the person, whoever asked for it.
    fn is_working(&self) -> bool;

    /// Whether a coding agent worked here a moment ago and may go on by itself.
    fn has_agent(&self) -> bool {
        false
    }

    /// The person answered the question that is shown in their own words.
    fn answer(&self, wish: &Wish);

    /// Whether the person types or speaks into the bar right now. Then it belongs to them, and nobody else gets it.
    fn is_used(&self, _used: bool) {}

    /// What they have said so far, whenever that changes. It begins with no words, and `submit` brings all of them. `rests` if they
    /// say nothing for a moment. What does no harm can begin with that, so it has to be quick.
    fn hears(&self, _words: &str, _rests: bool) {}

    /// Whether the last task ended early and could still go on.
    fn is_unfinished(&self) -> bool {
        false
    }

    /// Whether the last thing that they were told is a question, so that a "yes" means something.
    fn asked_back(&self) -> bool {
        false
    }

    /// Whether they were told last that an app asks something. A "yes" or "no" is then meant for that app.
    fn app_asks(&self) -> bool {
        false
    }

    /// Whether a text was typed for them a moment ago, so that their next words can belong to it.
    fn has_typed(&self) -> bool {
        false
    }

    /// The numbers are gone from the screen. From now on a number is only a number.
    fn numbers_left(&self) {}

    /// The person speaks to the task that runs, so it waits, until `add` or Resume. Returns whether it does: a row of keys or an
    /// app that opens takes in no words.
    fn wait(&self) -> bool;

    /// Whether openctrl answers these words itself, because they are about how it works and not about the task that runs. That one does
    /// not hear them, and if it waits, it waits on until Resume. A question for a yes or a no stays as well, and still needs one.
    fn answers_between(&self, _: &Wish) -> bool {
        false
    }

    /// The task goes on with what they said. Returns whether there was one that could still hear it.
    fn add(&self, wish: &Wish) -> bool;

    /// What openctrl does itself while the task goes on, such as "record the screen". The same scenes come as after `submit`. Returns
    /// whether it is that. Otherwise the words are for the task.
    fn beside(&self, _wish: &Wish, _show: Show) -> bool {
        false
    }

    /// What others ask for, such as a coding agent. Each entry holds the scenes of one of them. Asked for once, at the start.
    fn visits(&self) -> Option<UnboundedReceiver<UnboundedReceiver<Scene>>> {
        None
    }

    // The next four are for the windows with pictures. Each is a command like those of `submit`: it returns at once, ends the one
    // before, waits for its turn, can be stopped, and says in `show` what came of it.

    /// Takes a picture as a button says it, or of the area that the person has drawn. `more` is what they have said for the editor
    /// already, and often empty. If it is for the editor, or if they have to choose something first, it ends with
    /// [`Scene::Studio`].
    fn take(&self, take: &Take, more: &str, show: Show);

    /// Puts it where the caret is in the app that was used before, and sends nothing.
    fn insert(&self, picture: &Finished, show: Show);

    /// "Send it to Mara". An ordinary task of the AI, which finds the picture on the clipboard and never sees it.
    fn send(&self, wish: &Wish, picture: &Finished, show: Show);

    /// Asks the AI what the editor should do, if `editor::understand` does not know. Ends with [`Scene::Studio`] and its answer.
    fn orders(&self, asked: &AskedOfEditor, show: Show);

    /// The same for the windows with videos. One function for everything, because each of them is a command like the four above.
    fn video(&self, about: AboutVideo, show: Show);
}

/// What the windows with videos want from the engine.
#[derive(Clone, Debug, PartialEq)]
pub enum AboutVideo {
    /// Records as a button says it, or the area that the person has drawn. Only for a click or a word of the person. Ends with
    /// [`Scene::Studio`], also if they have to choose something first.
    Record(Record),
    /// Puts the finished video of the library where the caret is in the app that was used before, and sends nothing.
    Insert(Id),
    /// "Send it to Mara". An ordinary task of the AI, which finds the video on the clipboard and never sees it.
    Send(Wish, Id),
    /// Asks the AI what to do with the video in the window, if `film::understand` does not know. Ends with [`Scene::Studio`] and its
    /// answer.
    Orders(AskedOfFilm),
}

/// All that an AI hears of the video in the window. The engine masks the words before it makes `film::request` of them.
#[derive(Clone, Debug, PartialEq)]
pub struct AskedOfFilm {
    pub words: String,
    pub seen: film::Seen,
}

/// All that an AI hears of the picture in the editor. The engine masks each part before it makes `editor::request` of them, so this
/// is as it was said and as it stands in the picture, but without anything that a mark hides.
#[derive(Clone, Debug, PartialEq)]
pub struct AskedOfEditor {
    pub words: String,
    pub seen: editor::Seen,
    /// The names of what can be seen, from `PhotoWindow::readable`.
    pub things: Vec<String>,
    /// From `PhotoWindow::marks_in_words`, in the order of their numbers.
    pub marks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub label: String,
    /// One word about where it comes from.
    pub note: String,
    /// What is submitted if the person takes it.
    pub text: String,
    /// So likely meant that Return takes it. The person sees it marked before.
    pub likely: bool,
}

/// Where the scenes of one command go.
#[derive(Clone)]
pub struct Show(UnboundedSender<Scene>);

impl Show {
    /// With the other end, where the scenes come out.
    pub fn new() -> (Show, UnboundedReceiver<Scene>) {
        let (send, scenes) = unbounded();
        (Show(send), scenes)
    }

    /// Returns whether anyone is still looking. After a new command nobody is, and the old one should end.
    pub fn scene(&self, scene: Scene) -> bool {
        self.0.unbounded_send(scene).is_ok()
    }
}
