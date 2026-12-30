//! Google answers in a form of its own. A call arrives whole there, so what the other tests cut into pieces has no place here.

use super::server::Answer;
use super::*;
use crate::Offer;
use openctrl_core::action::Action;
use openctrl_core::screen::ControlId;
use serde_json::{Value, json};

/// Made by hand after the description of the service.
fn reply(part: &Value) -> Answer {
    let piece = |parts: Value, end: Option<&str>| {
        let mut candidate = json!({"index": 0, "content": {"role": "model", "parts": parts}});
        if let Some(end) = end {
            candidate["finishReason"] = json!(end);
        }
        let whole = json!({"candidates": [candidate], "modelVersion": "gemini-test", "usageMetadata": {
            "promptTokenCount": 1000, "cachedContentTokenCount": 200, "candidatesTokenCount": 30,
            "thoughtsTokenCount": 20, "totalTokenCount": 1050}});
        format!("data: {whole}\r\n\r\n")
    };
    Answer::stream(&[
        piece(json!([part]), None),
        piece(json!([{"text": ""}]), Some("STOP")),
    ])
}

fn steps(signature: &str) -> Answer {
    let steps = json!([
        {"do": "press", "control": 7, "n": 1},
        {"do": "done", "text": "Saved.", "n": 2},
    ]);
    reply(&json!({
        "functionCall": {"name": "do_steps", "args": {"steps": steps}},
        "thoughtSignature": signature,
    }))
}

fn service(server: &Server) -> Connection {
    let provider = Provider {
        name: "Test".into(),
        speaks: Speaks::Gemini,
        address: Url::parse(&server.address).unwrap(),
    };
    Connection::new(provider, KEY, "gemini-4-neon")
}

#[test]
fn its_steps_are_understood_and_cost_what_the_list_says() {
    let server = Server::new([steps("c2lnbmVk")]);
    let (steps, end) = ask(&service(&server));
    let press = Step::Do(Action::Press(ControlId(7)));
    assert_eq!(steps, [press, Step::Done("Saved.".into())]);
    let usage = end.unwrap().usage;
    assert_eq!((usage.sent_tokens, usage.known_tokens), (1000, 200));
    assert_eq!(usage.received_tokens, 50, "what it thinks is paid for, too");
    let seen = server.seen();
    assert_eq!(
        seen[0].path,
        "/v1beta/models/gemini-4-neon:streamGenerateContent?alt=sse"
    );
    assert_eq!(seen[0].head["x-goog-api-key"], KEY);
    let body = seen[0].json();
    let tool = &body["tools"][0]["functionDeclarations"][0];
    assert_eq!(tool["name"], "do_steps");
    assert!(tool["parametersJsonSchema"]["properties"]["steps"].is_object());
    assert_eq!(body["generationConfig"]["maxOutputTokens"], 16_000);
    assert!(
        body["systemInstruction"]
            .to_string()
            .contains("Work with care.")
    );
}

#[test]
fn an_answer_in_words_is_said() {
    let server = Server::new([reply(&json!({"text": "It is saved already."}))]);
    let (steps, end) = ask(&service(&server));
    assert_eq!(steps, [Step::Say("It is saved already.".into())]);
    assert!(end.is_ok());
}

/// It refuses the second request of a task if the signature of its own call is missing.
#[test]
fn it_gets_the_signature_of_its_steps_back() {
    let server = Server::new([steps("c2lnbmVk")]);
    let service = service(&server);
    let first = ask(&service).1.unwrap();
    let mut second = request();
    second.turns.push(Turn::Ai(Masked::fixed(Box::leak(
        first.text.into_boxed_str(),
    ))));
    second
        .turns
        .push(Turn::Screen(Masked::fixed("Done: 1, 2.")));
    let mut each = |_| ControlFlow::Continue(());
    service.ask(&second, &Signal::default(), &mut each).unwrap();
    let body = server.seen()[1].json();
    let contents = body["contents"].as_array().unwrap();
    let parts = contents
        .iter()
        .flat_map(|it| it["parts"].as_array().unwrap());
    let parts: Vec<&Value> = parts.collect();
    let call = parts.iter().find(|part| part["functionCall"].is_object());
    let signature = call.unwrap()["thoughtSignature"].as_str().unwrap();
    assert!(!signature.is_empty());
    let result = parts
        .iter()
        .find(|part| part["functionResponse"].is_object());
    assert!(result.unwrap().to_string().contains("Done: 1, 2."));
}

#[test]
fn its_models_are_listed_without_the_rest() {
    let model = |name: &str, shown: &str, can: &str| {
        json!({"name": name, "displayName": shown, "inputTokenLimit": 1_000_000,
            "supportedGenerationMethods": [can, "countTokens"]})
    };
    let list = json!({"models": [
        model("models/gemini-4-neon", "Gemini 4 Neon", "generateContent"),
        model("models/gemini-embedding", "Embedding", "embedContent"),
    ]});
    let server = Server::new([Answer::refusal(200, &list.to_string())]);
    let provider = service(&server).provider();
    let offer = Offer {
        id: "gemini-4-neon".into(),
        name: "Gemini 4 Neon".into(),
        sees: None,
        uses_tools: None,
        price: None,
    };
    assert_eq!(provider.offers(KEY), Ok(vec![offer]));
    let seen = server.seen();
    assert_eq!(seen[0].path, "/v1beta/models?pageSize=1000");
    assert_eq!(seen[0].head["x-goog-api-key"], KEY);
}

/// As it answered to a key that nobody has, on 2026-12-30.
#[test]
fn a_wrong_key_is_known_although_it_calls_it_a_wrong_request() {
    let body = json!({"error": {"code": 400, "message": "API key not valid. Please pass a valid API key.",
        "status": "INVALID_ARGUMENT", "details": [{"reason": "API_KEY_INVALID"}]}});
    let server = Server::new([Answer::refusal(400, &body.to_string())]);
    let service = service(&server);
    assert_eq!(service.provider().offers(KEY), Err(AiTrouble::KeyRefused));
    assert_eq!(ask(&service).1.unwrap_err(), AiTrouble::KeyRefused);
    // With these, another key would not help.
    for (status, words) in [
        (400, "This API key has no access to the model."),
        (400, "The picture is not valid."),
        (500, "The check of the API key is not valid now."),
    ] {
        let body = json!({"error": {"code": status, "message": words, "status": "ANY"}});
        let server = Server::new([Answer::refusal(status, &body.to_string())]);
        let found = self::service(&server).provider().offers(KEY);
        assert_ne!(found, Err(AiTrouble::KeyRefused), "{words}");
    }
}
