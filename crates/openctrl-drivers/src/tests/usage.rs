//! What a task has used is known as well as the service tells it, also if a reply does not come to its end. A limit on the
//! costs would be worthless otherwise.

use super::server::{Answer, Play};
use super::wire::{ALL, End, THOUGHT, failed, steps, untold};
use super::*;
use crate::connection::SoFar;
use crate::talk;
use openctrl_core::ai::Usage;
use std::time::{Duration, Instant};

const DONE: &str = "{\"steps\":[{\"do\":\"done\",\"text\":\"Saved.\",\"n\":1}";
/// Between the last step and the end of the reply, as on a real line.
const A_LITTLE_LATER: Duration = Duration::from_millis(60);

fn tokens(usage: Usage) -> (u64, u64, u64) {
    (usage.sent_tokens, usage.known_tokens, usage.received_tokens)
}

/// What the replies in `wire.rs` cost.
fn price(speaks: Speaks) -> Option<f64> {
    match speaks {
        // 100 new, 1,000 known, 200 kept and 89 received tokens, from the price list.
        Speaks::Anthropic | Speaks::OpenAi => Some(0.000_01 + 0.000_01 + 0.000_025 + 0.000_044_5),
        Speaks::OpenRouter => Some(0.000_95),
        Speaks::Common | Speaks::Gemini => None,
    }
}

fn assert_costs(speaks: Speaks, real: Option<f64>, expected: Option<f64>) {
    match (real, expected) {
        (Some(real), Some(expected)) => {
            let far = (real - expected).abs();
            assert!(far < 1e-9, "{speaks:?}: {real} is not {expected}");
        }
        (real, expected) => assert_eq!(real, expected, "{speaks:?}"),
    }
}

/// What a request like this has at least and at most, if the service does not say it. Four letters are about one token.
fn assert_estimated(speaks: Speaks, sent: u64, server: &Server) {
    let letters: u64 = server
        .seen()
        .iter()
        .map(|seen| seen.text.len() as u64)
        .sum();
    let likely = letters / 4..letters / 2;
    assert!(
        likely.contains(&sent),
        "{speaks:?}: {sent} is not in {likely:?}"
    );
}

/// The rest of the reply comes a little after the last step.
fn with_a_late_end(events: &[String], step: &str) -> Answer {
    let at = events
        .iter()
        .position(|event| event.contains(step))
        .unwrap();
    let mut answer = Answer::stream(&events[..=at]).then(Play::Wait(A_LITTLE_LATER));
    for event in &events[at + 1..] {
        answer = answer.then(Play::Send(event.clone().into_bytes()));
    }
    answer
}

fn up_to_the_step(speaks: Speaks) -> Vec<String> {
    let mut events = steps(speaks, &[DONE], End::Finished);
    let step = events.iter().position(|event| event.contains("Saved."));
    events.truncate(step.unwrap() + 1);
    events
}

fn enough(connection: &Connection) -> Reply {
    let mut handed = 0;
    let reply = connection.ask(&request(), &Signal::default(), &mut |_| {
        handed += 1;
        ControlFlow::Break(())
    });
    assert_eq!(handed, 1);
    reply.unwrap()
}

#[test]
fn a_reply_that_ends_with_done_is_counted_to_its_end() {
    for speaks in ALL {
        let events = steps(speaks, &[DONE, "]}"], End::Finished);
        let server = Server::new([with_a_late_end(&events, "Saved.")]);
        let connection = connection(speaks, &server);
        let begin = Instant::now();
        let reply = enough(&connection);
        assert!(begin.elapsed() < Duration::from_secs(1), "{speaks:?}");
        // The service has not told it yet, so it is estimated. Nothing at all would be wrong for sure.
        assert!(reply.usage.sent_tokens > 0, "{speaks:?}: {:?}", reply.usage);
        assert!(
            reply.usage.received_tokens > 1,
            "{speaks:?}: {:?}",
            reply.usage
        );
        assert!(
            wait_until(|| tokens(connection.used()) == (1300, 1000, 89)),
            "{speaks:?}: {:?}",
            connection.used()
        );
        assert_costs(speaks, connection.used().dollars, price(speaks));
    }
}

#[test]
fn after_enough_no_step_is_handed_over_although_the_rest_is_read() {
    let rest = ",{\"do\":\"look\",\"n\":2},{\"do\":\"look\",\"n\":3}]}";
    for speaks in ALL {
        let events = steps(speaks, &[DONE, rest], End::Finished);
        let server = Server::new([with_a_late_end(&events, "Saved.")]);
        let connection = connection(speaks, &server);
        assert_eq!(enough(&connection).text, format!("{DONE}]}}"), "{speaks:?}");
        assert!(
            wait_until(|| connection.used().received_tokens == 89),
            "{speaks:?}"
        );
    }
}

