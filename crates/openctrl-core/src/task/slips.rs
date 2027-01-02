//! Small things that go wrong all the time, with people, with an AI and with a screen. None of them may cost the person their task.

use super::fake::*;
use super::stage::{Stage, stage};
use super::*;
use crate::Wish;
use crate::action::Keys;
use crate::ai::Step;
use crate::scene::Scene;
use crate::screen::{ControlId, InFront};
use std::time::Duration;

/// Windows come to the front by themselves, also while somebody speaks.
#[test]
fn the_ai_hears_what_was_in_front_when_they_began_to_speak() {
    let of = |pid: u32, mut pane: Pane| {
        pane.window.app.pid = pid;
        pane
    };
    let mail = || {
        of(
            3,
            pane(2, "Mail", "Kim", vec![button("Reply", Effect::Nothing)]),
        )
    };
    let chat = || of(4, pane(3, "Chat", "Sam", vec![field("Message", "")]));
    let question = || {
        of(
            3,
            dialog(
                4,
                "Mail",
                "New mail",
                vec![button("Later", Effect::Nothing)],
            ),
        )
    };
    let play = |panes: Vec<Pane>, before: InFront, now: InFront| {
        let refused = Says {
            end: Err(AiTrouble::KeyRefused),
            ..says([])
        };
        let mut stage = stage(panes, [refused]);
        stage.world.borrow_mut().in_front = Some(now);
        let mut rest = Rest::new(Told {
            words: Some("answer this".into()),
            spoken: true,
            ..Told::default()
        });
        rest.was_said_to(Some(before));
        let report = stage.with(|worker| worker.go_on(rest));
        let rest = report.rest.expect("it can go on");
        (stage.told_ai(0), rest.told.began_in.unwrap_or_default())
    };
    let at = |pid, window| InFront { pid, window };
    const CAME_UP: &str = "came up while they spoke";
    let (told, began_in) = play(vec![mail(), chat()], at(3, 1), at(4, 1));
    contains(&told, CAME_UP);
    contains(&told, "the window of \"Mail\"");
    assert_eq!(began_in, "example.mail");
    // A question of the same app is new, but its next window often comes from a click of their own.
    let (told, _) = play(vec![mail(), question()], at(3, 1), at(3, 2));
    contains(&told, CAME_UP);
    let next = of(3, pane(4, "Mail", "Sam", vec![]));
    let same = [
        (vec![chat(), mail()], at(3, 1)),
        (vec![mail(), next], at(3, 2)),
        (vec![mail(), question()], at(3, 1)),
    ];
    for (panes, now) in same {
        let (told, began_in) = play(panes, at(3, 1), now);
        assert!(!told.contains(CAME_UP), "{told}");
        assert_eq!(began_in, "example.mail");
    }
    // Nobody knows which of two windows it was.
    let other = of(3, pane(5, "Mail", "Drafts", vec![]));
    let (told, began_in) = play(vec![other, mail(), chat()], at(3, 1), at(4, 1));
    contains(&told, "the window of \"Mail\"");
    assert_eq!(began_in, "");
    // The first one in the list was most likely the one in front.
    contains(&told, "most likely [window 5] \"Drafts\"");
    let mut asleep = of(3, pane(5, "Mail", "Drafts", vec![]));
    asleep.window.minimized = true;
    let (told, _) = play(vec![asleep, mail(), chat()], at(3, 1), at(4, 1));
    contains(&told, "the window of \"Mail\"");
    assert!(!told.contains("most likely [window"), "{told}");
    // It is gone, or private. Nobody can say any more where they were.
    let (told, began_in) = play(vec![chat()], at(3, 1), at(4, 1));
    contains(&told, CAME_UP);
    contains(&told, "not open any more");
    assert_eq!(began_in, "");
}

