//! Which pages the browsers show while it records. A thread of its own asks them, because a browser can take long for an answer. Each
//! system reads an address in its own way, and everything else is the same.

use super::Trouble;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Place, Unreadable};
use openctrl_core::taking::ShownWindow;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// What a browser shows, by the number of its window: the address of the page, or why nobody knows it.
pub(super) type Page = (u64, Result<String, Unreadable>);

/// So long a look waits for the addresses, if the person has hidden something or works in this browser, and for all others.
const PATIENCE: Duration = Duration::from_millis(350);
const PATIENCE_FOR_OTHERS: Duration = Duration::from_millis(150);
/// So long there are no pictures if nobody can tell a page that somebody could have opened just now. After it the window counts as one
/// whose page is unknown, and the others can be seen again.
const PATIENT: Duration = Duration::from_millis(900);

/// So long after its address has changed a page may still not be painted, and one sees the one before. The browser says the new address
/// as soon as it begins to open it.
const PAINTS: Duration = Duration::from_secs(1);

/// A window of a browser.
pub(super) struct Browser {
    pub window: ShownWindow,
    /// The person works in it, so it can show another page at any moment.
    pub is_in_front: bool,
}

/// Ends its thread when it is dropped.
pub(super) struct Pages {
    ask: Sender<Ask>,
    answers: Receiver<(u64, Vec<Page>)>,
    round: u64,
    known: HashMap<u64, Known>,
}

struct Ask {
    round: u64,
    /// The one in front comes first, and a slow one behind it does not cost its answer.
    parts: [(Vec<ShownWindow>, Instant); 2],
}

/// What was heard of one window.
pub(super) struct Known {
    /// Where it was at the last look.
    place: Place,
    last: Option<String>,
    /// Those before it, and up to when one may still see them. It can also be one that nobody knew.
    before: Vec<(Instant, Result<String, Unreadable>)>,
    /// Since when nobody can tell its page although it matters.
    silent: Option<Instant>,
    /// That lasts so long already that the page counts as unknown.
    is_missing: bool,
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
                let found = ask.parts.iter().flat_map(|it| read(&it.0, it.1));
                let found = found.collect();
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

    /// Of these windows, for the rules. Only an address that was asked for after this look began counts as the page that is there now,
    /// because an older one can be that of the page before. An error means that nobody knows at this moment, and then there must be no
    /// picture.
    pub fn of(&mut self, browsers: &[Browser], rules: &Rules) -> Result<Vec<Page>, Unreadable> {
        self.known
            .retain(|number, _| browsers.iter().any(|it| it.window.number == *number));
        if browsers.is_empty() {
            return Ok(Vec::new());
        }
        let has_hidden = !rules.hidden.is_empty();
        let mut answer = self.ask(browsers, has_hidden);
        let (now, mut pages) = (Instant::now(), Ok(Vec::new()));
        for browser in browsers {
            let ShownWindow { number, place, .. } = browser.window;
            let known = self.known.entry(number);
            let known = known.or_insert_with(|| Known::new(place));
            let found = known.hear(now, browser, has_hidden, answer.remove(&number));
            // All of them hear of this look, also if one cannot tell.
            pages = match (pages, found) {
                (Ok(mut pages), Some(found)) => {
                    pages.extend(found.into_iter().map(|it| (number, it)));
                    Ok(pages)
                }
                _ => Err(Unreadable),
            };
        }
        pages
    }

    /// Whether nobody can tell for a while already which page this window shows.
    pub fn misses(&self, number: u64) -> bool {
        self.known.get(&number).is_some_and(|it| it.is_missing)
    }

