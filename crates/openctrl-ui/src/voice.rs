//! What a person sees while they speak.

use crate::theme::Theme;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{Div, ParentElement, Styled, div, px};
use openctrl_core::answer::ByVoice;
use openctrl_core::film::During;
use openctrl_core::{Choice, Part, Wish};
use std::fmt;
use std::time::Instant;

/// What listens to the person.
pub trait Ears {
    /// What to show from now on. Asked for once, at the start.
    fn moments(&self) -> Option<UnboundedReceiver<(Aim, Moment)>>;

    /// Hands-free from now on, for the bar. Only a person who asked for it hears why that is not possible yet.
    fn listen(&self, asked: bool);

    /// The same because of its name. It ends soon if nobody goes on.
    fn answer(&self);

    /// Not hands-free any more. A key that is held still counts.
    fn rest(&self);

    /// Nobody can see that it listens, so it must not.
    fn stop(&self);

    /// What goes on right now. Said with every moment that the bar has shown.
    fn at_work(&self, now: AtWork);

    /// Whether openctrl's own player plays from now on. The microphone hears it as well, and no system tells about the sound of openctrl
    /// itself.
    fn plays(&self, plays: bool);
}

/// What openctrl does while the person speaks, as far as a word could stop or answer it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AtWork {
    /// A task works, or waits for the person.
    pub task: bool,
    /// Something else goes on: a recording, a file that is being made, or something that is on its way into an app.
    pub other: bool,
    /// The task shows a question, and one of these answers it.
    pub asks: Option<Asks>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asks {
    pub choices: Vec<Choice>,
    pub by_voice: ByVoice,
}

impl AtWork {
    pub fn is_any(&self) -> bool {
        self.task || self.other
    }
}

/// Where the words go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// Into the line of the bar. They start with Return, or by themselves if the person wants that.
    Bar,
    /// Into the field with the caret, in the app that the person uses.
    Field,
}

#[derive(Clone, PartialEq)]
pub enum Moment {
    /// Somebody said the name of openctrl while the bar was closed, and this is when they began. What they said with it comes once the bar
    /// listens.
    Called(Instant),
    /// Not listening yet.
    Starting,
    Listening(Listening),
    /// The key is up, and the last words are still being recognized.
    Finishing {
        words: String,
    },
    /// All of it. Empty if nobody said anything. Words for a field are there already.
    Over(Wish),
    /// The words did not go where they should. The person can copy them.
    Kept {
        words: String,
        why: String,
    },
    Problem {
        title: String,
        text: String,
        fix: Option<(String, Part)>,
    },
    /// Hands-free. The microphone is on, and nobody has said a word yet.
    Open(Open),
    /// The speech service does not work, and this computer recognizes the words of the person itself. Said once, after their words, because
    /// everything goes on.
    Instead(NoService),
    /// Hands-free, said alone while the computer plays sound or another app uses the microphone.
    Aside(Aside),
    /// Hands-free, and nobody has spoken for a minute.
    Quiet,
    /// Hands-free is over. `why` is empty if the person wanted that.
    Closed {
        why: String,
        /// It waits to go on by itself, such as for the microphone that went away. One that does not says so at the end.
        pauses: bool,
    },
}

