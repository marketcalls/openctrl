//! What a person reads when something goes wrong, and when openctrl tries again by itself.

use super::server::{Answer, Play};
use super::wire::{ALL, End, failed, steps, words};
use super::*;
use crate::network::LineTrouble;
use crate::trouble::{no_answer, refusal, understand};
use rig_core::{ErrorKind, ErrorReport};
use std::net::TcpListener;
use std::time::{Duration, Instant};

/// How each service writes an error, from the pages in `wire.rs`.
fn error(speaks: Speaks, status: u16, kind: &str, message: &str) -> Answer {
    let body = match speaks {
        Speaks::Anthropic => {
            serde_json::json!({"type": "error", "error": {"type": kind, "message": message},
            "request_id": "req_011CSHoEeqs5C35K2UUqR7Fy"})
        }
        Speaks::OpenRouter => {
            serde_json::json!({"error": {"code": status, "message": message, "metadata": {}}})
        }
        _ => {
            serde_json::json!({"error": {"message": message, "type": kind, "param": null, "code": kind}})
        }
    };
    Answer::refusal(status, &body.to_string())
}

fn trouble(speaks: Speaks, answers: impl IntoIterator<Item = Answer>) -> (AiTrouble, usize) {
    let server = Server::new(answers);
    let (steps, end) = ask(&connection(speaks, &server));
    assert_eq!(steps, [], "{speaks:?}");
    let seen = server.seen().len();
    (end.unwrap_err(), seen)
}

fn words_of(trouble: &AiTrouble) -> &str {
    match trouble {
        AiTrouble::Other(words)
        | AiTrouble::Limit(words)
        | AiTrouble::Wait(_, words)
        | AiTrouble::Unreachable(words)
        | AiTrouble::WrongChoice(words)
        | AiTrouble::TooLong(words) => words,
        other => panic!("{other:?} has no words"),
    }
}

#[test]
fn without_a_key_nothing_is_sent() {
    let server = Server::new([Answer::stream(&words(
        Speaks::Anthropic,
        &["Yes."],
        End::Finished,
    ))]);
    for speaks in [Speaks::Anthropic, Speaks::OpenAi, Speaks::OpenRouter] {
        let mut connection = connection(speaks, &server);
        for empty in ["", " \n"] {
            connection = Connection::new(connection.provider().clone(), empty, "model");
            assert_eq!(ask(&connection).1, Err(AiTrouble::KeyMissing), "{speaks:?}");
        }
    }
    assert_eq!(server.seen().len(), 0);
}

#[test]
fn a_model_server_without_a_key_gets_none() {
    let server = Server::new([Answer::stream(&words(
        Speaks::Common,
        &["Yes."],
        End::Finished,
    ))]);
    let connection = Connection::new(Provider::at(&server.address).unwrap(), "", "model");
    assert!(ask(&connection).1.is_ok());
    assert_eq!(server.seen()[0].head.get("authorization"), None);
}

#[test]
fn a_key_that_no_service_could_have_given_is_refused_without_a_word() {
    let server = Server::new([Answer::stream(&words(
        Speaks::Common,
        &["Yes."],
        End::Finished,
    ))]);
    for wrong in ["two words", "a\nb", "schlüssel"] {
        let connection = Connection::new(Provider::at(&server.address).unwrap(), wrong, "model");
        assert_eq!(ask(&connection).1, Err(AiTrouble::KeyRefused), "{wrong:?}");
    }
    assert_eq!(server.seen().len(), 0);
}

#[test]
fn a_refused_key_is_called_that_and_not_tried_again() {
    for speaks in ALL {
        let answer = error(speaks, 401, "authentication_error", "invalid x-api-key");
        assert_eq!(
            trouble(speaks, [answer]),
            (AiTrouble::KeyRefused, 1),
            "{speaks:?}"
        );
    }
    let answer = error(
        Speaks::Anthropic,
        403,
        "permission_error",
        "Your key does not have permission.",
    );
    assert_eq!(
        trouble(Speaks::Anthropic, [answer]),
        (AiTrouble::KeyRefused, 1)
    );
}

