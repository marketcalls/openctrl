//! Which AI gets pictures.

use super::server::Answer;
use super::wire::{ALL, End, steps};
use super::*;
use openctrl_core::privacy::{MaskedPicture, Masker};
use openctrl_core::screen::{Picture, Place};
use serde_json::Value;

/// One white pixel, as a file.
const PIXEL: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0,
    0, 0, 58, 126, 155, 85, 0, 0, 0, 10, 73, 68, 65, 84, 120, 156, 99, 248, 15, 0, 1, 1, 1, 0, 177,
    56, 246, 20, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

/// White, or painted over.
fn pixel(covered: bool) -> MaskedPicture {
    let picture = Picture {
        png: PIXEL.into(),
        place: Place {
            width: 1.0,
            height: 1.0,
            ..Place::default()
        },
    };
    let places = if covered { vec![picture.place] } else { vec![] };
    let picture = Masker::new(None).cover(&picture, &[], &places);
    picture.expect("a picture")
}

fn with_picture() -> Request {
    Request {
        picture: Some(pixel(false)),
        ..request()
    }
}

/// The files in it, in this order.
fn files(json: &Value) -> Vec<String> {
    match json {
        // The beginning of every such file.
        Value::String(text) => {
            let from = text.find("iVBORw0KGgo");
            from.map(|from| text[from..].into()).into_iter().collect()
        }
        Value::Array(parts) => parts.iter().flat_map(files).collect(),
        Value::Object(parts) => parts.values().flat_map(files).collect(),
        _ => Vec::new(),
    }
}

/// A service refuses a picture that is not what the request says.
#[test]
fn every_service_is_told_how_a_picture_is_written() {
    let mut number = 1_u32;
    let grain = |_| {
        number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        100 + (number >> 28) as u8
    };
    let data: Vec<u8> = (0..600 * 600 * 3).map(grain).collect();
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 600, 600);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    let place = Place {
        width: 1.0,
        height: 1.0,
        ..Place::default()
    };
    let photo = Picture {
        png: png.into(),
        place,
    };
    let photo = Masker::new(None).cover(&photo, &[], &[]).unwrap();
    for speaks in ALL {
        for (picture, kind, begins) in [
            (pixel(false), "image/png", "iVBORw0KGgo"),
            (photo.clone(), "image/jpeg", "/9j/"),
        ] {
            let done = r#"{"steps":[{"n":1,"do":"done","text":"Done."}]}"#;
            let server = Server::new([Answer::stream(&steps(speaks, &[done], End::Finished))]);
            let request = Request {
                picture: Some(picture),
                ..request()
            };
            send(&connection(speaks, &server).that_sees(), &request).unwrap();
            let sent = server.seen()[0].json().to_string();
            assert!(sent.contains(kind), "{speaks:?} {kind}");
            assert!(sent.contains(begins), "{speaks:?} {kind}");
        }
    }
}

#[test]
fn a_kept_picture_goes_along_before_the_newest() {
    for speaks in ALL {
        let sent = |kept: bool, newest: bool| {
            let done = r#"{"steps":[{"n":1,"do":"done","text":"Done."}]}"#;
            let server = Server::new([Answer::stream(&steps(speaks, &[done], End::Finished))]);
            let request = Request {
                kept: kept.then(|| pixel(true)),
                picture: newest.then(|| pixel(false)),
                ..request()
            };
            send(&connection(speaks, &server).that_sees(), &request).unwrap();
            files(&server.seen()[0].json())
        };
        let (kept, newest) = (sent(true, false), sent(false, true));
        assert_eq!((kept.len(), newest.len()), (1, 1), "{speaks:?}");
        assert_ne!(kept, newest, "{speaks:?}");
        assert_eq!(sent(true, true), [kept, newest].concat(), "{speaks:?}");
    }
}

fn send(connection: &Connection, request: &Request) -> Result<Reply, AiTrouble> {
    let mut each = |_| ControlFlow::Continue(());
    connection.ask(request, &Signal::default(), &mut each)
}

fn at(address: &str) -> Connection {
    let provider = Provider {
        name: "Test".into(),
        speaks: Speaks::Common,
        address: Url::parse(address).unwrap(),
    };
    Connection::new(provider, KEY, "maker/model")
}

fn refusal(status: u16, words: &str) -> Answer {
    let body = serde_json::json!({"error": {"message": words, "type": "invalid_request_error", "code": status}});
    Answer::refusal(status, &body.to_string())
}

