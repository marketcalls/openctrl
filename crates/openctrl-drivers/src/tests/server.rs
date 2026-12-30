//! A small web server on this computer that plays a service. It says exactly what a test tells it to, as slowly and as badly.

use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Answer {
    pub status: u16,
    pub head: Vec<(&'static str, String)>,
    pub plays: Vec<Play>,
}

#[derive(Clone)]
pub enum Play {
    Send(Vec<u8>),
    Wait(Duration),
    /// Says nothing more, until the other side goes away.
    Hold,
    /// Cuts the line, instead of ending the answer properly.
    BreakOff,
}

pub struct Seen {
    pub method: String,
    pub path: String,
    pub head: HashMap<String, String>,
    pub text: String,
    /// When its last letter was here.
    pub at: Instant,
    /// Counts the lines, so that a test can see which requests shared one.
    pub line: usize,
}

impl Seen {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or(Value::Null)
    }
}

#[derive(Default)]
struct Shared {
    answers: Mutex<VecDeque<Answer>>,
    seen: Mutex<Vec<Seen>>,
    /// When a line was first of no more use.
    left: Mutex<Option<Instant>>,
    news: Condvar,
    lines: Mutex<Vec<Weak<TcpStream>>>,
    over: AtomicBool,
}

pub struct Server {
    pub address: String,
    shared: Arc<Shared>,
}

/// A program may only have 256 files open on a Mac, and hundreds of tests run in one.
impl Drop for Server {
    fn drop(&mut self) {
        self.shared.over.store(true, Ordering::SeqCst);
        // Wakes the one who waits for the next line.
        let _ = TcpStream::connect(self.address.trim_start_matches("http://"));
        for line in self.shared.lines.lock().unwrap().iter() {
            let _ = line.upgrade().map(|line| line.shutdown(Shutdown::Both));
        }
    }
}

impl Answer {
    pub fn stream(events: &[String]) -> Answer {
        Answer {
            status: 200,
            head: vec![("content-type", "text/event-stream".into())],
            plays: events
                .iter()
                .map(|event| Play::Send(event.clone().into_bytes()))
                .collect(),
        }
    }

    pub fn refusal(status: u16, body: &str) -> Answer {
        Answer {
            status,
            head: vec![("content-type", "application/json".into())],
            plays: vec![Play::Send(body.into())],
        }
    }

    pub fn with(mut self, name: &'static str, value: &str) -> Answer {
        self.head.push((name, value.into()));
        self
    }

    /// Everything comes only after this time.
    pub fn after(mut self, pause: Duration) -> Answer {
        self.plays.insert(0, Play::Wait(pause));
        self
    }

    pub fn then(mut self, play: Play) -> Answer {
        self.plays.push(play);
        self
    }

    /// The same bytes in small pieces, which end in the middle of words and letters.
    pub fn in_pieces(mut self, size: usize, pause: Duration) -> Answer {
        let mut plays = vec![];
        for play in self.plays {
            match play {
                Play::Send(bytes) => {
                    for piece in bytes.chunks(size) {
                        plays.push(Play::Send(piece.into()));
                        plays.push(Play::Wait(pause));
                    }
                }
                other => plays.push(other),
            }
        }
        self.plays = plays;
        self
    }
}

impl Server {
    /// Gives these answers one after the other. The last one stays.
    pub fn new(answers: impl IntoIterator<Item = Answer>) -> Server {
        Server::on(TcpListener::bind("127.0.0.1:0").unwrap(), answers)
    }

    pub fn on(lines: TcpListener, answers: impl IntoIterator<Item = Answer>) -> Server {
        let address = format!("http://{}", lines.local_addr().unwrap());
        let shared = Arc::new(Shared {
            answers: Mutex::new(answers.into_iter().collect()),
            ..Shared::default()
        });
        let for_lines = shared.clone();
        std::thread::spawn(move || {
            for (number, line) in lines.incoming().enumerate() {
                let shared = for_lines.clone();
                if shared.over.load(Ordering::SeqCst) {
                    return;
                }
                let line = Arc::new(line.unwrap());
                shared.lines.lock().unwrap().push(Arc::downgrade(&line));
                std::thread::spawn(move || shared.serve(&line, number));
            }
        });
        Server { address, shared }
    }

