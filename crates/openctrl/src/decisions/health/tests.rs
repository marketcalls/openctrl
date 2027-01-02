use super::*;
use openctrl_core::ai::{Pick, Sure};
use openctrl_core::privacy::Masked;
use std::sync::atomic::{AtomicUsize, Ordering};

const GEMINI: DecisionsFrom = DecisionsFrom::Gemini;
const ROUTER: [DecisionsFrom; 3] = [
    DecisionsFrom::GeminiOverOpenRouter,
    DecisionsFrom::OpenAiOverOpenRouter,
    DecisionsFrom::JevOverOpenRouter,
];

fn slow() -> AiTrouble {
    AiTrouble::Unreachable("It did not answer in time.".into())
}

fn is_told(health: &Health) -> bool {
    health.news(true).is_some()
}

/// Without credit, all models at one company are without credit. A model that it does not offer says nothing about the others.
#[test]
fn what_is_wrong_with_a_key_counts_for_each_model_behind_it() {
    let now = Instant::now();
    for (trouble, resting) in [
        (AiTrouble::KeyRefused, &ROUTER[..]),
        (AiTrouble::Limit("No credit.".into()), &ROUTER),
        (
            AiTrouble::WrongChoice("Nobody has it.".into()),
            &ROUTER[2..],
        ),
        (slow(), &ROUTER),
        (AiTrouble::NoInternet, &[]),
        (AiTrouble::Stopped, &[]),
    ] {
        let health = Health::default();
        health.failed_at(ROUTER[2], &trouble, now);
        let mut rest = health.at_rest_at(now);
        rest.sort_by_key(|it| ROUTER.iter().position(|other| it == other));
        assert_eq!(rest, resting, "{trouble:?}");
        let later = now + LONG_REST;
        assert!(health.at_rest_at(later).is_empty(), "{trouble:?}");
    }
}

#[test]
fn a_service_that_wants_to_wait_is_left_alone_so_long() {
    let (health, now) = (Health::default(), Instant::now());
    let wait = |seconds| AiTrouble::Wait(Duration::from_secs(seconds), "Too many.".into());
    health.failed_at(GEMINI, &wait(20), now);
    assert_eq!(health.at_rest_at(now + Duration::from_secs(19)), [GEMINI]);
    let news = health.news(true);
    assert!(
        matches!(news, Some(News::Trouble { rests: false, .. })),
        "over before the next order: {news:?}"
    );
    assert!(health.at_rest_at(now + Duration::from_secs(20)).is_empty());
    health.failed_at(GEMINI, &wait(86_400), now);
    assert!(health.at_rest_at(now + SHORT_REST).is_empty());
}

/// Each order would wait a second for it. So the next ones do not, and after a minute one of them finds out.
#[test]
fn a_service_that_stays_silent_rests_at_once_and_longer_each_time() {
    let (health, now) = (Health::default(), Instant::now());
    for rest in [FIRST_REST, SHORT_REST, SHORT_REST] {
        health.failed_at(ROUTER[0], &slow(), now);
        // The same company answers for all of them.
        let mut rests = health.at_rest_at(now + rest - Duration::from_secs(1));
        rests.sort_by_key(|it| ROUTER.iter().position(|other| it == other));
        assert_eq!(rests, ROUTER);
        assert!(health.at_rest_at(now + rest).is_empty());
    }
    health.answered_at(ROUTER[0], Duration::ZERO, now);
    health.failed_at(ROUTER[0], &slow(), now);
    assert!(
        health.at_rest_at(now + FIRST_REST).is_empty(),
        "it worked in between"
    );
}

/// In time, and still so late that the AI would have been as quick.
#[test]
fn a_service_that_is_always_slow_rests_and_the_person_hears_it_once() {
    let (health, now) = (Health::default(), Instant::now());
    let quick = Duration::from_millis(400);
    for took in [SLOW, SLOW, quick, SLOW, SLOW] {
        health.answered_at(GEMINI, took, now);
    }
    assert!(health.at_rest_at(now).is_empty() && !is_told(&health));
    health.answered_at(GEMINI, SLOW, now);
    assert_eq!(health.at_rest_at(now), [GEMINI]);
    assert!(is_told(&health));
    for _ in 0..MOST_IN_A_ROW {
        health.answered_at(GEMINI, SLOW, now);
    }
    assert!(!is_told(&health));
}

#[test]
fn only_odd_answers_again_and_again_are_a_reason_to_rest() {
    let (health, now) = (Health::default(), Instant::now());
    for _ in 0..2 {
        for _ in 1..MOST_IN_A_ROW {
            health.failed_at(GEMINI, &AiTrouble::BrokenReply, now);
        }
        assert!(health.at_rest_at(now).is_empty());
        health.answered_at(GEMINI, Duration::ZERO, now);
    }
    for _ in 0..MOST_IN_A_ROW {
        health.failed_at(GEMINI, &AiTrouble::BrokenReply, now);
    }
    assert_eq!(health.at_rest_at(now), [GEMINI]);
    assert!(health.at_rest_at(now + SHORT_REST).is_empty());
}

