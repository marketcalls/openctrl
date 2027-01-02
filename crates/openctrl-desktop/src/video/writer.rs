//! Writes a video on a thread of its own, so that nobody who records has to wait.

use super::line::Line;
use super::{Format, Picture, Sound, Trouble, system};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// An MP4 that is being written. All of it can be used from any thread. Without [`finish`](Writer::finish) the file is completed
/// when this is dropped, and that waits as well. Nobody has the file open any more after that, because Windows neither reads nor moves
/// nor deletes one that somebody still writes.
pub struct Writer {
    file: PathBuf,
    line: Arc<Line>,
    thread: Option<JoinHandle<()>>,
}

/// The first video after the start of the computer can take some seconds.
const LIMIT: Duration = Duration::from_secs(20);
/// So long the file may take to be closed after an encoder was too slow. On a busy computer it was open for 0.4 seconds longer.
const CLOSES: Duration = Duration::from_secs(5);

impl Writer {
    /// Nothing may have this name yet. Waits until the system is ready.
    pub fn new(file: &Path, format: &Format) -> Result<Writer, Trouble> {
        if file.exists() {
            return Err(Trouble::Exists);
        }
        if format.sounds.len() > 2 || format.sounds.iter().any(|it| !(1..=2).contains(it)) {
            return Err(Trouble::Broken(TOO_MANY.into()));
        }
        let line = Arc::new(Line::new(format));
        let (began, has_begun) = channel();
        let work = {
            let (line, file, format) = (line.clone(), file.to_owned(), format.clone());
            // The parts of the system stay on the thread that made them.
            move || match system::File::create(&file, &format) {
                Ok(mut encoder) => {
                    let _ = began.send(Ok(())); // if nobody waits any more, the line ends by itself
                    if line.run(&mut encoder) == Err(Trouble::Empty) {
                        drop(encoder);
                        let _ = fs::remove_file(&file); // nothing is in it, and it was not there before
                    }
                }
                Err(trouble) => {
                    let _ = began.send(Err(trouble));
                }
            }
        };
        let thread = thread::Builder::new().name("video".into()).spawn(work);
        let thread = thread.map_err(|error| Trouble::Broken(error.to_string()))?;
        let writer = Writer {
            file: file.to_owned(),
            line,
            thread: Some(thread),
        };
        match has_begun.recv_timeout(LIMIT) {
            Ok(Ok(())) => Ok(writer),
            Ok(Err(trouble)) => {
                writer.line.give_up(trouble.clone());
                Err(trouble)
            }
            Err(_) => {
                writer.line.give_up(Trouble::TooSlow);
                Err(Trouble::TooSlow)
            }
        }
    }

    /// This is seen from its time on, until the next one. The first one is seen from the beginning. In a recording this never
    /// waits, and [`left_out`](Writer::left_out) says how many pictures the computer had no time for.
    pub fn picture(&self, picture: Picture) -> Result<(), Trouble> {
        self.line.add_picture(picture)
    }

    /// Gaps become silence, and small differences between two clocks are evened out. Sound that comes more than two seconds later
    /// than the rest has lost its place.
    pub fn sound(&self, track: usize, sound: &Sound) -> Result<(), Trouble> {
        self.line.add_sound(track, sound)
    }

    /// How many pictures are not in the video, because the computer was too slow or because they came in the wrong order.
    pub fn left_out(&self) -> u64 {
        self.line.left_out()
    }

    /// Completes the file. The last picture is seen until this time at least, because nobody else knows how long it stood. After an
    /// error the file keeps what was written before, if it can be read.
    pub fn finish(self, until: Duration) -> Result<(), Trouble> {
        self.end(until)
    }

    /// The same, and after an error nothing is left of the file.
    pub fn close(self, until: Duration) -> Result<(), Trouble> {
        let result = self.end(until);
        if result.is_err() {
            self.throw_away();
        }
        result
    }

    /// The thread can have the file open for a moment longer.
    pub(super) fn end(&self, until: Duration) -> Result<(), Trouble> {
        #[cfg(test)]
        if let Some(trouble) = tests::trouble_at_the_end(&self.file) {
            self.line.give_up(trouble);
        }
        self.line.finish(until)
    }

    /// Nobody wants it any more. Nothing is left of the file when this returns, and nobody waits for what was not written yet.
    pub fn throw_away(mut self) {
        self.line.give_up(Trouble::Empty);
        self.wait();
        let _ = fs::remove_file(&self.file); // it may be gone already, and it was not there before
    }

    fn closes_in_time(&self) -> bool {
        let is_open = || self.thread.as_ref().is_some_and(|it| !it.is_finished());
        let since = Instant::now();
        while is_open() && since.elapsed() < CLOSES {
            thread::sleep(Duration::from_millis(3));
        }
        !is_open()
    }

    fn wait(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join(); // it has nothing to say any more
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let result = self.end(Duration::ZERO); // whoever wants to know has asked before
        // The thread still has to close the file. If the system hangs, nobody waits for it for ever.
        if result != Err(Trouble::TooSlow) || self.closes_in_time() {
            self.wait();
        }
    }
}

const TOO_MANY: &str = "a video has two tracks of sound at most, and each has one or two channels";

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::video::Pace;
    use crate::video::tests::{Folder, SIZE, format, numbered, writer};
    use std::sync::{Mutex, PoisonError};

    static FAILS: Mutex<Vec<(PathBuf, Trouble)>> = Mutex::new(Vec::new());

    /// The system will write everything into this file, and then it cannot complete it.
    pub fn fail_at_the_end(file: &Path, why: Trouble) {
        let mut all = FAILS.lock().unwrap_or_else(PoisonError::into_inner);
        all.push((file.into(), why));
    }

    /// Windows neither moves nor deletes a file that somebody has open, and the encoder lives on that thread.
    #[test]
    fn nobody_has_the_file_open_any_more_afterwards() {
        let format = format(SIZE, &[], Pace::Live);
        let folder = Folder::new();
        for round in 0..12 {
            let file = folder.file(&format!("{round}.mp4"));
            let Some(writer) = writer(&file, &format) else {
                return;
            };
            let wanted = match round % 3 {
                0 => Ok(()),
                1 => Err(Trouble::NoSpace),
                _ => Err(Trouble::TooSlow),
            };
            if let Err(trouble) = &wanted {
                fail_at_the_end(&file, trouble.clone());
            }
            writer.picture(numbered(0, SIZE)).unwrap();
            let line = writer.line.clone();
            assert_eq!(writer.finish(Duration::from_secs(1)), wanted);
            assert_eq!(Arc::strong_count(&line), 1, "round {round}");
        }
    }

    /// Only for trying.
    pub fn tells(writer: &Writer) -> String {
        writer.line.tells()
    }

    /// Something still waits for the encoder.
    pub fn has_to_write(writer: &Writer) -> bool {
        writer.line.has_work()
    }

    pub(super) fn trouble_at_the_end(file: &Path) -> Option<Trouble> {
        let all = FAILS.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter().find(|it| it.0 == file).map(|it| it.1.clone())
    }
}
