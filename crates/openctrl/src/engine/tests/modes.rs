//! YOLO mode and safe mode, as the person says it.

use super::*;
use openctrl_core::Mode;
use openctrl_core::action::Action as Deed;
use openctrl_core::screen::ControlId;

/// Somebody in this mode, with an AI that says what it is told here.
fn in_mode(mode: Mode, replies: Vec<Vec<AiStep>>) -> (Desk, FakeTools) {
    let tools = FakeTools::saying(replies);
    *tools.0.no_questions.lock().unwrap() = mode == Mode::Yolo;
    let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
    engine.apps.wait();
    let (_, scenes) = Show::new();
    (Desk { engine, scenes }, tools)
}

/// What the card says first.
fn title(mode: Mode) -> String {
    format!("{} is on", mode.name())
}

fn mode(tools: &FakeTools) -> Mode {
    match *tools.0.no_questions.lock().unwrap() {
        true => Mode::Yolo,
        false => Mode::Safe,
    }
}

/// None of them opens an app, presses something or reaches the AI, whatever the words look like.
#[test]
fn the_mode_is_changed_by_voice_and_without_the_ai() {
    for (before, words) in [
        (Mode::Safe, "YOLO mode"),
        (Mode::Safe, "switch to YOLO mode"),
        (Mode::Safe, "turn on YOLO"),
        (Mode::Safe, "go back to YOLO mode"),
        (Mode::Safe, "stop asking me"),
        (Mode::Safe, "don't ask me again"),
        (Mode::Safe, "safe mode off"),
        (Mode::Safe, "turn off safe mode"),
        (Mode::Safe, "leave safe mode"),
        (Mode::Safe, "मुझसे बार बार मत पूछो"),
        (Mode::Safe, "YOLO mode चालू करो"),
        (Mode::Safe, "safe mode बंद करो"),
        (Mode::Safe, "இனிமே என்கிட்ட கேக்காத"),
        (Mode::Safe, "yolo mode on pannu"),
        (Mode::Safe, "safe mode ఆఫ్ చెయ్యి"),
        (Mode::Yolo, "safe mode"),
        (Mode::Yolo, "Safe mode."),
        (Mode::Yolo, "switch to safe mode"),
        (Mode::Yolo, "go to safe mode"),
        (Mode::Yolo, "turn safe mode on"),
        (Mode::Yolo, "ask me before you send anything"),
        (Mode::Yolo, "ask me before you send or delete anything"),
        (Mode::Yolo, "never send anything without asking me"),
        (Mode::Yolo, "don't delete anything without asking me"),
        (Mode::Yolo, "YOLO mode off"),
        (Mode::Yolo, "सेफ मोड चालू करो"),
        (Mode::Yolo, "भेजने से पहले मुझसे पूछो"),
        (Mode::Yolo, "கொஞ்சம் safe mode ஆன் பண்ணு"),
        (Mode::Yolo, "safe mode চালু করো"),
    ] {
        for is_spoken in [true, false] {
            let (mut desk, tools) = in_mode(before, vec![]);
            match is_spoken {
                true => desk.hears(words),
                false => desk.then(words),
            }
            assert_eq!(desk.answer(), title(before.other()), "{words}");
            assert_eq!(mode(&tools), before.other(), "{words}");
            assert_eq!(asked(&tools), 0, "{words}");
        }
    }
}

#[test]
fn it_says_which_mode_is_on_and_changes_nothing() {
    for before in Mode::ALL {
        for words in [
            "which mode is on?",
            "What mode are you in?",
            "is safe mode on?",
            "कौन सा मोड चालू है",
        ] {
            let (mut desk, tools) = in_mode(before, vec![]);
            desk.hears(words);
            assert_eq!(desk.answer(), title(before), "{words}");
            assert_eq!(mode(&tools), before, "{words}");
        }
    }
}

/// "Don't ask me" is also "who knows?". They hear how they get there, and no app and no AI gets to work.
#[test]
fn words_that_can_mean_something_else_take_no_questions_away() {
    for words in [
        "No more questions, thank you.",
        "Don't ask me.",
        "मुझसे मत पूछो",
    ] {
        let (mut desk, tools) = in_mode(Mode::Safe, vec![]);
        desk.hears(words);
        let scene = desk.next();
        let Scene::Answer {
            title: said, text, ..
        } = scene
        else {
            panic!("{scene:?}");
        };
        assert_eq!(said, title(Mode::Safe), "{words}");
        assert!(text.contains("Say “YOLO mode”"), "{words}: {text}");
        assert_eq!(mode(&tools), Mode::Safe, "{words}");
        assert_eq!(asked(&tools), 0, "{words}");
    }
}

