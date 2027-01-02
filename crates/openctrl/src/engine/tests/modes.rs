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
fn title(mode: Mode) -> &'static str {
    mode.is_on().split_once(". ").unwrap().0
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
        (Mode::Safe, "मुझसे मत पूछो"),
        (Mode::Safe, "YOLO mode चालू करो"),
        (Mode::Safe, "safe mode बंद करो"),
        (Mode::Safe, "என்கிட்ட கேக்காத"),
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
        "no more questions",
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

/// The AI wants to know something, and hears every word as the answer.
#[test]
fn a_question_of_the_ai_takes_the_words_itself() {
    let ask = AiStep::Ask("Which mode shall I set in the camera?".into(), vec![]);
    let (mut desk, tools) = in_mode(Mode::Yolo, vec![vec![ask], says("It is set")]);
    desk.hears("set the camera for the children");
    assert!(matches!(desk.next(), Scene::Question { .. }));
    assert!(
        !desk
            .engine
            .answers_between(&Wish::spoken("safe mode", None))
    );
    assert_eq!(mode(&tools), Mode::Yolo);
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
        "no more questions",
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
