//! Steps come one by one from the real format of every service, and a step that was cut off never does.

use super::server::{Answer, Play, Server};
use super::wire::{ALL, End, beside, steps, words};
use super::*;
use crate::connection::SoFar;
use crate::talk;
use openctrl_core::action::Action;
use openctrl_core::screen::ControlId;
use serde_json::json;
use std::time::{Duration, Instant};

const PIECES: [&str; 8] = [
    "",
    "{\"steps\":",
    "[{\"do\":\"press\",\"control\":7,\"n\":1}",
    ",{\"do\":\"type\",\"control\":8,\"te",
    "xt\":\"Hé, \\\"Sam\\\" 🙂}]\",\"n\":2},{\"do\"",
    ":\"look\",\"n\":3},",
    "{\"do\":\"done\",\"text\":\"Saved.\",\"n\":4}",
    "]}",
];

fn expected() -> Vec<Step> {
    vec![
        Step::Do(Action::Press(ControlId(7))),
        Step::Do(Action::Type(ControlId(8), "Hé, \"Sam\" 🙂}]".into())),
        Step::Look,
        Step::Done("Saved.".into()),
    ]
}

#[test]
fn every_service_is_understood() {
    for speaks in ALL {
        let server = Server::new([Answer::stream(&steps(speaks, &PIECES, End::Finished))]);
        let (steps, end) = ask(&connection(speaks, &server));
        let reply = end.unwrap_or_else(|trouble| panic!("{speaks:?}: {trouble:?}"));
        assert_eq!(steps, expected(), "{speaks:?}");
        assert_eq!(reply.text, PIECES.concat(), "{speaks:?}");
        assert_eq!(server.seen().len(), 1, "{speaks:?}");
    }
}

/// So few that a cut at every single byte takes seconds and not minutes.
const SHORT: [&str; 2] = [
    "{\"steps\":[{\"do\":\"say\",\"text\":\"é\",\"n\":1},",
    "{\"do\":\"look\",\"n\":2}]}",
];

#[test]
fn a_reply_that_breaks_off_anywhere_gives_whole_steps_or_nothing() {
    let all = [Step::Say("é".into()), Step::Look];
    std::thread::scope(|scope| {
        for speaks in ALL {
            let all = &all;
            scope.spawn(move || {
                let bytes = steps(speaks, &SHORT, End::Finished).concat().into_bytes();
                let request = talk::request(&request(), speaks, false, false).unwrap();
                let server = Server::new([]);
                let mut seen = [0; 3];
                for cut in 0..bytes.len() {
                    let answer = Answer::stream(&[]).then(Play::Send(bytes[..cut].into()));
                    // The line can go dead, or somebody in between ends the reply as if this was all.
                    server.now(match cut % 2 {
                        0 => answer.then(Play::BreakOff),
                        _ => answer,
                    });
                    let mut steps = vec![];
                    let mut each = |step| {
                        steps.push(step);
                        ControlFlow::Continue(())
                    };
                    let (signal, mut so_far) = (Signal::default(), SoFar::default());
                    let end = connection(speaks, &server).once(
                        request.clone(),
                        &signal,
                        &mut each,
                        &mut so_far,
                    );
                    let at = format!("{speaks:?} at {cut}: {steps:?}, {end:?}");
                    assert_eq!(steps, all[..steps.len()], "{at}");
                    match end {
                        Ok(text) => assert_eq!((steps.len(), text), (2, SHORT.concat()), "{at}"),
                        Err(failure) => assert_eq!(failure.trouble, AiTrouble::BrokenReply, "{at}"),
                    }
                    seen[steps.len()] += 1;
                }
                assert!(seen.iter().all(|cuts| *cuts > 10), "{speaks:?}: {seen:?}");
            });
        }
    });
}

