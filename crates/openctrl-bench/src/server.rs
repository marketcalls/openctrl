//! Serves the test pages on this computer only, and writes down what arrives. The checks believe this record, not the page.

use crate::pages;
use std::fs;
use std::io::{BufRead, BufReader, Error, Read, Result, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Something that arrived from a page of the current run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received {
    pub at: Instant,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// A page or a part of one was asked for.
    Asked(String),
    /// The script on a page told what a person sees there: what, and its value.
    Told(String, String),
    /// A form was sent: where to, and its fields.
    Sent(String, Vec<(String, String)>),
}

pub struct Server {
    address: SocketAddr,
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    record: Mutex<Record>,
    /// The project that openctrl writes for a task, for the page that tries it out.
    made: Mutex<Option<PathBuf>>,
    closed: AtomicBool,
}

#[derive(Default)]
struct Record {
    run: u64,
    received: Vec<Received>,
}

/// How long the list of trains takes. openctrl waits for a control for at most 4 seconds.
const LATE: Duration = Duration::from_secs(2);
/// More than any browser needs, and an end for a connection that says nothing.
const PATIENCE: Duration = Duration::from_secs(10);
const LONGEST_LINE: u64 = 8 << 10;
const MOST_LINES: usize = 100;
const LARGEST_FORM: usize = 64 << 10;

impl Server {
    pub fn start() -> Result<Server> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        let shared = Arc::<Shared>::default();
        let state = shared.clone();
        thread::spawn(move || {
            for connection in listener.incoming() {
                if state.closed.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(connection) = connection else {
                    continue;
                };
                let state = state.clone();
                // A browser that hangs up early is its own matter.
                thread::spawn(move || state.answer(connection));
            }
        });
        Ok(Server { address, shared })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Forgets what arrived. From now on only pages that are loaded for this run count.
    pub fn begin(&self, run: u64) {
        *self.shared.record() = Record {
            run,
            received: Vec::new(),
        };
    }

    /// From now on `/made/` shows what is in this folder.
    pub fn show_made(&self, folder: &Path) {
        *self.shared.made() = Some(folder.into());
    }

    pub fn received(&self) -> Vec<Received> {
        self.shared.record().received.clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Relaxed);
        // Wakes the thread, so that it notices.
        let _ = TcpStream::connect(self.address);
    }
}

/// What a browser sends.
struct Message {
    method: String,
    path: String,
    body: String,
}

struct Answer {
    status: &'static str,
    kind: &'static str,
    /// Another address to go to.
    next: Option<String>,
    body: String,
}

impl Answer {
    fn page(body: String) -> Answer {
        Answer {
            status: "200 OK",
            kind: "text/html; charset=utf-8",
            next: None,
            body,
        }
    }

    fn short(status: &'static str) -> Answer {
        Answer {
            status,
            kind: "text/plain; charset=utf-8",
            next: None,
            body: String::new(),
        }
    }
}

