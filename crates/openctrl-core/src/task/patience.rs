//! An AI service that needs a moment, a talk that has grown too long, and windows that openctrl cannot get into. Somebody who only
//! talks cannot press "Try again" each time.

use super::fake::*;
use super::run::Waits;
use super::stage::{Stage, stage};
use super::*;
use crate::ai::Step;
use std::time::Duration;

fn page() -> Vec<Pane> {
    let things = vec![button("Light", Effect::Switch), field("Body", "")];
    vec![pane(2, "Notes", "First", things)]
}

fn fails(trouble: AiTrouble) -> Says {
    fails_after([], trouble)
}

fn fails_after<const N: usize>(steps: [Cue; N], trouble: AiTrouble) -> Says {
    Says {
        end: Err(trouble),
        ..says(steps)
    }
}

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

fn needs(time: u64) -> AiTrouble {
    AiTrouble::Wait(seconds(time), "Slow down.".into())
}

fn done_with(words: &str) -> Outcome {
    Outcome::Done(words.into())
}

fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "{part:?} is missing in:\n{text}");
}

/// What the bar said while openctrl worked.
fn shown(stage: &Stage) -> Vec<String> {
    let now = |scene: &Scene| match scene {
        Scene::Working(progress) => Some(progress.now().to_owned()),
        _ => None,
    };
    stage.person.scenes.iter().filter_map(now).collect()
}

fn light_on() -> Says {
    says([press("Light"), done("It is on.")])
}

#[test]
fn a_pause_that_the_service_asks_for_is_waited_out() {
    let mut stage = stage(page(), [fails(needs(8)), light_on()]);
    let report = stage.play("light");
    assert_eq!(report.outcome, done_with("It is on."));
    assert_eq!(stage.person.waits, [seconds(8)]);
    let shown = shown(&stage);
    assert!(
        shown.contains(&"Your AI service needs 8 seconds".into()),
        "{shown:?}"
    );
    assert_eq!(
        shown.last().map(String::as_str),
        Some("light"),
        "the wait is over"
    );
    assert_eq!(report.so_far.did, ["Pressing Light"]);
}

#[test]
fn a_gap_in_the_connection_costs_no_task_and_the_pauses_grow() {
    let lost = || fails(AiTrouble::NoInternet);
    let mut stage = stage(page(), [lost(), lost(), lost(), light_on()]);
    assert_eq!(stage.play("light").outcome, done_with("It is on."));
    assert_eq!(stage.person.waits, [1, 2, 4].map(seconds));
    let shown = shown(&stage);
    let waits = "No internet connection. I try again in 1 second";
    assert!(shown.contains(&waits.into()), "{shown:?}");
}

#[test]
fn nobody_waits_for_ever() {
    for (trouble, least, longest) in [
        (AiTrouble::NoInternet, 35, 600),
        (AiTrouble::Unreachable("Is it running?".into()), 12, 600),
        (AiTrouble::BrokenReply, 12, 600),
        (needs(8), 12, 600),
        (needs(90), 6, 600),
        (needs(3600), 0, 0),
    ] {
        let mut stage = stage(page(), []);
        let always = trouble.clone();
        stage.ai.otherwise = Some(Box::new(move |_| fails(always.clone())));
        let report = stage.play("light");
        assert_eq!(report.outcome, Outcome::AiFailed(trouble.clone()));
        assert!(report.rest.is_some(), "it can go on");
        let waits = &stage.person.waits;
        assert!(waits.len() >= least, "{trouble:?}: {waits:?}");
        let in_all = waits.iter().sum::<Duration>();
        assert!(in_all <= seconds(longest), "{waits:?}");
    }
}

/// A request that gets nowhere costs nothing, and nobody should have to say "go on" when the connection is back.
#[test]
fn a_connection_that_is_gone_for_minutes_does_not_end_a_task() {
    let mut stage = stage(page(), []);
    let count = std::cell::Cell::new(0);
    stage.ai.otherwise = Some(Box::new(move |_| {
        count.set(count.get() + 1);
        match count.get() {
            ..=20 => fails(AiTrouble::NoInternet),
            // The line is there again, and the service needs a moment more.
            21..=23 => fails(AiTrouble::Unreachable("Is it running?".into())),
            _ => light_on(),
        }
    }));
    assert_eq!(stage.play("light").outcome, done_with("It is on."));
    let waits = &stage.person.waits;
    assert!(waits.iter().sum::<Duration>() > seconds(240), "{waits:?}");
    assert!(waits.iter().all(|it| *it <= seconds(16)), "{waits:?}");
    assert_eq!(waits[20..], [1, 2, 4].map(seconds));
}

