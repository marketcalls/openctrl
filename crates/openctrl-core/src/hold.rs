//! When openctrl listens, decided from the key that a person holds. Knows no system: the watchers say what happened and when.

use crate::settings::Keys;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// What a person holds while they speak.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldKey {
    RightCommand,
    /// Option on the Mac.
    RightAlt,
    RightControl,
    /// The keys that open the bar, held instead of tapped.
    Shortcut(Keys),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Start to listen.
    Begin,
    /// `WARNING` is left.
    SoonOver,
    /// Stop listening and finish the words.
    End(End),
    /// Stop listening and drop what was heard. Can come without a `Begin`, to tell why nothing happens.
    Cancel(Cancel),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Only then the words may go into the field.
    Released,
    /// The system says that the key is up, but nobody saw it. The screen may have been locked meanwhile, so the words wait to
    /// be copied.
    Lost,
    /// The key is still down, and letters could act as shortcuts. So the words wait to be copied.
    TooLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cancel {
    /// The person pressed something else, such as Esc or the second key of a shortcut.
    OtherKey,
    /// Someone types a password somewhere.
    Password,
}

/// What the system says at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    /// The key is down.
    pub down: bool,
    /// The system hides keys, because someone types a password.
    pub password: bool,
}

/// Shorter is a tap, or the beginning of a shortcut.
const HELD: Duration = Duration::from_millis(250);
/// For one recording.
pub const LONGEST: Duration = Duration::from_secs(120);
/// Before `LONGEST` is over.
pub const WARNING: Duration = Duration::from_secs(10);

/// So often the system is asked, because the release of a key can get lost.
const ASK: Duration = Duration::from_millis(200);
/// The system can know of a release a little before the watcher sees it.
const LATE: Duration = Duration::from_millis(100);

/// One key. All times count from the same moment, such as the start of the watcher.
#[derive(Debug, Default)]
pub struct Hold {
    state: State,
    /// Since when the system says that the key is up, although nobody saw that.
    gone: Option<Duration>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Up,
    Pressed {
        since: Duration,
    },
    Listening {
        since: Duration,
        warned: bool,
    },
    /// Still down, but it counts no more until it was up.
    Over,
}

impl Hold {
    /// The key went down, and nothing that belongs to a shortcut is held with it. Can come again and again while it is held.
    pub fn down(&mut self, now: Duration) {
        if self.state == State::Up {
            self.state = State::Pressed { since: now };
            self.gone = None;
        }
    }

    pub fn up(&mut self) -> Option<Change> {
        self.leave(End::Released)
    }

    /// Any other key went down. Nobody may tell this which one.
    pub fn other_key(&mut self) -> Option<Change> {
        match self.state {
            State::Pressed { .. } => self.click(),
            State::Listening { .. } => return self.close(Change::Cancel(Cancel::OtherKey)),
            State::Up | State::Over => {}
        }
        None
    }

    /// A click with the key held is a shortcut too. But whoever speaks already may click.
    pub fn click(&mut self) {
        if matches!(self.state, State::Pressed { .. }) {
            self.state = State::Over;
        }
    }

    /// Has to be called when `wait` is over.
    pub fn check(&mut self, now: Duration, system: Now) -> Option<Change> {
        if self.state == State::Up {
            return None;
        }
        if !system.down {
            let gone = *self.gone.get_or_insert(now);
            let is_late = now.saturating_sub(gone) < LATE;
            return if is_late { None } else { self.leave(End::Lost) };
        }
        self.gone = None;
        match self.state {
            State::Pressed { since } if now.saturating_sub(since) >= HELD => {
                if system.password {
                    return self.close(Change::Cancel(Cancel::Password));
                }
                self.state = State::Listening {
                    since: now,
                    warned: false,
                };
                Some(Change::Begin)
            }
            State::Listening { .. } if system.password => {
                self.close(Change::Cancel(Cancel::Password))
            }
            State::Listening { since, warned } => {
                let time = now.saturating_sub(since);
                if time >= LONGEST {
                    return self.close(Change::End(End::TooLong));
                }
                let warn = !warned && time >= LONGEST - WARNING;
                self.state = State::Listening {
                    since,
                    warned: warned || warn,
                };
                warn.then_some(Change::SoonOver)
            }
            _ => None,
        }
    }

    /// How long until the next `check`. Nothing while the key is up.
    pub fn wait(&self, now: Duration) -> Option<Duration> {
        let next = match (self.state, self.gone) {
            (State::Up, _) => return None,
            (_, Some(gone)) => gone + LATE,
            (State::Pressed { since }, _) => since + HELD,
            (State::Listening { since, warned }, _) => {
                let next = if warned { LONGEST } else { LONGEST - WARNING };
                (since + next).min(now + ASK)
            }
            (State::Over, _) => now + ASK,
        };
        Some(next.saturating_sub(now))
    }

