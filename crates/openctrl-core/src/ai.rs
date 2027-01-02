//! The AI, as the task loop sees it. The providers are in `openctrl-drivers`.

mod decision;

use crate::action::Action;
use crate::privacy::{Masked, MaskedPicture};
use crate::projects::Work;
use crate::screen::ControlId;
use crate::screen::Signal;
use crate::sketch::{Aim, Sketch};
use crate::slides::Order;
use std::ops::{Add, ControlFlow};
use std::time::Duration;

pub use decision::{
    DecisionModel, DecisionRequest, Entry, Goal, LONGEST_DECISION, Pick, Picked, Sorted, Sure, Who,
};

/// Between two tries to reach somebody. A gap in the connection is often over after a few seconds.
const BETWEEN_TRIES: Duration = Duration::from_secs(1);

/// Everything here is masked. It cannot be built from anything else.
#[derive(Clone, Debug, Default)]
pub struct Request {
    /// How to work, the same for every task.
    pub rules: Option<Masked>,
    /// From the first to the last.
    pub turns: Vec<Turn>,
    /// Of the newest look only.
    pub picture: Option<MaskedPicture>,
    /// One that the AI wants to go on seeing, such as the photo that it draws. It comes before the other one.
    pub kept: Option<MaskedPicture>,
    pub thought: Thought,
    /// openctrl can listen to what an app plays here. Only then the AI is told of that step.
    pub hears: bool,
    /// The same for writing presentations and the three steps for them.
    pub presents: bool,
}

/// How long the AI may think before it answers. A better answer comes later.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Thought {
    #[default]
    Little,
    More,
    Much,
    /// Only if the person wants it.
    VeryMuch,
    Most,
}

impl Thought {
    pub const ALL: [Thought; 5] = [
        Thought::Little,
        Thought::More,
        Thought::Much,
        Thought::VeryMuch,
        Thought::Most,
    ];

    /// For the person, in the words that the makers of the models use.
    pub fn name(self) -> &'static str {
        match self {
            Thought::Little => "Low",
            Thought::More => "Medium",
            Thought::Much => "High",
            Thought::VeryMuch => "Extra high",
            Thought::Most => "Max",
        }
    }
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
    /// The newest picture comes along with every request from now on.
    Keep,
    /// The next part of the long text that was read last, or only the places with these words.
    ReadOn(Option<String>),
    /// Something that takes long. The next turn comes when it is over, and never later than that.
    Watch(Until, Duration),
    /// What the app in front plays becomes words for the next turn. No longer than that.
    Listen(Duration),
    /// Something is drawn over the screen for the person.
    Show(Sketch<Aim>),
    /// Works on the software that the AI writes for the person.
    Project(Work),
    /// Makes, changes or reads a presentation.
    Slides(Order),
    /// Something only the person knows. With answers to choose from, or none for free text.
    Ask(String, Vec<String>),
    /// An answer that changes nothing on the screen.
    Say(String),
    /// An answer, and the control that shows it or that the person was looking for.
    Point(ControlId, String),
    /// Everything is done, in a few words.
    Done(String),
}

impl Step {
    /// Whether nothing on the computer is different after it.
    pub fn only_looks(&self) -> bool {
        match self {
            Step::Do(action) => action.only_looks(),
            Step::Slides(order) => matches!(order, Order::Read { .. }),
            Step::Project(_) => false,
            Step::Look
            | Step::Keep
            | Step::ReadOn(_)
            | Step::Watch(..)
            | Step::Listen(_)
            | Step::Show(_)
            | Step::Ask(..)
            | Step::Say(_)
            | Step::Point(..)
            | Step::Done(_) => true,
        }
    }
}

/// What ends a long wait. With neither of the two, that nothing in the window changes any more.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Until {
    /// These words are there.
    pub appears: Option<String>,
    /// These words were there and are not any more.
    pub gone: Option<String>,
    /// Something is there that was not there before, such as an answer in a chat.
    pub news: bool,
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

impl Usage {
    /// What came since then. Never less than nothing, also if an estimate was too high.
    pub fn since(self, before: Usage) -> Usage {
        let dollars = self.dollars.map(|now| {
            let new = now - before.dollars.unwrap_or_default();
            new.max(0.0)
        });
        Usage {
            sent_tokens: self.sent_tokens.saturating_sub(before.sent_tokens),
            known_tokens: self.known_tokens.saturating_sub(before.known_tokens),
            received_tokens: self.received_tokens.saturating_sub(before.received_tokens),
            dollars,
        }
    }
}

