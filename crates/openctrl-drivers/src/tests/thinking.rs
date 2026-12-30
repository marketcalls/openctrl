//! What the AI thought comes back with the reply that it belongs to, exactly as it was sent. If that is not certain, none of it
//! up to there does, because some services refuse a request over it.

use super::server::{Answer, Play};
use super::wire::{End, THOUGHT, beside, failed, steps, thought, words};
use super::*;
use crate::provider::KNOWN;
use crate::talk;
use crate::thinking::{Original, Originals};
use rig_core::message::{AssistantContent, Reasoning};
use rig_core::streaming::{Item, Part, PartKind, Relayed, StreamEvent};
use serde_json::{Value, json};
use std::collections::HashSet;

const PRESS: &str = "{\"steps\":[{\"do\":\"press\",\"control\":7,\"n\":1}]}";
const LOOK: &str = "{\"steps\":[{\"do\":\"look\",\"n\":1}]}";
const LOOK_TWICE: &str = "{\"steps\":[{\"do\":\"look\",\"n\":1},{\"do\":\"look\",\"n\":2}]}";
const TYPE: &str = "{\"steps\":[{\"do\":\"type\",\"control\":9,\"text\":\"code 4711\",\"n\":1}]}";
const TYPE_MASKED: &str =
    "{\"steps\":[{\"do\":\"type\",\"control\":9,\"text\":\"code ****\",\"n\":1}]}";

const RESULT: &str = "Done: 1. [9] field Name";

/// All that take it back. Of the others that share the common format, nobody knows whether they do.
const THINKING: [Speaks; 3] = [Speaks::Anthropic, Speaks::OpenAi, Speaks::OpenRouter];

/// A connection to a server, and the talk so far.
struct Task {
    connection: Connection,
    server: Server,
    speaks: Speaks,
    request: Request,
}

impl Task {
    fn new(speaks: Speaks, answers: impl IntoIterator<Item = Answer>) -> Task {
        let server = Server::new(answers);
        Task {
            connection: connection(speaks, &server),
            server,
            speaks,
            request: request(),
        }
    }

    /// The server gives one reply for each of these texts.
    fn with(speaks: Speaks, replies: &[&str]) -> Task {
        let replies = replies.iter().enumerate();
        Task::new(speaks, replies.map(|(n, text)| reply(speaks, text, n)))
    }

    fn ask(&self) -> Result<Reply, AiTrouble> {
        let mut each = |_| ControlFlow::Continue(());
        self.connection
            .ask(&self.request, &Signal::default(), &mut each)
    }

    fn ask_for_one_step(&self) -> Reply {
        let mut each = |_| ControlFlow::Break(());
        self.connection
            .ask(&self.request, &Signal::default(), &mut each)
            .unwrap()
    }

    /// Gives a reply back, with what came of it.
    fn goes_on(&mut self, reply: &'static str) {
        self.request.turns.extend([
            Turn::Ai(Masked::fixed(reply)),
            Turn::Screen(Masked::fixed(RESULT)),
        ]);
    }

    /// Asks, and gives the reply back.
    fn round(&mut self, reply: &'static str) {
        assert_eq!(self.ask().unwrap().text, reply);
        self.goes_on(reply);
    }

    fn last_sent(&self) -> Value {
        self.server.seen().last().unwrap().json()
    }

    /// Compares for every reply in the newest request what the AI thought before it. The numbers are those of the replies.
    fn assert_thoughts(&self, expected: &[Option<usize>]) {
        let body = self.last_sent();
        let original = |n: &Option<usize>| n.map(|n| original(self.speaks, n));
        let expected: Vec<_> = expected.iter().map(original).collect();
        assert_eq!(thoughts(self.speaks, &body), expected, "{:?}", self.speaks);
        assert_every_call_has_its_result(self.speaks, &body);
    }
}

/// Every reply is its own, so that a test can tell them apart.
fn numbered(events: &[String], n: usize) -> Vec<String> {
    let ids = ["toolu_01T1x1fJ34qAmk2tNTrN7Up6", "call_1234xyz", THOUGHT];
    let number = |event: &String| {
        ids.iter().fold(event.clone(), |event, id| {
            event.replace(id, &format!("{id}{n}"))
        })
    };
    events.iter().map(number).collect()
}

fn reply(speaks: Speaks, text: &str, n: usize) -> Answer {
    Answer::stream(&numbered(&steps(speaks, &[text], End::Finished), n))
}