#[test]
fn a_limit_is_told_in_the_words_of_the_service() {
    let message = "You have reached your API usage limits.";
    for speaks in ALL {
        for status in [402, 429] {
            let (trouble, requests) =
                trouble(speaks, [error(speaks, status, "rate_limit_error", message)]);
            assert_eq!(
                trouble,
                AiTrouble::Limit(message.into()),
                "{speaks:?}, {status}"
            );
            assert_eq!(requests, 1, "{speaks:?}, {status}");
        }
    }
    // Anthropic says this with the number for a wrong request.
    let message = "Your credit balance is too low to access the Anthropic API.";
    let answer = error(Speaks::Anthropic, 400, "invalid_request_error", message);
    assert_eq!(
        trouble(Speaks::Anthropic, [answer]).0,
        AiTrouble::Limit(message.into())
    );
}

#[test]
fn a_service_that_asks_for_a_moment_gets_it_once() {
    for speaks in ALL {
        let busy = error(speaks, 429, "rate_limit_error", "Slow down.").with("retry-after", "1");
        let fine = Answer::stream(&words(speaks, &["Yes."], End::Finished));
        let server = Server::new([busy.clone(), fine]);
        let begin = Instant::now();
        assert!(ask(&connection(speaks, &server)).1.is_ok(), "{speaks:?}");
        assert!(begin.elapsed() >= Duration::from_secs(1), "{speaks:?}");

        let long = error(speaks, 429, "rate_limit_error", "Slow down.").with("retry-after", "60");
        let begin = Instant::now();
        let wait = AiTrouble::Wait(Duration::from_secs(60), "Slow down.".into());
        assert_eq!(trouble(speaks, [long]), (wait, 1));
        assert!(begin.elapsed() < Duration::from_secs(1), "{speaks:?}");
    }
}

/// The task can wait for some minutes. For an empty account or a new day it cannot.
#[test]
fn a_pause_is_told_apart_from_an_empty_account() {
    type Expected = fn(u64, &str) -> AiTrouble;
    let (wait, limit): (Expected, Expected) = (
        |seconds, words| AiTrouble::Wait(Duration::from_secs(seconds), words.into()),
        |_, words| AiTrouble::Limit(words.into()),
    );
    for (header, kind, says, expected, seconds) in [
        (Some("8"), "rate_limit_error", "Slow down.", wait, 8),
        (Some("240"), "rate_limit_error", "Slow down.", wait, 240),
        (Some("3600"), "rate_limit_error", "Slow down.", limit, 0),
        (
            None,
            "rate_limit_error",
            "Please try again in 20s.",
            wait,
            20,
        ),
        (
            None,
            "rate_limit_error",
            "Requests per day: 200. Please try again in 7m12s.",
            limit,
            0,
        ),
        (None, "rate_limit_error", "Too many requests.", wait, 15),
        (
            None,
            "rate_limit_error",
            "Rate limit exceeded: free-models-per-min.",
            wait,
            15,
        ),
        (
            None,
            "rate_limit_error",
            "Rate limit exceeded: free-models-per-day.",
            limit,
            0,
        ),
        // Such a one speaks of money in every message, and says how long it needs only if that helps.
        (
            Some("12"),
            "rate_limit_error",
            "You exceeded your quota. Check your billing.",
            wait,
            12,
        ),
        (
            None,
            "rate_limit_error",
            "You exceeded your quota. Check your billing.",
            limit,
            0,
        ),
    ] {
        for speaks in ALL {
            let mut answer = error(speaks, 429, kind, says);
            if let Some(header) = header {
                answer = answer.with("retry-after", header);
            }
            let found = trouble(speaks, [answer]);
            assert_eq!(
                found,
                (expected(seconds, says), 1),
                "{speaks:?}: {header:?}, {says}"
            );
        }
    }
    // It speaks of money, but nobody has to wait for a new day.
    for says in [
        "You exceeded your quota of 10 requests per minute. Check your plan and billing.",
        "Quota exceeded: free-tier-requests-per-min.",
    ] {
        let answer = error(Speaks::Common, 429, "rate_limit_error", says);
        let (trouble, _) = trouble(Speaks::Common, [answer]);
        assert_eq!(trouble, wait(15, says));
    }
    let says = "Limit: 5 requests per minute and 200 per day.";
    let answer = error(Speaks::Common, 429, "rate_limit_error", says);
    assert_eq!(trouble(Speaks::Common, [answer]).0, limit(0, says));
    let says = "You exceeded your current quota.";
    let empty = error(Speaks::OpenAi, 429, "insufficient_quota", says).with("retry-after", "8");
    assert_eq!(
        trouble(Speaks::OpenAi, [empty]),
        (AiTrouble::Limit(says.into()), 1)
    );
}