/// The first thing that a sentence asks for is there before its end.
#[test]
fn the_ai_hears_what_was_opened_while_they_spoke() {
    let of = |pid: u32, mut pane: Pane| {
        pane.window.app.pid = pid;
        pane
    };
    let notes = || of(4, pane(3, "Notes", "Plan", vec![field("Body", "")]));
    let mail = || of(3, pane(2, "Mail", "Kim", vec![]));
    let play = |panes: Vec<Pane>, before: Option<InFront>| {
        let refused = Says {
            end: Err(AiTrouble::KeyRefused),
            ..says([])
        };
        let mut stage = stage(panes, [refused]);
        stage.world.borrow_mut().apps = vec![notes()];
        stage.world.borrow_mut().in_front = Some(InFront { pid: 4, window: 1 });
        let mut rest = Rest::new(Told {
            words: Some("open notes and write plan".into()),
            spoken: true,
            ..Told::default()
        });
        rest.was_said_to(before);
        rest.has_opened(vec![Action::OpenApp("Notes".into())]);
        let report = stage.with(|worker| worker.go_on(rest));
        let rest = report.rest.expect("it can go on");
        (stage.told_ai(0), rest.told.began_in.unwrap_or_default())
    };
    let before = Some(InFront { pid: 3, window: 1 });
    let (told, began_in) = play(vec![mail(), notes()], before);
    contains(&told, "openctrl has already opened \"Notes\"");
    contains(&told, "the window of \"Mail\"");
    contains_not(&told, "came up while they spoke");
    assert_eq!(began_in, "example.mail");
    // Nobody could say what was there, or it is gone.
    for (panes, before) in [(vec![mail(), notes()], None), (vec![notes()], before)] {
        let (told, _) = play(panes, before);
        contains(&told, "openctrl has already opened \"Notes\"");
        contains_not(&told, "\"Mail\" that was");
        contains_not(&told, "not open any more");
    }
}

fn page() -> Vec<Pane> {
    let next = pane(3, "Notes", "Second", vec![field("Title", "")]);
    vec![pane(
        2,
        "Notes",
        "First",
        vec![
            button("Next", Effect::Open(Box::new(next))),
            button("Light", Effect::Switch),
            button("Broken", Effect::Nothing),
            field("Body", ""),
        ],
    )]
}

fn wait(words: &str) -> Cue {
    step(Step::Do(Action::WaitFor(
        words.into(),
        Duration::from_secs(5),
    )))
}

fn say(words: &str) -> Cue {
    step(Step::Say(words.into()))
}

fn ask(question: &str, choices: &[&str]) -> Cue {
    let choices = choices.iter().map(|it| (*it).to_owned()).collect();
    step(Step::Ask(question.into(), choices))
}

fn done_with(words: &str) -> Outcome {
    Outcome::Done(words.into())
}

fn answered(words: &str) -> Outcome {
    Outcome::Said(words.into())
}

fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "{part:?} is missing in:\n{text}");
}

#[track_caller]
fn contains_not(text: &str, part: &str) {
    assert!(!text.contains(part), "{part:?} is in:\n{text}");
}

// Waiting

/// To wait changes nothing. The message is on its way, and a doubt about it would only invite the AI to send it again.
#[test]
fn a_word_that_never_comes_does_not_spoil_what_was_done() {
    let replies = [
        says([fill("Message", "hi"), press("Send"), wait("Delivered")]),
        says([done("Sent.")]),
    ];
    let mut stage = stage(vec![chat()], replies);
    let report = stage.play("send hi to Sam");
    assert_eq!(report.outcome, done_with("Sent."));
    assert_eq!((report.turns, stage.sent().len()), (2, 1));
}

/// A download takes longer than the longest wait.
#[test]
fn an_ai_can_wait_for_the_same_words_again() {
    let wait = || wait("Download complete");
    let replies = [
        says([press("Light"), wait()]),
        says([wait()]),
        says([wait()]),
        says([wait()]),
        says([wait(), done("It is there.")]),
    ];
    let mut stage = stage(page(), replies);
    stage.after(4, Moment::Think, |w| {
        w.front_mut().things.push(text("Download complete"));
    });
    let report = stage.play("tell me when the download is there");
    assert_eq!(report.outcome, done_with("It is there."));
}

#[test]
fn nobody_waits_forever() {
    let mut stage = stage(page(), []);
    stage.ai.otherwise = Some(Box::new(|_| says([wait("Never")])));
    let report = stage.play("wait for it");
    assert!(matches!(report.outcome, Outcome::Stuck(_)), "{report:?}");
    assert!(report.turns <= 12, "{}", report.turns);
}

// People say more while the AI thinks

#[test]
fn nobody_is_asked_what_they_have_just_said() {
    let replies = [
        says([ask("Which Sam?", &["Sam Miller", "Sam Jones"])]),
        says([press("Light"), done("Written.")]),
    ];
    let mut stage = stage(page(), replies);
    stage.person.adds = [vec![], vec!["Sam Miller, I mean".into()]].into();
    assert_eq!(stage.play("write to Sam").outcome, done_with("Written."));
    assert!(stage.person.questions.is_empty());
    let told = stage.told_ai(1);
    contains(&told, "PERSON Sam Miller, I mean");
    contains(&told, "Your question was not asked");
}