/// As the service sent it.
fn original(speaks: Speaks, n: usize) -> Value {
    let secret = format!("{THOUGHT}{n}");
    match speaks {
        Speaks::Anthropic => json!({"type": "thinking", "thinking": "", "signature": secret}),
        Speaks::OpenAi => {
            json!({"id": "rs_1", "type": "reasoning", "summary": [], "encrypted_content": secret})
        }
        _ => {
            let mut thought = thought();
            thought[0]["signature"] = secret.into();
            thought
        }
    }
}

fn thoughts(speaks: Speaks, body: &Value) -> Vec<Option<Value>> {
    if speaks == Speaks::OpenAi {
        let input = body["input"].as_array().unwrap();
        let calls = (0..input.len()).filter(|at| input[*at]["type"] == "function_call");
        let before = |at: usize| Some(input[at - 1].clone());
        let found: Vec<_> = calls
            .map(|at| before(at).filter(|item| item["type"] == "reasoning"))
            .collect();
        let all = input.iter().filter(|item| item["type"] == "reasoning");
        assert_eq!(all.count(), found.iter().flatten().count(), "{body}");
        return found;
    }
    let messages = body["messages"].as_array().unwrap();
    let replies = messages
        .iter()
        .filter(|message| message["role"] == "assistant");
    replies
        .map(|reply| match speaks {
            Speaks::Anthropic => match reply["content"].as_array().unwrap().as_slice() {
                [_call] => None,
                [thinking, _call] => Some(thinking.clone()),
                other => panic!("{other:?}"),
            },
            _ => reply.get("reasoning_details").cloned(),
        })
        .collect()
}

/// A request in which one of them is missing or named otherwise is refused.
fn assert_every_call_has_its_result(speaks: Speaks, body: &Value) {
    let list = match speaks {
        Speaks::OpenAi => &body["input"],
        _ => &body["messages"],
    };
    let of = |id: &Value| id.as_str().map(String::from);
    let (mut calls, mut results) = (vec![], vec![]);
    for item in list.as_array().unwrap() {
        match speaks {
            Speaks::Anthropic => {
                for part in item["content"].as_array().unwrap() {
                    calls.extend(of(&part["id"]));
                    results.extend(of(&part["tool_use_id"]));
                }
            }
            Speaks::OpenAi if item["type"] == "function_call" => calls.extend(of(&item["call_id"])),
            Speaks::OpenAi => results.extend(of(&item["call_id"])),
            _ => {
                calls.extend(of(&item["tool_calls"][0]["id"]));
                results.extend(of(&item["tool_call_id"]));
            }
        }
    }
    assert_eq!(calls, results, "{speaks:?}");
    // They have to be different, and a result with a wrong name would get lost on the way.
    let different: HashSet<_> = calls.iter().collect();
    assert_eq!(different.len(), calls.len(), "{speaks:?}: {calls:?}");
    let arrived = body.to_string().matches(RESULT).count();
    assert_eq!(arrived, calls.len(), "{speaks:?}: {body}");
}

/// Services refuse a call without its result, and an empty list beside an answer has none.
#[test]
fn an_answer_goes_back_without_the_empty_list_beside_it() {
    for speaks in THINKING {
        let answer = Answer::stream(&beside(speaks, "At three.", "{\"steps\":[]}"));
        let mut task = Task::new(speaks, [answer, reply(speaks, LOOK, 1)]);
        task.round("At three.");
        task.round(LOOK);
        let sent = task.last_sent();
        let turns = match speaks {
            Speaks::OpenAi => &sent["input"],
            _ => &sent["messages"],
        };
        let turns = turns.to_string();
        assert!(
            turns.contains("At three.") && turns.contains(THOUGHT),
            "{speaks:?}: {turns}"
        );
        for call in ["tool_use", "function_call", "tool_calls"] {
            assert!(!turns.contains(call), "{speaks:?}: {turns}");
        }
        assert_eq!(task.server.seen().len(), 2, "{speaks:?}");
    }
}

#[test]
fn what_the_ai_thought_goes_back_unchanged_with_its_reply() {
    for speaks in THINKING {
        let mut task = Task::with(speaks, &[PRESS, LOOK, TYPE, LOOK]);
        task.round(PRESS);
        task.assert_thoughts(&[]);
        task.round(LOOK);
        task.assert_thoughts(&[Some(0)]);
        task.request
            .turns
            .push(Turn::Person(Masked::fixed("And close it.")));
        task.round(TYPE);
        task.assert_thoughts(&[Some(0), Some(1)]);
        task.round(LOOK);
        task.assert_thoughts(&[Some(0), Some(1), Some(2)]);
    }
}

