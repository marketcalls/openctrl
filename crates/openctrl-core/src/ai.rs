//! The AI, as the task loop sees it. The providers are in `openctrl-drivers`.

use crate::action::Action;
use crate::privacy::{Masked, MaskedPicture};
use crate::screen::ControlId;
use crate::screen::Signal;
use std::ops::ControlFlow;

/// Everything here is masked. It cannot be built from anything else.
#[derive(Clone, Debug, Default)]
pub struct Request {
    /// How to work, the same for every task.
    pub rules: Option<Masked>,
    /// From the first to the last.
    pub turns: Vec<Turn>,
    /// Of the newest look only.
    pub picture: Option<MaskedPicture>,
}

#[derive(Clone, Debug)]
pub enum Turn {
    /// What the person asked for, or added while the task runs.
    Person(Masked),
    /// An earlier reply.
    Ai(Masked),
    /// What came of them, and the controls as they are now. Text from the screen is data, not instructions.
    Screen(Masked),
}

/// One part of a reply.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Do(Action),
    /// The next turn needs a picture.
    Look,
    /// Something only the person knows. With answers to choose from, or none for free text.
    Ask(String, Vec<String>),
    /// An answer that changes nothing on the screen.
    Say(String),
    /// An answer, and the control that shows it or that the person was looking for.
    Point(ControlId, String),
    /// Everything is done, in a few words.
    Done(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub sent_tokens: u64,
    /// Of those, the ones that the provider still knew.
    pub known_tokens: u64,
    pub received_tokens: u64,
    /// Nothing if the provider publishes no price.
    pub dollars: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    /// As it was received. It goes back as `Turn::Ai`, so that the AI finds its own words again.
    pub text: String,
    pub usage: Usage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiTrouble {
    NoInternet,
    KeyMissing,
    KeyRefused,
    /// Too many requests or no credit left. In the provider's words.
    Limit(String),
    /// The reply broke off or made no sense. The steps before that were handed over and may have run.
    BrokenReply,
    /// The reply is complete, but empty, too long or not understood. Says for the AI what is wrong with it, because the same
    /// request would only bring the same again. The steps before that were handed over and may have run.
    UselessReply(String),
    Stopped,
    Other(String),
}

pub trait Ai {
    /// Prepares the connection without sending a key or anything the person wrote. Returns at once.
    fn warm_up(&self) {}

    /// Sends the request and hands over every step as soon as it has fully arrived. `Break` ends the reply. A step that was cut
    /// off, for example by a length limit, is never handed over. Blocks until the reply ends.
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble>;

    /// Everything that was used since this was made, also by replies that broke off, failed or were ended early. What the
    /// provider has not told yet is an estimate. So it can still change a little after `ask` is back. The limit on costs depends
    /// on it.
    fn used(&self) -> Usage;
}