#[test]
fn who_completes_a_question_gets_one_answer() {
    let replies = [
        says([say("It is 20 degrees.")]),
        says([say("In Chennai it will be 31 degrees.")]),
    ];
    let mut stage = stage(page(), replies);
    stage.person.adds = [vec![], vec!["in Chennai, tomorrow".into()]].into();
    let report = stage.play("how warm is it");
    assert_eq!(
        report.outcome,
        answered("In Chennai it will be 31 degrees.")
    );
    contains(&stage.told_ai(1), "The person has not seen your answer");
}

/// The AI has to know when a name may have been heard wrong, and what a word of another language means.
#[test]
fn a_spoken_answer_keeps_its_meaning() {
    let replies = [
        says([ask("Who should get it?", &[])]),
        says([press("Light"), done("Written.")]),
    ];
    let mut stage = stage(page(), replies);
    let answer = Wish {
        english: Some("My brother".into()),
        spoken: true,
        ..Wish::from("என் தம்பி")
    };
    stage.person.answers = [answer].into();
    stage.play("write a letter");
    let told = stage.told_ai(1);
    contains(&told, "என் தம்பி");
    contains(&told, "(In English: My brother)");
    contains(&told, "(I said this aloud.)");
}

/// Or they answer it again, and those words are lost.
#[test]
fn the_question_leaves_as_soon_as_it_is_answered() {
    let replies = [
        says([ask("What should it be called?", &[])]),
        says([press("Light"), done("Named.")]),
    ];
    let mut stage = stage(page(), replies);
    stage.person.answers = ["Shopping".into()].into();
    stage.play("make a new list");
    let next = &stage.person.scenes[stage.person.answered_at];
    let Scene::Working(progress) = next else {
        panic!("{next:?}")
    };
    assert!(progress.steps.is_empty(), "before the AI thinks");
}

// What an AI does

/// Some models tell what they are about to do, in a reply of its own.
#[test]
fn to_announce_a_step_is_not_to_end() {
    for announced in [
        "Now I will turn the page.",
        "Next, I'll turn the page",
        "Let me turn the page.",
        "I'm going to turn the page now.",
        "Turning the page:",
    ] {
        let replies = [
            says([press("Light")]),
            says([say(announced)]),
            says([press("Next"), done("Turned.")]),
        ];
        let mut stage = stage(page(), replies);
        let report = stage.play("light, next");
        assert_eq!(report.outcome, done_with("Turned."), "{announced}");
        contains(&stage.told_ai(2), "only said what comes next");
    }
    // An answer costs no second request, and whoever insists is believed.
    let replies = [
        says([press("Light")]),
        says([say("They open at nine. Then they will close at five.")]),
    ];
    assert_eq!(stage(page(), replies).play("when").turns, 2);
    let will = || says([say("I will be here.")]);
    let mut stage = stage(page(), [will(), will()]);
    assert_eq!(
        stage.play("say that you will be here").outcome,
        answered("I will be here.")
    );
}

/// "What does it cost?" while openctrl fills in a form. The form stayed half empty, and nobody said so.
#[test]
fn a_question_in_between_does_not_end_the_task() {
    let first = || says([fill("Body", "Hall")]);
    let answers = || says([say("It costs 45 euros.")]);
    let asks = |stage: &mut Stage| {
        stage.person.adds = [vec![], vec![], vec!["what does it cost?".into()]].into();
    };
    let replies = [
        first(),
        answers(),
        says([press("Light"), done("Filled in.")]),
    ];
    let mut form = stage(page(), replies);
    asks(&mut form);
    let report = form.play("fill it in");
    assert_eq!(report.outcome, done_with("It costs 45 euros.\nFilled in."));
    contains(&form.told_ai(2), "still missing");

    // If nothing is missing, nobody reads the answer twice.
    let mut form = stage(page(), [first(), answers(), answers()]);
    asks(&mut form);
    let report = form.play("fill it in");
    assert_eq!(report.outcome, answered("It costs 45 euros."));
    assert_eq!(report.turns, 3);
}