/// A price that one of both does not publish stays out of the sum.
impl Add for Usage {
    type Output = Usage;

    fn add(self, more: Usage) -> Usage {
        let dollars = [self.dollars, more.dollars].into_iter().flatten();
        Usage {
            sent_tokens: self.sent_tokens + more.sent_tokens,
            known_tokens: self.known_tokens + more.known_tokens,
            received_tokens: self.received_tokens + more.received_tokens,
            dollars: dollars.reduce(Add::add),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    /// As it was received. It goes back as `Turn::Ai`, so that the AI finds its own words again.
    pub text: String,
    pub usage: Usage,
}

/// Each of them can also come after some steps were handed over, and those may have run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiTrouble {
    /// Nothing gets out of this computer.
    NoInternet,
    /// Nobody answers where the service should be. In words that name the place.
    Unreachable(String),
    KeyMissing,
    KeyRefused,
    /// No credit left, or a limit that lasts for hours. In the provider's words.
    Limit(String),
    /// The service is overloaded or was asked too often, and needs so long. In words for the person.
    Wait(Duration, String),
    /// The model or the address that the person chose does not work. Only another choice in the settings helps. In words that
    /// say which.
    WrongChoice(String),
    /// More than the model can read. A shorter request can work.
    TooLong(String),
    /// The reply broke off or made no sense.
    BrokenReply,
    /// The reply is complete, but empty, too long or not understood. Says for the AI what is wrong with it, because the same
    /// request would only bring the same again.
    UselessReply(String),
    /// The AI thought and thought without sending a step, so its reply was ended.
    Endless,
    Stopped,
    /// Anything else, if the same request would only run into it again. In words for the person.
    Other(String),
}

impl AiTrouble {
    /// Whether the same request can only fail again, however long somebody waits.
    pub fn is_final(&self) -> bool {
        match self {
            AiTrouble::KeyMissing
            | AiTrouble::KeyRefused
            | AiTrouble::Limit(_)
            | AiTrouble::WrongChoice(_)
            | AiTrouble::TooLong(_)
            | AiTrouble::UselessReply(_)
            | AiTrouble::Endless
            | AiTrouble::Other(_) => true,
            // It also comes when the person only said "wait". The signal knows whether that was the end.
            AiTrouble::Stopped => false,
            AiTrouble::NoInternet
            | AiTrouble::Unreachable(_)
            | AiTrouble::Wait(..)
            | AiTrouble::BrokenReply => false,
        }
    }

    /// How long to wait before the next try. Nothing if waiting is not what helps.
    pub fn waits(&self) -> Option<Duration> {
        match self {
            AiTrouble::NoInternet | AiTrouble::Unreachable(_) | AiTrouble::BrokenReply => {
                Some(BETWEEN_TRIES)
            }
            AiTrouble::Wait(time, _) => Some(*time),
            _ => None,
        }
    }
}

pub trait Ai {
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

    /// Whether it understands pictures. It can turn out later that it does not. Without a default, because whatever stands around an
    /// AI and forgets to pass this on makes it blind, and nobody notices.
    fn sees(&self) -> bool;

    /// It was asked while somebody still spoke, and from now on a task carries out what it replied. Only whoever measures has to know.
    fn is_taken_over(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_known_what_a_second_try_can_help() {
        let words = || "Some words.".to_string();
        let eight = Duration::from_secs(8);
        let a_second = Some(Duration::from_secs(1));
        for (trouble, is_final, waits) in [
            (AiTrouble::NoInternet, false, a_second),
            (AiTrouble::Unreachable(words()), false, a_second),
            (AiTrouble::KeyMissing, true, None),
            (AiTrouble::KeyRefused, true, None),
            (AiTrouble::Limit(words()), true, None),
            (AiTrouble::Wait(eight, words()), false, Some(eight)),
            (AiTrouble::WrongChoice(words()), true, None),
            (AiTrouble::TooLong(words()), true, None),
            (AiTrouble::BrokenReply, false, a_second),
            (AiTrouble::UselessReply(words()), true, None),
            (AiTrouble::Endless, true, None),
            (AiTrouble::Stopped, false, None),
            (AiTrouble::Other(words()), true, None),
        ] {
            assert_eq!(trouble.is_final(), is_final, "{trouble:?}");
            assert_eq!(trouble.waits(), waits, "{trouble:?}");
        }
    }
}
