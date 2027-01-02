//! What lies on the clipboard only until an app has pasted it: a picture, a file, or a text in one piece.

use openctrl_core::action::Keys;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// An app that has not fetched it by then never will. A page in a browser can take some seconds.
const LATER: Duration = Duration::from_secs(30);
/// An app that is slow gets so long with a text, also if the person has gone to another window.
const SOON: Duration = Duration::from_secs(2);
/// How often to ask whether they have.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// Why the clipboard stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) enum Stays {
    /// A Mac would ask the person whether openctrl may read what they copied, and somebody would have to click.
    Asks,
    /// A password, something very large, or something that only the other app can make.
    CannotComeBack,
    /// It did not get there.
    Failed,
}

impl Stays {
    pub(super) fn in_words(self) -> String {
        const INSTEAD: &str = "say “copy it”, and then “paste” where it should go.";
        match self {
            Stays::Asks => format!(
                "macOS does not let me keep what you copied before, so I left it there.\nAllow openctrl to paste from other apps in the \
                 privacy settings, or {INSTEAD}"
            ),
            Stays::CannotComeBack => format!(
                "I could not bring back what you copied before, so I left it there.\nIf you do not need it, {INSTEAD}"
            ),
            Stays::Failed => {
                "It did not get onto the clipboard.\nSay “insert it” to try again, or “save it”."
                    .into()
            }
        }
    }
}

/// What the clipboard of each system knows about something that was lent to it.
pub(crate) trait Lease: Send + 'static {
    /// Another one as soon as anybody copies something.
    type Number: Copy + PartialEq + Send;
    /// Nobody has copied anything else since.
    fn is_there(&self) -> bool;
    /// The number with what the person had there.
    fn before(&self) -> Self::Number;
    /// What the person had there does not come back. It is empty then.
    fn forget(&mut self);
    /// What somebody has copied since stays. Otherwise the number with what is back there.
    fn give_back(self) -> Option<Self::Number>;
}

pub(super) fn pastes(keys: &Keys) -> bool {
    let key = keys.key.to_lowercase();
    !keys.alt && (keys.main && key == "v" || keys.shift && key == "insert")
}

/// The one thing that lies there, in use or only until an app has fetched it. Whoever lends the next one takes it from here, because
/// only it knows what the person had copied before.
pub(super) struct Slot<L: Lease>(Arc<Mutex<Held<L>>>);

struct Held<L: Lease> {
    /// Of the last one. Whoever has another number has lost it to the next one.
    number: u64,
    lease: Option<L>,
    /// Somebody is going to paste it, so nothing else may lie over it.
    in_use: bool,
    /// What the person had copied under the first number lies there under the second one since it came back.
    came_back: Option<(L::Number, L::Number)>,
}

impl<L: Lease> Held<L> {
    fn give_back(&mut self) {
        let Some(lease) = self.lease.take().filter(L::is_there) else {
            return;
        };
        let before = lease.before();
        if let Some(now) = lease.give_back() {
            let first = self.came_back.filter(|(_, last)| *last == before);
            self.came_back = Some((first.map_or(before, |(first, _)| first), now));
        }
    }
}

impl<L: Lease> Clone for Slot<L> {
    /// The same one.
    fn clone(&self) -> Slot<L> {
        Slot(self.0.clone())
    }
}

impl<L: Lease> Slot<L> {
    pub fn new() -> Slot<L> {
        Slot(Arc::new(Mutex::new(Held {
            number: 0,
            lease: None,
            in_use: false,
            came_back: None,
        })))
    }