/// A task can take minutes, and the person is waiting for the answer now.
#[test]
fn the_answer_to_a_question_in_between_is_shown_at_once() {
    let replies = [
        says([fill("Body", "Hall")]),
        says([say("It costs 45 euros."), press("Light")]),
        says([press("Light")]),
        says([done("Filled in.")]),
    ];
    let mut form = stage(page(), replies);
    form.person.adds = [vec![], vec![], vec!["what does it cost?".into()]].into();
    form.play("fill it in");
    let shown = |scene: &Scene| match scene {
        Scene::Working(progress) => progress.said.clone(),
        _ => None,
    };
    let said: Vec<_> = form.person.scenes.iter().map(shown).collect();
    let first = said.iter().position(Option::is_some).expect("an answer");
    let answer = Some("It costs 45 euros.".to_owned());
    assert!(said[first..].iter().all(|it| *it == answer), "{said:?}");
    assert!(said.len() - first > 1, "it stays: {said:?}");
}

/// They had read it when they went on, and at the end it would look like the answer to what they said last.
#[test]
fn an_answer_that_they_went_on_from_does_not_come_back() {
    let replies = [
        says([fill("Body", "Hall")]),
        says([say("It costs 45 euros."), press("Light")]),
        says([press("Next")]),
        says([done("Turned.")]),
    ];
    let mut form = stage(page(), replies);
    let price = vec!["what does it cost?".into()];
    let next = vec!["turn the page".into()];
    form.person.adds = [vec![], vec![], price, vec![], next].into();
    let report = form.play("fill it in");
    assert_eq!(report.outcome, done_with("Turned."));
    let last = form
        .person
        .scenes
        .iter()
        .rev()
        .find_map(|scene| match scene {
            Scene::Working(progress) => Some(progress.clone()),
            _ => None,
        });
    let last = last.expect("a scene");
    assert_eq!((&*last.title, last.said), ("turn the page", None));
    // "And divide that by six" can still come after the end.
    let kept = report.for_later.unwrap_or_default();
    contains(&kept, "It costs 45 euros.");
}

/// "What was the price again?" is a new question, also if the answer is the old one.
#[test]
fn an_answer_that_they_ask_for_again_comes_again() {
    let price = "It costs 45 euros.";
    let replies = [
        says([fill("Body", "Hall")]),
        says([say(price), press("Light")]),
        says([press("Next")]),
        says([say(price), fill("Title", "Hall")]),
        says([done("Turned.")]),
    ];
    let mut form = stage(page(), replies);
    let asks = |words: &str| vec![words.into()];
    let first = asks("what does it cost?");
    form.person.adds = [
        vec![],
        vec![],
        first,
        vec![],
        asks("what was the price again?"),
    ]
    .into();
    let report = form.play("fill it in");
    assert_eq!(report.outcome, done_with("It costs 45 euros.\nTurned."));
}

/// What the AI says by itself comes at the end.
#[test]
fn nothing_else_is_shown_during_the_task() {
    let replies = [
        says([say("I see the form."), press("Light")]),
        says([done("Filled in.")]),
    ];
    let mut form = stage(page(), replies);
    form.play("fill it in");
    let said = |scene: &Scene| matches!(scene, Scene::Working(it) if it.said.is_some());
    assert!(!form.person.scenes.iter().any(said));
}