/// It leaves out the oldest part, and that is what the person asked for.
#[test]
fn a_model_server_that_reads_only_a_part_is_noticed() {
    let speaks = Speaks::Common;
    let reads = |tokens: u64| {
        let events = steps(speaks, &[DONE, "]}"], End::Finished).into_iter();
        let told = format!("\"prompt_tokens\":{tokens}");
        let events = events.map(|event| event.replace("\"prompt_tokens\":1300", &told));
        Answer::stream(&events.collect::<Vec<_>>())
    };
    let long = |letters: &str| {
        let mut request = request();
        let more = letters.repeat(30_000 / letters.chars().count());
        request.turns.push(Turn::Screen(Masked::fixed(more.leak())));
        request
    };
    for (tokens, letters, is_cut) in [
        (4096, "word ", true),
        (2048, "word ", true),
        (8_000, "word ", false),
        (9_500, "word ", false),
        // Three bytes each, and still only one letter.
        (9_500, "नमस्ते ", false),
        // Such a server counts only what is new to it.
        (300, "word ", false),
    ] {
        let server = Server::new([reads(tokens)]);
        let connection = connection(speaks, &server);
        let each = &mut |_| ControlFlow::Continue(());
        let end = connection.ask(&long(letters), &Signal::default(), each);
        match end {
            Err(AiTrouble::TooLong(why)) => {
                assert!(is_cut, "{tokens}, {letters}: {why}");
                let read = if tokens == 4096 { "4,000" } else { "2,000" };
                assert!(
                    why.contains(read) && why.contains("context length"),
                    "{why}"
                );
            }
            end => assert!(!is_cut && end.is_ok(), "{tokens}, {letters}: {end:?}"),
        }
    }
}

#[test]
fn a_reply_that_fails_in_the_middle_is_counted() {
    for speaks in ALL {
        let mut events = up_to_the_step(speaks);
        let broken_off = Answer::stream(&events).then(Play::BreakOff);
        events.push(failed(speaks));
        for answer in [Answer::stream(&events), broken_off] {
            let server = Server::new([answer]);
            let connection = connection(speaks, &server);
            let (steps, end) = ask(&connection);
            assert_eq!(steps, [Step::Done("Saved.".into())], "{speaks:?}");
            assert!(end.is_err(), "{speaks:?}");
            let used = connection.used();
            // Anthropic says at the start what was sent.
            match speaks {
                Speaks::Anthropic => assert_eq!(tokens(used).0, 1300),
                _ => assert_estimated(speaks, used.sent_tokens, &server),
            }
            let least = DONE.len() as u64 / 4;
            assert!(used.received_tokens >= least, "{speaks:?}: {used:?}");
            let has_price = matches!(speaks, Speaks::Anthropic | Speaks::OpenAi);
            assert_eq!(used.dollars.is_some_and(|dollars| dollars > 0.0), has_price);
        }
    }
}

#[test]
fn a_service_that_never_tells_what_was_used_is_estimated() {
    for (speaks, zero) in ALL
        .into_iter()
        .flat_map(|speaks| [(speaks, false), (speaks, true)])
    {
        let events = untold(steps(speaks, &[DONE, "]}"], End::Finished), zero);
        let server = Server::new([Answer::stream(&events)]);
        let connection = connection(speaks, &server);
        for rounds in 1..=2 {
            let usage = ask(&connection).1.unwrap().usage;
            let used = connection.used();
            assert_estimated(speaks, used.sent_tokens, &server);
            assert_eq!(used.sent_tokens, rounds * usage.sent_tokens, "{speaks:?}");
            assert_eq!(used.received_tokens, rounds * usage.received_tokens);
            assert!(usage.received_tokens >= DONE.len() as u64 / 4, "{speaks:?}");
            let has_price = matches!(speaks, Speaks::Anthropic | Speaks::OpenAi);
            assert_eq!(used.dollars.is_some(), has_price, "{speaks:?}");
        }
    }
}

/// Only OpenRouter itself knows what its models cost, and it tells it at the end.
#[test]
fn a_reply_without_a_price_counts_like_the_others() {
    let speaks = Speaks::OpenRouter;
    let whole = Answer::stream(&steps(speaks, &[DONE, "]}"], End::Finished));
    let half = Answer::stream(&up_to_the_step(speaks)).then(Play::BreakOff);
    let server = Server::new([whole, half]);
    let connection = connection(speaks, &server);
    assert!(ask(&connection).1.is_ok());
    let first = connection.used();
    assert_costs(speaks, first.dollars, price(speaks));
    assert!(ask(&connection).1.is_err());
    let both = connection.used();
    let tokens = |usage: Usage| (usage.sent_tokens + usage.received_tokens) as f64;
    let expected = price(speaks).unwrap() * tokens(both) / tokens(first);
    assert_costs(speaks, both.dollars, Some(expected));
}