#[test]
fn an_overloaded_service_gets_some_seconds() {
    for speaks in ALL {
        let busy = |status| error(speaks, status, "overloaded_error", "Overloaded");
        for (answer, seconds) in [
            (busy(503), 5),
            (busy(529), 5),
            (busy(503).with("retry-after", "30"), 30),
            (busy(503).with("retry-after", "0"), 1),
        ] {
            let (trouble, _) = trouble(speaks, [answer]);
            let AiTrouble::Wait(time, _) = trouble else {
                panic!("{speaks:?}: {trouble:?}")
            };
            assert_eq!(time, Duration::from_secs(seconds), "{speaks:?}");
        }
        let closed = busy(503).with("retry-after", "7200");
        let (trouble, requests) = trouble(speaks, [closed]);
        assert!(matches!(trouble, AiTrouble::Other(_)), "{trouble:?}");
        assert_eq!(requests, 1, "{speaks:?}");
    }
}

/// Most of these words are in the list of the provider library. The one about tokens per minute was not checked with a real
/// service.
#[test]
fn a_request_that_is_too_long_is_called_that() {
    let of_tokens =
        "Request too large for this model on tokens per min (TPM): Limit 30000, Requested 40000.";
    for (speaks, status, kind, says) in [
        (
            Speaks::Anthropic,
            400,
            "invalid_request_error",
            "prompt is too long: 210000 tokens > 200000 maximum",
        ),
        (
            Speaks::Anthropic,
            413,
            "request_too_large",
            "Request exceeds the maximum allowed number of bytes.",
        ),
        (
            Speaks::OpenAi,
            400,
            "context_length_exceeded",
            "Please adjust your input and try again.",
        ),
        (
            Speaks::OpenRouter,
            400,
            "",
            "This endpoint's maximum context length is 128000 tokens.",
        ),
        (
            Speaks::Common,
            400,
            "invalid_request_error",
            "This model's maximum context length is 4096 tokens.",
        ),
        (
            Speaks::Common,
            400,
            "exceed_context_size_error",
            "the request exceeds the available context size, try increasing it",
        ),
        (
            Speaks::Common,
            400,
            "",
            "prompt too long; exceeded max context length by 12 tokens",
        ),
        (Speaks::Common, 413, "tokens", of_tokens),
        // It counts per minute, but more minutes do not help.
        (Speaks::OpenAi, 429, "rate_limit_exceeded", of_tokens),
    ] {
        let (trouble, requests) = trouble(speaks, [error(speaks, status, kind, says)]);
        assert!(
            matches!(&trouble, AiTrouble::TooLong(words) if words.contains(says)),
            "{says}: {trouble:?}"
        );
        assert_eq!(requests, 1, "{says}");
    }
    let often = "Rate limit reached: too many tokens per minute.";
    let (trouble, _) = trouble(
        Speaks::OpenAi,
        [error(Speaks::OpenAi, 429, "rate_limit_exceeded", often)],
    );
    assert!(matches!(trouble, AiTrouble::Wait(..)), "{trouble:?}");
}

/// Two services begin their reply before they look at the length.
#[test]
fn a_request_can_also_turn_out_too_long_in_the_middle() {
    let says = "Your input exceeds the context window of this model.";
    for (speaks, code, new) in [
        (
            Speaks::OpenAi,
            "\"server_error\"",
            "\"context_length_exceeded\"",
        ),
        (Speaks::OpenRouter, "\"code\":502", "\"code\":400"),
    ] {
        let mut events = steps(speaks, &["{\"steps\":["], End::Finished);
        events.truncate(3);
        events.push(
            failed(speaks)
                .replace(code, new)
                .replace("Overloaded", says),
        );
        let (trouble, requests) = trouble(speaks, [Answer::stream(&events)]);
        assert!(
            matches!(&trouble, AiTrouble::TooLong(words) if words.contains(says)),
            "{speaks:?}: {trouble:?}"
        );
        assert_eq!(requests, 1, "{speaks:?}");
    }
}

