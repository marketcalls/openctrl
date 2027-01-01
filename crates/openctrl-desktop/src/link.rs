//! A line between openctrl and the helper that a coding agent starts. It stays on this computer, and only programs of the same
//! person can use it. There is no network port, so no website and no other computer can reach it.

use std::io::{self, ErrorKind, Read, Write};
use std::time::Duration;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use unix as system;
#[cfg(windows)]
use windows as system;

/// A picture of a large screen fits. More would only be a mistake or an attack, and would fill the memory.
const LONGEST: u32 = 64 * 1024 * 1024;

/// Where the app and its helpers meet.
#[derive(Clone, Debug)]
pub struct Place(system::Place);

impl Place {
    /// The one place of this person.
    pub fn usual() -> io::Result<Place> {
        system::Place::usual().map(Place)
    }

    /// Somewhere else, so that a test never meets the openctrl that this person uses.
    pub fn for_test(name: &str) -> io::Result<Place> {
        system::Place::for_test(&format!("{}-{name}", std::process::id())).map(Place)
    }
}

/// Where the app waits for helpers.
pub struct Listener(system::Listener);

impl Listener {
    /// If another openctrl listens there already, that is an error.
    pub fn open(place: &Place) -> io::Result<Listener> {
        system::Listener::open(&place.0).map(Listener)
    }

    /// Waits until a program calls.
    pub fn accept(&self) -> io::Result<Line> {
        self.0.accept().map(Line::new)
    }
}

/// Carries whole texts in both directions. Each one is its length in four bytes, and then the text itself.
pub struct Line {
    stream: system::Stream,
}

impl Line {
    /// Calls the app. Fails at once if it does not run.
    pub fn call(place: &Place) -> io::Result<Line> {
        system::call(&place.0).map(Line::new)
    }

    fn new(stream: system::Stream) -> Line {
        Line { stream }
    }

    /// The process on the other side, to find out in which app a coding agent runs.
    pub fn process(&self) -> Option<u32> {
        self.stream.process()
    }

    /// A person who starts openctrl once more wants to see the one that runs. Windows lets only the program that they started pass
    /// on that right.
    pub fn let_it_come_to_the_front(&self) {
        self.stream.let_it_come_to_the_front();
    }

    pub fn send(&mut self, text: &str) -> io::Result<()> {
        let length = u32::try_from(text.len()).map_err(|_| ErrorKind::InvalidInput)?;
        if length > LONGEST {
            return Err(ErrorKind::InvalidInput.into());
        }
        self.stream.write_all(&length.to_be_bytes())?;
        self.stream.write_all(text.as_bytes())?;
        self.stream.flush()
    }