#[test]
fn what_only_looks_alike_goes_to_the_ai_and_changes_nothing() {
    for before in Mode::ALL {
        for words in [
            "is it safe to open this",
            "write YOLO on the picture",
            "what is the safe mode of windows",
            "start the computer in safe mode",
            "stop asking me for the password",
            "ask me before you send it to Mara",
            "tell Sam to switch to safe mode",
            "फोटो पर YOLO लिखो",
        ] {
            let (mut desk, tools) = in_mode(before, vec![says("Seen"); 4]);
            desk.hears(words);
            desk.answer();
            assert_eq!(mode(&tools), before, "{words}");
            assert!(asked(&tools) > 0, "{words}");
        }
    }
}

/// Somebody who dictates says everything that a text can say.
#[test]
fn a_name_that_is_dictated_is_a_part_of_the_text() {
    for words in ["Safe mode.", "YOLO mode.", "No more questions."] {
        let (mut desk, tools) = dictates("type This is how it works:", vec![]);
        let before = mode(&tools);
        desk.writes(words);
        assert!(
            text(&tools).contains(words.trim_end_matches('.')),
            "{}",
            text(&tools)
        );
        assert_eq!(mode(&tools), before, "{words}");
        // Nothing else can be meant here, and the text stays as it is.
        let so_far = text(&tools);
        desk.hears(match before {
            Mode::Yolo => "switch to safe mode",
            Mode::Safe => "switch to YOLO mode",
        });
        assert_eq!(desk.answer(), title(before.other()));
        assert_eq!(text(&tools), so_far);
        desk.writes("It is easy.");
        assert!(text(&tools).contains("It is easy"), "{}", text(&tools));
    }
}

/// "Which mode shall the camera have?"
#[test]
fn an_answer_to_the_ai_is_no_choice() {
    let replies = vec![
        says("Which mode shall I set in the camera?"),
        says("It is set"),
    ];
    let (mut desk, tools) = in_mode(Mode::Yolo, replies);
    desk.hears("set the camera for the children");
    desk.answer();
    desk.hears("safe mode");
    assert_eq!(desk.answer(), "It is set");
    assert_eq!(mode(&tools), Mode::Yolo);
    desk.hears("turn on safe mode");
    desk.answer();
    assert_eq!(mode(&tools), Mode::Safe);
}

/// Many an AI ends like that. "Safe mode" is no answer to it, and must not be lost without a word.
#[test]
fn a_question_about_something_else_keeps_nobody_from_choosing() {
    for words in ["safe mode", "turn on safe mode", "सेफ मोड"] {
        let (mut desk, tools) = in_mode(Mode::Yolo, vec![says("Shall I do anything else?")]);
        desk.hears("what is on this page");
        desk.answer();
        desk.hears(words);
        assert_eq!(desk.answer(), title(Mode::Safe), "{words}");
        assert_eq!(mode(&tools), Mode::Safe, "{words}");
        assert_eq!(asked(&tools), 1, "{words}");
    }
}

/// Nothing in an app was done for it, so the key for undo would take back something of the person.
#[test]
fn undo_after_a_change_of_the_mode_presses_no_key() {
    let (mut desk, tools) = in_mode(Mode::Yolo, vec![]);
    desk.hears("safe mode");
    desk.answer();
    desk.hears("undo that");
    let said = desk.answer();
    assert!(said.contains("YOLO mode"), "{said}");
    assert_eq!(asked(&tools), 0);
}

/// They were the next words of a text. So nothing was chosen, and "undo that" is about the text.
#[test]
fn a_choice_that_was_only_written_down_is_not_taken_back() {
    for words in ["sort first", "safe mode"] {
        let (mut desk, tools) = dictates("type Before the trip we", vec![]);
        desk.writes(words);
        desk.hears("undo that");
        let said = desk.answer();
        assert!(!said.contains("mode"), "{words}: {said}");
        let about = tools.0.about_deciding.lock().unwrap();
        assert!(about.is_empty(), "{words}: {about:?}");
    }
}

/// The button that deletes the note.
fn delete() -> AiStep {
    AiStep::Do(Deed::Press(ControlId(4)))
}

/// What the bar shows next that has words of openctrl below its steps.
fn said_between(desk: &mut Desk) -> String {
    block_on(async {
        loop {
            match desk.scenes.next().await.expect("a scene") {
                Scene::Working(progress) | Scene::Paused(progress) => {
                    if let Some(said) = progress.said {
                        return said;
                    }
                }
                other => panic!("{other:?}"),
            }
        }
    })
}