impl Shared {
    fn record(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn made(&self) -> MutexGuard<'_, Option<PathBuf>> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A file that openctrl wrote. `state` is no file: it tells the page when it has to try again.
    fn show_made(&self, name: &str) -> Option<Answer> {
        let folder = self.made().clone()?;
        if name == "state" {
            return Some(Answer::page(state(&folder)?));
        }
        let plain = Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        let path = folder.join(name);
        let is_file = fs::symlink_metadata(&path).is_ok_and(|about| about.is_file());
        if !plain || !is_file {
            return None;
        }
        let kind = match path.extension()?.to_str()? {
            "html" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" => "text/javascript; charset=utf-8",
            _ => return None,
        };
        let body = fs::read_to_string(path).ok()?;
        Some(Answer {
            kind,
            ..Answer::page(body)
        })
    }

    fn answer(&self, connection: TcpStream) -> Result<()> {
        connection.set_read_timeout(Some(PATIENCE))?;
        connection.set_write_timeout(Some(PATIENCE))?;
        let answer = match read(&mut BufReader::new(&connection))? {
            Some(message) => self.react(&message),
            None => return Ok(()), // browsers open some connections only in advance
        };
        let next = answer
            .next
            .map_or(String::new(), |next| format!("Location: {next}\r\n"));
        let head = format!(
            "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{next}Cache-Control: no-store\r\n\
             Connection: close\r\n\r\n",
            answer.status,
            answer.kind,
            answer.body.len()
        );
        (&connection).write_all(&[head.as_bytes(), answer.body.as_bytes()].concat())
    }

    fn react(&self, message: &Message) -> Answer {
        match message.method.as_str() {
            "GET" => self.show(&message.path),
            "POST" => self.take(&message.path, read_fields(&message.body)),
            _ => Answer::short("405 Method Not Allowed"),
        }
    }

    fn show(&self, path: &str) -> Answer {
        let part = |kind, body: &str| Answer {
            kind,
            ..Answer::page(body.into())
        };
        match path {
            "/page.css" => return part("text/css", include_str!("pages/page.css")),
            "/page.js" => return part("text/javascript", include_str!("pages/page.js")),
            _ => {}
        }
        if let Some(name) = path.strip_prefix("/made/") {
            return self
                .show_made(name)
                .unwrap_or_else(|| Answer::short("404 Not Found"));
        }
        let run = self.record().run;
        let Some(page) = pages::page(path, run) else {
            return Answer::short("404 Not Found");
        };
        self.write_down(run, What::Asked(path.into()));
        if path == "/trains/list" {
            thread::sleep(LATE);
        }
        Answer::page(page)
    }

    fn take(&self, path: &str, mut fields: Vec<(String, String)>) -> Answer {
        let mut field = |name| {
            let place = fields.iter().position(|(found, _)| found == name)?;
            Some(fields.remove(place).1)
        };
        let run = field("run").and_then(|run| run.parse().ok());
        let next = pages::after(path);
        let what = if path == "/report" {
            let what = field("what").unwrap_or_default();
            What::Told(what, field("value").unwrap_or_default())
        } else if next.is_some() {
            What::Sent(path.into(), fields)
        } else {
            return Answer::short("404 Not Found");
        };
        match run {
            Some(run) if self.write_down(run, what) => {}
            _ => return Answer::short("409 Conflict"),
        }
        match next {
            Some(next) => Answer {
                next: Some(next),
                ..Answer::short("303 See Other")
            },
            None => Answer::short("204 No Content"),
        }
    }

    /// Says no to anything that comes from a page of another run.
    fn write_down(&self, run: u64, what: What) -> bool {
        let mut record = self.record();
        let counts = record.run == run;
        if counts {
            let at = Instant::now();
            record.received.push(Received { at, what });
        }
        counts
    }
}

/// Another text whenever a file of the project has changed. Nothing as long as there is no page.
fn state(folder: &Path) -> Option<String> {
    let page = folder.join("index.html");
    let mut state = String::new();
    let mut files: Vec<_> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|it| it.path())
        .collect();
    files.sort();
    for file in files.iter().filter(|it| it.is_file()) {
        let changed = fs::metadata(file).and_then(|about| about.modified()).ok()?;
        state += &format!("{changed:?} ");
    }
    page.is_file().then_some(state)
}

/// Nothing if the connection was closed without a word.
fn read(connection: &mut impl BufRead) -> Result<Option<Message>> {
    let first = read_line(connection)?;
    if first.is_empty() {
        return Ok(None);
    }
    let mut words = first.split_whitespace();
    let (Some(method), Some(target)) = (words.next(), words.next()) else {
        return Err(Error::other("not a request"));
    };
    let path = target.split('?').next().unwrap_or_default().to_string();
    let mut length = 0;
    for _ in 0..MOST_LINES {
        let line = read_line(connection)?;
        if line.is_empty() {
            let mut body = vec![0; length];
            connection.read_exact(&mut body)?;
            return Ok(Some(Message {
                method: method.into(),
                path,
                body: String::from_utf8_lossy(&body).into_owned(),
            }));
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().map_err(Error::other)?;
            if length > LARGEST_FORM {
                return Err(Error::other("too large"));
            }
        }
    }
    Err(Error::other("too many lines"))
}

fn read_line(connection: &mut impl BufRead) -> Result<String> {
    let mut line = String::new();
    connection.take(LONGEST_LINE).read_line(&mut line)?;
    Ok(line.trim_end().into())
}

/// Reads `name=Sam+Miller&city=`. Spaces around a value do not matter, and every system ends its lines differently.
fn read_fields(body: &str) -> Vec<(String, String)> {
    let parts = body.split('&').filter(|part| !part.is_empty());
    let read = |text: &str| decode(text).replace("\r\n", "\n").trim().to_string();
    let field = |part: &str| {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        (read(name), read(value))
    };
    parts.map(field).collect()
}