/// The person can only choose something else, so nothing is asked again and the settings can be opened.
#[test]
fn a_model_that_does_not_work_there_is_a_wrong_choice() {
    for speaks in ALL {
        let says = "The model `small` does not exist.";
        let (trouble, requests) = trouble(speaks, [error(speaks, 404, "model_not_found", says)]);
        let AiTrouble::WrongChoice(words) = trouble else {
            panic!("{speaks:?}: {trouble:?}")
        };
        assert!(
            words.contains("does not know this model") && words.contains(says),
            "{words}"
        );
        assert_eq!(requests, 1, "{speaks:?}");
    }
    let hosts = "No endpoints found matching your data policy.";
    // Not checked with a real service, like the one about a small model below.
    let tools = "No endpoints found that support tool use.";
    for (speaks, status, says, why) in [
        (Speaks::OpenRouter, 404, hosts, "keeps no data"),
        (Speaks::OpenRouter, 404, tools, "cannot use tools"),
        (
            Speaks::Common,
            400,
            "small:4b does not support tools",
            "cannot use tools",
        ),
    ] {
        let (trouble, requests) = trouble(speaks, [error(speaks, status, "", says)]);
        assert!(
            matches!(&trouble, AiTrouble::WrongChoice(words) if words.contains(why)),
            "{says}: {trouble:?}"
        );
        assert_eq!(requests, 1, "{says}");
    }
}

/// Not every service has a number of its own for that. The words are from its documentation or from reports of others.
#[test]
fn a_model_that_is_gone_is_a_wrong_choice_whatever_the_number() {
    for (status, kind, says, tools) in [
        (400, "invalid_request_error", "Model Not Exist", false),
        (
            400,
            "model_decommissioned",
            "The model `old` has been decommissioned and is no longer supported.",
            false,
        ),
        (400, "1500", "Invalid model: old", false),
        (400, "model_not_found", "invalid model ID", false),
        (400, "", "maker/old is not a valid model ID", false),
        (410, "", "The model old was retired.", false),
        (
            400,
            "model_terms_required",
            "The model `new` requires terms acceptance.",
            false,
        ),
        (
            400,
            "invalid_request_error",
            "The model `voice` does not support chat completions",
            false,
        ),
        (
            400,
            "invalid_request_error",
            "`tool calling` is not supported with this model",
            true,
        ),
        (
            400,
            "3051",
            "Function calling is not enabled for this model",
            true,
        ),
    ] {
        for speaks in ALL {
            let (trouble, requests) = trouble(speaks, [error(speaks, status, kind, says)]);
            let AiTrouble::WrongChoice(words) = trouble else {
                panic!("{speaks:?}, {says}: {trouble:?}")
            };
            assert!(words.contains(says), "{words}");
            assert_eq!(words.contains("cannot use tools"), tools, "{words}");
            assert_eq!(requests, 1, "{says}");
        }
    }
    // What is wrong here is the request.
    for says in [
        "Not so.",
        "Invalid value for `steps`.",
        "Tool results are missing.",
    ] {
        let (trouble, _) = trouble(Speaks::Common, [error(Speaks::Common, 400, "", says)]);
        assert!(
            matches!(trouble, AiTrouble::Other(_)),
            "{says}: {trouble:?}"
        );
    }
}