    fn leave(&mut self, end: End) -> Option<Change> {
        let was = std::mem::take(self).state;
        matches!(was, State::Listening { .. }).then_some(Change::End(end))
    }

    fn close(&mut self, change: Change) -> Option<Change> {
        self.state = State::Over;
        Some(change)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Now = Now {
        down: true,
        password: false,
    };
    const UP: Now = Now {
        down: false,
        password: false,
    };
    const PASSWORD: Now = Now {
        down: true,
        password: true,
    };

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Calls `check` when it is due, as a watcher does, and gives back everything until `end`.
    fn pass(hold: &mut Hold, from: Duration, end: Duration, system: Now) -> Vec<(u64, Change)> {
        let (mut now, mut seen) = (from, Vec::new());
        while let Some(wait) = hold.wait(now).filter(|wait| now + *wait <= end) {
            now += wait;
            let change = hold.check(now, system);
            seen.extend(change.map(|change| (now.as_millis() as u64, change)));
        }
        seen
    }

    fn listening() -> Hold {
        let mut hold = Hold::default();
        hold.down(ms(0));
        assert_eq!(
            pass(&mut hold, ms(0), ms(1000), DOWN),
            [(250, Change::Begin)]
        );
        hold
    }

    #[test]
    fn whoever_holds_the_key_is_heard_until_they_let_go() {
        let mut hold = listening();
        assert_eq!(hold.up(), Some(Change::End(End::Released)));
        assert_eq!(hold.wait(ms(1000)), None, "nothing to watch any more");
        hold.down(ms(5000));
        let again = pass(&mut hold, ms(5000), ms(6000), DOWN);
        assert_eq!(again, [(5250, Change::Begin)]);
    }

    #[test]
    fn a_tap_never_opens_the_microphone() {
        let mut hold = Hold::default();
        hold.down(ms(0));
        assert_eq!(pass(&mut hold, ms(0), ms(240), DOWN), []);
        assert_eq!(hold.up(), None);
        assert_eq!(hold.check(ms(300), UP), None);
    }

    #[test]
    fn a_shortcut_with_the_key_never_opens_the_microphone() {
        let mut hold = Hold::default();
        hold.down(ms(0));
        assert_eq!(hold.other_key(), None);
        assert_eq!(pass(&mut hold, ms(100), ms(5000), DOWN), [], "still held");
        assert_eq!(hold.other_key(), None);
        assert_eq!(hold.up(), None);
    }

    #[test]
    fn a_click_with_the_key_is_a_shortcut_but_one_while_speaking_is_not() {
        let mut hold = Hold::default();
        hold.down(ms(0));
        hold.click();
        assert_eq!(pass(&mut hold, ms(100), ms(5000), DOWN), []);

        let mut hold = listening();
        hold.click();
        assert_eq!(hold.up(), Some(Change::End(End::Released)));
    }

    #[test]
    fn any_other_key_drops_what_was_heard() {
        let mut hold = listening();
        assert_eq!(hold.other_key(), Some(Change::Cancel(Cancel::OtherKey)));
        assert_eq!(hold.other_key(), None, "only once");
        assert_eq!(pass(&mut hold, ms(1000), ms(9000), DOWN), [], "still held");
        assert_eq!(hold.up(), None);
    }

    /// Windows repeats every key that is held, also this one.
    #[test]
    fn a_key_that_repeats_does_not_begin_again() {
        let mut hold = Hold::default();
        for now in (0..200).step_by(30) {
            hold.down(ms(now));
        }
        assert_eq!(
            pass(&mut hold, ms(200), ms(500), DOWN),
            [(250, Change::Begin)]
        );
        hold.other_key();
        hold.down(ms(600));
        assert_eq!(pass(&mut hold, ms(600), ms(5000), DOWN), []);
    }

    #[test]
    fn a_lost_release_ends_the_recording_soon() {
        let mut hold = listening();
        let seen = pass(&mut hold, ms(1000), ms(60_000), UP);
        let [(when, Change::End(End::Lost))] = seen[..] else {
            panic!("{seen:?}")
        };
        assert!(when <= 1500, "only after {when} ms");
        assert_eq!(hold.up(), None, "the release comes after all");
    }

    /// The system knows it a moment earlier. That must not cost the person their words.
    #[test]
    fn a_release_that_arrives_a_little_late_is_no_lost_one() {
        let mut hold = listening();
        assert_eq!(hold.check(ms(1200), UP), None);
        assert_eq!(hold.up(), Some(Change::End(End::Released)));

        let mut hold = listening();
        assert_eq!(hold.check(ms(1200), UP), None);
        assert_eq!(hold.check(ms(1250), DOWN), None, "it was wrong");
        assert_eq!(
            hold.check(ms(1400), UP),
            None,
            "so this is a new first time"
        );
    }

    #[test]
    fn a_lost_release_before_the_beginning_never_opens_the_microphone() {
        let mut hold = Hold::default();
        hold.down(ms(0));
        assert_eq!(pass(&mut hold, ms(0), ms(5000), UP), []);
        assert_eq!(hold.wait(ms(5000)), None);
        hold.down(ms(9000));
        let next = pass(&mut hold, ms(9000), ms(9500), DOWN);
        assert_eq!(next, [(9250, Change::Begin)], "the next time works");
    }

    #[test]
    fn after_two_minutes_it_ends_with_a_warning_before() {
        let mut hold = Hold::default();
        hold.down(ms(0));
        let seen = pass(&mut hold, ms(0), ms(300_000), DOWN);
        let expected = [
            (250, Change::Begin),
            (110_250, Change::SoonOver),
            (120_250, Change::End(End::TooLong)),
        ];
        assert_eq!(seen, expected);
        assert_eq!(hold.up(), None);
    }

    #[test]
    fn a_watcher_that_slept_still_ends_after_two_minutes() {
        let mut hold = listening();
        let much_later = hold.check(ms(900_000), DOWN);
        assert_eq!(much_later, Some(Change::End(End::TooLong)));
    }

    #[test]
    fn nobody_listens_while_a_password_is_typed() {
        let mut hold = Hold::default();
        hold.down(ms(0));
        let instead = pass(&mut hold, ms(0), ms(5000), PASSWORD);
        assert_eq!(instead, [(250, Change::Cancel(Cancel::Password))]);
        assert_eq!(hold.up(), None);

        let mut hold = listening();
        let seen = hold.check(ms(1200), PASSWORD);
        assert_eq!(seen, Some(Change::Cancel(Cancel::Password)));
        assert_eq!(hold.up(), None);
    }

    /// Everything can happen in any order. An open microphone always closes, and never opens for a key that is up.
    #[test]
    fn whatever_happens_every_beginning_has_one_end() {
        let mut number = 7_u64;
        let mut random = |below: u64| {
            number = number
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (number >> 33) % below
        };
        for _ in 0..2000 {
            let (mut hold, mut now, mut open) = (Hold::default(), ms(0), None);
            for _ in 0..60 {
                now += ms(random(400) * random(20));
                let system = [DOWN, DOWN, DOWN, UP, PASSWORD][random(5) as usize];
                let change = match random(9) {
                    0 | 1 => {
                        hold.down(now);
                        None
                    }
                    2 => hold.up(),
                    3 => hold.other_key(),
                    4 => {
                        hold.click();
                        None
                    }
                    _ => {
                        let change = hold.check(now, system);
                        assert!(change != Some(Change::Begin) || system == DOWN);
                        change
                    }
                };
                match change {
                    Some(Change::Begin) => assert_eq!(open.replace(now), None),
                    Some(Change::SoonOver) => assert!(open.is_some()),
                    Some(Change::End(_)) => assert!(open.take().is_some()),
                    Some(Change::Cancel(Cancel::OtherKey)) => assert!(open.take().is_some()),
                    Some(Change::Cancel(Cancel::Password)) => open = None,
                    None => {}
                }
                let wait = hold.wait(now);
                assert!(open.is_none() || wait.is_some_and(|wait| wait <= ms(200)));
            }
            let rest = pass(&mut hold, now, now + LONGEST + ms(1000), DOWN);
            let ends =
                |(_, change): &(u64, Change)| matches!(change, Change::End(_) | Change::Cancel(_));
            let begins = rest.iter().any(|(_, change)| *change == Change::Begin);
            let expected = usize::from(open.is_some() || begins);
            assert_eq!(rest.iter().filter(|it| ends(it)).count(), expected);
        }
    }

    #[test]
    fn the_chosen_key_is_kept_in_a_file() {
        for key in [
            HoldKey::RightCommand,
            HoldKey::Shortcut(Keys::ControlAltSpace),
        ] {
            let text = serde_json::to_string(&key).unwrap();
            assert_eq!(serde_json::from_str::<HoldKey>(&text).unwrap(), key);
        }
        let known = r#"{"shortcut":"alt_space"}"#;
        let known: HoldKey = serde_json::from_str(known).unwrap();
        assert_eq!(known, HoldKey::Shortcut(Keys::AltSpace));
    }
}
