//! The one tool that an agent gets from openctrl while it carries out a task. It is at an address that only this computer can
//! reach, because some agents take their tools in no other way. Every call waits until openctrl has done the steps in it.

use super::words::Part;
use serde_json::{Value, json};
use std::hash::{BuildHasher, RandomState};
use std::io::{ErrorKind, Read, Result, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

/// What the agent calls it. In front of it stands the name of openctrl.
pub(super) const NAME: &str = "do_steps";
const ABOUT: &str = "\
Works the apps on the person's computer, step by step, in the order of the list. The first step that fails stops the rest. The \
answer says what came of it, and has the controls as they are then.";

const MOST_HEAD: usize = 16 * 1024;
const MOST_BODY: usize = 1024 * 1024;
/// For a request to arrive, and for an answer to leave.
const PATIENCE: Duration = Duration::from_secs(10);
/// How often somebody looks whether the agent has given up on its call.
const LOOK: Duration = Duration::from_millis(100);

/// Whoever drops it takes the tool away.
pub(super) struct Tool {
    at: SocketAddr,
    /// Any program on this computer can reach the address, but only the agent is told this.
    secret: String,
    pub(super) calls: Receiver<Call>,
    is_over: Arc<AtomicBool>,
}

/// The agent waits for the answer.
pub(super) struct Call {
    /// As it wrote them.
    pub(super) steps: Value,
    answer: Sender<Vec<Part>>,
    is_gone: Arc<AtomicBool>,
}

impl Call {
    /// The agent does not wait any more, for example because it was ended.
    pub(super) fn is_gone(&self) -> bool {
        self.is_gone.load(Ordering::SeqCst)
    }

    pub(super) fn answer(self, parts: Vec<Part>) {
        let _ = self.answer.send(parts); // whoever has gone needs none
    }
}

impl Tool {
    /// `steps` describes the list of steps that a call has in it.
    pub(super) fn open(steps: Value) -> Result<Tool> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let at = listener.local_addr()?;
        // The system gives new random numbers for these.
        let random = || RandomState::new().hash_one(at);
        let secret = format!("{:016x}{:016x}", random(), random());
        let (send, calls) = channel();
        let is_over = Arc::new(AtomicBool::new(false));
        let desk = Arc::new(Desk {
            allowed: format!("Bearer {secret}"),
            tools: json!({"tools": [{
                "name": NAME,
                "description": ABOUT,
                "inputSchema": {
                    "type": "object",
                    "properties": {"steps": steps},
                    "required": ["steps"],
                    "additionalProperties": false,
                },
            }]}),
        });
        let over = is_over.clone();
        thread::Builder::new().spawn(move || {
            for visitor in listener.incoming() {
                if over.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(visitor) = visitor else { continue };
                let (desk, send) = (desk.clone(), send.clone());
                // Without a thread, the agent hears that nobody is there.
                let _ = thread::Builder::new().spawn(move || desk.serve(visitor, &send));
            }
        })?;
        Ok(Tool {
            at,
            secret,
            calls,
            is_over,
        })
    }

    /// How the agent is told of it.
    pub(super) fn place(&self) -> Value {
        json!({
            "type": "http",
            "name": "openctrl",
            "url": format!("http://{}/", self.at),
            "headers": [{"name": "Authorization", "value": format!("Bearer {}", self.secret)}],
        })
    }
}

impl Drop for Tool {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::SeqCst);
        // It waits for the next visitor, so this one wakes it.
        let _ = TcpStream::connect_timeout(&self.at, LOOK);
    }
}

struct Desk {
    allowed: String,
    tools: Value,
}