/// The task had begun without questions. What it deletes later is asked about all the same.
#[test]
fn safe_mode_counts_from_the_next_step_of_a_task_that_runs() {
    let replies = vec![vec![delete()], vec![AiStep::Done("Deleted it".into())]];
    let (mut desk, tools) = in_mode(Mode::Yolo, replies);
    let thinking = tools.0.thinking.lock().unwrap();
    desk.hears("delete the note");
    eventually(|| asked(&tools) == 1);
    let wish = Wish::spoken("safe mode", None);
    assert!(desk.engine.answers_between(&wish));
    assert_eq!(said_between(&mut desk), "Safe mode is on");
    assert_eq!(mode(&tools), Mode::Safe);
    drop(thinking);
    let Scene::Question { title, .. } = desk.next() else {
        panic!("it has to ask");
    };
    assert!(!title.is_empty());
    desk.engine.choose_aloud(0);
    assert_eq!(desk.answer(), "Deleted it");
    let heard = tools.0.heard.lock().unwrap().join("\n").to_lowercase();
    assert!(
        !heard.contains("safe mode is on") && !heard.contains("\"safe mode\""),
        "no AI hears it: {heard}"
    );
}

/// They have gone away. Nothing is deleted, the rest of the order goes on, and the end comes without them.
#[test]
fn no_answer_for_a_long_time_is_no_yes_and_no_end() {
    let press = AiStep::Do(Deed::Press(ControlId(1)));
    let replies = vec![
        vec![delete()],
        vec![press, AiStep::Done("The rest is done".into())],
    ];
    let (mut desk, tools) = in_mode(Mode::Safe, replies);
    desk.engine.worker.waits = Duration::from_millis(50);
    desk.hears("delete the note and make a new one");
    assert!(matches!(desk.next(), Scene::Question { .. }));
    assert!(desk.answer().starts_with("The rest is done"));
    assert_eq!(pressed(&tools), 1, "only the other step");
    let heard = tools.0.heard.lock().unwrap().join("\n");
    assert!(heard.contains("Nobody answered the question"), "{heard}");
}

/// And what waits for an answer still waits for one.
#[test]
fn yolo_mode_is_no_yes_to_the_question_on_the_screen() {
    for words in [
        "YOLO mode",
        "stop asking me",
        "don't ask me again",
        "no more confirmations",
        "मुझसे मत पूछो",
    ] {
        let replies = vec![
            vec![delete()],
            vec![delete()],
            vec![AiStep::Done("Deleted it".into())],
        ];
        let (mut desk, tools) = in_mode(Mode::Safe, replies);
        desk.hears("delete the note");
        let Scene::Question { title, about, .. } = desk.next() else {
            panic!("it has to ask");
        };
        let wish = Wish::spoken(words, None);
        assert!(desk.engine.answers_between(&wish), "{words}");
        let Scene::Question {
            title: still,
            about: now,
            ..
        } = desk.next()
        else {
            panic!("it still has to ask");
        };
        assert_eq!(still, title, "{words}");
        assert!(
            now.starts_with("YOLO mode is on. This one still needs a yes or a no."),
            "{now}"
        );
        assert!(now.ends_with(&about), "{now}");
        assert_eq!(mode(&tools), Mode::Yolo);
        assert_eq!(asked(&tools), 1, "nothing was done yet");
        desk.engine.choose_aloud(0);
        // The second one is not asked about any more.
        assert_eq!(desk.answer(), "Deleted it", "{words}");
    }
}

/// The AI waits for an answer, and so does its question.
fn with_a_question(mode: Mode, question: &str) -> (Desk, FakeTools) {
    let ask = AiStep::Ask(question.into(), vec![]);
    let (mut desk, tools) = in_mode(mode, vec![vec![ask], says("It is done")]);
    desk.hears("set the camera for the children");
    assert!(matches!(desk.next(), Scene::Question { .. }));
    (desk, tools)
}

/// The name of a mode can be the answer to a question about one.
#[test]
fn a_question_of_the_ai_about_a_mode_takes_a_name_itself() {
    let question = "Which mode shall I set in the camera?";
    let (mut desk, tools) = with_a_question(Mode::Yolo, question);
    let name = Wish::spoken("safe mode", None);
    assert!(!desk.engine.answers_between(&name));
    desk.engine.answer(&name);
    assert_eq!(desk.answer(), "It is done");
    assert_eq!(mode(&tools), Mode::Yolo);
}