/// "This slot was just taken." The AI wrote "done" before it could read that.
#[test]
fn done_waits_for_a_look_while_the_form_is_still_there() {
    let form = |button| {
        vec![pane(
            2,
            "Notes",
            "Book a table",
            vec![field("Name", ""), button],
        )]
    };
    let taken = || Effect::Add("This slot was just taken");
    let books = |name| says([fill("Name", "Kim"), press(name), done("Booked.")]);
    let stage_with = |button: Thing, name| {
        let sorry = says([say("It was just taken.")]);
        stage(form(button), [books(name), sorry])
    };
    let mut refused = stage_with(button("Confirm", taken()), "Confirm");
    let report = refused.play("book for Kim");
    assert_eq!(report.outcome, answered("It was just taken."));
    let told = refused.told_ai(1);
    contains(&told, "This slot was just taken");
    contains(&told, "still there");

    // Also if a key or a button that needs a yes sent it, and if something harmless came after it.
    let enter = || {
        on("Name", |id| {
            let key = "return".into();
            Action::Key(
                id,
                Keys {
                    key,
                    ..Keys::default()
                },
            )
        })
    };
    for sends in [
        vec![enter()],
        vec![press("Send")],
        vec![press("Confirm"), press("Light")],
    ] {
        let mut reply = says([fill("Name", "Kim")]);
        reply.steps.extend(sends);
        reply.steps.push(done("Booked."));
        let mut panes = form(button("Confirm", taken()));
        panes[0].things.push(button("Send", taken()));
        panes[0].things.push(button("Light", Effect::Switch));
        let mut stage = stage(panes, [reply, says([say("It was just taken.")])]);
        assert_eq!(stage.play("send it for Kim").turns, 2);
    }

    // Whoever has looked is believed, and the person reads nothing about it.
    let same = || says([done("Booked.")]);
    let mut sure = stage(form(button("Confirm", taken())), [books("Confirm"), same()]);
    let report = sure.play("book for Kim");
    assert_eq!((report.outcome, report.turns), (done_with("Booked."), 2));

    // Nothing says that it went wrong: the form is empty or gone, or the button has nothing to do with it.
    let thanks = pane(3, "Notes", "Thank you", vec![text("See you soon")]);
    for (it, name) in [
        (button("Confirm", Effect::Send("Name")), "Confirm"),
        (button("Confirm", Effect::Open(Box::new(thanks))), "Confirm"),
        (button("Confirm", Effect::Remove("Confirm")), "Confirm"),
        (button("Search", taken()), "Search"),
    ] {
        let mut fine = stage_with(it.clone(), name);
        let report = fine.play("book for Kim");
        assert_eq!(
            (report.outcome, report.turns),
            (done_with("Booked."), 1),
            "{it:?}"
        );
    }
    let later: [fn(&mut World); 2] = [
        |w| w.front_mut().things[1].control.enabled = false,
        |w| w.front_mut().things[0].control.value = Some("Next guest".into()),
    ];
    for change in later {
        let mut fine = stage_with(button("Confirm", taken()), "Confirm");
        fine.after(1, Moment::Settle, change);
        assert_eq!(fine.play("book for Kim").turns, 1);
    }
}

/// The page is still loading, and nobody knows what it will say.
#[test]
fn done_waits_for_a_look_while_the_page_is_still_loading() {
    let play = |request, name| {
        let things = vec![
            button("Confirm", Effect::Add("One moment")),
            button("Next", Effect::Add("Two")),
        ];
        let replies = [
            says([press(name), done("Booked.")]),
            says([done("Booked.")]),
        ];
        let mut stage = stage(vec![pane(2, "Notes", "Book a table", things)], replies);
        stage.world.borrow_mut().never_quiet = true;
        let report = stage.play(request);
        assert_eq!(report.outcome, done_with("Booked."));
        report.turns
    };
    assert_eq!(play("book it", "Confirm"), 2);
    assert_eq!(play("book it", "Next"), 2);
    let film = play("show me the next one", "Next");
    assert_eq!(film, 1, "a film that plays is no reason to doubt");
}

/// The person asked for two things, and one of them was found out.
#[test]
fn an_answer_is_shown_also_if_the_rest_goes_wrong() {
    let meeting = "The meeting is at three.";
    let replies = [
        says([say(meeting), press("Light")]),
        says([press("Broken"), done("Written down.")]),
        says([done("Written down.")]),
    ];
    let report = stage(page(), replies).play("when is it, and write it down");
    let Outcome::Said(text) = &report.outcome else {
        panic!("{report:?}")
    };
    contains(text, meeting);

    let nowhere = || press("Nowhere");
    let replies = [
        says([say(meeting), press("Light")]),
        says([nowhere()]),
        says([nowhere()]),
    ];
    let report = stage(page(), replies).play("when is it, and write it down");
    assert!(matches!(report.outcome, Outcome::Stuck(_)), "{report:?}");
    assert_eq!(report.so_far.found_out.as_deref(), Some(meeting));
}

/// "Three guests" are three presses on the same button.
#[test]
fn what_was_passed_over_is_not_taken_for_done() {
    let ha = || types("Body", "ha");
    let replies = [
        makes_no_sense([ha()], "Step 2 is not known."),
        says([ha(), ha(), done("Three times.")]),
        says([ha(), done("Three times.")]),
    ];
    let mut stage = stage(page(), replies);
    assert_eq!(
        stage.play("write ha three times").outcome,
        done_with("Three times.")
    );
    assert_eq!(stage.value("Body"), "hahaha");
    contains(&stage.told_ai(2), "passed over");
}

