//! What a person can say or press while it records, and afterwards to cut it. All times are those of the recording.

use super::{CameraForm, CameraSize, Millis, Track};
use crate::editor::{Amount, At, Corner, Side};
use std::ops::RangeInclusive;

/// While it records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum During {
    Pause,
    GoOn,
    /// What was recorded until then is kept.
    Stop,
    /// It ends, and nothing of it is kept. The app puts the folder into the trash of the system, so it can be brought back.
    ThrowAway,
    /// A place to find again when it is cut: "remember this place".
    Mark,
}

/// In the window for cutting.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Play,
    Pause,
    GoTo(Moment),
    /// Plays only this, such as what is about to be cut out.
    Listen(Stretch),
    /// Only while one watches. The saved video has its usual speed.
    Speed(Speed),
    /// The part that [`Stretch::Chosen`] means from now on.
    Choose(Moment, Moment),
    /// Nothing is chosen any more, neither a part nor one of the hidden places.
    LetGo,
    /// How close the timeline is, in steps. Less than nothing goes back, and without a number all of it can be seen.
    Zoom(Option<f32>),

    /// Nothing before it is in the video.
    TrimStart(Moment),
    /// Nothing after it is in the video.
    TrimEnd(Moment),
    /// Nothing before this part and nothing after it is in the video.
    KeepOnly(Stretch),
    CutOut(Stretch),
    /// The sentences to openctrl itself, such as "pause" and "stop". They are cut out at first, so this is for somebody who brought
    /// them back.
    CutOwnCommands,
    BringBack(Back),

    /// In percent: 100 is as it was recorded. Of one sound, or of both.
    Loudness(Option<Track>, Amount),
    /// `false` turns it off and keeps how loud it was.
    Sound(Option<Track>, bool),
    Camera(bool),
    CameraIn(Corner),
    /// "To the left": into the corner on this side of where it is.
    CameraTo(Side),
    CameraSize(Grow),
    CameraForm(CameraForm),
    /// Pointer and clicks.
    Pointer(bool),
    /// Blacks out an area for a time.
    Hide(At, Stretch),
    /// Takes one of those off again, by its number from 1, or the last one.
    ShowAgain(Option<usize>),

    Undo(usize),
    Redo(usize),
    /// As it was when it was opened for the first time.
    Original,

    /// This moment as a picture, which opens in the editor for pictures.
    Picture(Moment),
    Use(Use),
}

impl Order {
    /// Whether it cuts away a time that they named, such as "the first ten seconds", and not "from here to the end".
    pub(super) fn cuts_a_time(&self) -> bool {
        match self {
            Order::TrimStart(at) | Order::TrimEnd(at) => at.is_a_time(),
            Order::CutOut(Stretch::Between(from, to))
            | Order::KeepOnly(Stretch::Between(from, to)) => from.is_a_time() || to.is_a_time(),
            _ => false,
        }
    }
}

/// A place in the recording, as people say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// Where the person is now.
    Here,
    /// "0:12", as the timeline shows it.
    At(Millis),
    /// So much after the beginning of what is left, so 0 is the beginning itself.
    AfterStart(Millis),
    /// So much before the end of what is left.
    BeforeEnd(Millis),
    /// So many thousandths of a second further, or back if it is less than nothing.
    By(i64),
    /// One that they marked while it recorded, from 1.
    Mark(usize),
    /// The marked places around where the person is now.
    NextMark,
    MarkBefore,
}

impl Moment {
    /// One picture of the video, in thousandths of a second. It is a little more than a thirtieth, because too little would be the same
    /// picture.
    pub const ONE_PICTURE: i64 = 34;

    fn is_a_time(&self) -> bool {
        match self {
            Moment::AfterStart(length) | Moment::BeforeEnd(length) => *length > Millis::default(),
            Moment::At(_) | Moment::By(_) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stretch {
    /// The part that is chosen in the timeline.
    Chosen,
    Between(Moment, Moment),
    /// All of it, for hiding something from the beginning to the end.
    Everything,
}

/// What comes back after it was cut out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// What was cut out last, or cut off.
    Last,
    /// One of the cuts by its number: from left to right, from 1. Those that are back already count as well, so a number stays the
    /// same when another one comes back.
    Number(usize),
    /// What was cut off there.
    Start,
    End,
    Part(Stretch),
    /// The sentences to openctrl itself.
    OwnCommands,
    Everything,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Speed {
    Faster,
    Slower,
    /// 1 is as usual.
    Times(f32),
}

impl Speed {
    /// Everything that the player can play. Whatever somebody says within it is played exactly so, and for the rest there is
    /// [`Speed::BEYOND`].
    pub const PLAYED: RangeInclusive<f32> = 0.25..=4.0;
    /// Why another speed is none, in words for the person.
    pub const BEYOND: &str = "The video can play from a quarter of its speed to four times as fast";
}

/// How large the camera becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grow {
    Bigger,
    Smaller,
    To(CameraSize),
}

/// What happens with the finished video. The state of the video does nothing with it, the app does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Use {
    Copy,
    Save(Format, Size),
    /// With a name.
    SaveAs(String, Format, Size),
    /// Into the app that was used before.
    Insert,
    Close,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Mp4,
    /// A moving GIF, which has no sound.
    Gif,
}

/// How large the saved pictures are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    /// As recorded. A GIF becomes smaller than that, because it would need far too much room.
    #[default]
    Usual,
    /// Of the usual size.
    Percent(u32),
    /// As large as fits into this, in pixels, and never larger than it was recorded.
    Within(u32, u32),
}

/// How wide the usual moving GIF is at most, in pixels. Its other sizes are smaller than that, and a percentage is one of it.
pub const GIF_WIDE: u32 = 1_000;

impl Size {
    pub const MEDIUM_GIF: Size = Size::Within(640, 640);
    pub const SMALL_GIF: Size = Size::Within(400, 400);
    /// Also for a GIF, if somebody really wants that.
    pub const AS_RECORDED: Size = Size::Within(u32::MAX, u32::MAX);
}