#[test]
fn each_trouble_is_told_once_until_it_worked_again() {
    let (health, now) = (Health::default(), Instant::now());
    for _ in 0..3 {
        health.failed_at(ROUTER[0], &AiTrouble::KeyRefused, now);
        health.failed_at(ROUTER[1], &AiTrouble::KeyRefused, now);
    }
    assert!(is_told(&health));
    health.failed_at(ROUTER[2], &AiTrouble::KeyRefused, now);
    assert!(!is_told(&health), "it is the same key");
    health.answered_at(ROUTER[0], Duration::ZERO, now);
    health.failed_at(ROUTER[0], &AiTrouble::KeyRefused, now);
    assert!(is_told(&health));
    // It comes and goes all day.
    health.failed_at(GEMINI, &slow(), now);
    assert!(is_told(&health));
    health.answered_at(GEMINI, Duration::ZERO, now);
    health.failed_at(GEMINI, &slow(), now);
    assert!(!is_told(&health));
}

/// An AI on this computer does the order without the internet, and the person wonders why it takes longer. It is no reason to leave the
/// service alone, because the first order with the internet gets its decision again.
#[test]
fn that_there_is_no_internet_is_told_once_and_nothing_rests() {
    let (health, now) = (Health::default(), Instant::now());
    for number in 0..5 {
        health.failed_at(GEMINI, &AiTrouble::NoInternet, now);
        assert!(health.at_rest_at(now).is_empty());
        assert_eq!(is_told(&health), number == 0, "{number}");
    }
}

/// The AI could not be reached either, and the person heard that. Later, with the next answer, it would be wrong.
#[test]
fn what_comes_and_goes_is_not_told_when_it_is_over() {
    let now = Instant::now();
    for trouble in [slow(), AiTrouble::NoInternet] {
        let health = Health::default();
        health.failed_at(GEMINI, &trouble, now);
        assert_eq!(health.news(false), None, "no room for it");
        assert_eq!(health.news(true), None, "{trouble:?}");
        health.failed_at(GEMINI, &trouble, now);
        health.answered_at(GEMINI, Duration::ZERO, now);
        assert!(!is_told(&health), "{trouble:?}");
        health.failed_at(GEMINI, &trouble, now);
        assert!(is_told(&health), "they have not heard it yet: {trouble:?}");
    }
    let health = Health::default();
    health.failed_at(GEMINI, &AiTrouble::KeyRefused, now);
    assert_eq!(health.news(false), None);
    assert!(is_told(&health), "a key does not get better by itself");
}

#[test]
fn an_odd_answer_is_told_only_if_there_is_one_after_the_other() {
    let (health, now) = (Health::default(), Instant::now());
    for number in 1..=MOST_IN_A_ROW {
        health.failed_at(GEMINI, &AiTrouble::BrokenReply, now);
        assert_eq!(is_told(&health), number == MOST_IN_A_ROW, "{number}");
    }
}

/// Without that, nobody would notice for an hour that the new key works.
#[test]
fn a_new_key_is_tried_at_once() {
    let (health, now) = (Health::default(), Instant::now());
    health.failed_at(GEMINI, &AiTrouble::KeyRefused, now);
    health.failed_at(ROUTER[0], &AiTrouble::KeyRefused, now);
    health.has_new_key(KeyOf::OpenRouter);
    assert_eq!(health.at_rest_at(now), [GEMINI]);
    assert!(!is_told(&health), "about the key before");
    health.has_new_key(KeyOf::Google);
    assert!(health.at_rest_at(now).is_empty());
}

struct Counts(AtomicUsize, Result<(), AiTrouble>);

impl DecisionModel for Counts {
    fn from(&self) -> DecisionsFrom {
        GEMINI
    }

    fn pick(&self, _: &DecisionRequest, _: Goal, _: &Signal) -> Result<Picked, AiTrouble> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let picked = Picked {
            pick: Sure::new(Pick::Nothing, 1.0),
            usage: Usage::default(),
        };
        self.1.clone().map(|()| picked)
    }

    fn sort(&self, _: &DecisionRequest, _: &Signal) -> Result<Sorted, AiTrouble> {
        unreachable!()
    }

    fn used(&self) -> Usage {
        Usage::default()
    }
}

/// A key that was refused is refused the next time, too. Each try would only take time from the order.
#[test]
fn a_source_that_rests_is_not_asked() {
    let request = DecisionRequest {
        order: Masked::fixed("show the next page"),
        done: vec![],
        controls: vec![],
    };
    for (answer, asked) in [(Ok(()), 3), (Err(AiTrouble::KeyRefused), 1)] {
        let model = Arc::new(Counts(AtomicUsize::new(0), answer));
        let watched = Watched::new(model.clone(), Arc::default());
        for _ in 0..3 {
            let _ = watched.pick(&request, Goal::Next, &Signal::default());
        }
        assert_eq!(model.0.load(Ordering::SeqCst), asked);
        assert_eq!(watched.from(), GEMINI);
    }
}
