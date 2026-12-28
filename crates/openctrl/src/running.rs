//! Only one openctrl runs for a person. Two would type every spoken sentence twice, and undo each other's settings.

use openctrl_core::agent::SHOW;
use openctrl_desktop::link::{Line, Listener, Place};
use std::thread;
use std::time::Duration;

/// Long enough for a computer that has just started and is busy.
const LIMIT: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// What a start finds.
pub enum Begin {
    /// This one is the only one, and coding agents reach it here.
    Alone(Listener),
    /// Another one runs, and shows its bar now.
    Shown,
    /// Something holds the line but does not answer.
    Unknown,
}

pub fn begin(place: &Place) -> Begin {
    match Listener::open(place) {
        Ok(listener) => Begin::Alone(listener),
        Err(_) if show_the_other(place) => Begin::Shown,
        Err(_) => Begin::Unknown,
    }
}

/// Asks the openctrl that runs to show its bar, and says whether it heard that.
pub fn show_the_other(place: &Place) -> bool {
    let ask = || -> std::io::Result<bool> {
        let mut line = Line::call(place)?;
        line.let_it_come_to_the_front();
        line.send(SHOW)?;
        // Nobody would wait for an answer that never comes.
        Ok(line.is_ready(LIMIT)? && line.receive()?.is_some())
    };
    ask().unwrap_or(false)
}

/// Takes the line as soon as it is free. During an update, the version before holds it until this one runs.
pub fn wait_for_line(place: &Place) -> Listener {
    loop {
        match Listener::open(place) {
            Ok(line) => return line,
            Err(_) => thread::sleep(LOOK_AGAIN),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn a_new_version_takes_over_the_line_when_the_old_one_ends() {
        let place = Place::for_test("takes-over").unwrap();
        let old = Listener::open(&place).unwrap();
        let (tell, told) = channel();
        let there = place.clone();
        thread::spawn(move || {
            let line = wait_for_line(&there);
            tell.send(()).unwrap();
            drop(line.accept());
        });
        assert!(told.recv_timeout(LOOK_AGAIN * 2).is_err());
        drop(old);
        told.recv_timeout(LIMIT).unwrap();
        Line::call(&place).unwrap();
    }

    #[test]
    fn the_first_one_is_alone_and_a_second_one_that_gets_no_answer_knows_it() {
        let place = Place::for_test("alone").unwrap();
        let Begin::Alone(first) = begin(&place) else {
            panic!("nobody else is there");
        };
        // It takes the call and leaves, like one that is about to end.
        thread::spawn(move || drop(first.accept()));
        assert!(matches!(begin(&place), Begin::Unknown));
    }
}
