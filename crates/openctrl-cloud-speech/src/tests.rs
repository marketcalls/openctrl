use super::*;
use crate::messages::{Answer, read};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::sync::mpsc::{Receiver, channel};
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
    /// Opens the connection, says this and hangs up.
    RefusesLater(&'static str),
    /// Takes everything and says nothing.
    Silent,
    /// Hangs up in the middle.
    Breaks,
    Says(&'static str),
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
                let got = answer(stream, way).await;
                if tell.send(got).is_err() {
                    return;
                }
            }
        });
    });
    let address = format!("http://127.0.0.1:{}/ws", port.recv().unwrap());
    let limits = Limits {
        connecting: Duration::from_secs(5),
        answer: Duration::from_millis(300),
    };
    let service = Service {
        address,
        key: "a key of a person".into(),
        language: None,
        limits,
    };
    (service, got)
}

#[allow(clippy::result_large_err)] // the library wants it like this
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
            _ => Ok(response),
        }
    };
    let Ok(mut socket) = accept_hdr_async(stream, look).await else {
        return got;
    };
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

#[test]
fn a_refusal_says_what_the_person_can_do() {
    for (status, why) in [
        (403, Lost::KeyRefused),
        (401, Lost::KeyRefused),
        (402, Lost::NoCredit),
        (503, Lost::Offline),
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
    assert_eq!(empty, Answer::Final(String::new()));
}
