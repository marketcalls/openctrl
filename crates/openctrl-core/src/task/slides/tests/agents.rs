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

/// The person said "take out slide 2" in between. The numbers that the agent has in mind stand for others now.
#[test]
fn what_changed_in_between_is_shown_before_anything_else_changes() {
    let takes_out = |slide| change(None, vec![Change::Remove { slide }]);
    for reads in [false, true] {
        let (mut agent, presents) = Agent::new();
        agent.sends([portion("Water", 1..=4, false)]);
        if reads {
            agent.sends([takes_out(4), Order::Read { name: None }]);
        }
        let many = presents.titles("Water").len();
        presents.kept.borrow_mut()[0].presentation.slides.remove(1);
        let heard = agent.sends([takes_out(3)]);
        assert!(heard.failed);
        assert_eq!(presents.titles("Water").len(), many - 1);
        contains(heard.text.as_str(), "since you last saw it");
        contains(heard.text.as_str(), "| 2 {\"title\":\"Fact 3\"");
        // Now it knows them.
        let heard = agent.sends([takes_out(2)]);
        assert!(!heard.failed, "{heard:?}");
        assert!(!presents.titles("Water").contains(&"Fact 3".to_owned()));
    }
    // Whoever has seen nothing of it goes by what the person said.
    let (mut agent, presents) = Agent::new();
    agent.sends([portion("Water", 1..=4, false)]);
    agent.visit = Visit::new("Another agent");
    presents.kept.borrow_mut()[0].presentation.slides.remove(1);
    assert!(!agent.sends([takes_out(3)]).failed);
    assert_eq!(presents.titles("Water"), ["Fact 1", "Fact 3"]);
}

/// Nobody has heard its person, so here only the words of the question count.
#[test]
fn an_agent_cannot_have_the_person_asked_about_slides() {
    for wants_no_questions in [false, true] {
        let ask = |question: &str, choices: &[&str]| {
            let (mut agent, _) = Agent::new();
            agent.stage.person.wants_no_questions = wants_no_questions;
            agent.stage.person.answers.push_back(Wish::default());
            let choices = choices.iter().map(|it| (*it).into()).collect();
            let visit = &mut agent.visit;
            let heard = (agent.stage).hands(|hands| hands.ask(visit, question.into(), choices));
            (heard, agent.stage.person.questions.len())
        };
        for (question, choices) in [
            ("How many slides should the presentation have?", &[][..]),
            (
                "Which style should the slides have?",
                &["Modern", "Classic"][..],
            ),
            ("Shall I make the presentation now?", &["Yes", "No"][..]),
            ("Does the presentation look good?", &[][..]),
            ("प्रेजेंटेशन में कितनी स्लाइड चाहिए?", &[][..]),
            ("எத்தனை ஸ்லைடு வேணும்?", &[][..]),
        ] {
            let (heard, asked) = ask(question, choices);
            assert_eq!(asked, 0, "{question}");
            contains(heard.text.as_str(), "nobody is asked about them");
        }
        let (_, asked) = ask(
            "Which Sam is the presentation for?",
            &["Sam Lee", "Sam Roy"],
        );
        assert_eq!(asked, 1);
    }
}

/// Many questions of an agent do not name the slides, and it has just made some.
#[test]
fn an_agent_that_makes_slides_asks_nobody_about_them() {
    for wants_no_questions in [false, true] {
        let ask = |question: &str, choices: &[&str]| {
            let (mut agent, _) = Agent::new();
            agent.stage.person.wants_no_questions = wants_no_questions;
            agent.stage.person.answers.push_back(Wish::default());
            agent.sends([portion("Maps", 1..=10, true)]);
            let choices = choices.iter().map(|it| (*it).into()).collect();
            let visit = &mut agent.visit;
            let heard = (agent.stage).hands(|hands| hands.ask(visit, question.into(), choices));
            (heard, agent.stage.person.questions.len())
        };
        for (question, choices) in [
            ("Which style do you want?", &["Modern", "Classic"][..]),
            ("What color scheme should I use?", &[]),
            ("How long should it be?", &[]),
            ("Who is the audience?", &["Students", "Colleagues"]),
            ("Does this look good?", &[]),
            ("Should I continue with the rest?", &["Yes", "No"]),
            ("कैसा लगा?", &[]),
            ("மீதிய பண்ணட்டுமா?", &[]),
        ] {
            let (heard, asked) = ask(question, choices);
            assert_eq!(asked, 0, "{question} {wants_no_questions}");
            contains(heard.text.as_str(), "nobody is asked about them");
        }
        // That is for the person, whatever it has made before.
        assert_eq!(ask("Which Sam do you mean?", &["Sam Lee", "Sam Roy"]).1, 1);
        let asked = ask("Should I delete the old file?", &["Yes", "No"]).1;
        assert_eq!(asked, usize::from(!wants_no_questions));
    }
}

/// Before it has made any, nobody knows what it is about. So only whoever wants no questions is not asked how something is to look.
#[test]
fn whoever_wants_no_questions_is_not_asked_how_it_is_to_look() {
    for (question, is_asked) in [
        ("Which style do you want?", false),
        ("What color scheme should I use?", false),
        ("How long should it be?", false),
        ("Who is the audience?", false),
        ("Which design do you prefer?", false),
        ("Which file should I send?", true),
        ("Which color should the shirt have?", true),
        ("Which number should I call?", true),
        ("How long is the table?", true),
    ] {
        for wants_no_questions in [false, true] {
            let (mut agent, _) = Agent::new();
            agent.stage.person.wants_no_questions = wants_no_questions;
            agent.stage.person.answers.push_back(Wish::default());
            let visit = &mut agent.visit;
            let heard = (agent.stage).hands(|hands| hands.ask(visit, question.into(), vec![]));
            let asked = agent.stage.person.questions.len() == 1;
            assert_eq!(asked, is_asked || !wants_no_questions, "{question}");
            if !asked {
                contains(heard.text.as_str(), "Decide it by what they asked you for.");
            }
        }
    }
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
        "\"Showing Water in its folder\": done.",
    );
}

/// The pages promise that. It would stand on the slide, and the agent looks at the slide.
#[test]
fn an_agent_gets_no_picture_of_the_person_onto_a_slide() {
    let newest = || Some(Picture::Newest);
    let (mut agent, presents) = Agent::new();
    *presents.picture.borrow_mut() = Some("river".into());
    agent.sends([portion("Water", 1..=8, false)]);
    let before = presents.calls();
    let with_it = Slide {
        picture: newest(),
        ..Slide::default()
    };
    let makes = Order::Make(Portion {
        name: "Boats".into(),
        slides: vec![with_it],
        ..Portion::default()
    });
    let puts = Change::Edit {
        slide: 2,
        with: vec![Field::Picture(newest())],
    };
    let changes = change(None, vec![puts]);
    for order in [makes, changes] {
        let heard = agent.sends([order]);
        contains(
            heard.text.as_str(),
            "The pictures of the person are for them alone",
        );
        assert!(heard.failed, "{heard:?}");
    }
    assert_eq!(presents.calls(), before);
}
