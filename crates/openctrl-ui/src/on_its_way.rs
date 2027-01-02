//! What leaves openctrl, from the word of the person until it is out of its hands: to somebody, into another app, to the printer. A
//! large picture takes a moment until it is drawn, and no task of the engine runs yet that could hear "stop".

use openctrl_core::screen::Signal;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

/// All of it. Clones belong together.
#[derive(Clone, Default)]
pub struct Leaving(Rc<RefCell<Vec<Weak<Signal>>>>);

/// Whoever is busy with it holds this. If nobody does any more, there is nothing left to stop.
pub struct OnItsWay(Rc<Signal>);

impl Leaving {
    /// Before the picture is drawn.
    pub fn begins(&self) -> OnItsWay {
        let signal = Rc::new(Signal::default());
        let mut all = self.0.borrow_mut();
        all.retain(|other| other.strong_count() > 0);
        all.push(Rc::downgrade(&signal));
        OnItsWay(signal)
    }

    pub fn is_any(&self) -> bool {
        let all = self.0.borrow();
        all.iter().any(|signal| signal.strong_count() > 0)
    }

    /// Returns whether there was anything.
    pub fn stops(&self) -> bool {
        let all = self.0.take();
        let all = all.iter().filter_map(Weak::upgrade);
        all.map(|signal| signal.stop()).count() > 0
    }
}

impl OnItsWay {
    /// Ask this right before it goes.
    pub fn is_stopped(&self) -> bool {
        self.0.check().is_err()
    }

    /// For what takes its time in the background.
    pub fn signal(&self) -> Signal {
        Signal::clone(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_on_its_way_can_be_stopped() {
        let leaving = Leaving::default();
        assert!(!leaving.is_any() && !leaving.stops());
        let (first, second) = (leaving.begins(), leaving.begins());
        drop(first);
        assert!(leaving.is_any() && leaving.stops());
        assert!(second.is_stopped() && second.signal().check().is_err());
        assert!(!leaving.is_any() && !leaving.stops());
        let later = leaving.begins();
        assert!(!later.is_stopped(), "only what was there by then");
        drop(later);
        assert!(!leaving.is_any());
    }
}