/// Nobody is at the computer, and the service is overloaded for some minutes or sends only half of what it has to say.
#[test]
fn a_short_trouble_of_the_service_does_not_end_a_task() {
    let silent = || AiTrouble::Unreachable("Is it running?".into());
    for (trouble, words) in [
        (silent(), "Your AI service does not answer"),
        (needs(5), "Your AI service needs"),
        (AiTrouble::BrokenReply, "The reply of your AI broke off"),
    ] {
        let mut stage = stage(page(), []);
        let (count, now) = (std::cell::Cell::new(0), trouble.clone());
        stage.ai.otherwise = Some(Box::new(move |_| {
            count.set(count.get() + 1);
            match count.get() {
                ..=8 => fails(now.clone()),
                _ => light_on(),
            }
        }));
        let report = stage.play("light");
        assert_eq!(report.outcome, done_with("It is on."), "{trouble:?}");
        assert_eq!(report.so_far.did, ["Pressing Light"]);
        let waits = &stage.person.waits;
        let in_all = waits.iter().sum::<Duration>();
        assert!(in_all > seconds(120), "{trouble:?}: {waits:?}");
        assert!(waits.is_sorted(), "{trouble:?}: {waits:?}");
        assert!(waits.iter().all(|it| *it <= seconds(60)), "{waits:?}");
        let shown = shown(&stage);
        let said = shown.iter().filter(|it| it.starts_with(words)).count();
        assert!(said >= 7, "{trouble:?}: {shown:?}");
    }
}

/// What it already did stands on the screen. Only the question is asked again, and a new one.
#[test]
fn what_was_sent_before_a_reply_broke_off_is_not_sent_again() {
    let chat = vec![field("Message", "hi"), button("Send", Effect::Switch)];
    let half = fails_after([press("Send")], AiTrouble::BrokenReply);
    let lost = || fails(AiTrouble::BrokenReply);
    let replies = [half, lost(), lost(), says([done("Sent.")])];
    let mut stage = stage(vec![pane(2, "Chat", "Kim", chat)], replies);
    let report = stage.play("send Kim hi");
    assert_eq!(report.outcome, done_with("Sent."));
    assert_eq!(report.so_far.did, ["Pressing Send"]);
    assert_eq!(stage.person.waits, [seconds(1)], "one is tried at once");
}

/// The bar has shown that it heard them, and "try again" goes on from here.
#[test]
fn what_they_say_while_the_service_is_silent_is_not_lost() {
    let mut stage = stage(page(), [fails(needs(8)), light_on()]);
    stage.person.adds = [vec![], vec!["and leave the text alone".into()]].into();
    assert_eq!(stage.play("light").outcome, done_with("It is on."));
    assert_eq!(stage.requests(), 2);
    contains(&stage.told_ai(1), "leave the text alone");

    // It gives up, and later the person says "try again".
    let costs = AiTrouble::TooLong("Too many words.".into());
    for trouble in [needs(3600), AiTrouble::KeyRefused, costs] {
        let mut stage = self::stage(page(), [fails(trouble.clone()), light_on()]);
        stage.person.adds = [vec![], vec!["and leave the text alone".into()]].into();
        let report = stage.play("light");
        assert_eq!(report.outcome, Outcome::AiFailed(trouble));
        assert!(stage.person.adds.is_empty());
        let rest = report.rest.expect("it can go on");
        stage.with(|worker| worker.go_on(rest));
        contains(&stage.told_ai(1), "leave the text alone");
    }
}

/// Each try can cost money, also if nothing comes back. So the longer one takes, the fewer there are.
#[test]
fn a_service_that_lets_each_try_wait_gets_fewer() {
    let silent = AiTrouble::Unreachable("Is it running?".into());
    for (took, tries) in [(0, 14), (3, 14), (20, 11), (60, 4), (120, 2), (300, 1)] {
        let mut waits = Waits::default();
        let more = std::iter::from_fn(|| waits.next(&silent, seconds(took)));
        assert_eq!(more.count(), tries, "{took}");
    }
}

/// A model that thinks in circles needs minutes for each reply.
#[test]
fn a_model_that_comes_to_no_end_is_asked_once_more() {
    let endless = || fails(AiTrouble::Endless);
    let mut stage = stage(page(), [endless(), light_on()]);
    assert_eq!(stage.play("light").outcome, done_with("It is on."));
    contains(&stage.told_ai(1), "without sending a step");

    let mut stage = self::stage(page(), [endless(), endless(), light_on()]);
    let report = stage.play("light");
    assert_eq!(report.outcome, Outcome::AiFailed(AiTrouble::Endless));
    assert_eq!(report.turns, 2);
    assert!(report.rest.is_some());

    // Not in a row, and with a step before it.
    let light = || says([press("Light")]);
    let half = fails_after([press("Light")], AiTrouble::Endless);
    let replies = [
        endless(),
        light(),
        half,
        endless(),
        says([done("It is on.")]),
    ];
    let mut stage = self::stage(page(), replies);
    assert_eq!(stage.play("light").outcome, done_with("It is on."));

    // A reply that did something is none of those that are of no use.
    let half = fails_after([press("Light")], AiTrouble::Endless);
    let replies = [endless(), half, says([done("It is on.")])];
    let mut stage = self::stage(page(), replies);
    assert_eq!(stage.play("light").outcome, done_with("It is on."));
}

