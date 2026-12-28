//! The list of models, which also shows whether a key works. Asking for it costs nothing.

use super::server::Answer;
use super::*;
use crate::Offer;
use serde_json::{Value, json};

fn provider(speaks: Speaks, server: &Server) -> Provider {
    Provider {
        name: "Test".into(),
        speaks,
        address: Url::parse(&format!("{}/base/", server.address)).unwrap(),
    }
}

fn list(body: &Value) -> Answer {
    Answer::refusal(200, &body.to_string())
}

fn offer(id: &str, name: &str, sees: Option<bool>, uses_tools: Option<bool>) -> Offer {
    Offer {
        id: id.into(),
        name: name.into(),
        sees,
        uses_tools,
        price: None,
    }
}

#[test]
fn every_service_is_asked_in_its_own_way() {
    let cases = [
        (Speaks::Anthropic, "/base/v1/models?limit=1000", "x-api-key"),
        (Speaks::OpenAi, "/base/models", "authorization"),
        (Speaks::Common, "/base/models", "authorization"),
        (Speaks::OpenRouter, "/base/key", "authorization"),
    ];
    for (speaks, path, head) in cases {
        let server = Server::new([list(&json!({"data": []}))]);
        assert_eq!(provider(speaks, &server).offers(KEY), Ok(vec![]));
        let seen = server.seen();
        assert_eq!(
            (seen[0].method.as_str(), seen[0].path.as_str()),
            ("GET", path)
        );
        assert!(seen[0].head[head].contains(KEY), "{speaks:?}");
        assert!(!seen[0].path.contains(KEY));
    }
}

#[test]
fn what_a_service_says_about_its_models_is_understood() {
    let anthropic = json!({"data": [
        {"id": "one", "display_name": "One", "capabilities": {"image_input": {"supported": true}}},
        {"id": "two", "display_name": "Two", "capabilities": null},
    ]});
    let server = Server::new([list(&anthropic)]);
    assert_eq!(
        provider(Speaks::Anthropic, &server).offers(KEY).unwrap(),
        [
            offer("one", "One", Some(true), Some(true)),
            offer("two", "Two", None, Some(true))
        ]
    );
    let common = json!({"object": "list", "data": [{"id": "small:4b", "object": "model"}, {"no": "id"}, "odd"]});
    let server = Server::new([list(&common)]);
    assert_eq!(
        provider(Speaks::Common, &server).offers("").unwrap(),
        [offer("small:4b", "small:4b", None, None)]
    );
    assert!(
        !server.seen()[0].head.contains_key("authorization"),
        "there is no key"
    );
}

#[test]
fn of_a_router_come_prices_and_only_models_that_write_text() {
    let model = |id: &str, sees: &[&str], writes: &str, can: &[&str], sent: &str| {
        json!({
            "id": id, "name": id.to_uppercase(),
            "architecture": {"input_modalities": sees, "output_modalities": [writes]},
            "supported_parameters": can,
            "pricing": {"prompt": sent, "completion": "0.000002"},
        })
    };
    let models = json!({"data": [
        model("a/sees", &["text", "image"], "text", &["tools"], "0.0000005"),
        model("a/blind", &["text"], "text", &["temperature"], "0"),
        model("a/draws", &["text"], "image", &[], "0"),
        model("a/varies", &["text"], "text", &["tools"], "-1"),
    ]});
    let server = Server::new([list(&json!({"data": {"label": "mine"}})), list(&models)]);
    let offers = provider(Speaks::OpenRouter, &server).offers(KEY).unwrap();
    let ids: Vec<_> = offers.iter().map(|offer| offer.id.as_str()).collect();
    assert_eq!(ids, ["a/sees", "a/blind", "a/varies"]);
    assert_eq!(
        (offers[0].sees, offers[0].uses_tools),
        (Some(true), Some(true))
    );
    assert_eq!(
        (offers[1].sees, offers[1].uses_tools),
        (Some(false), Some(false))
    );
    let (sent, received) = offers[0].price.unwrap();
    assert!((sent - 0.5).abs() < 1e-9 && (received - 2.0).abs() < 1e-9);
    assert_eq!(offers[2].price, None, "it is not known before");
    assert_eq!(server.seen()[1].path, "/base/models");
}

/// As its documentation shows it, and with models that nobody can talk to.
#[test]
fn a_list_without_anything_around_it_is_a_list_too() {
    let models = json!([
        {"id": "maker/small", "object": "model", "type": "chat", "display_name": "Small"},
        {"id": "maker/draws", "object": "model", "type": "image"},
        {"id": "maker/finds", "object": "model", "type": "embedding"},
    ]);
    let server = Server::new([list(&models)]);
    assert_eq!(
        provider(Speaks::Common, &server).offers(KEY).unwrap(),
        [offer("maker/small", "Small", None, None)]
    );
    // But not everything is one.
    for odd in [json!({"models": 3}), json!("maker/small"), json!(null)] {
        let server = Server::new([list(&odd)]);
        let answer = provider(Speaks::Common, &server).offers(KEY);
        assert!(answer.is_err(), "{answer:?}");
    }
}