/// A number of the web, and what comes with it.
type Answer = (&'static str, Option<Value>);

const FINE: &str = "200 OK";
const NO_SUCH_METHOD: i32 = -32601;
const WRONG_WORDS: i32 = -32602;

impl Desk {
    fn serve(&self, mut visitor: TcpStream, calls: &Sender<Call>) {
        let _ = visitor.set_nodelay(true);
        let _ = visitor.set_read_timeout(Some(PATIENCE));
        let _ = visitor.set_write_timeout(Some(PATIENCE));
        let answer = match Asked::read(&mut visitor) {
            Ok(asked) => self.answer(&asked, &visitor, calls),
            Err(_) => return,
        };
        let Some((number, body)) = answer else {
            return;
        };
        let body = body.map(|body| body.to_string()).unwrap_or_default();
        let head = format!(
            "HTTP/1.1 {number}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = visitor.write_all(format!("{head}{body}").as_bytes());
        let _ = visitor.flush();
    }

    /// Nothing if nobody waits for an answer any more.
    fn answer(&self, asked: &Asked, visitor: &TcpStream, calls: &Sender<Call>) -> Option<Answer> {
        // A page in a browser can write to this address too, but it always says where it is from.
        if asked.is_from_a_page {
            return Some(("403 Forbidden", None));
        }
        if asked.allowed != self.allowed {
            return Some(("401 Unauthorized", None));
        }
        if asked.method != "POST" {
            return Some(("405 Method Not Allowed", None));
        }
        let Ok(line) = serde_json::from_slice::<Value>(&asked.body) else {
            return Some(("400 Bad Request", None));
        };
        let Some(id) = line.get("id") else {
            return Some(("202 Accepted", None)); // it only tells something
        };
        let result = |result: Value| json!({"jsonrpc": "2.0", "id": id, "result": result});
        let error = |code: i32, why: &str| json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": why}});
        let params = &line["params"];
        let body = match line["method"].as_str().unwrap_or_default() {
            "initialize" => result(json!({
                "protocolVersion": params["protocolVersion"],
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "openctrl", "version": env!("CARGO_PKG_VERSION")},
            })),
            "ping" => result(json!({})),
            "tools/list" => result(self.tools.clone()),
            "tools/call" if params["name"] == NAME => {
                let steps = params["arguments"]["steps"].clone();
                result(content(&wait(steps, visitor, calls)?))
            }
            "tools/call" => error(WRONG_WORDS, "There is no such tool."),
            _ => error(NO_SUCH_METHOD, "openctrl does not know this."),
        };
        Some((FINE, Some(body)))
    }
}

/// Until the steps are done. That can take minutes.
fn wait(steps: Value, visitor: &TcpStream, calls: &Sender<Call>) -> Option<Vec<Part>> {
    let (answer, answered) = channel();
    let is_gone = Arc::new(AtomicBool::new(false));
    let call = Call {
        steps,
        answer,
        is_gone: is_gone.clone(),
    };
    calls.send(call).ok()?;
    loop {
        match answered.recv_timeout(LOOK) {
            Ok(parts) => return Some(parts),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) if has_left(visitor) => {
                is_gone.store(true, Ordering::SeqCst);
                return None;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn has_left(visitor: &TcpStream) -> bool {
    if visitor.set_nonblocking(true).is_err() {
        return true;
    }
    let left = match visitor.peek(&mut [0]) {
        Ok(read) => read == 0,
        Err(error) => error.kind() != ErrorKind::WouldBlock,
    };
    visitor.set_nonblocking(false).is_err() || left
}

fn content(parts: &[Part]) -> Value {
    let parts = parts.iter().map(|part| match part {
        Part::Text(text) => json!({"type": "text", "text": text}),
        Part::Picture(kind, file) => json!({"type": "image", "data": file, "mimeType": kind}),
    });
    json!({"content": parts.collect::<Vec<_>>()})
}

#[derive(Default)]
struct Asked {
    method: String,
    allowed: String,
    is_from_a_page: bool,
    body: Vec<u8>,
}

impl Asked {
    fn read(from: &mut impl Read) -> Result<Asked> {
        const END: &[u8] = b"\r\n\r\n";
        let wrong = |why: &str| std::io::Error::new(ErrorKind::InvalidData, why);
        let mut all = Vec::new();
        let mut piece = [0; 4096];
        let end = loop {
            let known = all.len();
            let read = from.read(&mut piece)?;
            if read == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            all.extend_from_slice(&piece[..read]);
            let from = known.saturating_sub(END.len() - 1);
            let found = all[from..].windows(END.len()).position(|it| it == END);
            if let Some(place) = found {
                break from + place;
            }
            if all.len() > MOST_HEAD {
                return Err(wrong("the head is too long"));
            }
        };
        let mut body = all.split_off(end + END.len());
        let head = String::from_utf8_lossy(&all);
        let mut lines = head.lines();
        let method = lines.next().and_then(|line| line.split(' ').next());
        let mut asked = Asked {
            method: method.unwrap_or_default().into(),
            ..Asked::default()
        };
        let mut length = 0;
        for (name, value) in lines.filter_map(|line| line.split_once(':')) {
            let value = value.trim();
            match name.to_ascii_lowercase().as_str() {
                "authorization" => asked.allowed = value.into(),
                "origin" => asked.is_from_a_page = true,
                "content-length" => length = value.parse().map_err(|_| wrong("no length"))?,
                "transfer-encoding" => return Err(wrong("in pieces")),
                _ => {}
            }
        }
        if length > MOST_BODY {
            return Err(wrong("the body is too long"));
        }
        while body.len() < length {
            let read = from.read(&mut piece)?;
            if read == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            body.extend_from_slice(&piece[..read]);
        }
        body.truncate(length);
        asked.body = body;
        Ok(asked)
    }
}
