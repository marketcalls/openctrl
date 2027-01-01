//! What the parts of one recording know of each other, and how their threads are woken and ended.

use crate::windows::points::{Area, Scale};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One for each recording.
#[derive(Default)]
pub struct Between {
    counts: Mutex<(Scale, Area)>,
    stirred: Mutex<Duration>,
    shows_others: AtomicBool,
    still: Mutex<()>,
}

impl Between {
    /// By which every place in this recording is counted in points: that of the display with the largest share of it. Also what is on
    /// another display counts by it, so that all of it stays on one straight line, whatever scale that display has.
    pub fn scale(&self) -> Scale {
        lock(&self.counts).0
    }

    /// What is recorded, in pixels over all displays. For a window it is where it was in the beginning.
    pub fn area(&self) -> Area {
        lock(&self.counts).1
    }

    pub fn begin(&self, scale: Scale, area: Area) {
        *lock(&self.counts) = (scale, area);
    }

    /// When somebody saw the last change of a window that must not be in the video, by the clock of the system. Older pictures may
    /// still show it where it was.
    pub fn stirred(&self) -> Duration {
        *lock(&self.stirred)
    }

    pub fn stir(&self, at: Duration) {
        let mut stirred = lock(&self.stirred);
        *stirred = at.max(*stirred);
    }

    /// Whether the pictures of a window also show what belongs to others and lies over it.
    pub fn shows_others(&self) -> bool {
        self.shows_others.load(Ordering::Relaxed)
    }

    pub fn show_others(&self, shows: bool) {
        self.shows_others.store(shows, Ordering::Relaxed);
    }

    /// Nobody copies the screen while somebody looks at the windows, and the other way round. Only for the slow way, which cannot say
    /// of which moment a picture is.
    pub fn still(&self) -> MutexGuard<'_, ()> {
        lock(&self.still)
    }
}

/// Wakes one thread. Whoever rings never waits.
#[derive(Default)]
pub struct Bell {
    state: Mutex<Rung>,
    rang: Condvar,
}

#[derive(Default)]
struct Rung {
    is_new: bool,
    is_over: bool,
}

impl Bell {
    pub fn ring(&self) {
        lock(&self.state).is_new = true;
        self.rang.notify_all();
    }

    fn end(&self) {
        lock(&self.state).is_over = true;
        self.rang.notify_all();
    }

    pub fn is_over(&self) -> bool {
        lock(&self.state).is_over
    }

    /// Until somebody rings, or it is over, or so much time has gone by.
    pub fn wait(&self, limit: Duration) {
        let waits = |rung: &mut Rung| !rung.is_new && !rung.is_over;
        let state = lock(&self.state);
        let state = self.rang.wait_timeout_while(state, limit, waits);
        state.unwrap_or_else(PoisonError::into_inner).0.is_new = false;
    }
}

/// Ends its thread when it is dropped, and does not wait for it: what the thread asks the system for could hang.
pub struct Running(pub Arc<Bell>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread, time::Instant};

    /// For a computer that is very slow.
    const LIMIT: Duration = Duration::from_secs(60);

    #[test]
    fn a_bell_wakes_and_ends_a_thread() {
        let bell = Arc::new(Bell::default());
        bell.ring();
        let began = Instant::now();
        bell.wait(LIMIT);
        assert!(began.elapsed() < LIMIT / 2, "it had rung before");
        bell.wait(Duration::from_millis(1));
        assert!(!bell.is_over());
        let waits = {
            let bell = bell.clone();
            thread::spawn(move || {
                while !bell.is_over() {
                    bell.wait(LIMIT);
                }
            })
        };
        drop(Running(bell));
        waits.join().unwrap();
        assert!(began.elapsed() < LIMIT);
    }

    #[test]
    fn a_change_stays_the_last_one() {
        let between = Between::default();
        between.stir(Duration::from_millis(50));
        between.stir(Duration::from_millis(20));
        assert_eq!(between.stirred(), Duration::from_millis(50));
    }
}