#[test]
fn thinking_that_nobody_can_read_is_counted_too() {
    let speaks = Speaks::Anthropic;
    let hidden = "a".repeat(9_000);
    let events = up_to_the_step(speaks).into_iter();
    let events: Vec<_> = events
        .map(|event| event.replace(THOUGHT, &hidden))
        .collect();
    let server = Server::new([Answer::stream(&events).then(Play::BreakOff)]);
    let connection = connection(speaks, &server);
    assert!(ask(&connection).1.is_err());
    let received = connection.used().received_tokens;
    assert!((2_250..4_500).contains(&received), "{received}");
}

/// After its first step the AI goes on writing for as long as somebody listens.
fn endless(speaks: Speaks) -> Answer {
    let events = up_to_the_step(speaks);
    let last = events.last().unwrap().clone().into_bytes();
    let mut answer = Answer::stream(&events);
    for _ in 0..500 {
        answer = answer.then(Play::Wait(Duration::from_millis(20)));
        answer = answer.then(Play::Send(last.clone()));
    }
    answer
}

#[test]
fn stop_also_ends_what_is_read_on_in_the_background() {
    for speaks in ALL {
        let server = Server::new([endless(speaks)]);
        let signal = Signal::default();
        let connection = connection(speaks, &server);
        let mut each = |_| ControlFlow::Break(());
        connection.ask(&request(), &signal, &mut each).unwrap();
        signal.stop();
        let stop = Instant::now();
        let took = server.left().saturating_duration_since(stop);
        assert!(took < Duration::from_secs(1), "{speaks:?}: {took:?}");
        // What was used until then still counts.
        assert!(connection.used().sent_tokens > 1000, "{speaks:?}");
    }
}

#[test]
fn nothing_is_read_on_for_long() {
    for speaks in ALL {
        let server = Server::new([endless(speaks)]);
        let connection = connection(speaks, &server);
        enough(&connection);
        let begin = Instant::now();
        let took = server.left().saturating_duration_since(begin);
        assert!(took < Duration::from_secs(4), "{speaks:?}: {took:?}");
    }
}

#[test]
fn a_request_that_was_refused_costs_nothing() {
    for speaks in ALL {
        let body = "{\"error\":{\"message\":\"Not so.\"}}";
        let server = Server::new([Answer::refusal(400, body)]);
        let connection = connection(speaks, &server);
        assert!(ask(&connection).1.is_err(), "{speaks:?}");
        assert_eq!(connection.used(), Usage::default(), "{speaks:?}");
    }
}

#[test]
fn a_service_that_heard_everything_and_never_answers_may_still_want_money() {
    for speaks in ALL {
        let server = Server::new([Answer::stream(&[]).then(Play::Hold)]);
        let connection = connection(speaks, &server).silent_for(Duration::from_millis(200));
        assert!(ask(&connection).1.is_err(), "{speaks:?}");
        assert_estimated(speaks, connection.used().sent_tokens, &server);
    }
}

#[test]
fn a_request_that_never_left_costs_nothing() {
    for speaks in ALL {
        let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", nobody.local_addr().unwrap());
        drop(nobody);
        let provider = Provider {
            address: Url::parse(&address).unwrap(),
            ..connection(speaks, &Server::new([])).provider().clone()
        };
        let connection = Connection::new(provider, KEY, "claude-haiku-5-5");
        assert!(ask(&connection).1.is_err(), "{speaks:?}");
        assert_eq!(connection.used(), Usage::default(), "{speaks:?}");
    }
}

#[test]
fn a_picture_is_not_estimated_by_its_letters() {
    let picture = vec![7; 900_000];
    for speaks in ALL {
        let events = untold(steps(speaks, &[DONE, "]}"], End::Finished), false);
        let server = Server::new([Answer::stream(&events)]);
        let connection = connection(speaks, &server);
        let request = talk::with_pictures(
            &request(),
            &[(&picture, PictureKind::Jpeg)],
            speaks,
            false,
            true,
        )
        .unwrap();
        let (signal, mut so_far) = (Signal::default(), SoFar::default());
        let mut each = |_| ControlFlow::Continue(());
        let end = connection.once(request, &signal, &mut each, &mut so_far);
        assert!(end.is_ok(), "{speaks:?}");
        let sent = connection.used().sent_tokens;
        // By its letters, it would be 300,000.
        assert!((5_000..20_000).contains(&sent), "{speaks:?}: {sent}");
    }
}
