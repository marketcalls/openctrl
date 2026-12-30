//! What the AI thought before its steps. It is signed or encrypted and belongs to one reply. If it does not come back with it
//! unchanged, the AI has to think everything again. If it comes back although something before it has changed, some services
//! refuse the whole request. So it only goes back if everything is certain, and to nobody but the service that sent it.

use crate::provider::Speaks;
use rig_core::completion::CompletionRequest;
use rig_core::message::{AssistantContent, AssistantMessage, CallId, Message, Origin, UserContent};
use rig_core::streaming::{Item, Part, PartKind, Relayed, StreamEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One reply exactly as the service sent it. The network fills it in, also after nobody listens any more. Clones belong
/// together.
#[derive(Clone, Default)]
pub(crate) struct Original(Arc<Mutex<Arriving>>);

#[derive(Clone, Default)]
struct Arriving {
    origin: Option<Origin>,
    /// By their place in the reply, because the provider library hands some of them over late.
    parts: BTreeMap<Part, AssistantContent>,
    /// Where the steps are, if it is not in words.
    steps: Option<Part>,
    whole: bool,
}

impl Original {
    fn arriving(&self) -> MutexGuard<'_, Arriving> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn take(&self, piece: &Relayed) {
        let mut arriving = self.arriving();
        match piece {
            Relayed::Origin(origin) => arriving.origin = Some(origin.clone()),
            Relayed::Done(_) => arriving.whole = true,
            Relayed::Item(Item::Event(StreamEvent::Start {
                part,
                kind: PartKind::ToolCall,
                ..
            })) => {
                arriving.steps.get_or_insert(*part);
            }
            Relayed::Item(Item::Event(StreamEvent::End { part, content })) => {
                arriving.parts.insert(*part, content.clone());
            }
            Relayed::Item(_) | Relayed::Usage(_) => {}
        }
    }

    /// Nothing if something may still be missing.
    fn so_far(&self, speaks: Speaks) -> Option<Arriving> {
        let mut arriving = self.arriving().clone();
        // Anthropic sends one part after the other. The rest can send thinking at the very end.
        let in_order = speaks == Speaks::Anthropic && arriving.steps.is_some();
        if let Some(steps) = arriving.steps {
            // The talk ends with the steps, so what came after them is not part of it.
            arriving.parts.retain(|part, _| *part <= steps);
        }
        (arriving.whole || in_order).then_some(arriving)
    }
}

impl Arriving {
    /// Puts it in the place of a reply of which only the steps or the words are known, and says how it calls its steps. Nothing
    /// if the AI did not think, because then nothing is missing.
    fn instead_of(&self, reply: &AssistantMessage) -> Option<(AssistantMessage, Option<CallId>)> {
        let thinks = |part: &AssistantContent| matches!(part, AssistantContent::Reasoning(_));
        if !self.parts.values().any(thinks) {
            return None;
        }
        let mut parts: Vec<_> = self.parts.values().cloned().collect();
        let mut id = None;
        if let [AssistantContent::Text(_)] = reply.content.as_slice() {
            // An empty list of steps beside an answer. Services refuse a call without its result, and it has none.
            parts.retain(|part| !matches!(part, AssistantContent::ToolCall(_)));
        }
        if let [AssistantContent::ToolCall(ours)] = reply.content.as_slice() {
            match parts.last_mut() {
                // Only the steps that were taken, if it was ended early.
                Some(AssistantContent::ToolCall(call)) => {
                    call.function = ours.function.clone();
                    id = Some(call.id.clone());
                }
                _ => parts.push(AssistantContent::ToolCall(ours.clone())),
            }
        }
        let mut whole = AssistantMessage::new(parts);
        // The provider library sends thinking back only to the same service and the same model.
        whole.origin = self.origin.clone();
        Some((whole, id))
    }
}

/// Of every reply that is part of the talk.
#[derive(Default)]
pub(crate) struct Originals {
    /// The talk as openctrl knows it, from its beginning to its newest reply, when it was last sent.
    talk: Vec<Arc<Message>>,
    /// Of every reply in there. Nothing for those whose thinking stays out.
    known: Vec<Option<Arriving>>,
    newest: Option<Newest>,
}

struct Newest {
    /// What was sent before it.
    talk: Vec<Arc<Message>>,
    words: String,
    original: Original,
}

impl Originals {
    /// Puts the replies back as they were, and says whether any thinking is in them. `replies` are the words of all of them.
    ///
    /// If one place has changed, what was thought before it stays out too, and never comes back: services allow it to be
    /// missing from the beginning on, but not in between.
    pub(crate) fn put_back(
        &mut self,
        request: &mut CompletionRequest,
        replies: &[&str],
        speaks: Speaks,
    ) -> bool {
        if !self.follows(&request.chat_history, replies, speaks) {
            self.known = vec![None; replies.len()];
        }
        let is_reply = |message: &Arc<Message>| matches!(**message, Message::Assistant(_));
        let newest = request.chat_history.iter().rposition(is_reply);
        self.talk = request.chat_history[..newest.map_or(0, |at| at + 1)].to_vec();
        self.replace(&mut request.chat_history)
    }

    fn replace(&self, talk: &mut [Arc<Message>]) -> bool {
        let mut known = self.known.iter();
        let (mut any, mut id) = (false, None);
        for message in talk {
            let new = match &**message {
                Message::Assistant(reply) => {
                    let original = known.next().and_then(Option::as_ref);
                    let original = original.and_then(|original| original.instead_of(reply));
                    original.map(|(original, called)| {
                        (any, id) = (true, called);
                        Message::Assistant(original)
                    })
                }
                Message::User { content } => id.take().map(|id| answer_to(id, content)),
                Message::System { .. } => None,
            };
            if let Some(new) = new {
                *message = Arc::new(new);
            }
        }
        any
    }

    /// Whether everything in the talk is what was sent before, and then what came back.
    fn follows(&mut self, talk: &[Arc<Message>], replies: &[&str], speaks: Speaks) -> bool {
        let Some(newest) = self.newest.take() else {
            return replies.len() == self.known.len() && talk.starts_with(&self.talk);
        };
        let same = replies.len() == self.known.len() + 1
            && replies.last() == Some(&newest.words.as_str())
            && talk.starts_with(&newest.talk);
        let original = newest.original.so_far(speaks).filter(|_| same);
        let follows = original.is_some();
        self.known.push(original);
        follows
    }

    /// The end of a reply that was ended early arrives in the background, and tests wait for it.
    #[cfg(test)]
    pub(crate) fn has_all_of_the_newest(&self, speaks: Speaks) -> bool {
        let newest = self.newest.as_ref();
        newest.is_some_and(|newest| newest.original.so_far(speaks).is_some())
    }

    /// A reply is here. `talk` is what openctrl knew when it was asked for.
    pub(crate) fn add(&mut self, talk: Vec<Arc<Message>>, words: &str, original: Original) {
        self.newest = Some(Newest {
            talk,
            words: words.into(),
            original,
        });
    }

    /// The service did not take it back.
    pub(crate) fn forget(&mut self) {
        self.known.fill_with(|| None);
    }
}

/// The result of steps names them the way they are named themselves.
fn answer_to(id: CallId, content: &[UserContent]) -> Message {
    let mut content = content.to_vec();
    for part in &mut content {
        if let UserContent::ToolResult(result) = part {
            result.call = id.clone();
        }
    }
    Message::User { content }
}
