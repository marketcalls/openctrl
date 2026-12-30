//! The sign-in of an agent. Its own program makes the page and hears when the person is done. openctrl opens that page, and sees
//! nothing of what happens there.

use super::codex;
use super::pool::Running;
use std::process::Command;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Whoever has not done it by then has closed the page.
const LIMIT: Duration = Duration::from_secs(15 * 60);
const LOOK: Duration = Duration::from_millis(200);
/// Until there is a page.
const PATIENCE: Duration = Duration::from_secs(20);

/// Never two at a time. The second would find the line taken on which the browser answers the first.
/// The one that waits ends as soon as this is gone.
static NOW: Mutex<Option<Sender<()>>> = Mutex::new(None);

/// The address of the page.
pub(super) fn start(command: Command) -> Result<String, String> {
    let mut now = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    *now = None;
    let running = codex::sign_in(command)?;
    let page = page(&running)?;
    let (goes_on, is_over) = channel();
    thread::Builder::new()
        .spawn(move || wait_for(&running, &is_over))
        .map_err(|error| error.to_string())?;
    *now = Some(goes_on);
    Ok(page)
}

fn page(running: &Running) -> Result<String, String> {
    let end = Instant::now() + PATIENCE;
    while let Some(rest) = end.checked_duration_since(Instant::now())
        && let Ok(line) = running.lines.recv_timeout(rest)
    {
        if let Some(page) = codex::page(&line) {
            return page;
        }
    }
    Err("it did not answer".into())
}

/// The program has to run until the browser has told it that the person is done.
fn wait_for(running: &Running, is_over: &Receiver<()>) {
    let begin = Instant::now();
    while begin.elapsed() < LIMIT && is_over.try_recv() == Err(TryRecvError::Empty) {
        match running.lines.recv_timeout(LOOK) {
            Ok(line) if codex::is_signed_in(&line) => return,
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