/// Some services read the steps before openctrl does. The AI can write them again, like every other reply that is of no use.
#[test]
fn steps_that_the_service_could_not_read_are_written_again() {
    let speaks = Speaks::Common;
    let says = "Failed to call a function. Please adjust your prompt. See 'failed_generation' for more details.";
    let body = |code: serde_json::Value| {
        serde_json::json!({"error": {"message": says, "type": "invalid_request_error", "code": code,
            "failed_generation": "<function=do_steps{\"steps\": [", "status_code": 400}})
        .to_string()
    };
    let at_once = Answer::refusal(400, &body("tool_use_failed".into()));
    let without_code = Answer::refusal(400, &body(serde_json::Value::Null));
    let in_the_middle = |code: &str| {
        let mut events = steps(speaks, &["{\"steps\":["], End::Finished);
        events.truncate(3);
        events.push(format!("data: {}\n\n", body(code.into())));
        Answer::stream(&events)
    };
    for answer in [at_once, without_code, in_the_middle("tool_use_failed")] {
        let (trouble, requests) = trouble(speaks, [answer]);
        let AiTrouble::UselessReply(why) = trouble else {
            panic!("{trouble:?}")
        };
        assert!(
            why.contains("do_steps") && why.contains("nothing from there on"),
            "{why}"
        );
        assert_eq!(requests, 1);
    }
}

fn paths(server: &Server) -> Vec<String> {
    server.seen().iter().map(|seen| seen.path.clone()).collect()
}

/// Whoever enters an address often leaves out the end.
#[test]
fn an_address_without_its_end_works_all_the_same() {
    let page = Answer::refusal(404, "404 page not found");
    let in_words = error(Speaks::Common, 404, "", "File Not Found");
    let site = Answer {
        head: vec![("content-type", "text/html".into())],
        ..Answer::refusal(200, "<html>A page for people</html>")
    };
    for wrong in [page, in_words, Answer::refusal(405, ""), site] {
        let fine = Answer::stream(&words(Speaks::Common, &["Yes."], End::Finished));
        let server = Server::new([wrong, fine]);
        let connection = Connection::new(Provider::at(&server.address).unwrap(), KEY, "model");
        for _ in 0..2 {
            let (steps, end) = ask(&connection);
            assert_eq!(steps, [Step::Say("Yes.".into())]);
            assert!(end.is_ok(), "{end:?}");
        }
        let long = "/v1/chat/completions";
        assert_eq!(paths(&server), ["/chat/completions", long, long]);
    }
}

#[test]
fn an_address_where_nobody_knows_the_question_is_a_wrong_choice() {
    let page = || Answer::refusal(404, "404 page not found");
    let server = Server::new([page()]);
    for (address, requests) in [("", 2), ("/v1", 1)] {
        server.now(page());
        let address = format!("{}{address}", server.address);
        let connection = Connection::new(Provider::at(&address).unwrap(), KEY, "model");
        let trouble = ask(&connection).1.unwrap_err();
        let AiTrouble::WrongChoice(words) = trouble else {
            panic!("{trouble:?}")
        };
        assert!(
            words.contains("address") && words.contains(&address),
            "{words}"
        );
        assert_eq!(server.seen().len(), requests);
    }
    // There is somebody at the longer address, so what that one says counts.
    let refused = error(Speaks::Common, 401, "", "Who are you?");
    let server = Server::new([page(), refused]);
    let connection = Connection::new(Provider::at(&server.address).unwrap(), KEY, "model");
    assert_eq!(ask(&connection).1, Err(AiTrouble::KeyRefused));
}

#[test]
fn who_cannot_be_reached_is_named() {
    let own = Provider::at("https://ai.example/v1").unwrap();
    let trouble = no_answer(LineTrouble::Nobody, &own).trouble;
    let AiTrouble::Unreachable(words) = trouble else {
        panic!("{trouble:?}")
    };
    assert!(
        words.contains("ai.example") && words.contains("address"),
        "{words}"
    );
    let known = Provider::known("OpenRouter").unwrap();
    let trouble = no_answer(LineTrouble::Nobody, &known).trouble;
    let AiTrouble::Unreachable(words) = trouble else {
        panic!("{trouble:?}")
    };
    assert!(
        words.contains("OpenRouter") && !words.contains("address"),
        "{words}"
    );
    // Without any network no name can be looked up, but a mistyped one is not known either.
    let trouble = no_answer(LineTrouble::Offline, &known).trouble;
    assert_eq!(trouble, AiTrouble::NoInternet);
    let trouble = no_answer(LineTrouble::Offline, &own).trouble;
    assert!(words_of(&trouble).contains("ai.example"), "{trouble:?}");
}