/// The provider library treats some models in its own way. None of them may lose anything.
#[test]
fn every_model_in_the_list_gets_back_what_it_thought() {
    for (service, speaks) in [("Anthropic", Speaks::Anthropic), ("OpenAI", Speaks::OpenAi)] {
        let known = KNOWN.iter().find(|known| known.name == service).unwrap();
        assert!(!known.models.is_empty());
        for model in known.models {
            let mut task = Task::with(speaks, &[PRESS, LOOK, LOOK]);
            let provider = task.connection.provider().clone();
            task.connection = Connection::new(provider, KEY, model.id);
            task.round(PRESS);
            task.round(LOOK);
            task.round(LOOK);
            assert_eq!(task.last_sent()["model"], model.id);
            task.assert_thoughts(&[Some(0), Some(1)]);
        }
    }
}

/// Some name them only within one reply.
#[test]
fn steps_that_a_service_calls_the_same_every_time_are_told_apart() {
    for speaks in THINKING {
        let always = Answer::stream(&steps(speaks, &[LOOK], End::Finished));
        let mut task = Task::new(speaks, [always]);
        task.round(LOOK);
        task.round(LOOK);
        task.round(LOOK);
        assert_every_call_has_its_result(speaks, &task.last_sent());
    }
}

#[test]
fn a_service_that_may_not_know_it_gets_no_thinking() {
    let mut task = Task::with(Speaks::Common, &[PRESS, LOOK]);
    task.round(PRESS);
    task.round(LOOK);
    assert!(!task.last_sent().to_string().contains("Save it."));
}

/// It refuses the request otherwise. Even if there is nothing to send, it wants the field.
#[test]
fn deepseek_gets_back_what_its_ai_thought() {
    let mut task = Task::with(Speaks::Common, &[PRESS, TYPE, LOOK]);
    // The provider library knows it by its address.
    let address = format!("{}/deepseek.com", task.server.address);
    let provider = Provider {
        address: Url::parse(&address).unwrap(),
        ..task.connection.provider().clone()
    };
    task.connection = Connection::new(provider, KEY, "deepseek-model").that_wants_thinking();
    task.round(PRESS);
    assert_eq!(task.ask().unwrap().text, TYPE);
    let reply = &task.last_sent()["messages"][2];
    assert_eq!(reply["reasoning_content"], "Save it.");
    assert_eq!(reply["tool_calls"][0]["function"]["arguments"], PRESS);
    task.goes_on(TYPE_MASKED);
    task.round(LOOK);
    for reply in [2, 4] {
        assert_eq!(task.last_sent()["messages"][reply]["reasoning_content"], "");
    }
    for (name, wants) in [("DeepSeek", true), ("Mistral", false), ("Ollama", false)] {
        let provider = Provider::known(name).unwrap();
        assert_eq!(provider.wants_thinking(), wants, "{name}");
    }
}

#[test]
fn if_a_reply_was_masked_the_thinking_up_to_it_stays_out_for_good() {
    for speaks in THINKING {
        let mut task = Task::with(speaks, &[PRESS, TYPE, LOOK, LOOK, LOOK]);
        task.round(PRESS);
        assert_eq!(task.ask().unwrap().text, TYPE);
        task.goes_on(TYPE_MASKED);
        task.round(LOOK);
        task.assert_thoughts(&[None, None]);
        assert!(!task.last_sent().to_string().contains("4711"));
        // What it thought after that belongs to the talk as it is now.
        task.round(LOOK);
        task.assert_thoughts(&[None, None, Some(2)]);
        task.round(LOOK);
        task.assert_thoughts(&[None, None, Some(2), Some(3)]);
    }
}

#[test]
fn if_anything_before_a_reply_has_changed_no_thinking_goes_back() {
    let changes: [fn(&mut Request); 5] = [
        |request| request.rules = Some(Masked::fixed("Work with more care.")),
        |request| request.rules = None,
        |request| request.turns[0] = Turn::Person(Masked::fixed("Save this ****.")),
        |request| request.turns[3] = Turn::Screen(Masked::fixed("Done: 1. [9] field Name ****")),
        |request| {
            request.turns.remove(1);
        },
    ];
    for speaks in THINKING {
        for change in changes {
            let mut task = Task::with(speaks, &[PRESS, LOOK, LOOK]);
            task.round(PRESS);
            task.round(LOOK);
            change(&mut task.request);
            task.round(LOOK);
            task.assert_thoughts(&[None, None]);
        }
    }
}

