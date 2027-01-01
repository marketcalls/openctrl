//! What the window leaves to the app: everything that is not about the marks on the picture.

use crate::on_its_way::OnItsWay;
use futures::channel::oneshot;
use openctrl_core::Wish;
use openctrl_core::editor::Use;
/// Called so here because an order about one is an `OwnStyle`, too.
pub use openctrl_picture::OwnStyle as KeptStyle;
use openctrl_picture::{Done, Pixmap, Sheet};
use std::sync::Arc;

/// Says whether it worked, or why not, in words for the person. Whoever drops it says that nothing came of it.
pub type Answer = oneshot::Sender<Result<(), String>>;

/// A picture that the app brings, and how many pixels a point has in it. Or why there is none, in words for the person. Whoever
/// drops it says that the person wants none any more.
pub type Brought = oneshot::Sender<Result<(Pixmap, f32), String>>;

/// Which picture comes beside the one on the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Another {
    /// By its number in the library, as the person says it.
    Number(usize),
    /// The newest one of the library that is not on the desk already.
    Last,
    /// The person chooses a file.
    File,
}

/// The app around the window. Nothing here may block, because it is called on the UI thread. Each picture that is shown brings its own
/// one, so an answer that takes its time still belongs to the right picture.
pub trait Host {
    /// Called before the picture is drawn for one of the next two, which get it back. Meanwhile the person can stop it.
    fn begins_to_leave(&self) -> OnItsWay;

    /// Copies, saves, prints or hands on the finished picture. `sheet` is what it was drawn from.
    fn use_it(&self, what: Use, sheet: Sheet, picture: Arc<Pixmap>, way: OnItsWay, answer: Answer);

    /// "Send it to Mara". The person gave it these words, and everything before them is done.
    fn send(&self, wish: Wish, sheet: Sheet, picture: Arc<Pixmap>, way: OnItsWay);

    /// Those that can be read in the chosen part, or in all of the picture. Never what a mark hides.
    fn copy_words(&self, words: String, answer: Answer);

    /// For the row below, the newest first. `PhotoWindow::look_again` asks once more.
    fn last_pictures(&self) -> Vec<LastPicture>;

    /// The person pressed one of them.
    fn open_picture(&self, number: u64);

    fn show_library(&self);

    /// A new picture of the screen.
    fn take_another(&self);

    fn own_styles(&self) -> Vec<KeptStyle>;

    /// All of them, every time that one is added, changed or forgotten.
    fn keep_styles(&self, styles: &[KeptStyle]) -> Result<(), String>;

    /// Pictures of the person for symbols and watermarks. Those that the app has read so far.
    fn own_pictures(&self) -> Vec<OwnPicture>;

    /// Lets the person choose a file for one more.
    fn add_own_picture(&self);

    /// For "several pictures in one". Hidden parts of a picture with marks are gone in it, as in everything that leaves the editor.
    /// What was said after it waits for the answer.
    fn bring_picture(&self, which: Another, answer: Brought);

    /// This came of what had to wait: for one of the numbers on the picture, which the person pressed, or for another picture.
    fn went_on(&self, done: Vec<Done>);

    /// Year, month, day, hour, minute and second, as the clock of the person shows it.
    fn now(&self) -> [i32; 6];

    /// For the bar that openctrl has already. The window has no second place for messages.
    fn tell(&self, words: &str);

    /// The window is gone. This is how the picture was left, with all its marks.
    fn closed(&self, sheet: Sheet);
}

/// One in the row below the desk.
#[derive(Clone)]
pub struct LastPicture {
    /// The app knows it by this.
    pub number: u64,
    pub name: String,
    /// Such as "Today, 10:42".
    pub when: String,
    /// Of a video, such as "0:48".
    pub length: Option<String>,
    /// About as large as it is shown, which is 104 x 58 points.
    pub small: Arc<Pixmap>,
    /// The one that stands on the desk.
    pub open: bool,
}

/// One that the person keeps to put it on others.
#[derive(Clone)]
pub struct OwnPicture {
    pub name: String,
    pub picture: Arc<Pixmap>,
}

impl OwnPicture {
    pub fn is(&self, other: &OwnPicture) -> bool {
        self.name == other.name && Arc::ptr_eq(&self.picture, &other.picture)
    }
}