#[test]
fn a_service_gets_pictures_and_a_model_server_at_home_gets_none() {
    for address in [
        "https://api.example.com/v1",
        "https://203.0.113.7/v1",
        "https://models.example.home.example.com",
    ] {
        assert!(at(address).sees(), "{address}");
    }
    for address in [
        "http://localhost:11434/v1",
        "http://127.0.0.1:1234",
        "http://192.168.1.20:11434/v1",
        "http://studio:8080/v1",
        "http://studio.local:8080/v1",
        "http://[fd00::7]:8080/v1",
    ] {
        assert!(!at(address).sees(), "{address}");
    }
}

/// Otherwise it asks for a picture that never comes.
#[test]
fn only_an_ai_that_sees_is_told_of_the_steps_with_pictures() {
    for speaks in ALL {
        let answer = || {
            Answer::stream(&steps(
                speaks,
                &[r#"{"steps":[{"n":1,"do":"done","text":"Done."}]}"#],
                End::Finished,
            ))
        };
        let server = Server::new([answer(), answer()]);
        send(&connection(speaks, &server), &request()).unwrap();
        send(&connection(speaks, &server).that_sees(), &request()).unwrap();
        let told: Vec<_> = server
            .seen()
            .iter()
            .map(|it| it.json().to_string())
            .collect();
        assert!(!told[0].contains("click_at"), "{speaks:?}");
        assert!(
            told[1].contains("click_at") && told[1].contains("\"look\""),
            "{speaks:?}"
        );
    }
}

/// The same for what an app plays, which not every computer can listen to.
#[test]
fn an_ai_is_told_of_listening_only_where_openctrl_can() {
    for speaks in ALL {
        let told = |hears: bool| {
            let done = r#"{"steps":[{"n":1,"do":"done","text":"Done."}]}"#;
            let server = Server::new([Answer::stream(&steps(speaks, &[done], End::Finished))]);
            let request = Request { hears, ..request() };
            send(&connection(speaks, &server), &request).unwrap();
            server.seen()[0].json().to_string()
        };
        assert!(!told(false).contains("\"listen\""), "{speaks:?}");
        assert!(told(true).contains("\"listen\""), "{speaks:?}");
    }
}

/// And for presentations, which nobody may be there to write.
#[test]
fn an_ai_is_told_of_presentations_only_where_openctrl_writes_them() {
    for speaks in ALL {
        let told = |presents: bool| {
            let done = r#"{"steps":[{"n":1,"do":"done","text":"Done."}]}"#;
            let server = Server::new([Answer::stream(&steps(speaks, &[done], End::Finished))]);
            let request = Request {
                presents,
                ..request()
            };
            send(&connection(speaks, &server), &request).unwrap();
            server.seen()[0].json().to_string()
        };
        assert!(!told(false).contains("_slides\""), "{speaks:?}");
        let told = told(true);
        for step in ["make_slides", "change_slides", "read_slides"] {
            assert!(told.contains(&format!("\"{step}\"")), "{speaks:?}: {step}");
        }
    }
}

#[test]
fn who_refuses_a_picture_gets_no_more() {
    for (status, words) in [
        (400, "This model does not support image inputs."),
        (404, "No endpoints found that support image input"),
        (422, "unknown variant `image_url`, expected `text`"),
    ] {
        let server = Server::new([refusal(status, words)]);
        let connection = connection(Speaks::Common, &server).that_sees();
        assert!(send(&connection, &with_picture()).is_err());
        assert!(!connection.sees(), "{status} {words}");
        let server = Server::new([refusal(status, words)]);
        let connection = super::connection(Speaks::Common, &server).that_sees();
        let kept = Request {
            kept: Some(pixel(false)),
            ..request()
        };
        assert!(send(&connection, &kept).is_err());
        assert!(!connection.sees(), "kept: {status} {words}");
    }
}

#[test]
fn other_trouble_does_not_make_an_ai_blind() {
    // Without a picture it was not about one.
    let server = Server::new([refusal(400, "Something is wrong.")]);
    let one = connection(Speaks::Common, &server).that_sees();
    assert!(send(&one, &request()).is_err());
    assert!(one.sees());
    for status in [401, 429, 529] {
        let server = Server::new([refusal(status, "Not now."), refusal(status, "Not now.")]);
        let one = connection(Speaks::Common, &server).that_sees();
        assert!(send(&one, &with_picture()).is_err());
        assert!(one.sees(), "{status}");
    }
}
