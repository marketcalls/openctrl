use super::*;
use crate::messages::{Answer, read};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Builder;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::{WebSocketStream, accept_hdr_async};

/// The longest wait for something that takes a moment, so that a mistake cannot stop the tests.
const SOON: Duration = Duration::from_secs(5);

/// What the pretended service got.
#[derive(Default, Debug)]
struct Got {
    query: String,
    key: String,
    events: Vec<String>,
    sound: Vec<u8>,
    /// In bytes.
    largest: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Friendly,
    /// The status of its first answer.
    Refuses(u16),
    /// The same, and it says why.
    RefusesWith(u16, &'static str),
    /// Opens the connection, says this and hangs up.
    RefusesLater(&'static str),
    /// Opens the connection, says this and never that it listens.
    Babbles(&'static str),
    /// Takes everything and says nothing.
    Silent,
    /// Hangs up in the middle.
    Breaks,
    Says(&'static str),
    /// Someone speaks Tamil. As the real one, it shows that in Latin letters until the end, unless it knows the language.
    Tamil,
    /// The same over a slow line: after so many milliseconds comes the English, and after so many the own words. Without the
    /// first number, that connection breaks.
    Slow(Option<u64>, u64),
    /// The same, but the connection for the English ends by itself while they still speak.
    EndsEarly,
}

fn service(way: Way) -> (Service, Receiver<Got>) {
    let (tell, got) = channel();
    let (tell_port, port) = channel();
    thread::spawn(move || {
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            tell_port
                .send(listener.local_addr().unwrap().port())
                .unwrap();
            while let Ok((stream, _)) = listener.accept().await {
                let tell = tell.clone();
                // Two at the same time, one of them for the words that appear at once.
                tokio::spawn(async move {
                    let _ = tell.send(answer(stream, way).await); // the test may be over
                });
            }
        });
    });
    let address = format!("http://127.0.0.1:{}/ws", port.recv().unwrap());
    let limits = Limits {
        connecting: Duration::from_secs(5),
        answer: Duration::from_millis(300),
        own: Duration::from_millis(200),
    };
    let service = Service {
        address,
        key: "a key of a person".into(),
        language: None,
        before: Before::default(),
        translates: false,
        limits,
    };
    (service, got)
}

#[allow(clippy::result_large_err)] // the library wants it like this
#[expect(clippy::too_many_lines, reason = "one way to answer after the other")]
async fn answer(stream: TcpStream, way: Way) -> Got {
    let mut got = Got::default();
    let look = |request: &Request, response: Response| {
        got.query = request.uri().query().unwrap_or_default().into();
        let key = request.headers().get("api-subscription-key");
        got.key = key
            .map(|key| key.to_str().unwrap().into())
            .unwrap_or_default();
        match way {
            Way::Refuses(status) => {
                let mut refusal = ErrorResponse::new(None);
                *refusal.status_mut() = status.try_into().unwrap();
                Err(refusal)
            }
            Way::RefusesWith(status, why) => {
                let mut refusal = ErrorResponse::new(Some(why.into()));
                *refusal.status_mut() = status.try_into().unwrap();
                Err(refusal)
            }
            _ => Ok(response),
        }
    };
    let Ok(mut socket) = accept_hdr_async(stream, look).await else {
        return got;
    };
    if let Way::Babbles(text) = way {
        say(&mut socket, text).await;
        while let Some(Ok(_)) = socket.next().await {}
        return got;
    }
    if let Way::RefusesLater(text) = way {
        say(&mut socket, text).await;
        let _ = socket.close(None).await;
        return got;
    }
    say(&mut socket, r#"{"event":"session.begin","request_id":"1"}"#).await;
    while let Some(Ok(message)) = socket.next().await {
        let Ok(text) = message.to_text() else {
            continue;
        };
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            continue;
        };
        let event = message["event"].as_str().unwrap().to_string();
        if let Some(sound) = message["audio"].as_str() {
            let sound = BASE64_STANDARD.decode(sound).unwrap();
            got.largest = got.largest.max(sound.len());
            got.sound.extend(sound);
        }
        if got.events.last() != Some(&event) {
            got.events.push(event.clone());
        }
        match (way, &*event) {
            (Way::Friendly, "audio_input") => {
                say(
                    &mut socket,
                    r#"{"event":"transcript.partial","text":"Chrome"}"#,
                )
                .await;
            }
            (Way::Friendly, "speech_end") => {
                let text = r#"{"event":"transcript.final","text":"Chrome open\n பண்ணு."}"#;
                say(&mut socket, text).await;
            }
            (Way::Tamil, "audio_input") => {
                let words = match got.query.contains("language_code=ta-IN&mode=codemix") {
                    true => "மேப்பை திற",
                    false => "mappai thira",
                };
                let text = serde_json::json!({"event": "transcript.partial", "text": words});
                say(&mut socket, &text.to_string()).await;
            }
            (Way::EndsEarly, "audio_input") if got.query.contains("mode=translate") => {
                say(&mut socket, r#"{"event":"session.end"}"#).await;
            }
            (Way::Slow(..) | Way::EndsEarly, "speech_end") => {
                let (english, own) = match way {
                    Way::Slow(english, own) => (english, own),
                    _ => (None, 0),
                };
                let (wait, words) = match got.query.contains("mode=translate") {
                    true => (english, "Open the map."),
                    false => (Some(own), "Map-ஐ திற."),
                };
                let Some(wait) = wait else { return got };
                tokio::time::sleep(Duration::from_millis(wait)).await;
                let end = serde_json::json!({"event": "transcript.final", "text": words});
                say(&mut socket, &end.to_string()).await;
            }
            (Way::Tamil, "speech_end") => {
                let mut end =
                    serde_json::json!({"event": "transcript.final", "text": "Map-ஐ திற."});
                if got.query.contains("mode=translate") {
                    end["text"] = "Open the map.".into();
                }
                if got.query.contains("language_code=auto") {
                    end["language"] = "ta-IN".into();
                    end["language_confidence"] = 0.97.into();
                }
                say(&mut socket, &end.to_string()).await;
            }
            (Way::Breaks, "audio_input") => return got,
            (Way::Says(text), "audio_input") => say(&mut socket, text).await,
            (Way::Silent, _) => {}
            (_, "end") => {
                say(&mut socket, r#"{"event":"session.end"}"#).await;
                break;
            }
            _ => {}
        }
    }
    got
}

async fn say(socket: &mut WebSocketStream<TcpStream>, text: &str) {
    let _ = socket.send(Message::text(text)).await;
}

/// Everything that is told about a recording with a bit of sound.
fn hear(service: &Service) -> Vec<Heard> {
    let (tell, heard) = channel();
    let recording = service.listen(move |now| {
        let _ = tell.send(now);
    });
    recording.hear(&[0.0, 0.5, -1.0, 2.0]);
    recording.finish();
    heard.iter().collect()
}

#[test]
fn speech_becomes_words() {
    let (service, got) = service(Way::Friendly);
    let heard = hear(&service);
    assert_eq!(heard.first(), Some(&Heard::Ready));
    assert!(heard.contains(&Heard::SoFar("Chrome".into())));
    assert_eq!(
        heard.last(),
        Some(&Heard::Final("Chrome open பண்ணு.".into()))
    );
    let got = got.recv_timeout(SOON).unwrap();
    assert_eq!(
        got.events,
        ["speech_start", "audio_input", "speech_end", "end"]
    );
    let samples: Vec<i16> = got
        .sound
        .chunks(2)
        .map(|two| i16::from_le_bytes([two[0], two[1]]))
        .collect();
    assert_eq!(samples, [0, 16383, -32767, 32767]);
}

/// The service drops a message with more than half a second, and the beginning of a sentence is often that long.
#[test]
fn long_sound_goes_in_small_pieces_and_nothing_gets_lost() {
    let (service, got) = service(Way::Friendly);
    let recording = service.listen(|_| {});
    recording.hear(&vec![0.5; 20_001]);
    recording.finish();
    let got = got.recv_timeout(SOON).unwrap();
    assert_eq!(got.sound.len(), 2 * 20_001);
    assert!(got.largest <= 3200, "{}", got.largest);
}

/// The key belongs into the header, because addresses get into logs on the way.
#[test]
fn the_address_holds_no_secret() {
    let (mut service, got) = service(Way::Friendly);
    hear(&service);
    let first = got.recv_timeout(SOON).unwrap();
    assert_eq!(first.key, "a key of a person");
    assert!(!first.query.contains("key"));
    assert!(first.query.contains("language_code=auto"));
    assert!(!format!("{service:?}").contains("a key"));
    service.language = Some("ta-IN".into());
    hear(&service);
    assert!(
        got.recv_timeout(SOON)
            .unwrap()
            .query
            .contains("language_code=ta-IN")
    );
    // Such as from the time before the person chose the service.
    service.language = Some("de-DE&mode=translate".into());
    hear(&service);
    assert!(
        got.recv_timeout(SOON)
            .unwrap()
            .query
            .contains("language_code=auto&")
    );
}

/// Nobody has to choose a language to see their own letters.
#[test]
fn the_words_appear_in_the_letters_of_the_language_that_was_spoken_last() {
    let (service, got) = service(Way::Tamil);
    let latin = Heard::SoFar("mappai thira".into());
    let first = hear(&service);
    assert!(first.contains(&latin), "it cannot know better yet");
    assert_eq!(service.before.language().as_deref(), Some("ta-IN"));
    assert!(got.recv_timeout(SOON).unwrap().query.contains("=auto"));
    assert!(got.try_recv().is_err(), "it costs only once");

    let (tell, heard) = channel();
    let recording = service.listen(move |now| {
        let _ = tell.send(now);
    });
    recording.hear(&[0.5; 100]);
    let tamil = Heard::SoFar("மேப்பை திற".into());
    let mut second = Vec::new();
    while second.last() != Some(&tamil) {
        second.push(heard.recv_timeout(SOON).unwrap());
    }
    recording.finish();
    second.extend(heard.iter());
    assert_eq!(second.first(), Some(&Heard::Ready));
    assert_eq!(second.last(), Some(&Heard::Final("Map-ஐ திற.".into())));
    let ends = |now: &&Heard| matches!(now, Heard::Final(_) | Heard::Lost(_));
    assert_eq!(second.iter().filter(ends).count(), 1);
    let sounds = [(); 2].map(|()| got.recv_timeout(SOON).unwrap().sound.len());
    assert_eq!(sounds, [200, 200], "both hear all of it");
}

/// What the bar needs. The person sees what they said, and everything here understands the English best.
#[test]
fn a_command_comes_in_the_own_words_and_in_english() {
    for language in [None, Some("ta-IN")] {
        let (mut service, got) = service(Way::Tamil);
        service.translates = true;
        service.language = language.map(Into::into);
        let heard = hear(&service);
        let end = [
            Heard::English("Open the map.".into()),
            Heard::Final("Map-ஐ திற.".into()),
        ];
        assert_eq!(heard[heard.len() - 2..], end);
        let queries = [(); 2].map(|()| got.recv_timeout(SOON).unwrap().query);
        let code = language.unwrap_or("auto");
        for mode in ["translate", "codemix"] {
            let wanted = format!("language_code={code}&mode={mode}&");
            assert!(
                queries.iter().any(|query| query.contains(&wanted)),
                "{queries:?}"
            );
        }
    }
}

fn slow(way: Way) -> Service {
    let mut service = service(way).0;
    service.translates = true;
    service.language = Some("ta-IN".into());
    service.limits.answer = SOON;
    service
}

/// Nobody gets their answer sooner if openctrl gives up the own words while it still waits for the English ones.
#[test]
fn over_a_slow_line_the_own_words_are_not_lost() {
    let own = || Heard::Final("Map-ஐ திற.".into());
    let both = [Heard::English("Open the map.".into()), own()];
    let heard = hear(&slow(Way::Slow(Some(500), 600)));
    assert_eq!(heard[heard.len() - 2..], both);
    // Without the English, there is nothing else to wait for.
    let heard = hear(&slow(Way::Slow(None, 600)));
    assert_eq!(heard.last(), Some(&own()));
}

#[test]
fn nobody_waits_long_for_the_own_words_once_the_english_is_there() {
    let since = Instant::now();
    let heard = hear(&slow(Way::Slow(Some(0), 4000)));
    assert!(since.elapsed() < Duration::from_secs(3));
    let end = [
        Heard::Translated("Tamil".into()),
        Heard::Final("Open the map.".into()),
    ];
    assert_eq!(heard[heard.len() - 2..], end);
}

#[test]
fn whoever_still_speaks_is_heard_to_the_end() {
    let service = slow(Way::EndsEarly);
    let (tell, heard) = channel();
    let recording = service.listen(move |now| {
        let _ = tell.send(now);
    });
    recording.hear(&[0.5]);
    thread::sleep(service.limits.own * 3);
    recording.hear(&[0.5]);
    recording.finish();
    let heard: Vec<_> = heard.iter().collect();
    assert_eq!(heard.last(), Some(&Heard::Final("Map-ஐ திற.".into())));
}

#[test]
fn whoever_speaks_only_english_is_heard_once() {
    for (chosen, before) in [(Some("en-IN"), None), (None, Some("en-IN"))] {
        let (mut service, got) = service(Way::Tamil);
        service.translates = true;
        service.language = chosen.map(Into::into);
        service.before = Before::new(before.map(Into::into));
        assert!(
            !hear(&service)
                .iter()
                .any(|now| matches!(now, Heard::English(_)))
        );
        let query = got.recv_timeout(SOON).unwrap().query;
        assert!(query.contains("mode=codemix"), "{query}");
        assert!(got.recv_timeout(Duration::from_millis(200)).is_err());
        // Until they say something else.
        assert_eq!(
            service.before.only_english(),
            chosen.is_some() && before.is_some()
        );
    }
}

#[test]
fn a_text_in_a_language_that_the_person_chose_costs_only_once() {
    let (mut service, got) = service(Way::Tamil);
    service.before = Before::new(Some("hi-IN".into()));
    service.language = Some("ta-IN".into());
    let recording = service.listen(|_| {});
    recording.hear(&[0.5]);
    drop(recording);
    let query = got.recv_timeout(SOON).unwrap().query;
    assert!(query.contains("language_code=ta-IN"), "{query}");
    let another = got.recv_timeout(Duration::from_millis(200));
    assert!(another.is_err());
}

#[test]
fn a_refusal_says_what_the_person_can_do() {
    for (status, why) in [
        (403, Lost::KeyRefused),
        (401, Lost::KeyRefused),
        (402, Lost::NoCredit),
        (429, Lost::TooMany),
        // It is there, and the connection of the person is fine.
        (503, Lost::Broken),
        (404, Lost::Broken),
    ] {
        let (service, _got) = service(Way::Refuses(status));
        assert_eq!(hear(&service), [Heard::Lost(why)], "{status}");
        assert_eq!(check(&service), Err(why));
    }
    // What the real one does with a wrong key.
    let wrong =
        r#"{"event":"error","code":"invalid_subscription_key","is_fatal":true,"status_code":401}"#;
    let (refuses, _got) = service(Way::RefusesLater(wrong));
    assert_eq!(check(&refuses), Err(Lost::KeyRefused));
    assert_eq!(hear(&refuses), [Heard::Lost(Lost::KeyRefused)]);
    let (friendly, _got) = service(Way::Friendly);
    assert_eq!(check(&friendly), Ok(()));
}

#[test]
fn a_service_that_fails_is_never_taken_for_silence() {
    let no_credit = r#"{"event":"error","code":"insufficient_quota_error","is_fatal":true}"#;
    for (way, why) in [
        (Way::Silent, Lost::Offline),
        (Way::Breaks, Lost::Crashed),
        (Way::Says(no_credit), Lost::NoCredit),
    ] {
        let (service, _got) = service(way);
        assert_eq!(hear(&service).last(), Some(&Heard::Lost(why)));
    }
    let mut nobody = service(Way::Friendly).0;
    nobody.address = "http://127.0.0.1:9/ws".into();
    assert_eq!(hear(&nobody), [Heard::Lost(Lost::Offline)]);
}

/// The same status stands for too many at once and for an account that is empty. Only one of the two is over in a moment.
#[test]
fn the_words_of_a_refusal_count_more_than_its_number() {
    let empty = r#"{"error":{"message":"No credits left.","code":"insufficient_quota_error"}}"#;
    let busy = r#"{"error":{"message":"Too fast.","code":"rate_limit_exceeded_error"}}"#;
    let wrong = r#"{"error":{"code":"invalid_api_key_error"}}"#;
    for (status, text, why) in [
        (429, empty, Lost::NoCredit),
        (429, busy, Lost::TooMany),
        (400, wrong, Lost::KeyRefused),
        (403, "<html>No.</html>", Lost::KeyRefused),
        (500, "<html>Oh no.</html>", Lost::Broken),
    ] {
        let (service, _got) = service(Way::RefusesWith(status, text));
        assert_eq!(check(&service), Err(why), "{status} {text}");
    }
    let busy = r#"{"event":"error","code":"rate_limit_exceeded_error","is_fatal":true}"#;
    let (service, _got) = service(Way::Says(busy));
    assert_eq!(hear(&service).last(), Some(&Heard::Lost(Lost::TooMany)));
}

/// Nobody may be told to look at their own connection then.
#[test]
fn an_answer_without_sense_is_a_fault_of_the_service() {
    for text in ["Hello!", "{", r#"{"event":"good morning"}"#] {
        let (mut service, _got) = service(Way::Babbles(text));
        service.limits.connecting = Duration::from_millis(300);
        assert_eq!(check(&service), Err(Lost::Broken), "{text}");
        assert_eq!(hear(&service), [Heard::Lost(Lost::Broken)], "{text}");
    }
    let fault = r#"{"event":"error","code":"internal_server_error","is_fatal":true}"#;
    for way in [Way::Says(fault), Way::RefusesLater(fault)] {
        let (service, _got) = service(way);
        assert_eq!(hear(&service).last(), Some(&Heard::Lost(Lost::Broken)));
    }
}

/// The door was heard, and nobody spoke.
#[test]
fn silence_is_an_empty_text() {
    let warning = r#"{"event":"error","code":"slow","is_fatal":false}"#;
    let (service, _got) = service(Way::Says(warning));
    assert_eq!(hear(&service).last(), Some(&Heard::Final(String::new())));
}

#[test]
fn whoever_cancels_is_left_alone() {
    let (service, got) = service(Way::Friendly);
    let (tell, heard) = channel();
    let recording = service.listen(move |now| {
        let _ = tell.send(now);
    });
    recording.hear(&[0.1]);
    assert_eq!(heard.recv_timeout(SOON), Ok(Heard::Ready));
    drop(recording);
    let rest: Vec<Heard> = heard.iter().collect();
    assert!(
        !rest
            .iter()
            .any(|now| matches!(now, Heard::Final(_) | Heard::Lost(_)))
    );
    assert!(
        !got.recv_timeout(SOON)
            .unwrap()
            .events
            .contains(&"speech_end".into())
    );
}

#[test]
fn what_nobody_expected_does_no_harm() {
    for text in ["", "{", "[]", "{\"event\":5}", "{\"event\":\"new\"}"] {
        assert_eq!(read(text), Answer::Other, "{text}");
    }
    let empty = read(r#"{"event":"transcript.final"}"#);
    let nothing = Answer::Final {
        words: String::new(),
        language: None,
    };
    assert_eq!(empty, nothing);
    let unsure = r#"{"event":"transcript.final","language":"mr-IN","language_confidence":0.4}"#;
    assert_eq!(read(unsure), nothing);
}
