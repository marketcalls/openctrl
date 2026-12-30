//! The sign-in of an agent, which its own program does in the browser.

use super::pool::{begin, end_all};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Whoever has not done it by then has closed the page.
const LIMIT: Duration = Duration::from_secs(15 * 60);
const LOOK: Duration = Duration::from_millis(500);

/// Never two at a time. The second would find the line taken on which the browser answers the first.
static NOW: Mutex<Option<Child>> = Mutex::new(None);

fn now() -> MutexGuard<'static, Option<Child>> {
    NOW.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn start(mut command: Command) -> std::io::Result<()> {
    command
        .arg("login")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    let mut now = now();
    if let Some(mut before) = now.take() {
        end_all(&mut before);
    }
    let child = begin(command)?;
    let number = child.id();
    *now = Some(child);
    drop(now);
    thread::Builder::new().spawn(move || wait_for(number))?;
    Ok(())
}

fn wait_for(number: u32) {
    let begin = Instant::now();
    loop {
        thread::sleep(LOOK);
        let mut now = now();
        let Some(child) = now.as_mut().filter(|child| child.id() == number) else {
            return; // another one took its place
        };
        let is_over = !matches!(child.try_wait(), Ok(None));
        if !is_over && begin.elapsed() < LIMIT {
            continue;
        }
        if !is_over {
            end_all(child);
        }
        *now = None;
        return;
    }
}
