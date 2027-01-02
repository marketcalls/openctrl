//! Something large that is made when somebody needs it, and that goes again when nobody has asked for it for a while. A picture can be
//! taken without any window, and then nobody would say that it is not needed any more. A coding agent does not say either that it will
//! not call again.

use super::locked;
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

/// So long somebody can look at their pictures without touching anything.
pub const LONG: Duration = Duration::from_secs(5 * 60);

pub struct Idle<T> {
    held: Arc<Mutex<Held<T>>>,
    long: Duration,
}

struct Held<T> {
    it: Option<T>,
    used: Instant,
    is_watched: bool,
}

impl<T: Send + 'static> Idle<T> {
    pub fn new(long: Duration) -> Idle<T> {
        let held = Held {
            it: None,
            used: Instant::now(),
            is_watched: false,
        };
        Idle {
            held: Arc::new(Mutex::new(held)),
            long,
        }
    }

    /// All others wait meanwhile.
    pub fn with<R>(&self, make: impl FnOnce() -> T, work: impl FnOnce(&mut T) -> R) -> R {
        let is_broken = self.held.is_poisoned();
        let mut held = locked(&self.held);
        if is_broken {
            // Something went wrong in the middle of a change, so it is made anew.
            held.it = None;
            self.held.clear_poison();
        }
        if !held.is_watched {
            let (this, long) = (Arc::downgrade(&self.held), self.long);
            let watches = thread::Builder::new().spawn(move || watch(&this, long));
            // Without a thread, it stays until somebody lets go of it.
            held.is_watched = watches.is_ok();
        }
        let done = work(held.it.get_or_insert_with(make));
        held.used = Instant::now();
        done
    }

    /// Instead of the one before, which goes only when this one is there.
    pub fn keep(&self, it: T) {
        let before = locked(&self.held).it.take();
        self.with(|| it, |_| ());
        drop(before);
    }

    #[cfg(test)]
    fn is_there(&self) -> bool {
        locked(&self.held).it.is_some()
    }

    pub fn let_go(&self) {
        locked(&self.held).it = None;
    }
}

fn watch<T>(held: &Weak<Mutex<Held<T>>>, long: Duration) {
    let mut left = long;
    loop {
        thread::sleep(left);
        let Some(held) = held.upgrade() else {
            return;
        };
        let mut held = locked(&held);
        left = long.saturating_sub(held.used.elapsed());
        if left.is_zero() {
            held.it = None;
        }
        if held.it.is_none() {
            held.is_watched = false;
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    /// Long enough for any computer, and nobody waits for it if all goes well.
    fn wait_until(is_so: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while !is_so() {
            assert!(Instant::now() < end);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn it_goes_by_itself_and_comes_back_when_it_is_needed() {
        let idle = Idle::new(Duration::from_millis(20));
        for number in 1..4 {
            let made = idle.with(|| number, |it| *it);
            assert_eq!(made, number);
            wait_until(|| !idle.is_there());
        }
    }

    /// Windows open and close all day long.
    #[test]
    fn only_one_thread_watches_it() {
        let idle = Idle::new(Duration::from_secs(3600));
        for _ in 0..20 {
            idle.with(|| 1, |_| ());
            idle.let_go();
        }
        // Each one holds on to it from afar.
        assert_eq!(Arc::weak_count(&idle.held), 1);
    }

    #[test]
    fn it_is_made_only_once_while_somebody_needs_it() {
        let idle = Idle::new(Duration::from_secs(3600));
        idle.with(|| 1, |it| *it += 1);
        assert_eq!(idle.with(|| panic!("it is there"), |it| *it), 2);
        idle.let_go();
        assert!(!idle.is_there());
        assert_eq!(idle.with(|| 7, |it| *it), 7);
    }

    #[test]
    fn a_new_one_takes_the_place_of_the_one_before() {
        let (idle, things) = (Idle::new(Duration::from_secs(3600)), Arc::new(()));
        for _ in 0..3 {
            idle.keep(things.clone());
            assert_eq!(Arc::strong_count(&things), 2);
        }
        idle.let_go();
        assert_eq!(Arc::strong_count(&things), 1);
    }

    #[test]
    fn a_fault_in_the_middle_costs_only_what_was_in_memory() {
        let idle = Idle::new(Duration::from_secs(3600));
        let fault = || idle.with(|| 1, |_| panic!("in the middle"));
        assert!(catch_unwind(AssertUnwindSafe(fault)).is_err());
        assert_eq!(idle.with(|| 2, |it| *it), 2, "made anew");
    }
}
