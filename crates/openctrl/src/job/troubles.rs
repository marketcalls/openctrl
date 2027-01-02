//! What openctrl knows about the services for decisions from one task to the next: what the person has heard of a trouble, and which
//! service is left alone for a while. The AI does the order in any case.

use super::Tools;
use openctrl_core::ai::{AiTrouble, DecisionModel};
use openctrl_core::decisions::{DecidingWith, DecisionsFrom};
use openctrl_core::task::{Decided, Outcome, Report};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// So long a service is not asked that does not work. Otherwise every order would lose the time that it takes.
const REST: Duration = Duration::from_secs(60);
/// One slow answer can happen to every service.
const IN_A_ROW: u32 = 2;

/// Shared by all tasks.
#[derive(Default)]
pub struct Troubles(Mutex<Vec<Service>>);

struct Service {
    from: DecisionsFrom,
    /// What the person knows already.
    told: Vec<Kind>,
    in_a_row: u32,
    rests_until: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    NoKey,
    WrongKey,
    Credit,
    Slow,
    Other,
}

impl Kind {
    fn of(trouble: &AiTrouble) -> Option<Kind> {
        Some(match trouble {
            AiTrouble::Stopped => return None,
            AiTrouble::KeyMissing => Kind::NoKey,
            AiTrouble::KeyRefused => Kind::WrongKey,
            AiTrouble::Limit(_) => Kind::Credit,
            AiTrouble::NoInternet | AiTrouble::Unreachable(_) | AiTrouble::Wait(..) => Kind::Slow,
            AiTrouble::WrongChoice(_)
            | AiTrouble::TooLong(_)
            | AiTrouble::UselessReply(_)
            | AiTrouble::BrokenReply
            | AiTrouble::Endless
            | AiTrouble::Other(_) => Kind::Other,
        })
    }

    /// Waiting does not help there, only the person can do something.
    fn is_for_the_person(self) -> bool {
        matches!(self, Kind::NoKey | Kind::WrongKey | Kind::Credit)
    }

    fn words(self, name: &str) -> String {
        match self {
            Kind::NoKey => format!(
                "There is no key for {name}, so your AI did it alone. Enter one in the settings."
            ),
            Kind::WrongKey => format!(
                "{name} did not accept your key, so your AI did it alone. Enter it again in the settings."
            ),
            Kind::Credit => format!(
                "Your credit or limit at {name} is used up, so your AI did it alone. Look at your account there."
            ),
            Kind::Slow => format!("{name} did not answer in time, so your AI did it alone."),
            Kind::Other => format!("{name} could not decide, so your AI did it alone."),
        }
    }
}

/// The decision model for the next task. Nothing if the person lets the AI decide alone, or while its service is left alone.
pub fn model(tools: &dyn Tools) -> Option<Arc<dyn DecisionModel>> {
    if tools.decides().group() == DecidingWith::AiOnly {
        return None;
    }
    let model = tools.decisions()?;
    let rests = tools.troubles().rests(model.from(), Instant::now());
    (!rests).then_some(model)
}

impl Troubles {
    fn rests(&self, from: DecisionsFrom, now: Instant) -> bool {
        self.about(from, |it| it.rests_until.is_some_and(|until| now < until))
    }

    /// What the person has to hear after this task, and once: not again before it has worked in between, and of a slow answer never
    /// again.
    pub fn after(&self, from: DecisionsFrom, report: &Report) -> Option<String> {
        // Whoever reads about another trouble, or has stopped it, hears of it the next time.
        let hears = matches!(report.outcome, Outcome::Done(_) | Outcome::Said(_));
        self.have_heard(from, &report.decided, hears, Instant::now())
    }

    fn have_heard(
        &self,
        from: DecisionsFrom,
        decided: &Decided,
        hears: bool,
        now: Instant,
    ) -> Option<String> {
        if decided.questions == 0 {
            return None;
        }
        self.about(from, |it| {
            let Some(trouble) = &decided.trouble else {
                it.in_a_row = 0;
                it.told.retain(|kind| !kind.is_for_the_person());
                return None;
            };
            let kind = Kind::of(trouble)?;
            it.in_a_row += 1;
            if kind.is_for_the_person() || it.in_a_row >= IN_A_ROW {
                let pause = match trouble {
                    AiTrouble::Wait(pause, _) => (*pause).max(REST),
                    _ => REST,
                };
                it.rests_until = now.checked_add(pause);
            }
            if !hears || it.told.contains(&kind) {
                return None;
            }
            it.told.push(kind);
            Some(kind.words(from.name()))
        })
    }