/// Only the newest look has one, so the talk is not the same any more in the next request.
#[test]
fn a_picture_that_is_gone_counts_as_a_change() {
    let speaks = Speaks::Anthropic;
    let original = Original::default();
    let part = Part::new(0);
    let (kind, name) = (PartKind::ToolCall, None);
    let content = AssistantContent::Reasoning(Reasoning::new("Save it."));
    for event in [
        StreamEvent::End { part, content },
        StreamEvent::Start {
            part: Part::new(1),
            kind,
            name,
        },
    ] {
        original.take(&Relayed::Item(Item::Event(event)));
    }
    for (picture, goes_back) in [
        (None, true),
        (Some((b"a picture".as_slice(), PictureKind::Png)), false),
    ] {
        let mut talk = request();
        let sent = talk::with_pictures(&talk, picture.as_slice(), speaks, false, true).unwrap();
        let mut originals = Originals::default();
        originals.add(sent.chat_history, LOOK, original.clone());
        talk.turns.push(Turn::Ai(Masked::fixed(LOOK)));
        let mut next = talk::request(&talk, speaks, false, true).unwrap();
        assert_eq!(originals.put_back(&mut next, &[LOOK], speaks), goes_back);
    }
}

#[test]
fn a_reply_that_openctrl_does_not_know_ends_what_goes_back() {
    for speaks in THINKING {
        let mut task = Task::with(speaks, &[PRESS, LOOK]);
        task.round(PRESS);
        task.goes_on(LOOK);
        task.round(LOOK);
        task.assert_thoughts(&[None, None]);
    }
}

#[test]
fn a_reply_that_was_ended_early_goes_back_with_its_thinking_and_only_the_steps_that_were_taken() {
    for speaks in THINKING {
        let mut task = Task::with(speaks, &[LOOK_TWICE, LOOK]);
        assert_eq!(task.ask_for_one_step().text, LOOK, "{speaks:?}");
        // The end of the reply is read in the background.
        assert!(wait_until(|| {
            task.connection.originals().has_all_of_the_newest(speaks)
        }));
        task.goes_on(LOOK);
        task.round(LOOK);
        task.assert_thoughts(&[Some(0)]);
        let sent = task.last_sent().to_string();
        assert!(!sent.contains("\"n\":2") && !sent.contains("\\\"n\\\":2"));
    }
}

/// Only Anthropic has always sent all of it before the first step.
#[test]
fn thinking_that_may_not_be_complete_stays_out_with_all_before_it() {
    for speaks in THINKING {
        let mut events = steps(speaks, &[LOOK], End::Finished);
        let step = events.iter().position(|event| event.contains("look"));
        events.truncate(step.unwrap() + 1);
        let half = Answer::stream(&numbered(&events, 1)).then(Play::Hold);
        let answers = [reply(speaks, PRESS, 0), half, reply(speaks, LOOK, 2)];
        let mut task = Task::new(speaks, answers);
        task.round(PRESS);
        assert_eq!(task.ask_for_one_step().text, LOOK, "{speaks:?}");
        task.goes_on(LOOK);
        task.round(LOOK);
        task.assert_thoughts(&match speaks {
            Speaks::Anthropic => [Some(0), Some(1)],
            _ => [None, None],
        });
    }
}

#[test]
fn a_reply_that_broke_off_leaves_no_thinking_behind() {
    for speaks in THINKING {
        let mut events = steps(speaks, &["{\"steps\":["], End::Finished);
        events.truncate(events.len() - 3);
        let broken = Answer::stream(&numbered(&events, 7)).then(Play::BreakOff);
        let whole = |n| reply(speaks, LOOK, n);
        let answers = [whole(0), broken.clone(), broken, whole(1), whole(2)];
        let mut task = Task::new(speaks, answers.clone());
        task.round(LOOK);
        assert_eq!(task.ask(), Err(AiTrouble::BrokenReply), "{speaks:?}");
        task.round(LOOK);
        task.assert_thoughts(&[Some(0)]);
        task.round(LOOK);
        task.assert_thoughts(&[Some(0), Some(1)]);

        // Between the two requests, something was masked.
        let mut task = Task::new(speaks, answers);
        task.round(LOOK);
        assert!(task.ask().is_err(), "{speaks:?}");
        task.request.turns[0] = Turn::Person(Masked::fixed("Save this ****."));
        task.round(LOOK);
        task.assert_thoughts(&[None]);
    }
}