/// Each of these replies did something.
#[test]
fn a_slip_in_every_reply_does_not_end_a_task_that_moves_on() {
    let replies = [
        makes_no_sense([press("Light")], "Step 2 is not known."),
        makes_no_sense([types("Body", "a")], "Step 2 is not known."),
        makes_no_sense([types("Body", "b")], "Step 2 is not known."),
        says([press("Next"), done("Ready.")]),
    ];
    let mut stage = stage(page(), replies);
    let words = "all of it, and then go on";
    assert_eq!(stage.play(words).outcome, done_with("Ready."));
}

/// Some web editors never show their text to other apps, so typing ends after the first few letters.
#[test]
fn what_may_be_there_only_in_part_is_asked_and_told_that_way() {
    let replies = [
        says([types("Body", "a long letter to Sam")]),
        says([done("Written.")]),
    ];
    let mut stage = stage(page(), replies);
    stage.world.borrow_mut().reports = vec![Trouble::Unclear];
    stage.play("write a letter to Sam");
    contains(&stage.person.questions[0], "Is all of it there?");
    contains(&stage.told_ai(1), "ended after the first part");
    contains_not(&stage.told_ai(1), "read_text");
}

/// The list shows only the beginning of it, and an AI that looks there writes the same part once more.
#[test]
fn whoever_looks_for_the_end_of_a_long_text_hears_how_to_read_it() {
    let long = "All night the wind pulled at the door. ".repeat(20).leak();
    let replies = [says([types("Body", long)]), says([done("Written.")])];
    let mut stage = stage(page(), replies);
    stage.world.borrow_mut().reports = vec![Trouble::Unclear];
    stage.play("write a letter to Sam");
    contains(&stage.told_ai(1), "ended after the first part");
    contains(&stage.told_ai(1), "read_text");
}

/// No window shows what was copied.
#[test]
fn to_copy_and_to_save_change_nothing_that_can_be_seen() {
    let keys = |key: &str| {
        let key = Keys {
            key: key.into(),
            main: true,
            ..Keys::default()
        };
        on("Body", move |id: ControlId| Action::Key(id, key.clone()))
    };
    for key in ["c", "s"] {
        let mut stage: Stage = stage(page(), [says([keys(key), done("Ready.")])]);
        let report = stage.play("copy this, or save it");
        assert_eq!(report.outcome, done_with("Ready."), "{key}");
        assert_eq!(report.turns, 1);
    }
}

/// Then the old one is still there. It may be a password, and the next step pastes it into a mail.
#[test]
fn the_ai_hears_that_nothing_was_copied() {
    let with = |key: &str, shift: bool| {
        let key = Keys {
            key: key.into(),
            main: true,
            shift,
            ..Keys::default()
        };
        on("Body", move |id: ControlId| Action::Key(id, key.clone()))
    };
    let keys = |key: &str| with(key, false);
    let menu = |name: &'static str| step(Step::Do(Action::Menu(vec!["Edit".into(), name.into()])));
    let play = |cue: Cue, counts: bool, copied_at: Option<Moment>| {
        let then = says([done("I could not copy it.")]);
        let mut stage: Stage = stage(
            page(),
            [says([cue, press("Light"), done("It is on.")]), then],
        );
        stage.world.borrow_mut().copies = counts.then_some(7);
        if let Some(moment) = copied_at {
            stage.at(moment, |world| world.copies = Some(8));
        }
        let has_ended = stage.play("copy this and switch on the light").turns > 1;
        let goes_on = stage
            .inputs()
            .iter()
            .any(|it| it.starts_with("Press Light"));
        assert_eq!(goes_on, !has_ended);
        if has_ended {
            contains(&stage.told_ai(1), "nothing new came onto the clipboard");
            contains(&stage.told_ai(1), "do not paste that");
        }
        goes_on
    };
    for cue in [keys("c"), keys("x"), menu("Copy"), menu("Cut")] {
        assert!(!play(cue, true, None));
    }
    for cue in [keys("c"), menu("Copy")] {
        assert!(play(cue, false, None), "nobody can tell");
    }
    for moment in [Moment::Act, Moment::Settle] {
        assert!(play(keys("c"), true, Some(moment)), "{moment:?}");
    }
    // They copy nothing yet, or nothing at all.
    for cue in [
        keys("s"),
        with("c", true),
        menu("Copy to Folder\u{2026}"),
        menu("Copy Link"),
    ] {
        assert!(play(cue, true, None));
    }
}
