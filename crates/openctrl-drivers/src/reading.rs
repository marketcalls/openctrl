//! Puts one reply together while it arrives.

use crate::list::List;
use crate::talk::TOOL;
use crate::trouble::Failure;
use openctrl_core::ai::Step;
use rig_core::completion::{CompletionResponse, FinishReason};
use rig_core::message::{AssistantContent, ToolFunction};
use rig_core::streaming::{Item, Part, PartKind, Relayed, StreamEvent};
use serde_json::{Map, Value, json};

const MOST_BYTES: usize = 1024 * 1024;

#[derive(Default)]
pub(crate) struct Reading {
    list: List,
    call: Option<Part>,
    /// Words outside of a tool call.
    said: String,
    /// The first piece is here.
    pub(crate) began: bool,
}

/// What came of a piece.
pub(crate) enum News {
    Nothing,
    Steps(Vec<Step>),
    /// These steps are fine, but nothing after them.
    StepsAndFailure(Vec<Step>, Failure),
    /// The service gave up in the middle and wrote why.
    GaveUp(Value),
    /// The last step, if the reply was in words, and the whole text.
    Whole(Option<Step>, String),
}

impl Reading {
    pub(crate) fn take(&mut self, piece: Relayed) -> News {
        match piece {
            Relayed::Item(Item::Event(event)) => {
                self.began = true;
                return self.event(event);
            }
            Relayed::Done(response) => return self.end(&response),
            Relayed::Origin(_) | Relayed::Usage(_) | Relayed::Item(Item::Unknown(_)) => {}
        }
        News::Nothing
    }

    /// The whole text if every step is here, although the reply never ended properly.
    pub(crate) fn whole(&self) -> Option<String> {
        self.list.is_whole().then(|| self.list.text().into())
    }

    /// As if the reply had ended after so many steps.
    pub(crate) fn first(&self, steps: usize) -> String {
        match self.call {
            Some(_) => self.list.first(steps),
            None => self.said.clone(),
        }
    }

    fn event(&mut self, event: StreamEvent) -> News {
        match event {
            StreamEvent::Start {
                part,
                kind: PartKind::ToolCall,
                name,
            } => {
                let known = name.is_some_and(|name| name == TOOL);
                if !known || self.call.is_some() {
                    return News::StepsAndFailure(vec![], Failure::broken());
                }
                self.call = Some(part);
            }
            // This is how the provider library closes a call to which nothing came. The end says why.
            StreamEvent::Arguments { json, .. } if json == "{}" && self.list.text().is_empty() => {}
            StreamEvent::Arguments { part, json } if self.call == Some(part) => {
                let steps = self.list.add(&json);
                return match self.list.is_broken() {
                    true => {
                        let why = self.list.what_is_wrong();
                        News::StepsAndFailure(steps, Failure::useless(why))
                    }
                    false => News::Steps(steps),
                };
            }
            StreamEvent::Text { text, .. } => {
                self.said.push_str(&text);
                if self.said.len() > MOST_BYTES {
                    return News::StepsAndFailure(vec![], Failure::broken());
                }
            }
            StreamEvent::End {
                part,
                content: AssistantContent::ToolCall(call),
            } if self.call == Some(part)
                && self.list.is_whole()
                && !self.is_same(&call.function) =>
            {
                return News::StepsAndFailure(vec![], Failure::broken());
            }
            _ => {}
        }
        News::Nothing
    }

    /// Some services send everything once more at the end. If a piece was lost or came twice, it shows here at the latest.
    fn is_same(&self, call: &ToolFunction) -> bool {
        serde_json::from_str(self.list.text()).is_ok_and(|steps: Map<_, _>| steps == call.arguments)
    }

    fn end(&mut self, response: &CompletionResponse) -> News {
        // Some services end the reply properly with an error in it.
        let error = response.raw.get("error").filter(|error| error.is_object());
        if let Some(error) = error
            && !self.list.is_whole()
        {
            return News::GaveUp(json!({ "error": error }));
        }
        let reason = response.finish_reason();
        let failure = match (&reason, self.call) {
            (Some(FinishReason::ContentFilter), _) => Failure::declined(),
            (_, Some(_)) if self.list.is_whole() => {
                return News::Whole(None, self.list.text().into());
            }
            (Some(FinishReason::Length), _) => Failure::too_long(),
            (Some(FinishReason::Stop | FinishReason::ToolCalls), _)
                if self.list.is_empty() && self.said.trim().is_empty() =>
            {
                Failure::empty()
            }
            (Some(FinishReason::Other(_)), _) | (_, Some(_)) => Failure::broken(),
            (_, None) if self.said.trim().is_empty() => Failure::broken(),
            (_, None) => {
                return News::Whole(Some(Step::Say(self.said.trim().into())), self.said.clone());
            }
        };
        News::StepsAndFailure(vec![], failure)
    }
}