/// The few words that count although they may come from a loudspeaker. None does harm if nobody meant it, and a yes has a number
/// that no loudspeaker knows. Whatever else is said then goes nowhere.
#[derive(Clone, PartialEq)]
pub enum Aside {
    /// Ends whatever goes on.
    Stop,
    /// The same with words that nobody means a recording with: "never mind", "enough".
    NeverMind(Wish),
    /// For the task that runs, and for a recording.
    Wait,
    /// The same, and for the music if no task runs.
    Pause,
    /// For a task that waits, and for a recording that does.
    GoOn,
    /// About the sound of the computer, in words that mean nothing else.
    Sound(&'static str),
    /// For the recording that runs, in words that name it.
    Recording(During),
    /// That it ends, and what they want then, with the video or otherwise: "stop recording and save it", "stop recording and open the
    /// calculator". Here is the second half.
    EndsAnd(Wish),
    /// Somebody began to speak then, and openctrl's own player plays. It becomes silent at once, or nobody would understand the rest.
    Speaks(Instant),
    /// What they said. This comes once after each of those, as long as the microphone is on.
    Spoke(Spoke),
    /// A yes with a number. Only the bar knows whether it is the right one.
    Yes(Wish),
    /// What they said did nothing, and nobody could see why.
    NotDone(NotDone),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotDone {
    /// They go on explaining something for a recording that ended by itself.
    RecordingIsOver,
    /// They called openctrl by its name while a recording ran. But something plays, which may have said it.
    BesideSound,
    /// The same in a call.
    InACall,
}

impl NotDone {
    /// The bar writes there what [`THE_KEYS`] are called.
    pub fn in_words(self) -> &'static str {
        match self {
            NotDone::RecordingIsOver => {
                "The recording is over, so this is not in your video. If it was for me, say it again with “hey control” before it."
            }
            NotDone::BesideSound => {
                "Something plays, so I did not do that. Pause it, or hold the keys, and say it again."
            }
            NotDone::InACall => {
                "Another app uses the microphone, so I did not do that. Hold the keys, and say it again."
            }
        }
    }
}

/// A sentence that began while openctrl's own player played. Most likely it is from the person, but a video says many things, too.
#[derive(Clone, PartialEq)]
pub struct Spoke {
    /// When it began, which is "here" in it.
    pub since: Instant,
    /// Without the name of openctrl. Nothing if it was only a noise, or for somebody else.
    pub wish: Wish,
    /// It began with the name.
    pub by_name: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Open {
    /// From 0 to 1, for the meter. 0 as long as nobody speaks.
    pub level: f32,
    /// The computer itself plays something, so of what is heard only an [`Aside`] counts.
    pub plays: bool,
    /// Another app uses the microphone, so the person may be talking to somebody else. Only a stop counts.
    pub taken: bool,
    pub muted: bool,
    /// The last sound could not be recognized, and the next one may be.
    pub lost: Option<Unheard>,
}

/// Why nobody knows what they said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unheard {
    /// It only happened to these words.
    Words,
    /// The speech service does not work, and nothing here recognizes words instead.
    Service(NoService),
    /// The same, but this computer recognizes "stop", the other words for what goes on, and short orders by itself. It has nothing for the
    /// language of the person.
    AllButStop(NoService),
}

/// Why the speech service that the person chose recognizes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoService {
    Unreachable,
    TooMany,
    /// It answers, but with a fault or with something that makes no sense.
    Broken,
    KeyRefused,
    NoCredit,
    /// The person chose it and has not given openctrl a key.
    NoKey,
    /// The system does not give the key away.
    KeyLocked,
}

impl NoService {
    fn what(self) -> &'static str {
        match self {
            NoService::Unreachable => "I can’t reach Sarvam.",
            NoService::TooMany => "Sarvam gets too many requests from your account.",
            NoService::Broken => "Sarvam has a problem.",
            NoService::KeyRefused => "Sarvam does not take your key any more.",
            NoService::NoCredit => "Your credit at Sarvam is used up.",
            NoService::NoKey => "I have no key for Sarvam.",
            NoService::KeyLocked => "Your computer does not give me your key for Sarvam.",
        }
    }

    /// What the person can do about it, in words that need no hand where there are any.
    fn way_out(self) -> &'static str {
        match self {
            NoService::Unreachable => "Please check your internet connection.",
            NoService::TooMany | NoService::Broken => "I try it again by myself.",
            NoService::KeyRefused => "Say “open your settings” to enter a new one.",
            NoService::NoCredit => "You can buy more on its website.",
            NoService::NoKey => "Say “open your settings” to enter one.",
            NoService::KeyLocked => "Allow it when your computer asks.",
        }
    }

    /// As long as this computer understands everything instead.
    pub fn in_words(self) -> String {
        let meanwhile = "Until it works again, this computer understands you by itself.";
        format!("{} {meanwhile} {}", self.what(), self.way_out())
    }
}