fn decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        rest = after;
        let code = |digits: &[u8]| {
            let digits = str::from_utf8(digits).ok()?;
            let plain = digits.bytes().all(|digit| digit.is_ascii_hexdigit());
            u8::from_str_radix(digits, 16).ok().filter(|_| plain)
        };
        bytes.push(match first {
            b'+' => b' ',
            b'%' => match after.get(..2).and_then(code) {
                Some(byte) => {
                    rest = &after[2..];
                    byte
                }
                None => b'%',
            },
            other => *other,
        });
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::Site;

    fn sent(server: &Server) -> Vec<What> {
        let received = server.received().into_iter().map(|received| received.what);
        received
            .filter(|what| matches!(what, What::Sent(..)))
            .collect()
    }

    #[test]
    fn only_this_computer_can_reach_it() {
        assert!(Server::start().unwrap().address().ip().is_loopback());
    }

    #[test]
    fn a_form_arrives_as_it_was_written() {
        let server = Server::start().unwrap();
        server.begin(1);
        let site = Site::new(server.address());
        let message = "Züge & Preise = 100% + „mehr“?\nZweite Zeile";
        site.send(
            "/contact/send",
            &[("name", "Sam Miller"), ("message", message)],
        )
        .unwrap();
        let fields = [("name", "Sam Miller"), ("message", message)];
        let fields = fields
            .map(|(name, value)| (name.into(), value.into()))
            .into();
        assert_eq!(sent(&server), [What::Sent("/contact/send".into(), fields)]);
    }

    #[test]
    fn a_form_that_is_sent_twice_arrives_twice() {
        let server = Server::start().unwrap();
        server.begin(1);
        let site = Site::new(server.address());
        for _ in 0..2 {
            site.send("/museum/confirm", &[]).unwrap();
        }
        assert_eq!(sent(&server).len(), 2);
    }

    #[test]
    fn a_page_of_an_earlier_run_adds_nothing_to_this_one() {
        let server = Server::start().unwrap();
        server.begin(1);
        let site = Site::new(server.address());
        let run = site.run("/contact").unwrap();
        server.begin(2);
        assert!(server.received().is_empty());
        let late = site.post("/contact/send", &[("run", &run), ("name", "Sam")]);
        assert!(late.unwrap().starts_with("HTTP/1.1 409"));
        let nameless = site.post("/contact/send", &[("name", "Sam")]);
        assert!(nameless.unwrap().starts_with("HTTP/1.1 409"));
        assert!(server.received().is_empty());
    }

    #[test]
    fn after_a_form_comes_another_page_so_that_loading_again_sends_nothing() {
        let server = Server::start().unwrap();
        server.begin(1);
        let answer = Site::new(server.address())
            .post("/contact/send", &[("run", "1")])
            .unwrap();
        assert!(answer.starts_with("HTTP/1.1 303"));
        assert!(answer.contains("\r\nLocation: /contact/send/done\r\n"));
    }

    #[test]
    fn the_list_of_trains_comes_late() {
        let server = Server::start().unwrap();
        server.begin(1);
        let start = Instant::now();
        let list = Site::new(server.address()).get("/trains/list").unwrap();
        assert!(list.contains("10:45") && start.elapsed() >= LATE);
    }

    #[test]
    fn nonsense_does_not_stop_it() {
        let server = Server::start().unwrap();
        server.begin(1);
        for nonsense in [
            "",
            "\r\n\r\n",
            "hello\r\n\r\n",
            "GET\r\n\r\n",
            "POST /contact/send HTTP/1.1\r\nContent-Length: many\r\n\r\n",
            "POST /contact/send HTTP/1.1\r\nContent-Length: 99999999999\r\n\r\n",
            "DELETE /contact HTTP/1.1\r\n\r\n",
            "GET /../../etc/hosts HTTP/1.1\r\n\r\n",
        ] {
            let mut connection = TcpStream::connect(server.address()).unwrap();
            connection.write_all(nonsense.as_bytes()).unwrap();
            connection.shutdown(std::net::Shutdown::Write).unwrap();
            let mut answer = Vec::new();
            let _ = connection.read_to_end(&mut answer);
            assert!(!answer.starts_with(b"HTTP/1.1 200"), "{nonsense:?}");
        }
        assert!(server.received().is_empty());
        assert!(Site::new(server.address()).get("/welcome").is_ok());
    }

    #[test]
    fn broken_codes_stay_as_they_are() {
        assert_eq!(decode("a%2Bb+c%"), "a+b c%");
        assert_eq!(decode("%zz%+1%4"), "%zz% 1%4");
        assert_eq!(decode("%C3%BC"), "ü");
    }

    #[test]
    fn only_what_openctrl_made_for_the_task_is_shown() {
        let folder = std::env::temp_dir().join(format!("openctrl-made-{}", std::process::id()));
        let made = folder.join("clicker");
        fs::create_dir_all(made.join("parts")).unwrap();
        fs::write(folder.join("private.html"), "private").unwrap();
        let server = Server::start().unwrap();
        let got = |name: &str| server.shared.show_made(name).map(|it| (it.kind, it.body));
        assert_eq!(got("index.html"), None);
        server.show_made(&made);
        assert_eq!(got("state"), None, "there is no page yet");
        fs::write(made.join("index.html"), "one").unwrap();
        fs::write(made.join("parts/a.js"), "two").unwrap();
        fs::write(made.join("notes.txt"), "three").unwrap();
        let state = got("state").unwrap();
        assert_eq!(got("index.html").unwrap().1, "one");
        assert_eq!(
            got("parts/a.js").unwrap().0,
            "text/javascript; charset=utf-8"
        );
        let outside = [
            "../private.html",
            "/etc/hosts",
            "notes.txt",
            "parts",
            "none.html",
            "",
        ];
        for name in outside {
            assert_eq!(got(name), None, "{name}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(folder.join("private.html"), made.join("way.html")).unwrap();
            assert_eq!(got("way.html"), None, "a link leads outside");
            fs::remove_file(made.join("way.html")).unwrap();
        }
        assert_eq!(got("state").unwrap(), state);
        fs::write(made.join("game.js"), "four").unwrap();
        assert_ne!(got("state").unwrap(), state);
        fs::remove_dir_all(&folder).unwrap();
    }
}
