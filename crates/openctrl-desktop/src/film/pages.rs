//! Which pages the browsers show while it records. A thread of its own asks them, because a browser can take long for an answer. Each
//! system reads an address in its own way, and everything else is the same.

use super::Trouble;
use openctrl_core::safety::Rules;
use openctrl_core::screen::Unreadable;
use openctrl_core::taking::ShownWindow;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// What a browser shows, by the number of its window: the address of the page, or why nobody knows it.
pub(super) type Page = (u64, Result<String, Unreadable>);

/// So long a look waits for the addresses, if the person has hidden something, and if not.
const PATIENCE: Duration = Duration::from_millis(350);
const PATIENCE_FOR_OTHERS: Duration = Duration::from_millis(150);

/// Ends its thread when it is dropped.
pub(super) struct Pages {
    ask: Sender<Ask>,
    answers: Receiver<(u64, Vec<Page>)>,
    round: u64,
    /// The last address of each window, and when it was there.
    known: HashMap<u64, (Instant, String)>,
}

struct Ask {
    round: u64,
    windows: Vec<ShownWindow>,
    until: Instant,
}

impl Pages {
    /// `begin` is called once on the new thread. What it gives back reads the addresses of these windows, and not longer than until
    /// then. Without it no address is ever known.
    pub fn open<R>(begin: impl FnOnce() -> Option<R> + Send + 'static) -> Result<Pages, Trouble>
    where
        R: FnMut(&[ShownWindow], Instant) -> Vec<Page>,
    {
        let (ask, asked) = channel::<Ask>();
        let (answer, answers) = channel();
        let work = move || {
            let Some(mut read) = begin() else {
                return;
            };
            while let Ok(mut ask) = asked.recv() {
                while let Ok(newer) = asked.try_recv() {
                    ask = newer; // nobody waits for the older one any more
                }
                let found = read(&ask.windows, ask.until);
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
    pub fn of(
        &mut self,
        windows: Vec<ShownWindow>,
        rules: &Rules,
    ) -> Result<Vec<Page>, Unreadable> {
        if windows.is_empty() {
            self.known.clear();
            return Ok(Vec::new());
        }
        self.round += 1;
        let numbers: Vec<u64> = windows.iter().map(|it| it.number).collect();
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

/// How long an address still counts as the newest one if its browser does not answer. In this time there are no pictures, because
/// nobody knows the page. After it the window counts as hidden, and the others can be seen again.
const PATIENT: Duration = Duration::from_millis(900);

/// What the rules get to hear about a page. `known` is the last address of this window and how old it is. An error means that there
/// must be no picture now.
fn page(
    rules: &Rules,
    answer: Option<Result<String, Unreadable>>,
    known: Option<(&str, Duration)>,
) -> Result<Result<String, Unreadable>, Unreadable> {
    if let Some(Ok(address)) = answer {
        return Ok(Ok(address));
    }
    match known.filter(|it| it.1 <= PATIENT) {
        Some(_) if !rules.hidden.is_empty() => Err(Unreadable),
        Some((address, _)) => Ok(Ok(address.into())),
        None => Ok(Err(Unreadable)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(hidden: &[&str]) -> Rules {
        Rules {
            hidden: hidden.iter().map(ToString::to_string).collect(),
            agent: None,
        }
    }

    #[test]
    fn without_the_address_there_is_no_picture_for_a_moment_and_then_no_window() {
        let old = |millis| Some(("https://example.org/", Duration::from_millis(millis)));
        let site = || Ok("https://example.com/".to_string());
        let (hidden, nothing) = (rules(&["private.example.com"]), rules(&[]));
        assert_eq!(page(&hidden, Some(site()), None), Ok(site()));
        for answer in [None, Some(Err(Unreadable))] {
            let page = |rules, known| page(rules, answer.clone(), known);
            assert_eq!(page(&hidden, old(300)), Err(Unreadable));
            assert_eq!(page(&hidden, old(3_000)), Ok(Err(Unreadable)));
            assert_eq!(page(&hidden, None), Ok(Err(Unreadable)));
            // Who has hidden nothing only needs the sites of password managers, and there the last address is the best guess.
            let last = Ok("https://example.org/".to_string());
            assert_eq!(page(&nothing, old(300)), Ok(last));
            assert_eq!(page(&nothing, old(3_000)), Ok(Err(Unreadable)));
        }
    }
}