    /// The next text, or nothing if the other side has left.
    pub fn receive(&mut self) -> io::Result<Option<String>> {
        let mut length = [0; 4];
        let mut there = 0;
        while there < length.len() {
            match self.stream.read(&mut length[there..]) {
                Ok(0) if there == 0 => return Ok(None),
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(count) => there += count,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        let length = u32::from_be_bytes(length);
        if length > LONGEST {
            return Err(ErrorKind::InvalidData.into());
        }
        // Grows with what really arrives, whatever length was announced.
        let mut text = Vec::new();
        let mut whole = Read::by_ref(&mut self.stream).take(length.into());
        whole.read_to_end(&mut text)?;
        if text.len() < length as usize {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        let text = String::from_utf8(text).map_err(|_| ErrorKind::InvalidData)?;
        Ok(Some(text))
    }

    /// Waits until a text begins to arrive or the other side leaves, and says whether that happened within the limit.
    pub fn is_ready(&mut self, limit: Duration) -> io::Result<bool> {
        self.stream.is_ready(limit)
    }

    /// Whether the other side has left. Never waits, so a task can ask it while it runs.
    pub fn is_gone(&self) -> bool {
        self.stream.is_gone()
    }
}

/// For a test that gives a place back and takes it again, and for one that starts a program. Every program holds all open files of its
/// starter for a moment, also the lock of a place, and then the place would not be free yet.
#[cfg(test)]
pub(crate) fn no_program_starts() -> std::sync::MutexGuard<'static, ()> {
    static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ALONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Instant;

    fn place(test: &str) -> Place {
        Place::for_test(test).unwrap()
    }

    fn pair(test: &str) -> (Listener, Line, Line) {
        let place = place(test);
        let listener = Listener::open(&place).unwrap();
        let caller = thread::spawn(move || Line::call(&place).unwrap());
        let app = listener.accept().unwrap();
        (listener, app, caller.join().unwrap())
    }

    #[test]
    fn texts_arrive_whole_and_in_order() {
        let (_listener, mut app, mut helper) = pair("order");
        let long = "a line\nand \"quotes\" – ü".repeat(200_000);
        let texts = ["one".to_string(), String::new(), long.clone()];
        let sent = texts.clone();
        let sender = thread::spawn(move || {
            for text in &sent {
                helper.send(text).unwrap();
            }
            helper
        });
        for text in texts {
            assert!(app.receive().unwrap() == Some(text));
        }
        let mut helper = sender.join().unwrap();
        app.send("answer").unwrap();
        assert_eq!(helper.receive().unwrap().as_deref(), Some("answer"));
    }

    #[test]
    fn knows_who_calls_and_when_they_leave() {
        let (_listener, mut app, helper) = pair("leaves");
        assert_eq!(app.process(), Some(std::process::id()));
        assert!(!app.is_gone());
        drop(helper);
        let since = Instant::now();
        while !app.is_gone() {
            assert!(since.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.receive().unwrap(), None);
    }

    #[test]
    fn a_waiting_text_is_not_taken_for_a_goodbye() {
        let (_listener, mut app, mut helper) = pair("waiting");
        helper.send("first").unwrap();
        helper.send("second").unwrap();
        thread::sleep(Duration::from_millis(50));
        assert!(!app.is_gone());
        assert_eq!(app.receive().unwrap().as_deref(), Some("first"));
        assert!(!app.is_gone());
        assert_eq!(app.receive().unwrap().as_deref(), Some("second"));
    }

    #[test]
    fn waiting_for_an_answer_has_a_limit() {
        let (_listener, mut app, mut helper) = pair("limit");
        let since = Instant::now();
        assert!(!helper.is_ready(Duration::from_millis(60)).unwrap());
        assert!(since.elapsed() >= Duration::from_millis(60));

        let answer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            app.send("answer").unwrap();
            app
        });
        assert!(helper.is_ready(Duration::from_secs(30)).unwrap());
        assert!(since.elapsed() < Duration::from_secs(20));
        assert_eq!(helper.receive().unwrap().as_deref(), Some("answer"));

        drop(answer.join().unwrap());
        assert!(helper.is_ready(Duration::from_secs(30)).unwrap());
        assert_eq!(helper.receive().unwrap(), None);
    }

    #[test]
    fn a_text_without_an_end_is_refused_before_it_fills_the_memory() {
        let (_listener, mut app, helper) = pair("endless");
        let sender = thread::spawn(move || {
            let mut stream = helper.stream;
            let part = vec![b'x'; 1024 * 1024];
            // Ends when the app hangs up.
            while stream.write_all(&part).is_ok() {}
        });
        assert!(app.receive().is_err());
        drop(app);
        sender.join().unwrap();
    }

    #[test]
    fn half_a_text_is_no_text() {
        let (_listener, mut app, helper) = pair("half");
        let mut stream = helper.stream;
        stream.write_all(&[0, 0, 0, 9]).unwrap();
        stream.write_all(b"half").unwrap();
        drop(stream);
        assert!(app.receive().is_err());

        let (_listener, mut app, helper) = pair("half-a-length");
        let mut stream = helper.stream;
        stream.write_all(&[0, 0]).unwrap();
        drop(stream);
        assert!(app.receive().is_err());
    }

    #[test]
    fn nobody_answers_if_the_app_does_not_run() {
        assert!(Line::call(&place("nobody")).is_err());
    }

    #[test]
    fn only_one_app_listens_and_after_it_the_next_can() {
        let _alone = no_program_starts();
        let place = place("one");
        let first = Listener::open(&place).unwrap();
        assert!(Listener::open(&place).is_err());
        drop(first);
        drop(Listener::open(&place).unwrap());
    }

    #[test]
    fn several_helpers_at_once_do_not_mix() {
        let place = place("several");
        let listener = Listener::open(&place).unwrap();
        let mut helpers: Vec<Line> = Vec::new();
        let mut lines = Vec::new();
        for number in 0..3 {
            let for_call = place.clone();
            let caller = thread::spawn(move || Line::call(&for_call).unwrap());
            lines.push(listener.accept().unwrap());
            let mut helper = caller.join().unwrap();
            helper.send(&number.to_string()).unwrap();
            helpers.push(helper);
        }
        for (number, line) in lines.iter_mut().enumerate() {
            assert_eq!(line.receive().unwrap(), Some(number.to_string()));
        }
    }
}
