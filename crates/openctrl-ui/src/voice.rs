//! What a person sees while they speak.

use crate::theme::Theme;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{Div, ParentElement, Styled, div, px};
use openctrl_core::{Part, Wish};
use std::fmt;

/// What listens to the person.
pub trait Ears {
    /// What to show from now on. Asked for once, at the start.
    fn moments(&self) -> Option<UnboundedReceiver<(Aim, Moment)>>;

    /// Hands-free from now on, for the bar. Only a person who asked for it hears why that is not possible yet.
    fn listen(&self, asked: bool);

    /// Not hands-free any more. A key that is held still counts.
    fn rest(&self);

    /// Nobody can see that it listens, so it must not.
    fn stop(&self);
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
    /// Hands-free, and nobody has spoken for a minute.
    Quiet,
    /// Hands-free is over. `why` is empty if the person wanted that.
    Closed {
        why: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Open {
    /// From 0 to 1, for the meter. 0 as long as nobody speaks.
    pub level: f32,
    /// The computer itself plays something, so nothing that is heard counts.
    pub plays: bool,
    pub muted: bool,
    /// The last sound could not be recognized, and the next one may be.
    pub lost: bool,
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
}

/// Never shows what was said, so it cannot get into a log this way.
impl fmt::Debug for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Moment::Starting => f.write_str("Starting"),
            Moment::Listening(now) => write!(f, "Listening({} bytes)", now.words.len()),
            Moment::Finishing { words } => write!(f, "Finishing({} bytes)", words.len()),
            Moment::Over(wish) => write!(f, "Over({} bytes)", wish.words.len()),
            Moment::Kept { words, why } => write!(f, "Kept({} bytes, {why})", words.len()),
            Moment::Problem { title, .. } => write!(f, "Problem({title})"),
            Moment::Open(now) => write!(f, "{now:?}"),
            Moment::Quiet => f.write_str("Quiet"),
            Moment::Closed { why } => write!(f, "Closed({why})"),
        }
    }
}

pub const SPEAK_NOW: &str = "Speak now";
pub const NOTHING_HEARD: &str = "Nothing but silence comes from the microphone. Is it muted?";
pub const LOST: &str = "I could not make out the last words. Please say them again.";
pub const PLAYS: &str = "Your computer plays sound. Pause it, or hold the keys while you speak.";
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