#[test]
fn a_request_that_is_refused_over_the_thinking_is_sent_once_more_without_it() {
    for speaks in THINKING {
        let refusal = "{\"error\":{\"type\":\"invalid_request_error\",\"message\":\"The prefix has changed.\"}}";
        let refused = Answer::refusal(400, refusal);
        let whole = |n| reply(speaks, LOOK, n);
        let answers = [whole(0), refused.clone(), whole(1), whole(2), refused];
        let mut task = Task::new(speaks, answers);
        task.round(LOOK);
        task.round(LOOK);
        assert_eq!(task.server.seen().len(), 3, "{speaks:?}");
        task.assert_thoughts(&[None]);
        // What stayed out once never comes back.
        task.round(LOOK);
        task.assert_thoughts(&[None, Some(1)]);
        // It is not sent again and again.
        assert!(task.ask().is_err(), "{speaks:?}");
        assert_eq!(task.server.seen().len(), 6, "{speaks:?}");
        assert!(task.ask().is_err(), "{speaks:?}");
        assert_eq!(task.server.seen().len(), 7, "{speaks:?}");
    }
}

/// The same request would do the first step twice.
#[test]
fn nothing_is_sent_once_more_after_a_step_was_handed_over() {
    let speaks = Speaks::OpenRouter;
    let begin = LOOK.trim_end_matches("]}");
    let mut events = steps(speaks, &[begin], End::Finished);
    let step = events.iter().position(|event| event.contains("look"));
    events.truncate(step.unwrap() + 1);
    events.push(failed(speaks).replace("502", "400"));
    let refused = Answer::stream(&events);
    let mut task = Task::new(speaks, [reply(speaks, LOOK, 0), refused]);
    task.round(LOOK);
    let mut handed = 0;
    let end = task
        .connection
        .ask(&task.request, &Signal::default(), &mut |_| {
            handed += 1;
            ControlFlow::Continue(())
        });
    assert!(end.is_err());
    assert_eq!((handed, task.server.seen().len()), (1, 2));
}

#[test]
fn thinking_in_the_middle_of_a_reply_goes_back_to_its_place() {
    let speaks = Speaks::Anthropic;
    let mut events = numbered(&words(speaks, &["I save it."], End::Finished), 0);
    events.truncate(events.len() - 2);
    let rest = numbered(&steps(speaks, &[LOOK], End::Finished), 1);
    events.extend(rest[1..].iter().map(|event| {
        let event = event.replace("\"index\":1", "\"index\":3");
        event.replace("\"index\":0", "\"index\":2")
    }));
    let mut task = Task::new(speaks, [Answer::stream(&events), reply(speaks, LOOK, 2)]);
    task.round(LOOK);
    task.round(LOOK);
    let body = task.last_sent();
    let content = body["messages"][1]["content"].as_array().unwrap();
    let words = json!({"type": "text", "text": "I save it."});
    let expected = [original(speaks, 0), words, original(speaks, 1)];
    assert_eq!(content[..3], expected);
    assert_eq!(content[3]["type"], "tool_use");
    assert_every_call_has_its_result(speaks, &body);
}

/// The talk goes on with what came of the steps, so nothing can stand between the two.
#[test]
fn what_the_ai_wrote_after_its_steps_does_not_go_back() {
    let speaks = Speaks::Anthropic;
    let mut events = numbered(&steps(speaks, &[LOOK], End::Finished), 0);
    let end = events.split_off(events.len() - 2);
    let text = numbered(&words(speaks, &["I looked."], End::Finished), 0);
    let text = text[5..text.len() - 2].iter();
    events.extend(text.map(|event| event.replace("\"index\":1", "\"index\":2")));
    events.extend(end);
    assert!(events.concat().contains("I looked."));
    let mut task = Task::new(speaks, [Answer::stream(&events), reply(speaks, LOOK, 1)]);
    task.round(LOOK);
    task.round(LOOK);
    task.assert_thoughts(&[Some(0)]);
}

#[test]
fn a_reply_in_words_takes_its_thinking_with_it() {
    let speaks = Speaks::Anthropic;
    let answer = numbered(&words(speaks, &["Yes."], End::Finished), 0);
    let mut task = Task::new(speaks, [Answer::stream(&answer)]);
    task.round("Yes.");
    task.round("Yes.");
    let expected = json!([original(speaks, 0), {"type": "text", "text": "Yes."}]);
    assert_eq!(task.last_sent()["messages"][1]["content"], expected);
}