/// Or a bad connection would soon look like a task that gets nowhere.
#[test]
fn a_try_that_reached_nobody_does_not_count_as_a_turn() {
    let mut stage = stage(page(), []);
    let count = std::cell::Cell::new(0);
    stage.ai.otherwise = Some(Box::new(move |_| {
        count.set(count.get() + 1);
        match count.get() {
            24.. => says([done("Enough.")]),
            it if it % 3 == 0 => says([press("Light")]),
            _ => fails(AiTrouble::NoInternet),
        }
    }));
    assert_eq!(stage.play("light").outcome, done_with("Enough."));
}

#[test]
fn stop_works_while_it_waits() {
    let mut stage = stage(page(), [fails(needs(30))]);
    stage.at(Moment::Wait, |w| w.signal.stop());
    assert_eq!(stage.play("light").outcome, Outcome::Stopped);
    assert_eq!(stage.ai.asked.borrow().len(), 1);
}

#[test]
fn what_is_said_while_it_waits_is_heard() {
    let mut stage = stage(page(), [fails(needs(30)), light_on()]);
    stage.person.in_pause.push_back("and quickly".into());
    stage.at(Moment::Wait, |w| w.signal.pause());
    stage.play("light");
    contains(&stage.told_ai(1), "and quickly");
}

/// The same request again would write it twice.
#[test]
fn a_pause_in_the_middle_of_a_reply_repeats_no_step() {
    let half = fails_after([types("Body", "ha")], needs(8));
    let mut stage = stage(page(), [half, says([done("Written.")])]);
    assert_eq!(stage.play("write ha").outcome, done_with("Written."));
    assert_eq!(stage.value("Body"), "ha");
    assert_eq!(stage.person.waits, [seconds(8)]);
    contains(&stage.told_ai(1), "What happened");
}

#[test]
fn what_no_second_try_can_help_is_asked_only_once() {
    let words = || "No such model.".to_string();
    for trouble in [
        AiTrouble::KeyRefused,
        AiTrouble::Limit(words()),
        AiTrouble::WrongChoice(words()),
        AiTrouble::Other(words()),
    ] {
        let mut stage = stage(page(), [fails(trouble.clone()), light_on()]);
        assert_eq!(stage.play("light").outcome, Outcome::AiFailed(trouble));
        assert_eq!(stage.ai.asked.borrow().len(), 1);
    }
}

// Too long

const TOO_LONG: &str = "This task has become too long for this model.";

/// Twelve replies, each of which reads the same long text and turns the light.
fn long_task(reads_at_most: usize) -> Stage {
    let long = "These words fill the page. ".repeat(250);
    let mut things = vec![button("Light", Effect::Switch)];
    things.push(field("Body", &long));
    let mut stage = stage(vec![pane(2, "Notes", "First", things)], []);
    let count = std::cell::Cell::new(0);
    stage.ai.reads_at_most.set(reads_at_most);
    stage.ai.otherwise = Some(Box::new(move |_| {
        count.set(count.get() + 1);
        match count.get() {
            12.. => says([done("All done.")]),
            _ => says([on("Body", crate::action::Action::ReadText), press("Light")]),
        }
    }));
    stage
}

#[test]
fn a_talk_that_has_grown_too_long_is_shortened_by_itself() {
    let mut free = long_task(usize::MAX);
    assert_eq!(free.play("read it aloud").outcome, done_with("All done."));
    let asked = free.ai.asked.borrow();
    let whole = asked.last().unwrap().len();
    let first = asked.first().unwrap().len();

    let most = whole / 2;
    assert!(first * 2 < most, "{first} of {most}");
    let mut stage = long_task(most);
    let report = stage.play("read it aloud");
    assert_eq!(report.outcome, done_with("All done."));
    let asked = stage.ai.asked.borrow();
    let last = asked.last().unwrap();
    assert!(last.len() <= most);
    contains(last, "PERSON read it aloud");
    assert_eq!(
        last.matches("\"Pressing Light\": done").count(),
        11,
        "{last}"
    );
    contains(last, "left out");
}