#[test]
fn nothing_is_asked_again_when_a_step_may_have_run() {
    for speaks in ALL {
        let events = steps(speaks, &PIECES, End::Finished);
        let last = events
            .iter()
            .position(|event| event.contains("Saved."))
            .unwrap();
        let half = Answer::stream(&events[..last]).then(Play::BreakOff);
        let server = Server::new([half, Answer::stream(&events)]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(steps, expected()[..steps.len()], "{speaks:?}");
        assert!(!steps.is_empty(), "{speaks:?}");
        assert_eq!(end, Err(AiTrouble::BrokenReply), "{speaks:?}");
        assert_eq!(server.seen().len(), 1, "{speaks:?}");
    }
}

#[test]
fn a_reply_that_broke_off_before_the_first_step_is_asked_for_once_more() {
    for speaks in ALL {
        let events = steps(speaks, &PIECES, End::Finished);
        for begin in [&events[..0], &events[..3]] {
            let half = Answer::stream(begin).then(Play::BreakOff);
            let server = Server::new([half.clone(), Answer::stream(&events)]);
            let (steps, end) = ask(&connection(speaks, &server));
            assert_eq!(steps, expected(), "{speaks:?}");
            assert!(end.is_ok(), "{speaks:?}");

            let server = Server::new([half]);
            let (steps, end) = ask(&connection(speaks, &server));
            assert_eq!(
                (steps, end),
                (vec![], Err(AiTrouble::BrokenReply)),
                "{speaks:?}"
            );
            assert_eq!(server.seen().len(), 2, "{speaks:?}");
        }
    }
}

#[test]
fn it_does_not_matter_how_the_network_cuts_a_reply() {
    for speaks in ALL {
        for size in [1, 7, 64] {
            let answer = Answer::stream(&steps(speaks, &PIECES, End::Finished));
            let pause = Duration::from_micros(if size == 1 { 0 } else { 200 });
            let server = Server::new([answer.in_pieces(size, pause)]);
            let (steps, end) = ask(&connection(speaks, &server));
            assert_eq!(steps, expected(), "{speaks:?}, {size}");
            assert!(end.is_ok(), "{speaks:?}, {size}");
        }
    }
}

#[test]
fn a_step_is_there_while_the_next_one_is_still_being_written() {
    for speaks in ALL {
        let mut answer = Answer::stream(&[]);
        for event in steps(speaks, &PIECES, End::Finished) {
            let last_piece = event.contains("Saved.");
            if last_piece
                && !answer
                    .plays
                    .iter()
                    .any(|play| matches!(play, Play::Wait(_)))
            {
                answer = answer.then(Play::Wait(Duration::from_millis(400)));
            }
            answer = answer.then(Play::Send(event.into_bytes()));
        }
        let server = Server::new([answer]);
        let mut times = vec![];
        connection(speaks, &server)
            .ask(&request(), &Signal::default(), &mut |_| {
                times.push(Instant::now());
                ControlFlow::Continue(())
            })
            .unwrap();
        let waited = times[3] - times[2];
        assert!(
            waited > Duration::from_millis(300),
            "{speaks:?}: all came at once, {waited:?}"
        );
    }
}

#[test]
fn a_step_that_the_length_limit_cut_off_is_never_handed_over() {
    for speaks in ALL {
        let cut = &PIECES[..4];
        let server = Server::new([Answer::stream(&steps(speaks, cut, End::TooLong))]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(steps, expected()[..1], "{speaks:?}");
        let why = useless(end.map(|reply| reply.text));
        assert!(why.contains("too long"), "{speaks:?}: {why}");
    }
}

#[test]
fn the_same_request_is_not_sent_again_if_the_reply_was_too_long() {
    for speaks in ALL {
        for answer in [
            steps(speaks, &["{\"steps\":[{\"do\":\"say\",\"te"], End::TooLong),
            words(speaks, &["It was a dark and"], End::TooLong),
        ] {
            let server = Server::new([Answer::stream(&answer)]);
            let (steps, end) = ask(&connection(speaks, &server));
            assert_eq!(steps, [], "{speaks:?}");
            let why = useless(end.map(|reply| reply.text));
            assert!(why.contains("too long"), "{speaks:?}: {why}");
            // "Fewer steps" alone does not help with a single one.
            assert!(why.contains("type only its next part"), "{speaks:?}: {why}");
            assert_eq!(server.seen().len(), 1, "{speaks:?}");
        }
    }
}

/// Some servers set no limit of their own, and a small model can think in circles for hours.
#[test]
fn a_reply_without_an_end_is_ended() {
    let long = |letters| "é".repeat(letters);
    for speaks in [Speaks::Common, Speaks::OpenRouter] {
        let thinks = |letters| {
            let usual = steps(speaks, &PIECES, End::Finished).into_iter();
            let events: Vec<_> = usual
                .map(|event| event.replace("Save it.", &long(letters)))
                .collect();
            assert!(events.iter().any(|event| event.len() > letters));
            let server = Server::new([Answer::stream(&events)]);
            ask(&connection(speaks, &server))
        };
        let (steps, end) = thinks(30_000);
        assert_eq!(steps, expected(), "{speaks:?}");
        assert!(end.is_ok(), "{speaks:?}: {end:?}");
        let (steps, end) = thinks(70_000);
        assert_eq!(steps, [], "{speaks:?}");
        assert_eq!(end, Err(AiTrouble::Endless), "{speaks:?}");
    }
    for speaks in ALL {
        let piece = long(10_000);
        // In words, as some models think.
        let answer = |pieces| {
            let words = words(speaks, &vec![piece.as_str(); pieces], End::Finished);
            let server = Server::new([Answer::stream(&words)]);
            ask(&connection(speaks, &server)).1
        };
        assert!(answer(6).is_ok(), "{speaks:?}");
        assert_eq!(answer(7), Err(AiTrouble::Endless), "{speaks:?}");
        // In a step. The one before it has run.
        let mut pieces = PIECES[..4].to_vec();
        pieces.extend([piece.as_str(); 7]);
        let server = Server::new([Answer::stream(&steps(speaks, &pieces, End::Finished))]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(steps, expected()[..1], "{speaks:?}");
        let why = useless(end.map(|reply| reply.text));
        assert!(why.contains("too long"), "{speaks:?}: {why}");
    }
}

#[test]
fn an_event_that_comes_twice_never_makes_a_step_twice() {
    let pieces = [
        "{\"steps\":[",
        "{\"do\":\"press\",\"control\":7,\"n\":1}",
        ",{\"do\":\"look\",\"n\":2}",
        ",{\"do\":\"done\",\"text\":\"Saved.\",\"n\":3}",
        "]}",
    ];
    let all = [
        Step::Do(Action::Press(ControlId(7))),
        Step::Look,
        Step::Done("Saved.".into()),
    ];
    for speaks in ALL {
        let events = steps(speaks, &pieces, End::Finished);
        for twice in 0..events.len() {
            let mut answer = events.clone();
            answer.insert(twice, events[twice].clone());
            let server = Server::new([Answer::stream(&answer)]);
            let (steps, end) = ask(&connection(speaks, &server));
            let at = format!(
                "{speaks:?}: {} came twice, {steps:?}, {end:?}",
                events[twice]
            );
            assert!(steps.len() <= 3, "{at}");
            assert_eq!(steps, all[..steps.len()], "{at}");
            assert!(end.is_err() || steps.len() == 3, "{at}");
        }
    }
}

#[test]
fn an_answer_in_words_is_said_when_it_is_whole() {
    for speaks in ALL {
        let answer = words(speaks, &["It is ", "raining, é 🙂.\n"], End::Finished);
        let server = Server::new([Answer::stream(&answer)]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(
            steps,
            [Step::Say("It is raining, é 🙂.".into())],
            "{speaks:?}"
        );
        assert_eq!(end.unwrap().text, "It is raining, é 🙂.\n", "{speaks:?}");

        let lost = Answer::stream(&answer[..answer.len() / 2]);
        let server = Server::new([lost.then(Play::BreakOff)]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(
            (steps, end),
            (vec![], Err(AiTrouble::BrokenReply)),
            "{speaks:?}"
        );
    }
}

#[test]
fn words_that_ended_for_an_unknown_reason_are_not_taken_for_whole() {
    for (speaks, reason) in [
        (Speaks::Anthropic, "\"end_turn\""),
        (Speaks::OpenRouter, "\"finish_reason\":\"stop\""),
        (Speaks::Common, "\"finish_reason\":\"stop\""),
    ] {
        let new = reason
            .replace("end_turn", "new_reason")
            .replace("stop", "new_reason");
        let answer: Vec<String> = words(speaks, &["Send it to"], End::Finished)
            .iter()
            .map(|event| event.replace(reason, &new))
            .collect();
        assert!(answer.concat().contains("new_reason"), "{speaks:?}");
        let server = Server::new([Answer::stream(&answer)]);
        let end = (vec![], Err(AiTrouble::BrokenReply));
        assert_eq!(ask(&connection(speaks, &server)), end, "{speaks:?}");
    }
}

fn useless(end: Result<String, AiTrouble>) -> String {
    match end {
        Err(AiTrouble::UselessReply(why)) => why,
        end => panic!("{end:?}"),
    }
}

#[test]
fn an_empty_reply_is_not_asked_for_again_in_the_same_words() {
    for speaks in ALL {
        for answer in [
            words(speaks, &[], End::Finished),
            words(speaks, &[" \n"], End::Finished),
            steps(speaks, &["{\"steps\":[]}"], End::Finished),
            steps(speaks, &["{}"], End::Finished),
            steps(speaks, &[], End::Finished),
        ] {
            let server = Server::new([Answer::stream(&answer)]);
            let (steps, end) = ask(&connection(speaks, &server));
            assert_eq!(steps, []);
            let why = useless(end.map(|reply| reply.text));
            assert!(why.contains("empty"), "{why}");
            assert_eq!(server.seen().len(), 1, "{speaks:?}: {answer:?}");
        }
    }
}

#[test]
fn the_ai_hears_which_step_nobody_understands() {
    for speaks in ALL {
        for (reply, words) in [
            (
                r#"{"steps":[{"do":"look","n":1},{"do":"fly","to":"Rome","n":2}]}"#,
                ["Step 2", "\"fly\"", "\"to\":\"Rome\""],
            ),
            (
                r#"{"steps":[{"do":"look","n":1},{"do":"press","n":2}]}"#,
                ["Step 2", "\"control\"", "\"press\""],
            ),
            (
                r#"{"steps":"[{\"do\":\"look\",\"n\":1}]"}"#,
                ["\"steps\"", "list", "text"],
            ),
        ] {
            let server = Server::new([Answer::stream(&steps(speaks, &[reply], End::Finished))]);
            let (_, end) = ask(&connection(speaks, &server));
            let why = useless(end.map(|reply| reply.text));
            for word in words {
                assert!(why.contains(word), "{speaks:?}: {word} in {why}");
            }
            assert_eq!(server.seen().len(), 1, "{speaks:?}");
        }
    }
}

#[test]
fn only_the_one_tool_is_understood() {
    for speaks in ALL {
        let other: Vec<String> = steps(speaks, &PIECES, End::Finished)
            .iter()
            .map(|event| event.replace("do_steps", "run_command"))
            .collect();
        let server = Server::new([Answer::stream(&other)]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(steps, [], "{speaks:?}");
        // The same request would only bring the same tool again.
        let why = useless(end.map(|reply| reply.text));
        assert!(why.contains("do_steps"), "{speaks:?}: {why}");
        assert_eq!(server.seen().len(), 1, "{speaks:?}");
    }
}

/// What stands in an answer can come from the screen, so it never runs. And nobody wants to read it.
#[test]
fn steps_that_are_written_as_words_are_neither_run_nor_shown() {
    for reply in [
        r#"{"steps":[{"do":"press","control":7,"n":1}]}"#,
        "I open it.\n```json\n{\n  \"steps\": [\n    {\"n\": 1, \"do\": \"open_app\", \"app\": \"Notes\"}\n  ]\n}\n```",
        r#"<tool_call>{"name":"do_steps","arguments":{"steps":[{"do":"look","n":1}]}}</tool_call>"#,
        r#"[{"do":"open_app","app":"Notes"}]"#,
        r#"{"do" : "done", "text": "Ready."}"#,
        "do_steps(steps=[{'do': 'look', 'n': 1}])",
        // Small models lose a bracket at the end.
        r#"{"steps":[{"do":"open_app","app":"Notes","n":1}"#,
    ] {
        for speaks in ALL {
            let server = Server::new([Answer::stream(&words(speaks, &[reply], End::Finished))]);
            let (steps, end) = ask(&connection(speaks, &server));
            assert_eq!(steps, [], "{speaks:?}: {reply}");
            let why = useless(end.map(|reply| reply.text));
            assert!(why.contains("do_steps"), "{why}");
            assert_eq!(server.seen().len(), 1, "{speaks:?}");
        }
    }
    for answer in [
        "Send {\"name\": \"Sam\"} to that address.",
        "Three steps: [1] open it, [2] sign, [3] send it back.",
        "He wrote \"do it\": that is all.",
    ] {
        let reply = words(Speaks::Common, &[answer], End::Finished);
        let server = Server::new([Answer::stream(&reply)]);
        let (steps, _) = ask(&connection(Speaks::Common, &server));
        assert_eq!(steps, [Step::Say(answer.into())]);
    }
}

#[test]
fn words_beside_an_empty_list_are_the_answer() {
    for speaks in ALL {
        let reply = beside(speaks, "At three.", "{\"steps\":[]}");
        let server = Server::new([Answer::stream(&reply)]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(
            steps,
            [Step::Say("At three.".into())],
            "{speaks:?}: {end:?}"
        );
        assert_eq!(end.unwrap().text, "At three.", "{speaks:?}");
        assert_eq!(server.seen().len(), 1, "{speaks:?}");

        // Here the steps themselves may be missing, so the AI has to say which of the two it meant.
        let server = Server::new([Answer::stream(&beside(speaks, "I open it.", "{}"))]);
        let (steps, end) = ask(&connection(speaks, &server));
        assert_eq!(steps, [], "{speaks:?}");
        let why = useless(end.map(|reply| reply.text));
        assert!(why.contains("without any steps"), "{speaks:?}: {why}");
        assert_eq!(server.seen().len(), 1, "{speaks:?}");
    }
}

#[test]
fn a_second_tool_call_in_one_reply_is_not_run() {
    let call = |index: u8, arguments: &str| {
        let call = json!({"choices": [{"index": 0, "finish_reason": null, "delta": {"tool_calls": [{
            "index": index, "id": format!("call_{index}"), "type": "function",
            "function": {"name": "do_steps", "arguments": arguments}}]}}]});
        format!("data: {call}\n\n")
    };
    let press =
        |control: u8, n: u8| format!("{{\"do\":\"press\",\"control\":{control},\"n\":{n}}}");
    for (first, second, is_told) in [
        (
            format!("{{\"steps\":[{}]}}", press(7, 1)),
            format!("{{\"steps\":[{}]}}", press(8, 1)),
            true,
        ),
        // As if the second one went on where the first one stopped.
        (
            format!("{{\"steps\":[{}", press(7, 1)),
            format!(",{}]}}", press(8, 2)),
            false,
        ),
    ] {
        let answer = [call(0, &first), call(1, &second), "data: [DONE]\n\n".into()];
        let server = Server::new([Answer::stream(&answer)]);
        let (steps, end) = ask(&connection(Speaks::Common, &server));
        assert_eq!(steps, [Step::Do(Action::Press(ControlId(7)))]);
        if !is_told {
            assert_eq!(end, Err(AiTrouble::BrokenReply));
            continue;
        }
        // Otherwise it would go on like that, with one request for every step.
        let why = useless(end.map(|reply| reply.text));
        assert!(why.contains("into one list"), "{why}");
        assert_eq!(server.seen().len(), 1);
    }
}

/// The text of a step cannot show that a piece of it came twice. This service sends everything once more at the end.
#[test]
fn a_reply_that_is_not_the_same_at_the_end_is_not_trusted() {
    let pieces = [
        "{\"steps\":[{\"do\":\"say\",\"text\":\"one ",
        "two ",
        "three\",\"n\":1}]}",
    ];
    let mut events = steps(Speaks::OpenAi, &pieces, End::Finished);
    let twice = events
        .iter()
        .position(|event| event.contains("\"two \""))
        .unwrap();
    events.insert(twice, events[twice].clone());
    let server = Server::new([Answer::stream(&events)]);
    let (_, end) = ask(&connection(Speaks::OpenAi, &server));
    assert_eq!(end, Err(AiTrouble::BrokenReply));
}

#[test]
fn after_the_task_loop_has_enough_the_ai_remembers_only_what_it_took() {
    for speaks in ALL {
        let server = Server::new([Answer::stream(&steps(speaks, &PIECES, End::Finished))]);
        let mut steps = 0;
        let reply = connection(speaks, &server).ask(&request(), &Signal::default(), &mut |_| {
            steps += 1;
            if steps == 2 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        assert_eq!(steps, 2, "{speaks:?}");
        let text = PIECES.concat();
        let end = text.find(",{\"do\":\"look\"").unwrap();
        assert_eq!(
            reply.unwrap().text,
            format!("{}]}}", &text[..end]),
            "{speaks:?}"
        );
    }
}

#[test]
fn what_a_reply_cost_is_counted() {
    for speaks in ALL {
        let server = Server::new([Answer::stream(&steps(speaks, &PIECES, End::Finished))]);
        let usage = ask(&connection(speaks, &server)).1.unwrap().usage;
        assert_eq!(
            (usage.sent_tokens, usage.known_tokens, usage.received_tokens),
            (1300, 1000, 89),
            "{speaks:?}"
        );
        let expected = match speaks {
            // 100 new, 1,000 known, 200 kept and 89 received tokens, from the price list.
            Speaks::Anthropic | Speaks::OpenAi => {
                Some(0.000_01 + 0.000_01 + 0.000_025 + 0.000_044_5)
            }
            Speaks::OpenRouter => Some(0.000_95),
            Speaks::Common | Speaks::Gemini => None,
        };
        match (usage.dollars, expected) {
            (Some(real), Some(expected)) => {
                assert!(
                    (real - expected).abs() < 1e-9,
                    "{speaks:?}: {real} is not {expected}"
                )
            }
            (real, expected) => assert_eq!(real, expected, "{speaks:?}"),
        }
    }
}

#[test]
fn a_second_try_costs_too() {
    for speaks in ALL {
        let fine = steps(speaks, &PIECES, End::Finished);
        let broken = steps(speaks, &PIECES[..2], End::Finished);
        let server = Server::new([Answer::stream(&broken), Answer::stream(&fine)]);
        let connection = connection(speaks, &server);
        let (steps, end) = ask(&connection);
        assert_eq!(steps, expected(), "{speaks:?}");
        let usage = end.unwrap().usage;
        assert!(usage.sent_tokens > 1300, "{speaks:?}: {usage:?}");
        let all = || {
            let used = connection.used();
            (used.sent_tokens, used.known_tokens, used.received_tokens)
        };
        assert!(
            wait_until(|| all() == (2600, 2000, 178)),
            "{speaks:?}: {:?}",
            all()
        );
    }
}