impl Unheard {
    pub fn in_words(self) -> String {
        let meanwhile = "Until it works again, I only hear words like “stop”, “wait” and “go on”, and short orders in English.";
        match self {
            Unheard::Words => LOST.into(),
            // Nobody would hear "open your settings".
            Unheard::Service(why @ (NoService::KeyRefused | NoService::NoKey)) => {
                format!("{} Please enter one in the settings.", why.what())
            }
            Unheard::Service(why) => format!("{} {}", why.what(), why.way_out()),
            Unheard::AllButStop(why) => format!("{} {meanwhile} {}", why.what(), why.way_out()),
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Listening {
    /// From 0 to 1, for the meter.
    pub level: f32,
    pub words: String,
    /// The words come a little later.
    pub loading: bool,
    /// Ten seconds are left.
    pub soon_over: bool,
    /// Nothing but plain silence comes from the microphone.
    pub muted: bool,
    /// They say nothing for a moment, and all of it is recognized. They may still go on.
    pub rests: bool,
    /// When the first sound of this sentence was there. The words come later than that. Nothing if nobody knows it better than whoever
    /// gets this.
    pub began: Option<Instant>,
}

/// Without the number that was said, like the words of a [`Moment`].
impl fmt::Debug for Aside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Aside::Stop => "stop",
            Aside::NeverMind(_) => "never mind",
            Aside::GoOn => "go on",
            Aside::Wait => "wait",
            Aside::Pause => "pause",
            Aside::Sound(words) => words,
            Aside::Recording(_) => "recording",
            Aside::EndsAnd(_) => "ends and",
            Aside::Speaks(_) => "speaks",
            Aside::Spoke(_) => "spoke",
            Aside::Yes(_) => "yes",
            Aside::NotDone(_) => "not done",
        })
    }
}

/// Never shows what was said, so it cannot get into a log this way.
impl fmt::Debug for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Moment::Called(_) => f.write_str("Called"),
            Moment::Starting => f.write_str("Starting"),
            Moment::Listening(now) => write!(f, "Listening({} bytes)", now.words.len()),
            Moment::Finishing { words } => write!(f, "Finishing({} bytes)", words.len()),
            Moment::Over(wish) => write!(f, "Over({} bytes)", wish.words.len()),
            Moment::Kept { words, why } => write!(f, "Kept({} bytes, {why})", words.len()),
            Moment::Problem { title, .. } => write!(f, "Problem({title})"),
            Moment::Open(now) => write!(f, "{now:?}"),
            Moment::Instead(why) => write!(f, "Instead({why:?})"),
            Moment::Aside(aside) => write!(f, "Aside({aside:?})"),
            Moment::Quiet => f.write_str("Quiet"),
            Moment::Closed { why, pauses: true } => write!(f, "Pauses({why})"),
            Moment::Closed { why, .. } => write!(f, "Closed({why})"),
        }
    }
}

pub const SPEAK_NOW: &str = "Speak now";
pub const NOTHING_HEARD: &str = "Nothing but silence comes from the microphone. Is it muted?";
pub const LOST: &str = "I could not make out the last words. Please say them again.";
/// Beside sound or during a call, when they cannot simply say it again.
pub const HEARS_NOTHING: &str = "I can’t recognize any words right now, not even “stop”.";
/// Loud sound covers the words, and then nothing seems to happen.
pub const PLAYS: &str = "Your computer plays sound, so I only hear words like “pause”, “quieter” and “next”, and best in a quiet \
                         moment. Or hold the keys while you speak.";
pub const PLAYS_AT_WORK: &str = "Your computer plays sound, so I only hear words like “stop”, “wait” and “quieter”, and best in a \
                                 quiet moment. Or hold the keys while you speak.";
pub const PLAYS_BUT_STOP: &str = "Your computer plays sound, so I only hear “stop”, and best in a quiet moment. Or hold the keys \
                                  while you speak.";
pub const TAKEN: &str =
    "Another app uses the microphone, so I don’t listen. Hold the keys while you speak.";
pub const TAKEN_BUT_STOP: &str =
    "Another app uses the microphone, so I only hear “stop”. Or hold the keys while you speak.";
/// In the sentences above. The bar writes there what they are called.
pub const THE_KEYS: &str = "the keys";
pub const SOON_OVER: &str = "10 seconds are left.";

/// Bars that grow with the voice, as wide as an icon.
pub fn meter(level: f32, theme: &Theme) -> Div {
    const HEIGHT: f32 = 16.0;
    // The middle ones move most, as with a voice.
    let bar = |share: f32| {
        let height = (HEIGHT * level.clamp(0.0, 1.0) * share).max(3.0);
        div()
            .w(px(2.5))
            .h(px(height))
            .rounded(px(1.25))
            .bg(theme.pointer)
    };
    div()
        .size(px(HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .children([0.6, 1.0, 0.8, 0.45].map(bar))
}