/// Nine buttons "Download" look the same, also afterwards. Without the row, the AI would have to guess where it was.
#[test]
fn the_ai_knows_which_row_was_done_when_the_old_screens_are_gone() {
    let row = "Statement March 2026";
    let mut stage = long_task(usize::MAX);
    stage.world.borrow_mut().front_mut().things[0].control.row = Some(row.into());
    stage.play("read it aloud");
    let most = stage.ai.asked.borrow().last().unwrap().len() / 2;
    let mut stage = long_task(most);
    stage.world.borrow_mut().front_mut().things[0].control.row = Some(row.into());
    stage.play("read it aloud");
    let asked = stage.ai.asked.borrow();
    let last = asked.last().unwrap();
    contains(last, "left out");
    let known = format!("\"Pressing Light in row {row}\": done");
    assert_eq!(last.matches(&known).count(), 11, "{last}");
    // The person sees where it is.
    assert!(stage.scenes().iter().all(|it| !it.contains("in row")));
}

/// What failed has its row as well, and a row that says no more than the name is left out.
#[test]
fn a_step_that_did_not_work_names_its_row() {
    let things = vec![
        button("Broken", Effect::Nothing).in_row("Statement April 2026"),
        button("Light", Effect::Switch).in_row("Light"),
        button("Next", Effect::Nothing)
            .in_row("Payment of March with the card of the company 4111 1111 1111 1111"),
    ];
    let replies = [
        says([press("Light"), press("Next"), press("Broken")]),
        says([done("No.")]),
    ];
    let mut stage = stage(vec![pane(2, "Notes", "First", things)], replies);
    stage.after(1, Moment::Think, |w| {
        w.thing("Broken").control.name = "Mended".into();
    });
    stage.play("load the statement of April");
    contains(&stage.told_ai(1), "\"Pressing Light\": done");
    contains(
        &stage.told_ai(1),
        "\"Pressing Broken in row Statement April 2026\": not done",
    );
    // Nobody recognizes half a card number, so it would not be hidden.
    contains(
        &stage.told_ai(1),
        "\"Pressing Next in row Payment of March with the card of the company…\": done",
    );
}

#[test]
fn what_cannot_be_shortened_ends_it() {
    let mut stage = long_task(100);
    let report = stage.play("read it aloud");
    let end = Outcome::AiFailed(AiTrouble::TooLong(TOO_LONG.into()));
    assert_eq!(report.outcome, end);
    assert_eq!(stage.ai.asked.borrow().len(), 1);
}

// Windows

/// A window that belongs to an administrator, for example.
#[test]
fn one_window_out_of_reach_does_not_end_a_task_that_wants_to_leave_it() {
    let away = pane(5, "Letters", "Inbox", vec![button("Light", Effect::Switch)]);
    let mut stage = stage(page(), [says([opens("Letters")]), light_on()]);
    stage.world.borrow_mut().apps.push(away);
    let why = "This app runs as administrator.";
    stage.world.borrow_mut().unreadable = Some(Trouble::OutOfReach(why.into()));
    stage.at(Moment::Act, |w| w.unreadable = None);
    let report = stage.play("turn on the light in letters");
    assert_eq!(report.outcome, done_with("It is on."));
    contains(&stage.told_ai(0), "out of reach");
    contains(&stage.told_ai(0), "open another app");
}

#[test]
fn whoever_stays_at_a_window_out_of_reach_hears_why_it_ends() {
    let mut stage = stage(page(), []);
    let why = || "This app runs as administrator.".to_string();
    stage.world.borrow_mut().unreadable = Some(Trouble::OutOfReach(why()));
    stage.ai.otherwise = Some(Box::new(|_| says([press("Light")])));
    let report = stage.play("light");
    assert_eq!(report.outcome, Outcome::Stuck(Trouble::OutOfReach(why())));
}

/// "Do you want to save this?"
#[test]
fn an_app_that_asks_before_it_closes_is_not_called_closed() {
    let close = || step(Step::Do(crate::action::Action::CloseApp("Notes".into())));
    let answers = says([press("Light"), done("Closed.")]);
    let replies = [says([close(), press("Light"), done("Closed.")]), answers];
    let mut stage = stage(page(), replies);
    stage.world.borrow_mut().asks_before_closing = true;
    assert_eq!(stage.play("close notes").outcome, done_with("Closed."));
    contains(
        &stage.told_ai(1),
        "not closed yet, because it asks something first",
    );
    contains(
        &stage.told_ai(1),
        "Nothing after that step was carried out.",
    );
    assert_eq!(
        stage.inputs(),
        ["Close Notes in First", "Press Light in First"]
    );
}
