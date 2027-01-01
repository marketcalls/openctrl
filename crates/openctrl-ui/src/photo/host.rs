//! What the window leaves to the app: everything that is not about the marks on the picture.

use futures::channel::oneshot;
use openctrl_core::editor::{Tool, Use};
use openctrl_picture::{Pixmap, Sheet, Style};
use std::sync::Arc;

/// Says whether it worked, or why not, in words for the person. Whoever drops it says that nothing came of it.
pub type Answer = oneshot::Sender<Result<(), String>>;

/// The app around the window. Nothing here may block, because it is called on the UI thread.
pub trait Host {
    /// Copies, saves, prints or hands on the finished picture, in the size of the file. `scale` says how many pixels a point has.
    fn use_it(&self, what: Use, picture: Arc<Pixmap>, scale: f32, answer: Answer);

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

    /// Pictures of the person for symbols and watermarks, by their names.
    fn own_pictures(&self) -> Vec<String>;

    /// Lets the person choose a file for it.
    fn add_own_picture(&self);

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

/// A style that the person gave a name.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptStyle {
    pub name: String,
    /// Such as "Work colors".
    pub set: String,
    pub tool: Tool,
    pub style: Style,
}
