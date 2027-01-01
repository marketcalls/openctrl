//! What the window leaves to the app: the files, the library, and everything that leaves the window.

pub use crate::editors::{Answer, LastPicture};
use futures::channel::oneshot;
use openctrl_core::film::{Changes, Format, Millis, Part, Recorded, Size, Steps, Use};
use openctrl_picture::Thing;
use std::sync::Arc;
use std::time::Duration;

/// A video as the app opens it, with everything that the window needs to show it. Its files stay open until [`Player::close`] and
/// [`Strip::close`].
pub struct ToCut {
    /// As the library calls it.
    pub name: String,
    /// Year, month, day, hour, minute and second, as the clock of the person showed them.
    pub taken: [i32; 6],
    pub recorded: Arc<Recorded>,
    pub changes: Changes,
    pub steps: Steps,
    pub player: Box<dyn Player>,
    pub strip: Box<dyn Strip>,
}

impl ToCut {
    /// Nobody wants to see it any more.
    pub fn into_files(self) -> Files {
        Files {
            player: self.player,
            strip: self.strip,
        }
    }
}

/// A picture of a video with everything that lies over it. What is hidden in it is covered already.
#[derive(Clone, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Blue, green, red, and 255, row by row from the top and without gaps. So GPUI takes it as it is.
    pub pixels: Vec<u8>,
}

/// Plays a video as it will be when it is saved. All times are those of the recording, also where something is cut out. Everything but
/// [`close`](Player::close) returns at once, so the UI thread may use it.
///
/// Whoever shows it asks for [`picture`](Player::picture), draws it if there is a new one, and asks again after
/// [`until_next`](Player::until_next), and after every change and every order.
pub trait Player: Send {
    /// After every order that changed the video. It goes on playing if it plays.
    fn change(&mut self, changes: &Changes);

    fn play(&mut self);

    fn pause(&mut self);

    fn plays(&self) -> bool;

    fn go_to(&mut self, time: Millis);

    /// To the next picture, and to the one before.
    fn step_on(&mut self);

    fn step_back(&mut self);

    /// Plays only this part, also if it is cut out, and stops then.
    fn listen(&mut self, part: Part);

    /// 1 is as usual. An error if the video cannot be played so fast.
    fn set_speed(&mut self, speed: f32) -> Result<(), String>;

    /// Which moment one hears and sees.
    fn time(&self) -> Millis;

    /// The same moment in the finished video, and how long that is.
    fn finished(&self) -> (Millis, Millis);

    /// The pictures come no larger than this from now on, in pixels. A small window needs much less work then.
    fn fit_into(&mut self, width: u32, height: u32);

    /// The finished picture of this moment, if it is another one than before.
    fn picture(&mut self) -> Option<Frame>;

    /// Whether the last picture is only near the moment that the person wants to see. The right one follows by itself.
    fn is_rough(&self) -> bool;

    /// When to ask again. Nothing if the picture stays until somebody does something.
    fn until_next(&self) -> Option<Duration>;

    /// Why it does not go on, in words for the person.
    fn trouble(&self) -> Option<String>;

    /// Waits until the files are free, so never on the UI thread. Windows neither moves nor deletes a file that is still open.
    fn close(self: Box<Self>);
}

/// What the timeline shows. It is made in the background, so there is more of it after a while.
pub trait Strip: Send {
    /// The same one as before if nothing is new, which [`Arc::ptr_eq`] says.
    fn now(&self) -> Arc<StripNow>;

    /// So many small pictures there are. Each stands for an equal part of the whole recording.
    fn pictures(&self) -> usize;

    /// One of them, with black over everything that is hidden then. Nothing as long as it is not there yet. Ask again after every
    /// change of what is hidden.
    fn picture(&self, index: usize, changes: &Changes) -> Option<Frame>;

    /// As for [`Player::close`].
    fn close(self: Box<Self>);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StripNow {
    /// For each track of sound, see [`Tracks::number`](openctrl_core::film::Tracks::number): one number for each
    /// [`each`](StripNow::each), from 0 for silence to 255. A track that is not read to its end yet is shorter.
    pub loudness: Vec<Vec<u8>>,
    /// So long one number of the loudness stands for.
    pub each: Millis,
    /// Nothing more will come.
    pub is_complete: bool,
}

/// What can be read at a moment, so that "hide the address" finds it. Whoever drops it says that nobody could look.
pub type Read = oneshot::Sender<Vec<Thing>>;

/// Such as "about 14 MB". Whoever drops it says that nobody knows.
pub type HowLarge = oneshot::Sender<String>;

/// The app around the window. Nothing here may block, because it is called on the UI thread. Each video that is shown brings its own
/// one, so an answer that takes its time still belongs to the right video.
pub trait Host {
    /// Called after every change, before anything else is asked for. Whatever is made of the video is made of what was kept last, and
    /// with this everything goes that showed what is hidden now.
    fn keep(&self, changes: Changes, steps: Steps);

    /// Copies, saves or hands on the finished video. It takes as long as it takes, and the app says what comes of it, also if the
    /// window is gone by then. The answer says only whether it has begun.
    fn use_it(&self, what: Use, answer: Answer);

    /// The finished picture of this moment goes into the library, and the editor for pictures opens with it.
    fn as_picture(&self, at: Millis, answer: Answer);

    /// What is in the picture of this moment, without what is hidden in it. Asked for when the video stands still.
    fn read(&self, at: Millis, changes: Changes, answer: Read);

    /// For the settings of "Save".
    #[expect(dead_code, reason = "the settings are not drawn yet")]
    fn how_large(&self, format: Format, size: Size, answer: HowLarge);

    /// For the row below, the newest first. [`FilmWindow::look_again`](super::FilmWindow::look_again) asks once more.
    fn last_pictures(&self) -> Vec<LastPicture>;

    /// The person pressed one of them.
    fn open_picture(&self, number: u64);

    fn show_library(&self);

    /// Takes the bar for taking onto the screen, and that stands at videos.
    fn take_another(&self);

    /// Year, month, day, hour, minute and second, as the clock of the person shows it.
    fn now(&self) -> [i32; 6];

    /// For the bar that openctrl has already. The window has no second place for messages.
    fn tell(&self, words: &str);

    /// The window is gone, or another video is in it. Its last changes were kept, and its files are still open.
    fn closed(&self, files: Files);
}

/// What a window has open of a video. [`close`](Files::close) waits, so call it in the background, and before the folder of the
/// recording goes anywhere.
pub struct Files {
    pub player: Box<dyn Player>,
    pub strip: Box<dyn Strip>,
}

impl Files {
    pub fn close(self) {
        self.player.close();
        self.strip.close();
    }
}