/// `type` says something else at every service.
#[test]
fn a_service_can_say_what_its_models_are_able_to_do() {
    let able = |chat, tools, sees| json!({"completion_chat": chat, "function_calling": tools, "vision": sees});
    let models = json!({"object": "list", "data": [
        {"id": "large", "type": "base", "capabilities": able(true, true, true)},
        {"id": "mine", "type": "fine-tuned", "capabilities": able(true, false, false)},
        {"id": "finds", "type": "base", "capabilities": able(false, false, false)},
    ]});
    let server = Server::new([list(&models)]);
    assert_eq!(
        provider(Speaks::Common, &server).offers(KEY).unwrap(),
        [
            offer("large", "large", Some(true), Some(true)),
            offer("mine", "mine", Some(false), Some(false))
        ]
    );
}

#[test]
fn a_wrong_key_is_noticed_and_never_repeated() {
    let body =
        json!({"error": {"message": format!("Incorrect API key provided: {KEY}")}}).to_string();
    for speaks in [
        Speaks::Anthropic,
        Speaks::OpenAi,
        Speaks::OpenRouter,
        Speaks::Common,
    ] {
        let server = Server::new([Answer::refusal(401, &body)]);
        let answer = provider(speaks, &server).offers(KEY);
        assert_eq!(answer, Err(AiTrouble::KeyRefused), "{speaks:?}");
        assert_eq!(server.seen().len(), 1, "no second try with a wrong key");
        let server = Server::new([Answer::refusal(500, &body)]);
        let answer = provider(speaks, &server).offers(KEY);
        assert!(!format!("{answer:?}").contains(KEY), "{answer:?}");
        assert!(answer.is_err());
    }
}

#[test]
fn a_key_that_cannot_be_sent_is_not_sent() {
    let server = Server::new([list(&json!({"data": []}))]);
    let service = provider(Speaks::OpenAi, &server);
    assert_eq!(service.offers("my key\n"), Err(AiTrouble::KeyRefused));
    assert_eq!(service.offers(" "), Err(AiTrouble::KeyMissing));
    assert!(server.seen().is_empty());
}

/// Such a service works, only nobody knows its models.
#[test]
fn a_service_without_a_list_is_fine() {
    for status in [404, 405] {
        let server = Server::new([Answer::refusal(status, "not here")]);
        assert_eq!(provider(Speaks::Common, &server).offers(KEY), Ok(vec![]));
    }
}

/// Whoever enters an address often leaves out the end. The list shows it before the first task.
#[test]
fn the_list_is_also_looked_for_at_the_longer_address() {
    let models = || list(&json!({"data": [{"id": "small"}]}));
    let page = "<html>A page for people</html>";
    for (status, body) in [(404, "404 page not found"), (405, ""), (200, page)] {
        let server = Server::new([Answer::refusal(status, body), models()]);
        let found = provider(Speaks::Common, &server).offers(KEY);
        assert_eq!(found, Ok(vec![offer("small", "small", None, None)]));
        let paths: Vec<_> = server.seen().iter().map(|seen| seen.path.clone()).collect();
        assert_eq!(paths, ["/base/models", "/base/v1/models"]);
    }
    let refused = Answer::refusal(401, "");
    let server = Server::new([Answer::refusal(404, ""), refused]);
    let answer = provider(Speaks::Common, &server).offers(KEY);
    assert_eq!(answer, Err(AiTrouble::KeyRefused));
    // Whatever is there, it is no such service, and the first one may still work without a list.
    let server = Server::new([Answer::refusal(404, ""), Answer::refusal(500, "")]);
    assert_eq!(provider(Speaks::Common, &server).offers(KEY), Ok(vec![]));
}

#[test]
fn what_is_no_service_is_not_taken_for_one() {
    let page = Answer::refusal(200, "<html>Please sign in to this network</html>");
    let server = Server::new([page]);
    let answer = provider(Speaks::Common, &server).offers(KEY);
    assert!(
        matches!(answer, Err(AiTrouble::WrongChoice(_))),
        "{answer:?}"
    );
    let moved = Answer::refusal(302, "").with("location", "http://127.0.0.1:1/");
    let server = Server::new([moved]);
    let answer = provider(Speaks::Common, &server).offers(KEY);
    assert!(
        matches!(answer, Err(AiTrouble::WrongChoice(_))),
        "{answer:?}"
    );
    let nobody = Provider::at("http://127.0.0.1:1/v1").unwrap().offers("");
    let Err(AiTrouble::Unreachable(words)) = nobody else {
        panic!("{nobody:?}")
    };
    assert!(words.contains("Is it running?"), "{words}");
}