/// The task waits for the network, and shows it. A second try at once would only be over as fast as the first.
#[test]
fn a_gap_in_the_connection_is_left_to_the_task() {
    for provider in ["OpenRouter", "Ollama"].map(|name| Provider::known(name).unwrap()) {
        for (line, at_once, waits) in [
            (LineTrouble::Offline, false, true),
            (LineTrouble::Nobody, false, true),
            // An old connection that broke. A new one can be fine.
            (LineTrouble::Cut, true, true),
            (LineTrouble::Unsafe, false, false),
        ] {
            let failure = no_answer(line, &provider);
            assert_eq!(failure.again.is_some(), at_once, "{line:?}");
            assert_eq!(failure.trouble.waits().is_some(), waits, "{line:?}");
            assert_eq!(failure.trouble.is_final(), !waits, "{line:?}");
        }
    }
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = free.local_addr().unwrap();
    drop(free);
    let connection = Connection::new(
        Provider::at(&format!("http://{place}/v1")).unwrap(),
        "",
        "model",
    );
    let trouble = ask(&connection).1.unwrap_err();
    assert!(trouble.waits().is_some(), "{trouble:?}");
    let fine = Answer::stream(&words(Speaks::Common, &["Yes."], End::Finished));
    let _server = Server::on(TcpListener::bind(place).unwrap(), [fine]);
    assert_eq!(ask(&connection).0, [Step::Say("Yes.".into())]);
}

/// Whatever the connection itself tries again, the task may try again too.
#[test]
fn nothing_is_both_tried_again_and_final() {
    let sayings = [
        "",
        "Not found.",
        "You exceeded your quota.",
        "The model does not exist.",
        "prompt is too long",
        "It does not support tools.",
        "No endpoints found.",
        "rate limit",
    ];
    for speaks in ALL {
        let provider = connection(speaks, &Server::new([])).provider();
        for (status, says) in (300..600).flat_map(|status| sayings.map(|says| (status, says))) {
            let body = serde_json::json!({"error": {"message": says}}).to_string();
            let failure = refusal(status, body.as_bytes(), &provider, KEY);
            let trouble = &failure.trouble;
            let at = format!("{speaks:?}, {status}, {says}: {failure:?}");
            assert!(failure.again.is_none() || !trouble.is_final(), "{at}");
            assert_eq!(trouble.waits().is_some(), !trouble.is_final(), "{at}");
        }
    }
}

#[test]
fn a_service_with_a_problem_of_its_own_is_asked_once_more() {
    for speaks in ALL {
        for status in [500, 529] {
            let down = error(speaks, status, "overloaded_error", "Overloaded");
            let (trouble, requests) = trouble(speaks, [down]);
            assert_eq!(requests, 2, "{speaks:?}, {status}");
            let words = words_of(&trouble);
            assert!(
                words.contains("Overloaded") && words.contains("Test"),
                "{words}"
            );
        }
    }
}

#[test]
fn a_problem_in_the_middle_of_a_reply_counts_the_same() {
    let broken = |speaks| {
        let mut start = steps(speaks, &["{\"steps\":["], End::Finished);
        start.truncate(3);
        start.push(failed(speaks));
        Answer::stream(&start)
    };
    for speaks in ALL {
        let (trouble, requests) = trouble(speaks, [broken(speaks)]);
        assert!(
            words_of(&trouble).contains("Overloaded"),
            "{speaks:?}: {trouble:?}"
        );
        assert_eq!(requests, 2, "{speaks:?}");
        let fine = Answer::stream(&words(speaks, &["Yes."], End::Finished));
        let server = Server::new([broken(speaks), fine]);
        assert!(ask(&connection(speaks, &server)).1.is_ok(), "{speaks:?}");
    }
}

#[test]
fn a_request_that_cannot_work_is_not_repeated() {
    for speaks in ALL {
        for (status, says) in [(400, "wrong"), (404, "model"), (413, "long")] {
            let (trouble, requests) = trouble(
                speaks,
                [error(speaks, status, "not_found_error", "Not so.")],
            );
            assert_eq!(requests, 1, "{speaks:?}, {status}");
            let words = words_of(&trouble);
            assert!(words.contains(says), "{speaks:?}, {status}: {words}");
        }
    }
}