    fn held(&self) -> MutexGuard<'_, Held<L>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn take(&self) -> Option<L> {
        let lease = self.held().lease.take();
        lease.filter(L::is_there)
    }

    /// It is in use now. The number is for everything that follows.
    pub fn keep(&self, lease: L) -> u64 {
        let mut held = self.held();
        held.number += 1;
        (held.lease, held.in_use) = (Some(lease), true);
        held.number
    }

    pub fn is_there(&self, number: u64) -> bool {
        let held = self.held();
        held.number == number && held.lease.as_ref().is_some_and(L::is_there)
    }

    pub fn give_back(&self, number: u64) {
        let mut held = self.held();
        // Another one may lie there now, and its time is not up.
        if held.number == number {
            held.give_back();
        }
    }

    /// Nobody is going to paste it any more, but the app may still fetch it. `false` if the next one lies there.
    pub fn is_pasted(&self, number: u64) -> bool {
        let mut held = self.held();
        let is_last = held.number == number;
        if is_last {
            held.in_use = false;
        }
        is_last
    }

    /// Does not wait for it.
    pub fn give_back_later(&self, number: u64) {
        self.give_back_within((LATER, LATER), number, |_| false);
    }

    /// The same, but sooner if the person goes to another window. `has_gone` tells whether they have since then.
    pub fn give_back_when_they_go(
        &self,
        number: u64,
        has_gone: impl Fn(Instant) -> bool + Send + 'static,
    ) {
        self.give_back_within((SOON, LATER), number, has_gone);
    }

    fn give_back_within(
        &self,
        (soonest, latest): (Duration, Duration),
        number: u64,
        has_gone: impl Fn(Instant) -> bool + Send + 'static,
    ) {
        if !self.is_pasted(number) {
            return;
        }
        let (slot, since) = (self.clone(), Instant::now());
        thread::spawn(move || {
            thread::sleep(soonest);
            while since.elapsed() < latest && slot.is_there(number) && !has_gone(since) {
                thread::sleep(LOOK_AGAIN);
            }
            slot.give_back(number);
        });
    }

    /// Before a text goes there for a moment. It brings back what lay there before, and if that came from openctrl, nobody could bring
    /// back any more what the person had copied. `false` if it is still needed. Otherwise the app has had its time.
    pub fn makes_room(&self) -> bool {
        let mut held = self.held();
        let is_needed = held.in_use && held.lease.as_ref().is_some_and(L::is_there);
        if !is_needed {
            held.give_back();
        }
        !is_needed
    }

    /// The same for somebody who can wait. `goes_on` is asked again and again.
    pub fn makes_room_soon(&self, goes_on: impl Fn() -> bool) -> bool {
        while goes_on() {
            if self.makes_room() {
                return true;
            }
            thread::sleep(LOOK_AGAIN);
        }
        false
    }

    /// What the person copied under this number is to go. Gives the number under which it lies there now. Nothing if something from
    /// openctrl lies over it: it does not come back after that.
    pub fn let_go(&self, number: L::Number) -> Option<L::Number> {
        let mut held = self.held();
        let back = held.came_back.filter(|(first, _)| *first == number);
        let number = back.map_or(number, |(_, now)| now);
        let over_it = held.lease.as_mut().filter(|it| it.before() == number);
        match over_it {
            Some(lease) => lease.forget(),
            None => return Some(number),
        }
        None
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
        type Number = u32;

        fn is_there(&self) -> bool {
            self.is_there.load(Ordering::SeqCst)
        }

        fn before(&self) -> u32 {
            0
        }

        fn forget(&mut self) {}

        fn give_back(self) -> Option<u32> {
            self.back.send(self.name).unwrap();
            None
        }
    }

    /// What lies on the clipboard, and its number.
    #[derive(Clone, Default)]
    struct Board(Arc<Mutex<(String, u32)>>);

    impl Board {
        /// Gives the number of it.
        fn copies(&self, words: &str) -> u32 {
            let mut board = self.0.lock().unwrap();
            *board = (words.into(), board.1 + 1);
            board.1
        }

        fn there(&self) -> (String, u32) {
            self.0.lock().unwrap().clone()
        }

        fn lends(&self, words: &str) -> OnBoard {
            let (old, before) = self.there();
            OnBoard {
                old,
                before,
                number: self.copies(words),
                board: self.clone(),
            }
        }

        /// As each system does it.
        fn takes_away(&self, slot: &Slot<OnBoard>, number: u32) {
            if slot.let_go(number) == Some(self.there().1) {
                self.copies("");
            }
        }
    }

    struct OnBoard {
        old: String,
        before: u32,
        number: u32,
        board: Board,
    }

    impl Lease for OnBoard {
        type Number = u32;

        fn is_there(&self) -> bool {
            self.board.there().1 == self.number
        }

        fn before(&self) -> u32 {
            self.before
        }

        fn forget(&mut self) {
            self.old.clear();
        }

        fn give_back(self) -> Option<u32> {
            self.is_there().then(|| self.board.copies(&self.old))
        }
    }

    /// A task types on while openctrl tries a key that the person copied, and borrows the clipboard for a long text.
    #[test]
    fn a_key_that_was_taken_away_does_not_come_back_after_a_paste() {
        let (board, slot) = (Board::default(), Slot::new());
        let key = board.copies("the key");
        // The text still lies over it.
        let text = slot.keep(board.lends("a long text"));
        board.takes_away(&slot, key);
        assert_eq!(board.there().0, "a long text", "the app still needs it");
        slot.give_back(text);
        assert_eq!(board.there().0, "");

        // It has come back twice meanwhile.
        let key = board.copies("the key");
        for _ in 0..2 {
            let text = slot.keep(board.lends("a long text"));
            slot.give_back(text);
            assert_eq!(board.there().0, "the key");
        }
        board.takes_away(&slot, key);
        assert_eq!(board.there().0, "");

        // And then a third one lies there.
        let key = board.copies("the key");
        for _ in 0..2 {
            let text = slot.keep(board.lends("a long text"));
            slot.give_back(text);
        }
        let text = slot.keep(board.lends("a long text"));
        board.takes_away(&slot, key);
        slot.give_back(text);
        assert_eq!(board.there().0, "");
    }

    #[test]
    fn what_the_person_copied_since_then_stays() {
        let (board, slot) = (Board::default(), Slot::new());
        let key = board.copies("the key");
        let text = slot.keep(board.lends("a long text"));
        slot.give_back(text);
        board.copies("an address");
        board.takes_away(&slot, key);
        assert_eq!(board.there().0, "an address");
        let text = slot.keep(board.lends("a long text"));
        board.takes_away(&slot, key);
        slot.give_back(text);
        assert_eq!(board.there().0, "an address");
    }

    /// Before, "use the key I copied" found the picture that a task was pasting at that moment.
    #[test]
    fn who_reads_what_was_copied_waits_for_a_paste() {
        let (board, slot) = (Board::default(), Slot::new());
        board.copies("the key");
        let text = slot.keep(board.lends("a long text"));
        let app = slot.clone();
        let pasted = thread::spawn(move || {
            thread::sleep(LOOK_AGAIN);
            app.give_back(text);
        });
        assert!(slot.makes_room_soon(|| true));
        assert_eq!(board.there().0, "the key");
        pasted.join().unwrap();

        slot.keep(board.lends("a long text"));
        assert!(!slot.makes_room_soon(|| false), "they said stop");
        assert_eq!(board.there().0, "a long text");
    }

    fn give_back_after(slot: &Slot<Fake>, time: Duration, number: u64) {
        slot.give_back_within((time, time), number, |_| false);
    }

    #[test]
    fn it_comes_back_by_itself_and_only_once() {
        let (back, told) = channel();
        let is_there = Arc::new(AtomicBool::new(true));
        let slot = Slot::new();
        let fake = Fake {
            name: "first",
            is_there,
            back,
        };
        give_back_after(&slot, Duration::from_millis(1), slot.keep(fake));
        assert_eq!(told.recv(), Ok("first"));
        assert!(slot.take().is_none());
        // Nobody else has it any more.
        assert!(told.recv().is_err());
    }

    /// Otherwise the first picture would count as what the person had copied.
    #[test]
    fn the_next_one_takes_over_what_was_there_before() {
        let (back, told) = channel();
        let is_there = Arc::new(AtomicBool::new(true));
        let slot = Slot::new();
        let fake = |name| Fake {
            name,
            is_there: is_there.clone(),
            back: back.clone(),
        };
        // Long enough that a busy computer does not give it back before the next line.
        give_back_after(&slot, Duration::from_secs(60), slot.keep(fake("first")));
        assert_eq!(slot.take().unwrap().name, "first");
        give_back_after(&slot, Duration::from_millis(50), slot.keep(fake("second")));
        assert_eq!(told.recv(), Ok("second"));
        // The person has copied something else meanwhile.
        give_back_after(&slot, Duration::from_secs(60), slot.keep(fake("third")));
        is_there.store(false, Ordering::SeqCst);
        assert!(slot.take().is_none());
    }

    /// They mean what they have copied themselves. Before, a second picture came for half a minute after "insert it".
    #[test]
    fn only_a_paste_needs_the_clipboard_as_it_was() {
        let keys = |key: &str, main, shift| Keys {
            key: key.into(),
            main,
            shift,
            alt: false,
            other: false,
        };
        assert!(pastes(&keys("v", true, false)));
        assert!(pastes(&keys("V", true, true)), "without its look");
        assert!(pastes(&keys("insert", false, true)));
        for other in [
            keys("v", false, false),
            keys("c", true, false),
            keys("insert", false, false),
            keys("return", true, false),
        ] {
            assert!(!pastes(&other), "{other:?}");
        }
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

    /// A text that is pasted for a moment brings back what lay there before it. That must not be a picture, or nobody could bring
    /// back any more what the person had copied.
    #[test]
    fn a_text_never_lies_over_a_picture_that_is_lent() {
        let (back, told) = channel();
        let is_there = Arc::new(AtomicBool::new(true));
        let slot = Slot::new();
        assert!(slot.makes_room());
        let fake = |name| Fake {
            name,
            is_there: is_there.clone(),
            back: back.clone(),
        };
        let first = slot.keep(fake("first"));
        assert!(!slot.makes_room(), "a task still needs it");
        assert!(slot.is_there(first) && told.try_recv().is_err());
        give_back_after(&slot, Duration::from_secs(3600), first);
        // The app has had time to fetch it, so the clipboard is as it was from now on.
        assert!(slot.makes_room());
        assert_eq!(told.try_recv(), Ok("first"));
        // The person has copied something else, and that can come back.
        slot.keep(fake("second"));
        is_there.store(false, Ordering::SeqCst);
        assert!(slot.makes_room());
        assert!(told.try_recv().is_err());
    }

    /// Then they may paste something themselves, and that has to be what they have copied. An app that is slow gets a moment in any case.
    #[test]
    fn it_comes_back_sooner_if_the_person_goes_to_another_window() {
        let (back, told) = channel();
        let is_there = Arc::new(AtomicBool::new(true));
        let slot = Slot::new();
        let fake = |name| Fake {
            name,
            is_there: is_there.clone(),
            back: back.clone(),
        };
        let hour = Duration::from_secs(3600);
        let at_once = (Duration::ZERO, hour);
        slot.give_back_within(at_once, slot.keep(fake("first")), |_| true);
        assert_eq!(told.recv(), Ok("first"));

        let gone = Arc::new(AtomicBool::new(false));
        let has_gone = gone.clone();
        let since = move |_| has_gone.load(Ordering::SeqCst);
        slot.give_back_within(at_once, slot.keep(fake("second")), since);
        thread::sleep(LOOK_AGAIN * 3);
        assert!(told.try_recv().is_err(), "they have not gone anywhere");
        gone.store(true, Ordering::SeqCst);
        assert_eq!(told.recv(), Ok("second"));

        slot.give_back_within((hour, hour), slot.keep(fake("third")), |_| true);
        thread::sleep(LOOK_AGAIN * 3);
        assert!(told.try_recv().is_err(), "the app is not done yet");
    }

    /// Whoever lost it to the next one can neither paste nor take away what is not theirs.
    #[test]
    fn only_the_last_one_counts() {
        let (back, told) = channel();
        let is_there = Arc::new(AtomicBool::new(true));
        let slot = Slot::new();
        let fake = |name| Fake {
            name,
            is_there: is_there.clone(),
            back: back.clone(),
        };
        let first = slot.keep(fake("first"));
        assert_eq!(slot.take().unwrap().name, "first");
        let second = slot.keep(fake("second"));
        assert!(!slot.is_there(first) && slot.is_there(second));
        slot.give_back(first);
        give_back_after(&slot, Duration::ZERO, first);
        assert!(slot.is_there(second) && !slot.makes_room());
        // openctrl ends in the middle of it.
        assert_eq!(slot.take().unwrap().name, "second");
        slot.give_back(second);
        assert!(
            told.try_recv().is_err(),
            "it was given back by somebody else"
        );
    }
}
