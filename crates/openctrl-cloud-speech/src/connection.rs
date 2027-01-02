//! One connection for each recording.

use crate::live::{Now, Sentence};
use crate::messages::{self, Answer};
use crate::{BOTH, Said, Service, Way};
use futures_util::{SinkExt, StreamExt};
use openctrl_speech::Lost;
use reqwest::header::{CONNECTION, HeaderValue, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, UPGRADE};
use reqwest::{Client, Response, StatusCode, Upgraded};
use std::cell::Cell;
use std::future::{Future, pending};
use std::time::Duration;
use tokio::runtime::Builder;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{sleep, sleep_until, timeout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::client::generate_key;
use tokio_tungstenite::tungstenite::protocol::Role;

type Socket = WebSocketStream<Upgraded>;

/// In bytes. What a refusal says is short, and a whole page is none.
const LONGEST_REFUSAL: usize = 8 * 1024;
/// For its text. The status alone tells enough if that does not come.
const REST_OF_A_REFUSAL: Duration = Duration::from_secs(1);

/// How the recording ended. Nothing if nobody waits for it any more.
pub fn run(
    service: &Service,
    way: &Way,
    said: UnboundedReceiver<Said>,
    tell: &mut dyn FnMut(Now),
) -> Option<Now> {
    let limits = service.limits;
    let work = async {
        let socket = connect(service, way).await?;
        listen(limits.answer, socket, said, tell).await
    };
    let end = wait_for(async {
        // Also while the sound is still on its way, because that takes longest over a slow line.
        tokio::select! {
            end = work => end,
            () = too_late(way, limits.own) => Err(Lost::Offline),
        }
    });
    end.unwrap_or_else(|why| Some(Now::Lost(why)))
}

async fn too_late(way: &Way, limit: Duration) {
    match &way.enough {
        Some(enough) if enough.acquire_many(BOTH).await.is_ok() => sleep(limit).await,
        _ => pending().await,
    }
}

pub fn check(service: &Service) -> Result<(), Lost> {
    let way = Way {
        language: None,
        translates: false,
        enough: None,
    };
    wait_for(async {
        let mut socket = connect(service, &way).await?;
        let _ = socket.close(None).await; // it has answered, and that was the question
        Ok(())
    })
}

fn wait_for<T>(work: impl Future<Output = Result<T, Lost>>) -> Result<T, Lost> {
    let runtime = Builder::new_current_thread().enable_all().build();
    runtime.map_err(|_| Lost::Crashed)?.block_on(work)
}

/// Through the same library as every other connection, so with the certificates and the proxy of the system.
async fn connect(service: &Service, way: &Way) -> Result<Socket, Lost> {
    let client = Client::builder()
        .https_only(service.address.starts_with("https://"))
        .http1_only() // the only one that can turn into a connection for messages
        .connect_timeout(service.limits.connecting)
        .user_agent("openctrl")
        .build()
        .map_err(|_| Lost::Offline)?;
    let mut key = HeaderValue::from_str(service.key.trim()).map_err(|_| Lost::KeyRefused)?;
    key.set_sensitive(true);
    let request = client
        .get(messages::address(&service.address, way))
        .header(CONNECTION, "Upgrade")
        .header(UPGRADE, "websocket")
        .header(SEC_WEBSOCKET_VERSION, "13")
        .header(SEC_WEBSOCKET_KEY, generate_key())
        .header("api-subscription-key", key);
    // Whoever has answered is there, and then nobody has to look at their own connection.
    let is_there = Cell::new(false);
    let connect = async {
        let answer = request.send().await.map_err(|_| Lost::Offline)?;
        is_there.set(true);
        match answer.status() {
            StatusCode::SWITCHING_PROTOCOLS => answer.upgrade().await.map_err(|_| Lost::Offline),
            status => Err(messages::refused(status.as_u16(), &text_of(answer).await)),
        }
    };
    let ready = async {
        let mut socket = WebSocketStream::from_raw_socket(connect.await?, Role::Client, None).await;
        // It opens the connection for everyone, and tells only then whether it takes the key.
        while let Some(Ok(message)) = socket.next().await {
            match messages::read(message.to_text().unwrap_or_default()) {
                Answer::Ready => return Ok(socket),
                Answer::Lost(why) => return Err(why),
                _ => {}
            }
        }
        Err(Lost::Broken)
    };
    let ready = timeout(service.limits.connecting, ready).await;
    ready.map_err(|_| match is_there.get() {
        true => Lost::Broken,
        false => Lost::Offline,
    })?
}

/// As much of it as is needed to know why.
async fn text_of(mut refusal: Response) -> String {
    let mut text = Vec::new();
    let read = async {
        while text.len() < LONGEST_REFUSAL
            && let Ok(Some(piece)) = refusal.chunk().await
        {
            text.extend_from_slice(&piece);
        }
    };
    let _ = timeout(REST_OF_A_REFUSAL, read).await; // what is there by then may tell enough
    String::from_utf8_lossy(&text).into_owned()
}

async fn listen(
    longest: Duration,
    mut socket: Socket,
    mut said: UnboundedReceiver<Said>,
    tell: &mut dyn FnMut(Now),
) -> Result<Option<Now>, Lost> {
    let broken = |_| Lost::Crashed;
    tell(Now::Ready);
    socket
        .send(Message::text(messages::begin()))
        .await
        .map_err(broken)?;
    let mut all = Sentence::default();
    let mut finished = false;
    let mut limit = tokio::time::Instant::now();
    loop {
        tokio::select! {
            now = said.recv(), if !finished => match now {
                Some(Said::Sound(samples)) => {
                    let sound = Message::text(messages::sound(&samples));
                    socket.send(sound).await.map_err(broken)?;
                }
                Some(Said::Finish) => {
                    for text in messages::end() {
                        socket.send(Message::text(text)).await.map_err(broken)?;
                    }
                    finished = true;
                    limit = tokio::time::Instant::now() + longest;
                }
                None => return Ok(None),
            },
            message = socket.next() => {
                let answer = match message {
                    Some(Ok(message)) => messages::read(message.to_text().unwrap_or_default()),
                    // It hangs up when all is said.
                    _ if finished && !all.words.is_empty() => Answer::Over,
                    _ => return Err(Lost::Crashed),
                };
                match answer {
                    Answer::SoFar(now) => tell(Now::SoFar(now)),
                    // One sentence, unless it cut a long one.
                    Answer::Final { words: now, language } => {
                        if !all.words.is_empty() && !now.is_empty() {
                            all.words.push(' ');
                        }
                        all.words.push_str(&now);
                        all.language = language.or(all.language.take());
                    }
                    Answer::Over => return Ok(Some(Now::Over(all))),
                    Answer::Lost(why) => return Err(why),
                    Answer::Ready | Answer::Other => {}
                }
            }
            () = sleep_until(limit), if finished => return Err(Lost::Offline),
        }
    }
}