#[test]
fn if_no_host_keeps_nothing_the_person_is_told_and_no_other_one_is_asked() {
    for (status, message) in [
        (
            404,
            "No endpoints found matching your data policy (Zero data retention).",
        ),
        (
            503,
            "There is no available model provider that meets your routing requirements",
        ),
    ] {
        let answer = error(Speaks::OpenRouter, status, "", message);
        let (trouble, _) = trouble(Speaks::OpenRouter, [answer]);
        let words = words_of(&trouble);
        assert!(words.contains("keeps no data"), "{status}: {words}");
    }
    let server = Server::new([error(
        Speaks::OpenRouter,
        404,
        "",
        "No endpoints found matching your data policy.",
    )]);
    ask(&connection(Speaks::OpenRouter, &server)).1.unwrap_err();
    for seen in server.seen().iter() {
        assert_eq!(seen.json()["provider"]["zdr"], true);
    }
}

#[test]
fn an_ai_that_declines_is_not_asked_again() {
    let refusal = steps(
        Speaks::Anthropic,
        &["{\"steps\":[{\"do\":\"say\",\"te"],
        End::Finished,
    );
    let refusal: Vec<String> = refusal
        .iter()
        .map(|event| {
            event.replace(
                "\"stop_reason\":\"tool_use\"",
                "\"stop_reason\":\"refusal\"",
            )
        })
        .collect();
    let (trouble, requests) = trouble(Speaks::Anthropic, [Answer::stream(&refusal)]);
    assert!(words_of(&trouble).contains("declined"), "{trouble:?}");
    assert_eq!(requests, 1);
}

#[test]
fn the_key_and_the_words_never_go_to_another_address() {
    for speaks in ALL {
        let other = Server::new([Answer::stream(&words(speaks, &["Yes."], End::Finished))]);
        let address = format!("{}/elsewhere", other.address);
        let (trouble, _) = trouble(
            speaks,
            [Answer::refusal(307, "").with("location", &address)],
        );
        assert!(
            words_of(&trouble).contains("another address"),
            "{speaks:?}: {trouble:?}"
        );
        assert_eq!(other.seen().len(), 0, "{speaks:?}");
    }
}

#[test]
fn nobody_there_is_told_apart_from_no_internet() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", free.local_addr().unwrap());
    drop(free);
    let connection = Connection::new(Provider::at(&address).unwrap(), "", "model");
    let trouble = ask(&connection).1.unwrap_err();
    let AiTrouble::Unreachable(words) = trouble else {
        panic!("{trouble:?}")
    };
    assert!(words.contains("No model server answers"), "{words}");
}

#[test]
fn the_key_is_in_no_message_and_no_debug_output() {
    for speaks in ALL {
        let repeats = format!("Incorrect API key provided: {KEY}. Try another.");
        for status in [400, 402, 404, 429] {
            let (trouble, _) = trouble(speaks, [error(speaks, status, "some_error", &repeats)]);
            let words = format!("{trouble:?}");
            assert!(
                words.contains("Incorrect") && !words.contains(KEY),
                "{speaks:?}: {words}"
            );
        }
        let server = Server::new([]);
        let shown = format!("{:?}", connection(speaks, &server));
        assert!(shown.contains("Test") && !shown.contains(KEY), "{shown}");
    }
}

#[test]
fn a_very_long_message_is_cut() {
    let (trouble, _) = trouble(
        Speaks::OpenAi,
        [error(Speaks::OpenAi, 400, "x", &"é".repeat(5000))],
    );
    assert!(words_of(&trouble).chars().count() < 500);
}

