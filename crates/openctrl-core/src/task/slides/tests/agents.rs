//! The same for a coding agent, which comes in single calls and whose person nobody has heard.

use super::*;

struct Agent {
    stage: Stage,
    visit: Visit,
}

impl Agent {
    fn new() -> (Agent, Rc<Presents>) {
        let (stage, presents) = desk([]);
        let visit = Visit::new("Example agent");
        (Agent { stage, visit }, presents)
    }

    fn sends<const N: usize>(&mut self, orders: [Order; N]) -> Heard {
        let steps = orders.into_iter().map(Step::Slides).collect();
        let visit = &mut self.visit;
        self.stage.hands(|hands| hands.work(visit, steps))
    }
}

#[test]
fn an_agent_makes_and_changes_slides_without_a_question() {
    for wants_no_questions in [false, true] {
        let (mut agent, presents) = Agent::new();
        agent.stage.person.wants_no_questions = wants_no_questions;
        let mail = pane(3, "Mail", "Hello", vec![text("A mail from somebody else")]);
        agent.stage.world.borrow_mut().show(mail);
        let heard = agent.sends([portion("Water", 1..=8, false)]);
        assert!(!heard.failed, "{heard:?}");
        contains(
            heard.text.as_str(),
            "It is saved in Documents as \"Water\", with 8 slides.",
        );
        contains(heard.text.as_str(), "It is open in \"Slides\".");
        contains(heard.text.as_str(), "Window: \"Water - Slides\"");
        let heard = agent.sends([Order::Read { name: None }]);
        contains(heard.text.as_str(), "| 8 {\"title\":\"Fact 8\"");
        let heard = agent.sends([change(None, vec![retitles(3, "Rain")])]);
        assert!(!heard.failed, "{heard:?}");
        assert_eq!(presents.titles("Water")[2], "Rain");
        let calls = [
            "write 8 into Water",
            "open Water in Slides",
            "write 8 into Water",
            "open Water in Slides",
        ];
        assert_eq!(presents.calls(), calls);
        nobody_was_asked(&agent.stage);
    }
}

#[test]
fn sixty_slides_can_come_in_many_calls() {
    let (mut agent, presents) = Agent::new();
    for ten in 1..=6 {
        let heard = agent.sends([portion("Maps", ten * 10 - 9..=ten * 10, ten < 6)]);
        assert!(!heard.failed, "{heard:?}");
    }
    assert_eq!(presents.titles("Maps").len(), 60);
    let calls = presents.calls();
    assert_eq!(calls.len(), 7);
    assert_eq!(calls[6], "open Maps in Slides");
}

/// An agent that gives up never hears what was done. So a call ends before that, and nothing is lost.
#[test]
fn a_call_that_takes_too_long_leaves_the_rest_for_the_next_one() {
    let (mut agent, presents) = Agent::new();
    agent.visit.limit = Some(Limit {
        end: Instant::now() + TAKES / 2,
        question: Duration::ZERO,
    });
    let second = portion("Maps", 11..=20, false);
    let heard = agent.sends([portion("Maps", 1..=10, true), second.clone()]);
    assert!(heard.failed);
    contains(heard.text.as_str(), "\"Writing slides 1 to 10\": done.");
    contains(
        heard.text.as_str(),
        "\"Writing slides 11 to 20\": not done yet, because this call has taken too long.",
    );
    assert_eq!(presents.calls(), ["write 10 into Maps"]);
    assert!(!agent.sends([second]).failed);
    assert_eq!(presents.titles("Maps").len(), 20);
}

/// Nobody ends a task for an agent, so its last portion opens what is there, also if that one does not fit.
#[test]
fn a_last_portion_that_does_not_fit_opens_what_is_there() {
    let (mut agent, presents) = Agent::new();
    agent.sends([portion("Maps", 1..=10, true)]);
    presents
        .not_written
        .borrow_mut()
        .push_back(NotWritten::TooMany(203));
    let heard = agent.sends([portion("Maps", 11..=20, false)]);
    assert!(heard.failed);
    contains(heard.text.as_str(), "it still has 10 slides");
    assert_eq!(presents.calls().last().unwrap(), "open Maps in Slides");
    // And it can still go on with fewer.
    let heard = agent.sends([portion("Maps", 11..=12, false)]);
    assert!(!heard.failed, "{heard:?}");
    assert_eq!(presents.titles("Maps").len(), 12);
}

#[test]
fn an_agent_hears_after_stop_what_is_there() {
    let (mut agent, presents) = Agent::new();
    agent.stage.at(Moment::Written, |world| world.signal.stop());
    let heard = agent.sends([
        portion("Maps", 1..=10, true),
        portion("Maps", 11..=20, false),
    ]);
    assert!(heard.over);
    contains(heard.text.as_str(), "The person pressed Stop.");
    contains(
        heard.text.as_str(),
        "\u{201c}Maps\u{201d} is in Documents, with 10 slides.",
    );
    assert_eq!(presents.calls(), ["write 10 into Maps"]);
}

/// "Undo that" takes a presentation away, and an agent stays for many jobs.
#[test]
fn what_was_taken_back_can_be_made_again() {
    let (mut agent, presents) = Agent::new();
    agent.sends([portion("Water", 1..=8, false)]);
    agent.stage.world.borrow_mut().panes.pop();
    presents.kept.borrow_mut().clear();
    let heard = agent.sends([portion("Water", 1..=8, false)]);
    assert!(!heard.failed, "{heard:?}");
    assert_eq!(presents.titles("Water").len(), 8);
    assert_eq!(presents.calls().len(), 4);

    // And what is no longer there does not come back with the next portion.
    agent.sends([portion("Maps", 1..=10, true)]);
    presents.kept.borrow_mut()[0]
        .presentation
        .slides
        .truncate(2);
    agent.sends([portion("Maps", 11..=12, false)]);
    let expected = ["Fact 1", "Fact 2", "Fact 11", "Fact 12"];
    assert_eq!(presents.titles("Maps"), expected);
}

#[test]
fn an_agent_hears_that_there_is_no_app() {
    let (mut agent, presents) = Agent::new();
    presents.apps.borrow_mut().clear();
    let heard = agent.sends([portion("Water", 1..=8, false)]);
    contains(
        heard.text.as_str(),
        "No app on this computer shows presentations. It is saved in Documents as \"Water\".",
    );
    contains(
        heard.text.as_str(),
        "\"Opening the documents folder\": done.",
    );
}
