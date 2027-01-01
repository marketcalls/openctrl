//! A picture that lies on the clipboard only until an app has pasted it.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// An app that has not fetched the picture by then never will. A page in a browser can take some seconds.
const LATER: Duration = Duration::from_secs(30);

/// Why the clipboard stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) enum Stays {
    /// A Mac would ask the person whether openctrl may read what they copied, and somebody would have to click.
    Asks,
    /// A password, something very large, or something that only the other app can make.
    CannotComeBack,
    /// The picture did not get there.
    Failed,
}

impl Stays {
    pub(super) fn in_words(self) -> String {
        const INSTEAD: &str = "say “copy it”, and then “paste” where the picture should go.";
        match self {
            Stays::Asks => format!(
                "macOS does not let me keep what you copied before, so I left it there.\nAllow openctrl under “Paste from Other Apps” in the \
                 privacy settings, or {INSTEAD}"
            ),
            Stays::CannotComeBack => format!(
                "I could not bring back what you copied before, so I left it there.\nIf you do not need it, {INSTEAD}"
            ),
            Stays::Failed => "The picture did not get onto the clipboard.\nSay “insert it” to try again, or “save it”.".into(),
        }
    }
}

/// What the clipboard of each system knows about something that was lent to it.
pub(crate) trait Lease: Send + 'static {
    /// Nobody has copied anything else since.
    fn is_there(&self) -> bool;
    /// What somebody has copied since stays.
    fn give_back(self);
}

/// The one picture that an app may still fetch. Whoever lends the next one takes it from here, because only it knows what the person
/// had copied before.
pub(super) struct Waiting<L>(Arc<Mutex<(u64, Option<L>)>>);

impl<L: Lease> Waiting<L> {
    pub fn new() -> Waiting<L> {
        Waiting(Arc::new(Mutex::new((0, None))))
    }

    pub fn take(&self) -> Option<L> {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        slot.1.take().filter(L::is_there)
    }

    /// Does not wait for it.
    pub fn give_back_later(&self, lease: L) {
        self.give_back_after(LATER, lease);
    }

    fn give_back_after(&self, time: Duration, lease: L) {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        slot.0 += 1;
        let number = slot.0;
        slot.1 = Some(lease);
        drop(slot);
        let waiting = self.0.clone();
        thread::spawn(move || {
            thread::sleep(time);
            let mut slot = waiting.lock().unwrap_or_else(PoisonError::into_inner);
            // Another one may wait there now, and its time is not up.
            let lease = if slot.0 == number {
                slot.1.take()
            } else {
                None
            };
            drop(slot);
            if let Some(lease) = lease {
                lease.give_back();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Sender, channel};

    struct Fake {
        name: &'static str,
        is_there: Arc<AtomicBool>,
        back: Sender<&'static str>,
    }

    impl Lease for Fake {
        fn is_there(&self) -> bool {
            self.is_there.load(Ordering::SeqCst)
        }

        fn give_back(self) {
            self.back.send(self.name).unwrap();
        }
    }

    #[test]
    fn it_comes_back_by_itself_and_only_once() {
        let (back, told) = channel();
        let is_there = Arc::new(AtomicBool::new(true));
        let waiting = Waiting::new();
        let fake = Fake {
            name: "first",
            is_there,
            back,
        };
        waiting.give_back_after(Duration::from_millis(1), fake);
        assert_eq!(told.recv(), Ok("first"));
        assert!(waiting.take().is_none());
        // Nobody else has it any more.
        assert!(told.recv().is_err());
    }

    /// Otherwise the first picture would count as what the person had copied.
    #[test]
    fn the_next_one_takes_over_what_was_there_before() {
        let (back, told) = channel();
        let is_there = Arc::new(AtomicBool::new(true));
        let waiting = Waiting::new();
        let fake = |name| Fake {
            name,
            is_there: is_there.clone(),
            back: back.clone(),
        };
        waiting.give_back_after(Duration::from_millis(50), fake("first"));
        assert_eq!(waiting.take().unwrap().name, "first");
        waiting.give_back_after(Duration::from_millis(50), fake("second"));
        assert_eq!(told.recv(), Ok("second"));
        // The person has copied something else meanwhile.
        waiting.give_back_after(Duration::from_secs(60), fake("third"));
        is_there.store(false, Ordering::SeqCst);
        assert!(waiting.take().is_none());
    }

    #[test]
    fn every_reason_says_what_to_say() {
        for why in [Stays::Asks, Stays::CannotComeBack, Stays::Failed] {
            let text = why.in_words();
            assert!(
                text.contains("“copy it”") || text.contains("“save it”"),
                "{text}"
            );
        }
    }
}