#[test]
fn a_page_that_is_no_reply_is_not_shown_to_the_person() {
    for speaks in ALL {
        let page = Answer {
            status: 502,
            head: vec![("content-type", "text/html".into())],
            plays: vec![Play::Send(b"<html><h1>Bad gateway</h1></html>".into())],
        };
        let (trouble, _) = trouble(speaks, [page]);
        assert!(!words_of(&trouble).contains('<'), "{speaks:?}: {trouble:?}");
        let page = Answer {
            status: 200,
            head: vec![("content-type", "text/html".into())],
            plays: vec![Play::Send(
                b"<html>Sign in to this wireless network</html>".into(),
            )],
        };
        let server = Server::new([page]);
        let trouble = ask(&connection(speaks, &server)).1.unwrap_err();
        assert!(
            !format!("{trouble:?}").contains('<'),
            "{speaks:?}: {trouble:?}"
        );
    }
}

#[test]
fn a_service_that_falls_silent_is_not_waited_for_forever() {
    let short = Duration::from_millis(200);
    for speaks in ALL {
        // It says nothing at all.
        let deaf = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = Url::parse(&format!("http://{}", deaf.local_addr().unwrap())).unwrap();
        let provider = Provider {
            address,
            ..connection(speaks, &Server::new([])).provider().clone()
        };
        let connection = Connection::new(provider, KEY, "model").silent_for(short);
        let begin = Instant::now();
        let trouble = ask(&connection).1.unwrap_err();
        assert!(
            words_of(&trouble).contains("in time"),
            "{speaks:?}: {trouble:?}"
        );
        assert!(begin.elapsed() < short * 5, "{speaks:?}");
    }
}

/// Its reply would be lost, and it has to be paid for.
#[test]
fn a_service_that_thinks_for_long_is_waited_for() {
    let short = Duration::from_millis(150);
    for (thought, comes) in [
        (Thought::Much, false),
        (Thought::VeryMuch, true),
        (Thought::Most, true),
    ] {
        let reply = Answer::stream(&words(Speaks::Anthropic, &["Yes."], End::Finished));
        let server = Server::new([reply.after(short * 3)]);
        let connection = connection(Speaks::Anthropic, &server).silent_for(short);
        let request = Request {
            thought,
            ..request()
        };
        let end = connection.ask(&request, &Signal::default(), &mut |_| {
            ControlFlow::Continue(())
        });
        assert_eq!(end.is_ok(), comes, "{thought:?}: {end:?}");
    }
}

/// It was reached, but perhaps the wireless network was gone before it could answer. The task waits as for a lost connection.
#[test]
fn a_silent_service_gets_the_patience_of_a_lost_connection() {
    let silent = ErrorReport::new(ErrorKind::Timeout, "nothing came");
    let silence = |provider: &Provider, began| understand(&silent, None, provider, KEY, began);
    for name in ["OpenRouter", "Mistral"] {
        let provider = Provider::known(name).unwrap();
        let failure = silence(&provider, false);
        let AiTrouble::Unreachable(words) = &failure.trouble else {
            panic!("{failure:?}")
        };
        assert!(words.contains("in time"), "{words}");
        assert!(failure.again.is_none(), "the task shows the pause");
        let half = silence(&provider, true);
        assert_eq!(half.trouble, AiTrouble::BrokenReply);
    }
    // On this computer it had five minutes, and there is no line that could be lost.
    let here = Provider::known("Ollama").unwrap();
    assert!(silence(&here, false).trouble.is_final());
}

#[test]
fn a_service_that_falls_silent_in_the_middle_is_not_waited_for_forever() {
    let short = Duration::from_millis(200);
    for speaks in ALL {
        let begin = steps(
            speaks,
            &["{\"steps\":[{\"do\":\"look\",\"n\":1}", "]}"],
            End::Finished,
        );
        let half = begin
            .iter()
            .position(|event| event.contains("look"))
            .unwrap();
        let server = Server::new([Answer::stream(&begin[..=half]).then(Play::Hold)]);
        let connection = connection(speaks, &server).silent_for(short);
        let begin = Instant::now();
        let (steps, end) = ask(&connection);
        assert_eq!(
            (steps, end),
            (vec![Step::Look], Err(AiTrouble::BrokenReply)),
            "{speaks:?}"
        );
        assert!(begin.elapsed() < short * 5, "{speaks:?}");
        assert_eq!(server.seen().len(), 1, "{speaks:?}");
    }
}