/// Whoever wants to be asked says it at any time. The AI still waits for its answer, and does not hear these words as one.
#[test]
fn safe_mode_can_be_chosen_while_the_ai_waits_for_an_answer() {
    for (question, words) in [
        ("Which Sam?", "safe mode"),
        ("Which Sam?", "turn on safe mode"),
        ("Which Sam?", "Ask me before you delete anything."),
        ("Which Sam?", "never delete anything without asking me"),
        ("Which mode shall I set?", "switch to safe mode"),
    ] {
        let (mut desk, tools) = with_a_question(Mode::Yolo, question);
        assert!(
            desk.engine.answers_between(&Wish::spoken(words, None)),
            "{words}"
        );
        let Scene::Question { title, about, .. } = desk.next() else {
            panic!("{words}: the question has to stay");
        };
        assert_eq!(title, question);
        assert!(about.starts_with("Safe mode is on"), "{about}");
        assert!(!about.contains("a yes or a no"), "{about}");
        assert_eq!(mode(&tools), Mode::Safe, "{words}");
        desk.engine.answer(&Wish::spoken("the first one", None));
        assert_eq!(desk.answer(), "It is done", "{words}");
        let heard = tools.0.heard.lock().unwrap().join("\n");
        assert!(!heard.to_lowercase().contains(words), "{heard}");
    }
}

/// That is about this question as well, so it does not stay there and wait.
#[test]
fn stop_asking_me_is_also_the_answer_to_the_ai() {
    let (mut desk, tools) = with_a_question(Mode::Safe, "Which Sam?");
    let words = Wish::spoken("stop asking me", None);
    assert!(!desk.engine.answers_between(&words));
    desk.engine.answer(&words);
    eventually(|| mode(&tools) == Mode::Yolo);
    assert_eq!(desk.answer(), "It is done");
}

#[test]
fn words_for_the_task_still_reach_it() {
    let done = || vec![AiStep::Done("Made it".into())];
    let replies = vec![vec![press()], done(), done(), done()];
    let (mut desk, tools) = in_mode(Mode::Yolo, replies);
    let thinking = tools.0.thinking.lock().unwrap();
    desk.hears("make a note");
    eventually(|| asked(&tools) == 1);
    for words in [
        "and ask me before you send it to Mara",
        "write YOLO below it",
        "the safe mode of the phone",
    ] {
        let wish = Wish::spoken(words, None);
        assert!(!desk.engine.answers_between(&wish), "{words}");
        assert!(desk.engine.add(&wish), "{words}");
    }
    drop(thinking);
    desk.answer();
    assert_eq!(mode(&tools), Mode::Yolo);
}

/// "Don't" and "no" at the start say at other times that the last command was wrong.
#[test]
fn it_says_nothing_about_the_command_before() {
    for words in [
        "don't ask me again",
        "no more confirmations",
        "stop asking me",
        "YOLO mode",
    ] {
        let (mut desk, tools) = in_mode(Mode::Safe, vec![new_note(); 2]);
        desk.hears("make a new note");
        desk.answer();
        desk.hears(words);
        assert_eq!(desk.answer(), title(Mode::Yolo), "{words}");
        assert!(tools.0.forgotten.lock().unwrap().is_empty(), "{words}");
        assert_eq!(pressed(&tools), 1, "{words}");
        // And what they want next is done as always.
        desk.hears("make another note");
        desk.answer();
        assert_eq!(pressed(&tools), 2, "{words}");
    }
}

/// Somebody is signed out as soon as the page opens. So safe mode asks, whoever opens it, and nothing opens before they have said it all.
#[test]
fn an_address_that_does_something_is_asked_about_in_safe_mode() {
    const OUT: &str = "open www.example.com/logout";
    let opened = |desk: &Desk, tools: &FakeTools| {
        let by_system = desk.engine.system.opened.lock().unwrap().len();
        by_system + tools.0.opened.lock().unwrap().len()
    };
    for (answer, opens) in [("yes", 1), ("no", 0)] {
        let (mut desk, tools) = in_mode(Mode::Safe, vec![]);
        desk.engine.hears(OUT, true);
        desk.hears(OUT);
        assert_eq!(opened(&desk, &tools), 0, "nobody has said yes");
        let scene = desk.next();
        let Scene::Question { title, about, .. } = scene else {
            panic!("it has to ask: {scene:?}");
        };
        assert_eq!(title, "Open www.example.com?");
        assert!(about.contains("/logout"), "{about}");
        desk.engine.choose_aloud(usize::from(answer == "no"));
        desk.next();
        assert_eq!(opened(&desk, &tools), opens, "{answer}");
    }
    // A page that only shows something opens at once, and so does everything in YOLO mode.
    for (mode, words) in [(Mode::Safe, "open www.example.com/cart"), (Mode::Yolo, OUT)] {
        let (mut desk, tools) = in_mode(mode, vec![]);
        desk.hears(words);
        eventually(|| opened(&desk, &tools) == 1);
    }
}
