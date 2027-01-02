//! That nobody waits longer with a decision model than without one: a pause, a slow service, a window that the rules cannot read and an
//! order that wants an answer.

use super::*;

/// The AI was stopped for it, and then it could not be made. So the AI had to be asked once more.
#[test]
fn the_ai_is_not_stopped_for_a_press_that_cannot_be_made() {
    let form = || {
        let filled = field("Name of the guest", "Kim Stone");
        vec![
            filled,
            button("Next", Effect::Nothing),
            button("Back", Effect::Nothing),
        ]
    };
    let tabs = || {
        vec![
            thing(Role::Tab, "Unread", Effect::Nothing),
            button("Next", Effect::Nothing),
        ]
    };
    for (things, language, name) in [
        (form(), "en", "Next"),
        (tabs(), "hi", "Unread"),
        (tabs(), "de", "Next"),
    ] {
        let slow: Cue = Box::new(|_| {
            std::thread::sleep(Duration::from_millis(300));
            Step::Say("Hm.".into())
        });
        let mut stage = real(vec![pane(1, "Trips", "Trains", things)], [says([slow])]);
        stage.world.borrow_mut().language = language;
        with(&mut stage, Deciding::Together, [sure(name)]);
        let report = play(&mut stage, ("take the early one", None));
        assert_eq!(stage.requests(), 1, "{name} {language}");
        assert_eq!(stage.inputs(), [""; 0]);
        assert_eq!(report.decided.pressed, 0);
    }
}

/// The rules know the names of buttons only in English, so there it could press nothing. Asking only takes time.
#[test]
fn it_is_not_asked_in_a_window_in_another_language() {
    for way in WITH_DECISIONS {
        for (language, is_asked) in [("de", false), ("hi", false), ("", false), ("en-GB", true)] {
            let mut stage = real(letters(), [says([press("Unread"), done("Filtered.")])]);
            stage.world.borrow_mut().language = language;
            with(&mut stage, way, [picks("", 0.0)]);
            let decided = play(&mut stage, UNREAD[0]).decided;
            assert_eq!(decided.questions > 0, is_asked, "{way:?} {language}");
            assert_eq!(stage.inputs(), ["Press Unread in Inbox"]);
        }
    }
}

/// Somebody holds a key for a moment, says "wait" and "go on", or speaks to somebody else. Each time the question ends.
#[test]
fn many_short_pauses_are_no_reason_to_give_up() {
    for way in Deciding::ALL {
        // On a busy computer a pause can hit the AI, too, and then it is asked once more.
        let replies = [(); 5].map(|()| says([press("Unread"), done("Filtered.")]));
        let mut stage = real(letters(), replies);
        let slow = || picks("", 0.0).after(Duration::from_millis(40));
        with(
            &mut stage,
            way,
            [slow(), slow(), slow(), slow(), slow(), slow()],
        );
        let signal = stage.world.borrow().signal.clone();
        let model = stage.decisions.clone().unwrap();
        let pauses = std::thread::spawn(move || {
            for times in 1..=4 {
                let end = Instant::now() + Duration::from_millis(500);
                while model.asked().len() < times && Instant::now() < end {
                    std::thread::sleep(Duration::from_millis(1));
                }
                signal.pause();
                std::thread::sleep(Duration::from_millis(15));
                signal.resume();
            }
        });
        let report = play(&mut stage, UNREAD[0]);
        pauses.join().unwrap();
        assert_eq!(report.outcome, Outcome::Done("Filtered.".into()), "{way:?}");
        // If it was between the press and the end, this pretend AI presses again, because it does not look.
        let mut inputs = stage.inputs();
        inputs.dedup();
        assert_eq!(inputs, ["Press Unread in Inbox"], "{way:?}");
    }
}

/// The question was never answered, so it is put once more when they go on.
#[test]
fn a_pause_takes_no_question_away() {
    let mut stage = real(letters(), [says([press("Unread"), done("Filtered.")])]);
    let says = [
        sure("Unread").after(Duration::from_secs(25)),
        sure("Unread"),
    ];
    with(&mut stage, Deciding::SortFirst, says);
    let signal = stage.world.borrow().signal.clone();
    let model = stage.decisions.clone().unwrap();
    let pauses = std::thread::spawn(move || {
        while model.asked().is_empty() {
            std::thread::sleep(Duration::from_millis(1));
        }
        signal.pause();
        std::thread::sleep(Duration::from_millis(50));
        signal.resume();
    });
    let report = play(&mut stage, UNREAD[0]);
    pauses.join().unwrap();
    assert_eq!(report.decided.pressed, 1);
    assert_eq!((asked(&stage).len(), stage.requests()), (2, 0));
}

/// It answers in time, so there is no trouble to tell. But each answer that helps nothing makes the order longer.
#[test]
fn a_slow_service_is_not_asked_again_and_again() {
    let pages = [
        says([press("Write")]),
        says([press("Unread")]),
        says([done("Filtered.")]),
    ];
    let mut stage = real(letters(), pages);
    let slow = || picks("", 0.0).after(Duration::from_millis(600));
    with(
        &mut stage,
        Deciding::DecisionsFirst,
        [slow(), slow(), slow()],
    );
    let report = play(&mut stage, UNREAD[0]);
    assert_eq!(report.outcome, Outcome::Done("Filtered.".into()));
    assert_eq!(asked(&stage).len(), 1);
}

/// Whoever wants to know something hears it from the AI, also without a question mark: a service that writes down what they say leaves it
/// out now and then.
#[test]
fn what_wants_an_answer_is_for_the_ai_at_once() {
    let orders: [Order; 24] = [
        ("how many are unread", None),
        ("what is the newest one about", None),
        ("what's in the first one", None),
        ("whose is the newest one", None),
        ("is there a new one from Kim", None),
        ("did Kim write", None),
        ("read me the newest one", None),
        ("read the newest one out loud", None),
        ("please tell me the time", None),
        ("summarize the newest one", None),
        ("translate this page", None),
        ("explain this", None),
        ("count the unread ones", None),
        ("kitne unread hain", None),
        ("sabse naya kya hai", None),
        ("कितने बिना पढ़े हैं", Some("how many are unread")),
        ("सबसे नया वाला पढ़कर सुनाओ", None),
        ("समय बताओ", None),
        ("இன்னும் எத்தனை படிக்கல", None),
        ("புதுசா வந்ததை படிச்சு சொல்லு", None),
        ("நேரம் என்ன", Some("what is the time")),
        ("इस पन्ने का अनुवाद करो", None),
        ("இதை மொழிபெயர்", None),
        ("ek line mein batao ismein kya likha hai", None),
    ];
    for way in WITH_DECISIONS {
        for order in orders {
            let mut stage = real(letters(), [says([step(Step::Say("Two.".into()))])]);
            with(&mut stage, way, [sure("Unread")]);
            play(&mut stage, order);
            assert_eq!(asked(&stage), [""; 0], "{way:?} {order:?}");
        }
    }
    for order in [
        ("show the unread ones", None),
        ("open what is new", None),
        ("go to the day after this one", None),
        ("நாட்காட்டியை காட்டு", Some("show the calendar")),
        ("कैलेंडर दिखाओ", None),
    ] {
        let mut stage = real(letters(), [says([step(Step::Say("Hm.".into()))])]);
        with(&mut stage, Deciding::DecisionsFirst, [picks("", 0.0)]);
        play(&mut stage, order);
        assert!(!asked(&stage).is_empty(), "{order:?}");
    }
}
