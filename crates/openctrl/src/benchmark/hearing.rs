//! Listens as always, and notes when the last word of an order was there. The words themselves go on to the bar and nowhere else.

use super::stopwatch::Stopwatch;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::executor::block_on;
use openctrl_ui::{Aim, AtWork, Ears, Moment};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

pub struct Hears<E> {
    pub ears: E,
    pub watch: Arc<Stopwatch>,
}

impl<E: Ears> Ears for Hears<E> {
    fn moments(&self) -> Option<UnboundedReceiver<(Aim, Moment)>> {
        let mut moments = self.ears.moments()?;
        let (send, receive) = unbounded();
        let watch = self.watch.clone();
        thread::spawn(move || {
            let mut words = String::new();
            while let Some((aim, moment)) = block_on(moments.next()) {
                let now = match &moment {
                    Moment::Listening(now) => Some(&now.words),
                    Moment::Finishing { words } => Some(words),
                    _ => None,
                };
                if let Some(now) = now.filter(|now| aim == Aim::Bar && **now != words) {
                    // When a new sentence begins, those of the one before go away.
                    if !now.is_empty() {
                        watch.word(Instant::now());
                    }
                    words.clone_from(now);
                }
                // Nobody shows it any more.
                if send.unbounded_send((aim, moment)).is_err() {
                    return;
                }
            }
        });
        Some(receive)
    }

    fn listen(&self, asked: bool) {
        self.ears.listen(asked);
    }

    fn answer(&self) {
        self.ears.answer();
    }

    fn rest(&self) {
        self.ears.rest();
    }

    fn stop(&self) {
        self.ears.stop();
    }

    fn at_work(&self, now: AtWork) {
        self.ears.at_work(now);
    }

    fn plays(&self, plays: bool) {
        self.ears.plays(plays);
    }
}

#[cfg(test)]
mod tests {
    use super::super::stopwatch::Mark;
    use super::*;
    use futures::channel::mpsc::UnboundedSender;
    use openctrl_ui::Listening;
    use std::cell::RefCell;
    use std::time::Duration;

    /// Some systems wake up a little too soon.
    const EARLY: Duration = Duration::from_millis(5);

    struct Says(RefCell<Option<UnboundedReceiver<(Aim, Moment)>>>);

    impl Ears for Says {
        fn moments(&self) -> Option<UnboundedReceiver<(Aim, Moment)>> {
            self.0.take()
        }
        fn listen(&self, _: bool) {}
        fn answer(&self) {}
        fn rest(&self) {}
        fn stop(&self) {}
        fn at_work(&self, _: AtWork) {}
        fn plays(&self, _: bool) {}
    }

    fn said(words: &str) -> Moment {
        Moment::Listening(Listening {
            words: words.into(),
            ..Listening::default()
        })
    }

    /// Says these, and gives back how long the last new word was ago at the end, and what went on to the bar.
    fn hear(moments: &[(Aim, Moment)], pause: Duration) -> (Option<Duration>, usize) {
        let (send, receive) = unbounded();
        let watch = Arc::new(Stopwatch::default());
        let ears = Hears {
            ears: Says(RefCell::new(Some(receive))),
            watch: watch.clone(),
        };
        let mut bar = ears.moments().unwrap();
        assert!(ears.moments().is_none(), "asked for only once");
        let say = |send: &UnboundedSender<_>, it: &(Aim, Moment)| {
            send.unbounded_send(it.clone()).unwrap();
        };
        let mut shown = 0;
        for moment in moments {
            say(&send, moment);
            assert!(block_on(bar.next()).is_some_and(|it| it == *moment));
            shown += 1;
            thread::sleep(pause);
        }
        let now = Instant::now();
        watch.order(true, now);
        watch.mark(Mark::Acts, now);
        (watch.first_step().unwrap().hears, shown)
    }

    #[test]
    fn the_time_runs_from_the_last_new_word_in_the_bar() {
        const PAUSE: Duration = Duration::from_millis(40);
        let bar = |moment| (Aim::Bar, moment);
        // The same words once more are no new ones, and those for another field are none for the bar.
        let silent = [
            bar(said("open the")),
            bar(said("open the light")),
            bar(said("open the light")),
            (Aim::Field, said("dear Sam")),
            bar(Moment::Over("open the light".into())),
        ];
        let (hears, shown) = hear(&silent, PAUSE);
        assert_eq!(shown, silent.len());
        assert!(hears.unwrap() + EARLY >= PAUSE * 4, "{hears:?}");
        let (none, _) = hear(&[bar(Moment::Starting)], PAUSE);
        assert_eq!(none, None);
    }

    /// Some services bring all words together at the end. Then the time in which somebody speaks must not count as if openctrl were
    /// slow, only because the words of the sentence before went away when it began.
    #[test]
    fn words_that_go_away_are_no_new_ones() {
        const PAUSE: Duration = Duration::from_millis(40);
        let moments = [said("open the light"), said("")].map(|moment| (Aim::Bar, moment));
        let (hears, _) = hear(&moments, PAUSE);
        assert!(hears.unwrap() + EARLY >= PAUSE * 2, "{hears:?}");
    }
}