    fn ask(
        &mut self,
        browsers: &[Browser],
        has_hidden: bool,
    ) -> HashMap<u64, Result<String, Unreadable>> {
        self.round += 1;
        let of = |is_in_front: bool| {
            let windows = browsers.iter().filter(|it| it.is_in_front == is_in_front);
            let windows: Vec<ShownWindow> = windows.map(|it| it.window.clone()).collect();
            let patience = match windows.is_empty() {
                true => Duration::ZERO,
                false if is_in_front || has_hidden => PATIENCE,
                false => PATIENCE_FOR_OTHERS,
            };
            (windows, Instant::now() + patience)
        };
        let parts = [of(true), of(false)];
        let until = parts[0].1.max(parts[1].1);
        let round = self.round;
        // Without the thread there is no answer, and whoever wants one deals with that.
        let _ = self.ask.send(Ask { round, parts });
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

impl Known {
    pub fn new(place: Place) -> Known {
        Known {
            place,
            last: None,
            before: Vec::new(),
            silent: None,
            is_missing: false,
        }
    }

    /// What the rules get to hear about this window. All of it counts, so if one of several pages must not be seen, the window goes.
    /// Nothing means that there must be no picture now.
    pub fn hear(
        &mut self,
        now: Instant,
        browser: &Browser,
        has_hidden: bool,
        answer: Option<Result<String, Unreadable>>,
    ) -> Option<Vec<Result<String, Unreadable>>> {
        let mut found = self.now(now, browser, has_hidden, answer)?;
        self.before.retain(|it| it.0 > now);
        found.extend(self.before.iter().map(|it| it.1.clone()));
        Some(found)
    }

    /// The same without the pages before.
    fn now(
        &mut self,
        now: Instant,
        browser: &Browser,
        has_hidden: bool,
        answer: Option<Result<String, Unreadable>>,
    ) -> Option<Vec<Result<String, Unreadable>>> {
        let place = browser.window.place;
        let has_moved = std::mem::replace(&mut self.place, place) != place;
        if let Some(Ok(address)) = answer {
            let unknown = self.is_missing.then_some(Err(Unreadable));
            (self.silent, self.is_missing) = (None, false);
            let last = self.last.replace(address.clone());
            let last = last.filter(|it| *it != address).map(Ok);
            let before = last.into_iter().chain(unknown);
            self.before.extend(before.map(|it| (now + PAINTS, it)));
            return Some(vec![Ok(address)]);
        }
        let last = self.last.clone().map(Ok);
        // Nobody opens another page in a window behind the others, or while they drag it somewhere. Many browsers do not tell the
        // address then. Whoever has hidden something wants to be sure nevertheless.
        if !has_hidden
            && (!browser.is_in_front || has_moved)
            && let Some(last) = last
        {
            (self.silent, self.is_missing) = (None, false);
            return Some(vec![last]);
        }
        let since = *self.silent.get_or_insert(now);
        let waits = now.saturating_duration_since(since) <= PATIENT;
        self.is_missing = !waits;
        // One that never told its page is hidden at once if the person has hidden something. Otherwise it may only need a moment.
        let is_worth_it = last.is_some() || browser.is_in_front && !has_hidden;
        (!waits || !is_worth_it).then(|| [Err(Unreadable)].into_iter().chain(last).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::screen::Running;

    const PLACE: Place = Place {
        x: 10.0,
        y: 10.0,
        width: 800.0,
        height: 600.0,
    };

    /// One window in front or behind, by the clock in thousandths.
    struct Made {
        began: Instant,
        known: Known,
        browser: Browser,
        has_hidden: bool,
    }

    type Heard = Option<Vec<Result<String, Unreadable>>>;

    impl Made {
        fn new(is_in_front: bool, has_hidden: bool) -> Made {
            let began = Instant::now();
            Made {
                began,
                known: Known::new(PLACE),
                browser: Browser {
                    window: ShownWindow {
                        number: 6,
                        app: Running::default(),
                        title: "Page".into(),
                        place: PLACE,
                        is_beside: false,
                    },
                    is_in_front,
                },
                has_hidden,
            }
        }

        fn hears(&mut self, at: u64, answer: Option<Result<&str, Unreadable>>) -> Heard {
            let now = self.began + Duration::from_millis(at);
            let answer = answer.map(|it| it.map(Into::into));
            self.known.hear(now, &self.browser, self.has_hidden, answer)
        }
    }

    const NEWS: &str = "https://example.org/";
    const SILENT: [Option<Result<&str, Unreadable>>; 2] = [None, Some(Err(Unreadable))];

    fn news() -> Result<String, Unreadable> {
        Ok(NEWS.into())
    }

    #[test]
    fn whoever_has_hidden_something_sees_no_window_whose_page_nobody_knows() {
        for (silent, is_in_front) in [(SILENT[0], true), (SILENT[1], false)] {
            let mut made = Made::new(is_in_front, true);
            assert_eq!(made.hears(0, silent), Some(vec![Err(Unreadable)]));
            assert_eq!(made.hears(100, Some(Ok(NEWS))), Some(vec![news()]));
            assert_eq!(made.hears(400, silent), None, "it can be another page");
            assert!(!made.known.is_missing);
            let later = Some(vec![Err(Unreadable), news()]);
            assert_eq!(made.hears(1_400, silent), later);
            assert!(made.known.is_missing);
        }
    }

    /// A slow browser that opens the page of a password manager. The address from before says nothing about it.
    #[test]
    fn in_front_an_old_address_counts_for_nobody() {
        for silent in SILENT {
            let mut made = Made::new(true, false);
            assert_eq!(made.hears(0, silent), None, "it may come in a moment");
            assert_eq!(made.hears(100, Some(Ok(NEWS))), Some(vec![news()]));
            assert_eq!(made.hears(300, silent), None);
            assert_eq!(made.hears(1_200, silent), None);
            let later = Some(vec![Err(Unreadable), news()]);
            assert_eq!(made.hears(1_300, silent), later);
            assert!(made.known.is_missing, "and the person is told");
            // The page that nobody knew can still be seen, as any other before.
            let both = Some(vec![news(), Err(Unreadable)]);
            assert_eq!(made.hears(1_400, Some(Ok(NEWS))), both);
            assert!(!made.known.is_missing);
            assert_eq!(made.hears(2_300, Some(Ok(NEWS))), both);
            assert_eq!(made.hears(2_500, Some(Ok(NEWS))), Some(vec![news()]));
        }
    }

    /// A browser says the new address as soon as it begins to open the page, and until it has painted that, one sees the one before.
    #[test]
    fn the_page_before_counts_until_the_new_one_is_painted() {
        let bank = "https://bank.example.com/";
        let mut made = Made::new(true, true);
        made.hears(0, Some(Ok(bank)));
        let both = Some(vec![news(), Ok(bank.into())]);
        assert_eq!(made.hears(100, Some(Ok(NEWS))), both);
        assert_eq!(made.hears(500, Some(Ok(NEWS))), both);
        let third = "https://example.com/";
        let all = made.hears(600, Some(Ok(third))).unwrap();
        assert_eq!(all, [Ok(third.into()), Ok(bank.into()), news()]);
        let late = made.hears(3_000, Some(Ok(third)));
        assert_eq!(late, Some(vec![Ok(third.into())]));
    }

    /// Or the video would stand still whenever somebody changes to another app or drags a window.
    #[test]
    fn behind_and_on_its_way_a_window_still_shows_the_same_page() {
        for silent in SILENT {
            let mut made = Made::new(false, false);
            assert_eq!(made.hears(0, silent), Some(vec![Err(Unreadable)]));
            made.hears(100, Some(Ok(NEWS)));
            assert_eq!(made.hears(9_000, silent), Some(vec![news()]));
            made.browser.is_in_front = true;
            assert_eq!(made.hears(9_100, silent), None, "now it matters");
            let mut made = Made::new(true, false);
            made.hears(100, Some(Ok(NEWS)));
            made.browser.window.place.x += 30.0;
            assert_eq!(made.hears(200, silent), Some(vec![news()]));
            assert_eq!(made.hears(300, silent), None, "it stands still again");
        }
    }

    /// The thread is gone, such as where the system gives no access to other apps.
    #[test]
    fn without_a_reader_nobody_knows_a_page() {
        type Reader = fn(&[ShownWindow], Instant) -> Vec<Page>;
        let mut pages = Pages::open(|| None::<Reader>).unwrap();
        let browser = [Made::new(true, true).browser];
        let rules = Rules {
            hidden: vec!["private.example.com".into()],
            agent: None,
        };
        assert_eq!(pages.of(&browser, &rules), Ok(vec![(6, Err(Unreadable))]));
        assert_eq!(pages.of(&[], &rules), Ok(Vec::new()));
        assert!(pages.known.is_empty());
    }
}