    fn about<T>(&self, from: DecisionsFrom, what: impl FnOnce(&mut Service) -> T) -> T {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = all.iter().position(|it| it.from == from);
        let at = at.unwrap_or_else(|| {
            all.push(Service {
                from,
                told: Vec::new(),
                in_a_row: 0,
                rests_until: None,
            });
            all.len() - 1
        });
        what(&mut all[at])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: DecisionsFrom = DecisionsFrom::Gemini;

    fn after(trouble: Option<AiTrouble>) -> Decided {
        Decided {
            questions: 1,
            trouble,
            ..Decided::default()
        }
    }

    fn slow() -> AiTrouble {
        AiTrouble::Unreachable("The words of the service.".into())
    }

    #[test]
    fn a_key_that_is_refused_is_told_again_only_after_it_has_worked() {
        let (troubles, now) = (Troubles::default(), Instant::now());
        let heard = |trouble| troubles.have_heard(FROM, &after(trouble), true, now);
        let words = "Gemini did not accept your key, so your AI did it alone. Enter it again in the settings.";
        let refused = || Some(AiTrouble::KeyRefused);
        assert_eq!(heard(refused()).as_deref(), Some(words));
        assert_eq!(heard(refused()), None);
        assert!(
            heard(Some(AiTrouble::Limit("No credit.".into()))).is_some(),
            "that is something else"
        );
        assert_eq!(heard(None), None);
        assert_eq!(heard(refused()).as_deref(), Some(words));
        // Another service is another thing.
        let other = DecisionsFrom::OpenAi;
        let heard = troubles.have_heard(other, &after(refused()), true, now);
        assert!(heard.is_some_and(|words| words.starts_with("OpenAI ")));
    }

    #[test]
    fn slow_answers_are_told_once_for_all() {
        let (troubles, now) = (Troubles::default(), Instant::now());
        let heard = |trouble| troubles.have_heard(FROM, &after(trouble), true, now);
        let words = "Gemini did not answer in time, so your AI did it alone.";
        assert_eq!(heard(Some(slow())).as_deref(), Some(words));
        for trouble in [
            Some(slow()),
            None,
            Some(slow()),
            Some(AiTrouble::NoInternet),
        ] {
            assert_eq!(heard(trouble), None);
        }
    }

    /// The words of a service could hold anything, and nobody would know who said them.
    #[test]
    fn nobody_hears_the_words_of_the_service() {
        for trouble in [
            slow(),
            AiTrouble::Limit("The words of the service.".into()),
            AiTrouble::Other("The words of the service.".into()),
        ] {
            let heard =
                Troubles::default().have_heard(FROM, &after(Some(trouble)), true, Instant::now());
            assert!(!heard.unwrap().contains("words of the service"));
        }
    }

    #[test]
    fn whoever_has_something_else_to_read_hears_of_it_later() {
        let (troubles, now) = (Troubles::default(), Instant::now());
        let heard = |hears| troubles.have_heard(FROM, &after(Some(slow())), hears, now);
        assert_eq!(heard(false), None);
        assert!(heard(true).is_some());
        let nobody_was_asked = Decided::default();
        assert_eq!(
            troubles.have_heard(FROM, &nobody_was_asked, true, now),
            None
        );
        let stopped = after(Some(AiTrouble::Stopped));
        assert_eq!(troubles.have_heard(FROM, &stopped, true, now), None);
    }

    #[test]
    fn a_service_that_does_not_work_is_left_alone_for_a_while() {
        let now = Instant::now();
        let second = Duration::from_secs(1);
        let rests = |all: &[AiTrouble], at: Instant| {
            let troubles = Troubles::default();
            for trouble in all {
                troubles.have_heard(FROM, &after(Some(trouble.clone())), true, now);
            }
            assert!(!troubles.rests(DecisionsFrom::OpenAi, at));
            troubles.rests(FROM, at)
        };
        assert!(!rests(&[], now));
        assert!(!rests(&[slow()], now), "one slow answer can happen");
        assert!(rests(&[slow(), slow()], now + REST - second));
        assert!(!rests(&[slow(), slow()], now + REST));
        assert!(rests(&[AiTrouble::KeyRefused], now + REST - second));
        let wants_a_pause = AiTrouble::Wait(2 * REST, "Too many.".into());
        assert!(rests(
            &[wants_a_pause.clone(), wants_a_pause],
            now + 2 * REST - second
        ));
    }
}
