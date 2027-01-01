//! Asks the browsers for the addresses of their pages, on a thread of its own, because a browser can take long for an answer.

use super::hidden::{Page, page};
use super::subject::handle;
use crate::film::Trouble;
use crate::microphone::prepare;
use crate::windows::system;
use crate::windows::uia::Uia;
use crate::windows::window::Windows;
use openctrl_core::safety::Rules;
use openctrl_core::screen::Unreadable;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// So long a look waits for them, if the person has hidden something, and if not.
const PATIENCE: Duration = Duration::from_millis(350);
const PATIENCE_FOR_OTHERS: Duration = Duration::from_millis(150);

/// Ends its thread when it is dropped.
pub struct Pages {
    ask: Sender<Ask>,
    answers: Receiver<(u64, Vec<Page>)>,
    round: u64,
    /// The last address of each window, and when it was there.
    known: HashMap<u64, (Instant, String)>,
}

struct Ask {
    round: u64,
    /// The numbers of the windows, and their processes.
    windows: Vec<(u64, u32)>,
    until: Instant,
}

impl Pages {
    pub fn open() -> Result<Pages, Trouble> {
        let (ask, asked) = channel::<Ask>();
        let (answer, answers) = channel();
        let work = move || {
            system::count_in_pixels();
            prepare();
            let Ok(uia) = Uia::new() else {
                return; // then no address is ever known, and that is dealt with below
            };
            let mut windows = Windows::default();
            while let Ok(mut ask) = asked.recv() {
                while let Ok(newer) = asked.try_recv() {
                    ask = newer; // nobody waits for the older one any more
                }
                let until = ask.until;
                let read = |(number, pid)| {
                    let found = windows.address_from_outside(&uia, handle(number), pid, until)?;
                    Some((number, found))
                };
                let found = ask.windows.into_iter().filter_map(read).collect();
                if answer.send((ask.round, found)).is_err() {
                    return;
                }
            }
        };
        let thread = thread::Builder::new().name("recording pages".into());
        thread
            .spawn(work)
            .map_err(|why| Trouble::Failed(why.to_string()))?;
        Ok(Pages {
            ask,
            answers,
            round: 0,
            known: HashMap::new(),
        })
    }

    /// Of these windows, which all belong to browsers. Only an address that was asked for after this look began counts, because an
    /// older one can be that of the page before. An error means that nobody knows at this moment.
    pub fn of(&mut self, windows: Vec<(u64, u32)>, rules: &Rules) -> Result<Vec<Page>, Unreadable> {
        if windows.is_empty() {
            self.known.clear();
            return Ok(Vec::new());
        }
        self.round += 1;
        let numbers: Vec<u64> = windows.iter().map(|it| it.0).collect();
        let patience = match rules.hidden.is_empty() {
            true => PATIENCE_FOR_OTHERS,
            false => PATIENCE,
        };
        let until = Instant::now() + patience;
        let ask = Ask {
            round: self.round,
            windows,
            until,
        };
        let _ = self.ask.send(ask); // without the thread there is no answer, and that is dealt with below
        let mut answer = self.answer(until);
        let now = Instant::now();
        self.known.retain(|number, _| numbers.contains(number));
        let mut pages = Vec::new();
        for number in numbers {
            let known = self.known.get(&number);
            let known = known.map(|(at, address)| (&**address, now.duration_since(*at)));
            let new = answer.remove(&number);
            let is_new = matches!(new, Some(Ok(_)));
            let address = page(rules, new, known)?;
            if let Ok(address) = &address
                && is_new
            {
                self.known.insert(number, (now, address.clone()));
            }
            pages.push((number, address));
        }
        Ok(pages)
    }

    fn answer(&self, until: Instant) -> HashMap<u64, Result<String, Unreadable>> {
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match self.answers.recv_timeout(left) {
                Ok((round, found)) if round == self.round => return found.into_iter().collect(),
                Ok(_) => {} // from a look that did not wait for it
                Err(_) => return HashMap::new(),
            }
        }
    }
}