    /// From now on it gives only this answer. The requests before do not count any more.
    pub fn now(&self, answer: Answer) {
        *self.shared.answers.lock().unwrap() = [answer].into();
        self.seen().clear();
    }

    /// The requests that came so far.
    pub fn seen(&self) -> std::sync::MutexGuard<'_, Vec<Seen>> {
        self.shared.seen.lock().unwrap()
    }

    /// Waits until so many requests are here.
    pub fn wait_for(&self, requests: usize) {
        let (seen, time) = self
            .shared
            .news
            .wait_timeout_while(self.seen(), Duration::from_secs(5), |seen| {
                seen.len() < requests
            })
            .unwrap();
        assert!(!time.timed_out(), "only {} requests came", seen.len());
    }

    /// When the other side went away.
    pub fn left(&self) -> Instant {
        let left = self.shared.left.lock().unwrap();
        let (left, _) = self
            .shared
            .news
            .wait_timeout_while(left, Duration::from_secs(5), |left| left.is_none())
            .unwrap();
        left.expect("the request still runs")
    }
}

impl Shared {
    fn serve(&self, mut line: &TcpStream, number: usize) {
        line.set_nodelay(true).unwrap();
        let mut reader = BufReader::new(line);
        while let Some(seen) = read(&mut reader, number) {
            let is_question = seen.method != "HEAD";
            self.seen.lock().unwrap().push(seen);
            self.news.notify_all();
            let played = match is_question {
                true => self.play(&self.answer(), line, &mut reader),
                false => line.write_all(b"HTTP/1.1 404 Said\r\ncontent-length: 0\r\n\r\n"),
            };
            if played.is_err() {
                self.left.lock().unwrap().get_or_insert(Instant::now());
                self.news.notify_all();
                return;
            }
        }
    }

    fn answer(&self) -> Answer {
        let mut answers = self.answers.lock().unwrap();
        match answers.len() {
            0 | 1 => answers.front().expect("no answer was given").clone(),
            _ => answers.pop_front().unwrap(),
        }
    }

    /// An error if the line cannot be used any more.
    fn play(
        &self,
        answer: &Answer,
        mut line: &TcpStream,
        reader: &mut impl Read,
    ) -> std::io::Result<()> {
        write!(line, "HTTP/1.1 {} Said\r\n", answer.status)?;
        for (name, value) in &answer.head {
            write!(line, "{name}: {value}\r\n")?;
        }
        write!(line, "transfer-encoding: chunked\r\n\r\n")?;
        for play in &answer.plays {
            match play {
                Play::Send(bytes) if bytes.is_empty() => {}
                Play::Send(bytes) => {
                    let mut piece = format!("{:x}\r\n", bytes.len()).into_bytes();
                    piece.extend(bytes);
                    piece.extend(b"\r\n");
                    line.write_all(&piece)?;
                }
                Play::Wait(time) => std::thread::sleep(*time),
                Play::Hold => {
                    let _ = reader.read(&mut [0]);
                    return Err(std::io::ErrorKind::ConnectionAborted.into());
                }
                Play::BreakOff => {
                    line.shutdown(Shutdown::Both)?;
                    return Err(std::io::ErrorKind::ConnectionAborted.into());
                }
            }
        }
        write!(line, "0\r\n\r\n")
    }
}

fn read(reader: &mut BufReader<&TcpStream>, line: usize) -> Option<Seen> {
    let mut first = String::new();
    reader.read_line(&mut first).ok().filter(|read| *read > 0)?;
    let mut words = first.split_whitespace().map(String::from);
    let (method, path) = (words.next()?, words.next()?);
    let mut head = HashMap::new();
    loop {
        let mut entry = String::new();
        reader.read_line(&mut entry).ok()?;
        let Some((name, value)) = entry.split_once(':') else {
            break;
        };
        head.insert(name.to_lowercase(), value.trim().to_string());
    }
    let length = head.get("content-length").map_or(0, |n| n.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Seen {
        method,
        path,
        head,
        text: String::from_utf8(body).unwrap(),
        at: Instant::now(),
        line,
    })
}
