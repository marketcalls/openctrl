use super::*;
use crate::action::{Action, Click, Dial, Keys, Position};
use crate::ai::Step;
use crate::safety::{Rules, Told};
use crate::screen::{Control, ControlId, Desktop, Look, Role, Target, Trouble, Window, WindowId};
use crate::sketch::{Board, Sketch};
use crate::task::fake::*;
use crate::task::stage::{Stage, stage};
use crate::task::{Outcome, Report, Rest};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

pub(super) fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

/// A light, a name, and a list with a button in every row.
pub(super) fn page() -> Vec<Pane> {
    let next = pane(3, "Notes", "Details", vec![field("Title", "")]);
    let things = vec![
        light("off"),
        field("Name", ""),
        button("Details", Effect::Open(Box::new(next))),
        button("Broken", Effect::Nothing),
        button("Delete", Effect::RemoveRow("Old offer")).in_row("Old offer"),
        button("Delete", Effect::RemoveRow("Trip")).in_row("Trip"),
    ];
    vec![pane(2, "Notes", "First", things)]
}

pub(super) fn light(state: &str) -> Thing {
    let mut light = thing(Role::Switch, "Light", Effect::Switch);
    light.control.value = Some(state.into());
    light
}

pub(super) fn press_in(row: &'static str, name: &'static str) -> Cue {
    Box::new(move |look: &Look| {
        let here = |c: &&crate::screen::Control| c.name == name && c.row.as_deref() == Some(row);
        let control = look.controls.iter().find(here);
        Step::Do(Action::Press(control.map_or(ControlId(9), |c| c.id)))
    })
}

/// Through the AI. The person says yes to everything.
pub(super) fn by_ai<const N: usize>(
    words: &str,
    panes: Vec<Pane>,
    replies: [Says; N],
) -> (Stage, Report) {
    let mut stage = stage(panes, replies);
    stage.person.yes = [true; 9].into();
    let report = stage.play(words);
    (stage, report)
}

pub(super) const LIGHT: &str = "Turn on the light and set the name to hall";

pub(super) fn light_and_name() -> [Says; 1] {
    [says([
        press("Light"),
        fill("Name", "hall"),
        done("It is on."),
    ])]
}

/// After it worked through the AI as often as this.
fn after<const N: usize>(
    times: usize,
    words: &str,
    panes: impl Fn() -> Vec<Pane>,
    replies: impl Fn() -> [Says; N],
) -> Memory {
    let mut memory = Memory::default();
    for time in 0..times {
        let (_, report) = by_ai(words, panes(), replies());
        assert!(
            matches!(report.outcome, Outcome::Done(_)),
            "{:?}",
            report.outcome
        );
        memory.learn(&report, at(time as u64));
    }
    memory
}

fn requests(memory: &Memory) -> Vec<&str> {
    memory.tasks().map(Task::words).collect()
}

// Only tasks whose content is fixed

#[test]
fn a_task_with_fixed_content_is_saved_after_it_worked_twice() {
    let once = after(1, LIGHT, page, light_and_name);
    assert!(once.find(LIGHT).is_none());
    assert_eq!(requests(&once), [""; 0], "seen once is not saved");
    let twice = after(2, LIGHT, page, light_and_name);
    let task = twice.find(LIGHT).expect("a saved task");
    assert_eq!(
        (task.words(), task.steps(), task.last_used()),
        (LIGHT, 2, at(1))
    );
    assert_eq!(requests(&twice), [LIGHT]);
}

/// Without an AI, nobody knows what to draw today, and they would miss it.
#[test]
fn a_task_with_a_drawing_is_not_saved() {
    let draws = || {
        let board = Board {
            title: "The light".into(),
            ..Board::default()
        };
        let board = Some(board);
        let marks = vec![];
        let draw = step(Step::Show(Sketch { marks, board }));
        [says([
            press("Light"),
            fill("Name", "hall"),
            draw,
            done("It is on."),
        ])]
    };
    assert!(after(2, LIGHT, page, draws).find(LIGHT).is_none());
}

/// It looks for the window that it goes to in the newest list, and no AI looks again.
#[test]
fn a_saved_task_knows_all_windows_after_every_step() {
    let memory = after(2, LIGHT, page, light_and_name);
    let mut stage = stage(page(), []);
    let played = stage.again(memory.find(LIGHT).unwrap());
    assert!(matches!(played, Played::Ended(_)));
    let world = stage.world.borrow();
    assert!(world.looks.len() > 2);
    assert_eq!(world.looked_around as usize, world.looks.len());
}

/// "Change it back" works after a saved task as well.
#[test]
fn a_saved_task_says_what_stood_in_a_field_before() {
    let named = || {
        let mut panes = page();
        panes[0].things[1] = field("Name", "attic");
        panes
    };
    let memory = after(2, LIGHT, named, light_and_name);
    let Played::Ended(report) = stage(named(), []).again(memory.find(LIGHT).unwrap()) else {
        panic!("it needs the AI");
    };
    assert_eq!(report.so_far.was, ["Name: attic"]);
}

#[test]
fn everything_that_was_typed_has_to_be_named_in_the_request() {
    let words = "Turn on the light and enter a good name";
    let memory = after(2, words, page, light_and_name);
    assert!(memory.find(words).is_none());
}

#[test]
fn everything_that_was_chosen_has_to_be_named_in_the_request() {
    let delete = || [says([press_in("Old offer", "Delete"), done("Gone.")])];
    let named = "Delete the draft called Old offer";
    assert!(after(2, named, page, delete).find(named).is_some());
    for words in [
        "Delete the draft with the offer",
        "Delete the draft",
        "Delete the old draft",
    ] {
        assert!(
            after(2, words, page, delete).find(words).is_none(),
            "{words}"
        );
    }
}

/// Nobody said which file, and tomorrow another one can be selected.
#[test]
fn what_a_command_applies_to_has_to_be_named_in_the_request() {
    let files = || {
        let note = pane(3, "Files", "New note", vec![field("Title", "")]);
        let things = vec![
            text("plan.txt").in_row("plan.txt"),
            button("Delete", Effect::RemoveRow("plan.txt")),
            button("New note", Effect::Open(Box::new(note))),
        ];
        vec![pane(2, "Files", "Work", things)]
    };
    let with = |replies: Vec<Says>, selected: &[&str]| {
        let mut stage = stage(files(), []);
        *stage.ai.replies.borrow_mut() = replies.into_iter().collect();
        stage.person.yes = [true; 9].into();
        let selected = selected.iter().map(|name| (*name).into());
        stage.world.borrow_mut().selected = selected.collect();
        stage
    };
    let learned = |words: &str, name: &'static str, selected: &[&str]| {
        let mut memory = Memory::default();
        for _ in 0..2 {
            let mut stage = with(vec![says([press(name), done("Done.")])], selected);
            memory.learn(&stage.play(words), at(1));
        }
        memory.find(words).cloned()
    };
    let screenshot = "Delete the screenshot";
    assert!(learned(screenshot, "Delete", &["Screenshot 2026-12-28.png"]).is_none());
    let words = "Delete plan.txt";
    for selected in [&["plan.txt", ""][..], &["plan.txt", "contract.pdf"]] {
        assert!(learned(words, "Delete", selected).is_none(), "{selected:?}");
    }
    let task = learned(words, "Delete", &["plan.txt"]).expect("a saved task");
    let mut same = with(vec![], &["plan.txt"]);
    assert!(matches!(same.again(&task), Played::Ended(_)));
    let mut other = with(vec![], &["contract.pdf"]);
    assert!(matches!(other.again(&task), Played::NeedsAi(_)));
    assert_eq!(other.inputs(), [""; 0]);

    // This one does nothing with what is selected.
    let task = learned("Make a new note", "New note", &["Shopping list"]);
    let mut other = with(vec![], &["Letter"]);
    let task = task.expect("a saved task");
    assert!(matches!(other.again(&task), Played::Ended(_)));
}

/// That is how most people say it.
#[test]
fn a_polite_request_is_saved_too() {
    for words in [
        "Can you turn on the light and set the name to hall?",
        "Okay, turn on the light and set the name to hall",
    ] {
        let memory = after(2, words, page, light_and_name);
        assert!(memory.find(words).is_some(), "{words}");
    }
}

#[test]
fn a_message_is_not_named_by_its_sender() {
    let inbox = || {
        let next = pane(3, "Mail", "Lunch?", vec![text("At one?")]);
        let from = thing(Role::Cell, "Sam", Effect::Open(Box::new(next)));
        vec![pane(
            2,
            "Mail",
            "Inbox",
            vec![from.in_row("Sam Lunch? 10:42")],
        )]
    };
    let words = "Open the message from Sam";
    let replies = || [says([press("Sam"), done("Open.")])];
    assert!(after(2, words, inbox, replies).find(words).is_none());
}

#[test]
fn a_request_with_words_that_change_their_meaning_is_not_saved() {
    let words = "Turn on this light and set the name to hall";
    assert!(after(2, words, page, light_and_name).find(words).is_none());
}

#[test]
fn a_name_that_may_be_a_person_or_a_message_has_to_be_named_too() {
    let chat = |name: &'static str| {
        move || {
            let next = pane(3, "Chat", name, vec![field("Message", "")]);
            let person = button(name, Effect::Open(Box::new(next)));
            vec![pane(2, "Chat", "Chats", vec![person])]
        }
    };
    let words = "Open the chat with Sam";
    let sam = || [says([press("Sam"), done("Open.")])];
    assert!(after(2, words, chat("Sam"), sam).find(words).is_some());
    let miller = || [says([press("Sam Miller"), done("Open.")])];
    let memory = after(2, words, chat("Sam Miller"), miller);
    assert!(memory.find(words).is_none());
    // It could be a button of the app, but also somebody.
    let words = "Open the chat with the team";
    let mark = || [says([press("Mark"), done("Open.")])];
    assert!(after(2, words, chat("Mark"), mark).find(words).is_none());
}

// After it worked twice

#[test]
fn a_run_with_a_failed_step_does_not_count() {
    let mut memory = Memory::default();
    for _ in 0..3 {
        let replies = [
            says([press("Nowhere")]),
            says([press("Light"), fill("Name", "hall"), done("On.")]),
        ];
        let (_, report) = by_ai(LIGHT, page(), replies);
        assert!(matches!(report.outcome, Outcome::Done(_)));
        memory.learn(&report, at(1));
    }
    assert!(memory.find(LIGHT).is_none());
    // It also takes back what was seen before.
    let mut memory = after(1, LIGHT, page, light_and_name);
    let failed = [
        says([press("Nowhere")]),
        light_and_name().into_iter().next().unwrap(),
    ];
    memory.learn(&by_ai(LIGHT, page(), failed).1, at(2));
    memory.learn(&by_ai(LIGHT, page(), light_and_name()).1, at(3));
    assert!(memory.find(LIGHT).is_none());
}

#[test]
fn a_run_whose_end_was_in_doubt_does_not_count() {
    let words = "Turn on the light";
    // The AI only insists after it heard that a dialog opened.
    let sorry = || dialog(8, "Notes", "Sorry", vec![button("OK", Effect::Close)]);
    let world = move || {
        let mut world = page();
        world[0].things[0].effect = Effect::Open(Box::new(sorry()));
        world
    };
    let replies = || [says([press("Light"), done("On.")]), says([done("On.")])];
    assert!(after(2, words, world, replies).find(words).is_none());
}

#[test]
fn a_step_that_nobody_could_see_working_does_not_count() {
    let words = "Turn on the light and press Broken";
    let replies = || [says([press("Broken"), press("Light"), done("On.")])];
    assert!(after(2, words, page, replies).find(words).is_none());
}

#[test]
fn two_different_ways_are_not_the_same_task() {
    let the_other_way = || {
        [says([
            fill("Name", "hall"),
            press("Light"),
            done("It is on."),
        ])]
    };
    let mut memory = after(1, LIGHT, page, light_and_name);
    memory.learn(&by_ai(LIGHT, page(), the_other_way()).1, at(2));
    assert!(memory.find(LIGHT).is_none());
    memory.learn(&by_ai(LIGHT, page(), the_other_way()).1, at(3));
    assert!(memory.find(LIGHT).is_some(), "now this way worked twice");
}

#[test]
fn stop_a_no_and_a_correction_forget_the_task() {
    let taught = || after(2, LIGHT, page, light_and_name);
    let mut memory = taught();
    let mut stopped = stage(page(), light_and_name());
    stopped.at(Moment::Settle, |w| w.signal.stop());
    assert!(memory.learn(&stopped.play(LIGHT), at(3)));
    assert!(memory.find(LIGHT).is_none());

    let mut memory = taught();
    let delete = || press_in("Trip", "Delete");
    let ends = says([done("It stays.")]);
    let mut refused = stage(page(), [says([delete()]), says([delete()]), ends]);
    memory.learn(&refused.play(LIGHT), at(3));
    assert_eq!(refused.person.questions.len(), 1);
    assert!(memory.find(LIGHT).is_none());

    let mut memory = taught();
    let [first] = light_and_name();
    let mut corrected = stage(
        page(),
        [first, says([fill("Name", "attic"), done("Attic.")])],
    );
    corrected.person.adds = [vec![], vec!["no, attic".into()]].into();
    memory.learn(&corrected.play(LIGHT), at(3));
    assert!(memory.find(LIGHT).is_none());
}

#[test]
fn what_was_undone_or_shall_be_done_afresh_is_forgotten() {
    let mut memory = after(2, LIGHT, page, light_and_name);
    assert!(memory.forget(&format!(" {LIGHT} ")));
    assert!(memory.find(LIGHT).is_none());
    assert!(!memory.forget(LIGHT), "there is nothing left");

    let mut once = after(1, LIGHT, page, light_and_name);
    assert!(once.forget(LIGHT));
    once.learn(&by_ai(LIGHT, page(), light_and_name()).1, at(2));
    assert!(once.find(LIGHT).is_none(), "the first time does not count");
}

// Only the same text

#[test]
fn only_exactly_the_same_text_counts() {
    let words = "Set the name to 1.50";
    let replies = || [says([fill("Name", "1.50"), done("Set.")])];
    let memory = after(2, words, page, replies);
    assert!(memory.find(&format!("  {words}\n")).is_some());
    for other in [
        "Set the name to 150",
        "Set the name to 1.5",
        "set the name to 1.50",
        "Set the  name to 1.50",
        "Set the name to 1.50.",
        "Set the name to",
    ] {
        assert!(memory.find(other).is_none(), "{other}");
    }
}

// Never saved

#[test]
fn answers_and_what_was_read_or_asked_are_never_saved() {
    let on = |name| on(name, Action::ReadText);
    let say = || step(Step::Say("It is a light.".into()));
    let ask = || step(Step::Ask("Which light?".into(), vec![]));
    for replies in [
        [
            says([press("Light"), say(), fill("Name", "hall"), done("On.")]),
            says([]),
        ],
        [
            says([
                on("Light"),
                press("Light"),
                fill("Name", "hall"),
                done("On."),
            ]),
            says([]),
        ],
        [
            says([press("Light"), ask()]),
            says([fill("Name", "hall"), done("On.")]),
        ],
    ] {
        let mut stage = stage(page(), replies);
        stage.person.answers = ["The first".into()].into();
        let report = stage.play(LIGHT);
        assert!(matches!(report.outcome, Outcome::Done(_)), "{report:?}");
        let mut memory = Memory::default();
        assert!(!memory.learn(&report, at(1)), "not even as seen once");
    }
}

/// The light is turned on, with something else before it.
fn recorded(before: impl FnOnce(&mut Record, &mut Look, &mut Target)) -> bool {
    let mut record = Record::new(Some(LIGHT));
    let world = stage(page(), []).world;
    let mut look = FakeDesktop(world).look(false).expect("a look");
    let window = look.window.clone().expect("a window");
    let light = look.controls[0].clone();
    let mut target = Target {
        app: window.app.clone(),
        window: Some(window),
        control: Some(light.clone()),
        ..Target::default()
    };
    record.see(Some(&look));
    before(&mut record, &mut look, &mut target);
    record.begin(&Action::Press(light.id), &target, &look, false, false);
    look.controls[0].value = Some("on".into());
    record.see(Some(&look));
    record.end(true);
    record.way().is_some()
}

/// Neither a place in a picture nor a place on the screen means the same tomorrow.
#[test]
fn a_task_that_clicked_at_a_place_or_moved_a_window_is_never_saved() {
    assert!(recorded(|_, _, _| {}));
    for other in [
        Action::ClickAt {
            x: 4.0,
            y: 7.0,
            how: Click::Once,
        },
        Action::DragAt {
            from: (4.0, 7.0),
            to: (9.0, 7.0),
        },
        Action::ReadText(ControlId(0)),
        Action::Arrange(WindowId(2), Position::Minimized),
    ] {
        assert!(!recorded(|record, look, target| {
            record.begin(&other, target, look, false, false);
            record.see(Some(look));
        }));
    }
}

/// What the list is called does not matter, only what the key does something with. Tomorrow another file can be selected.
#[test]
fn a_key_in_a_list_is_saved_only_if_the_request_names_what_is_selected() {
    let with = |role: Role, name: &str, selected: &[&str]| {
        recorded(|record, look, target| {
            let list = Control {
                id: ControlId(90),
                role,
                name: name.into(),
                enabled: true,
                ..Control::default()
            };
            look.controls.push(list.clone());
            let target = Target {
                control: Some(list),
                selected: selected.iter().map(|name| (*name).into()).collect(),
                ..target.clone()
            };
            let keys = Keys {
                key: "return".into(),
                ..Keys::default()
            };
            let key = Action::Key(ControlId(90), keys);
            record.begin(&key, &target, look, false, false);
            record.see(Some(look));
        })
    };
    for role in [Role::List, Role::Table] {
        assert!(with(role, "icon view", &["hall"]));
        // Many apps do not say what is selected in them.
        assert!(!with(role, "icon view", &[]));
        assert!(!with(role, "icon view", &["letter.txt"]));
        assert!(!with(role, "icon view", &["hall", "letter.txt"]));
        assert!(with(role, "Light", &[]), "the request names the list");
    }
    assert!(with(Role::TextField, "File name", &[]), "a field");
}

/// Without an AI nobody would notice that the number is another one.
#[test]
fn a_task_with_a_field_that_changed_the_text_is_never_saved() {
    let mut stage = stage(
        page(),
        [
            says([fill("Name", "hall"), done("Set.")]),
            says([done("It is set.")]),
        ],
    );
    stage.world.borrow_mut().takes = Some(|text| text.chars().take(3).collect());
    let report = stage.play("Set the name to hall");
    assert!(matches!(report.outcome, Outcome::Done(_)), "{report:?}");
    let mut memory = Memory::default();
    assert!(!memory.learn(&report, at(1)), "not even as seen once");
}

#[test]
fn a_step_that_did_not_go_where_the_ai_saw_it_going_is_never_saved() {
    let window = |target: &mut Target| target.window.take().unwrap_or_default();
    assert!(!recorded(|_, _, target| {
        target.window = Some(Window {
            title: "Second".into(),
            ..window(target)
        });
    }));
    assert!(!recorded(|_, _, target| target.window = None));
    assert!(!recorded(|record, _, _| record.see(None)));
}

#[test]
fn a_moment_in_which_openctrl_saw_nothing_is_never_saved() {
    let first = |moment_of_nothing: bool| {
        recorded(|record, look, target| {
            let name = look.controls[1].clone();
            let fill = Action::SetValue(name.id, "hall".into());
            let target = Target {
                control: Some(name),
                ..target.clone()
            };
            record.begin(&fill, &target, look, false, false);
            look.controls[1].value = Some("hall".into());
            if moment_of_nothing {
                record.see(None);
            }
            record.see(Some(look));
        })
    };
    assert!(first(false));
    assert!(!first(true));
}

/// The key goes to a field, but what it presses is a button.
#[test]
fn a_key_that_pastes_through_a_button_is_never_saved() {
    let paste = |target: &mut Target| {
        let light = target.control.clone().unwrap_or_default();
        target.pressed_by_key = Some(crate::screen::Control {
            name: "Paste".into(),
            ..light
        });
    };
    assert!(!recorded(|_, _, target| paste(target)));
    assert!(!recorded(
        |_, _, target| target.menu_item = vec!["Paste and go".into()]
    ));
}

/// "Write hall into the name" can be about the text that is marked, and nobody said so.
#[test]
fn a_task_that_began_with_something_selected_is_never_saved() {
    let mut memory = Memory::default();
    for _ in 0..3 {
        let mut stage = stage(page(), light_and_name());
        stage.world.borrow_mut().selection = Some("a whole chapter".into());
        memory.learn(&stage.play(LIGHT), at(1));
    }
    assert!(memory.find(LIGHT).is_none());
}

#[test]
fn a_task_that_touched_a_password_field_is_never_saved() {
    for secret in [
        thing(Role::PasswordField, "Password", Effect::Nothing),
        thing(Role::PasswordField, "", Effect::Nothing),
    ] {
        let sign_in = move || {
            let things = vec![field("User", ""), secret.clone(), light("off")];
            vec![pane(2, "Shop", "Sign in", things)]
        };
        let words = "Set the user to sam";
        let replies = || [says([fill("User", "sam"), done("Set.")])];
        assert!(after(2, words, sign_in, replies).find(words).is_none());
    }
    let words = "Enter 4711 as the pin";
    let pin = || vec![pane(2, "Shop", "Sign in", vec![field("PIN", "")])];
    let replies = || [says([fill("PIN", "4711"), done("Set.")])];
    let mut memory = Memory::default();
    for _ in 0..2 {
        memory.learn(&by_ai(words, pin(), replies()).1, at(1));
    }
    assert!(memory.find(words).is_none());
}

#[test]
fn a_task_with_anything_masked_in_it_is_never_saved() {
    let card = "4111 1111 1111 1111";
    let words = format!("Set the name to {card}");
    let fill_in = || [says([fill("Name", "HIDDEN_CARD"), done("Set.")])];
    let (stage, report) = by_ai(&words, page(), fill_in());
    assert_eq!(stage.value("Name"), card);
    assert!(!Memory::default().learn(&report, at(1)));

    // Also if it only stood on the screen.
    let world = || {
        let mut world = page();
        world[0].things.push(field("One-time code", "483920"));
        world
    };
    assert!(after(2, LIGHT, world, light_and_name).find(LIGHT).is_none());
}

#[test]
fn a_control_that_cannot_be_told_from_another_one_is_not_remembered() {
    let words = "Open Details";
    let two = || {
        let mut world = page();
        let twin = button("Details", Effect::Nothing);
        world[0].things.push(twin);
        world
    };
    let replies = || [says([press("Details"), done("Open.")])];
    assert!(after(2, words, page, replies).find(words).is_some());
    assert!(after(2, words, two, replies).find(words).is_none());
}

#[test]
fn what_a_coding_agent_did_is_not_saved() {
    let mut stage = stage(page(), light_and_name());
    let report = stage.with(|worker| worker.work(Default::default()));
    assert!(!Memory::default().learn(&report, at(1)));
}

#[test]
fn a_step_that_may_not_have_worked_is_not_remembered() {
    for trouble in [Trouble::Unclear, Trouble::NoAnswer] {
        let mut memory = Memory::default();
        for _ in 0..2 {
            let mut stage = stage(
                vec![chat()],
                [
                    says([fill("Message", "hi"), press("Send")]),
                    says([done("Sent.")]),
                ],
            );
            let then = trouble.clone();
            stage.after(1, Moment::Act, |w| w.reports.push(then));
            stage.person.answers = ["Yes, it worked".into()].into();
            memory.learn(&stage.play("send hi to Sam"), at(1));
        }
        assert!(memory.find("send hi to Sam").is_none(), "{trouble:?}");
    }
}

// The memory

#[test]
fn everything_comes_back_as_it_was_written() {
    let mut memory = after(2, LIGHT, page, light_and_name);
    let words = "Open Notes and set the title to plan";
    let replies = || {
        [
            says([opens("Notes"), press("Details")]),
            says([fill("Title", "plan"), done("Named.")]),
        ]
    };
    memory.learn(&by_ai(words, page(), replies()).1, at(5));
    let file = memory.write();
    let mut again = Memory::read(&file);
    assert_eq!(again.write(), file);
    assert!(again.find(LIGHT).is_some());
    assert!(again.find(words).is_none());
    again.learn(&by_ai(words, page(), replies()).1, at(6));
    assert!(again.find(words).is_some(), "seen once also counts later");
}

#[test]
fn a_damaged_or_unknown_file_is_an_empty_memory() {
    let file = after(2, LIGHT, page, light_and_name).write();
    let damaged = [
        String::new(),
        "{}".into(),
        "[]".into(),
        "\0\0\0".into(),
        file[..file.len() / 2].into(),
        file.replace("\"version\":1", "\"version\":2"),
        file.replacen('{', "{\"more\":1,", 1),
        file.replace("\"press\"", "\"something_new\""),
    ];
    for text in damaged {
        assert_ne!(text, file);
        let memory = Memory::read(&text);
        assert_eq!(memory.tasks().count(), 0, "{text}");
        assert_eq!(memory.write(), Memory::default().write(), "{text}");
    }
}

/// Whatever stands in the file, nothing runs that could not have been saved.
#[test]
fn a_task_that_somebody_changed_in_the_file_is_not_read() {
    let file = after(2, LIGHT, page, light_and_name).write();
    assert_eq!(Memory::read(&file).tasks().count(), 1);
    for (from, to) in [
        ("\"hall\"", "\"cellar\""),
        ("set the name to hall", "do it to hall"),
        ("\"switch\"", "\"password_field\""),
        ("\"Light\"", "\"Sam Miller\""),
    ] {
        let changed = file.replace(from, to);
        assert_ne!(changed, file, "{from}");
        assert_eq!(Memory::read(&changed).tasks().count(), 0, "{from}");
    }
}

#[test]
fn the_file_holds_nothing_of_the_screen_that_no_step_needs() {
    let world = || {
        let mut world = page();
        world[0].things.push(text("A letter from Kim"));
        world[0].window.title = "Private plans".into();
        world
    };
    let file = after(2, LIGHT, world, light_and_name).write();
    for text in ["Kim", "Private", "Old offer", "Broken"] {
        assert!(!file.contains(text), "{text} in {file}");
    }
    let debug = format!("{:?}", by_ai(LIGHT, world(), light_and_name()).1);
    for text in ["hall", "Light", "Kim"] {
        assert!(!debug.contains(text), "{text} in {debug}");
    }
}

#[test]
fn one_task_or_all_can_be_deleted() {
    let mut memory = after(2, LIGHT, page, light_and_name);
    let words = "Open Details";
    let details = || [says([press("Details"), done("Open.")])];
    for time in [5, 6] {
        memory.learn(&by_ai(words, page(), details()).1, at(time));
    }
    assert_eq!(requests(&memory), [words, LIGHT], "the newest first");
    let mut one = memory.clone();
    assert!(one.forget(LIGHT));
    assert_eq!(requests(&one), [words]);
    memory.forget_all();
    assert_eq!(memory.write(), Memory::default().write());
}

#[test]
fn the_memory_does_not_grow_forever() {
    let mut memory = Memory::default();
    let words = |number: usize| format!("Set the name to a{number}");
    for number in 0..MOST + 5 {
        for time in 0..2 {
            let name = format!("a{number}");
            let set = move |id| Action::SetValue(id, name.clone());
            let replies = [says([on("Name", set), done("Set.")])];
            let report = by_ai(&words(number), page(), replies).1;
            memory.learn(&report, at((number * 2 + time) as u64));
        }
    }
    assert_eq!(memory.tasks().count(), MOST);
    assert!(memory.find(&words(0)).is_none(), "the oldest one is gone");
    assert!(memory.find(&words(MOST + 4)).is_some());
}

// Playing it

fn saved(memory: &Memory, words: &str) -> Task {
    memory.find(words).expect("a saved task").clone()
}

fn light_task() -> Task {
    saved(&after(2, LIGHT, page, light_and_name), LIGHT)
}

/// Without any AI. The person says yes to everything.
fn play(task: &Task, panes: Vec<Pane>) -> (Stage, Played) {
    let mut stage = stage(panes, []);
    stage.person.yes = [true; 9].into();
    let played = stage.again(task);
    assert_eq!(stage.requests(), 0);
    (stage, played)
}

#[track_caller]
fn ended(played: Played) -> Report {
    match played {
        Played::Ended(report) => *report,
        Played::NeedsAi(_) => panic!("the AI had to take over"),
    }
}

#[track_caller]
fn rest(played: Played) -> Rest {
    match played {
        Played::Ended(report) => panic!("{report:?}"),
        Played::NeedsAi(rest) => *rest,
    }
}

/// What the AI gets to hear when it takes over, and everything that was done in the end.
fn goes_on<const N: usize>(stage: &mut Stage, played: Played, replies: [Says; N]) -> Report {
    *stage.ai.replies.borrow_mut() = replies.into_iter().collect();
    let rest = rest(played);
    stage.with(|worker| worker.go_on(rest))
}

#[test]
fn a_saved_task_runs_without_any_ai() {
    let (stage, played) = play(&light_task(), page());
    let report = ended(played);
    assert!(matches!(report.outcome, Outcome::Done(_)), "{report:?}");
    assert_eq!(report.turns, 0);
    let (by_ai, _) = by_ai(LIGHT, page(), light_and_name());
    assert_eq!(stage.world.borrow().touched, by_ai.world.borrow().touched);
    assert_eq!(
        (stage.value("Light"), stage.value("Name")),
        ("on".into(), "hall".into())
    );
    assert!(stage.scenes().contains(&"Pressing Light".to_owned()));
}

#[test]
fn a_task_through_several_windows_and_apps_runs_without_any_ai() {
    let words = "Open Notes, go to Details and set the title to plan";
    let world = || vec![pane(5, "Files", "Papers", vec![])];
    let replies = || {
        [
            says([opens("Notes")]),
            says([press("Details")]),
            says([fill("Title", "plan"), done("Named.")]),
        ]
    };
    let mut memory = Memory::default();
    for _ in 0..2 {
        let mut stage = stage(world(), replies());
        stage.world.borrow_mut().apps = page();
        memory.learn(&stage.play(words), at(1));
    }
    let mut stage = stage(world(), []);
    stage.world.borrow_mut().apps = page();
    ended(stage.again(&saved(&memory, words)));
    assert_eq!(stage.value("Title"), "plan");
}

/// While they are still speaking, openctrl can open what they named first.
#[test]
fn what_was_opened_early_belongs_to_the_task_and_is_not_opened_twice() {
    let words = "Open Notes, go to Details and set the title to plan";
    let open = || vec![Action::OpenApp("Notes".into())];
    let papers = || pane(5, "Files", "Papers", vec![]);
    let there = || [vec![papers()], page()].concat();
    let mut memory = Memory::default();
    for _ in 0..2 {
        let replies = [
            says([press("Details")]),
            says([fill("Title", "plan"), done("Named.")]),
        ];
        let mut stage = stage(there(), replies);
        stage.world.borrow_mut().apps = page();
        let mut rest = Rest::new(Told {
            words: Some(words.into()),
            ..Told::default()
        });
        rest.has_opened(open());
        memory.learn(&stage.with(|worker| worker.go_on(rest)), at(1));
    }
    let task = saved(&memory, words);
    assert_eq!(task.after_opening(&open()).steps() + 1, task.steps());
    let opened = |stage: &Stage| {
        let inputs = stage.inputs();
        inputs.iter().filter(|it| it.starts_with("Open ")).count()
    };
    for (task, panes, times) in [
        (task.clone(), vec![papers()], 1),
        (task.after_opening(&open()), there(), 0),
        // Something else was opened, so that does not count.
        (
            task.after_opening(&[Action::OpenApp("Files".into())]),
            vec![papers()],
            1,
        ),
    ] {
        let mut stage = stage(panes, []);
        stage.world.borrow_mut().apps = page();
        ended(stage.again(&task));
        assert_eq!(
            (stage.value("Title").as_str(), opened(&stage)),
            ("plan", times)
        );
    }
}

/// A list of files with a date in every row, as file managers show it.
pub(super) fn files(day: &'static str) -> Vec<Pane> {
    let old = "draft-notes.txt";
    let ok = button("OK", Effect::Rename(old));
    let rename = dialog(6, "Files", "Rename", vec![field("New name", old), ok]);
    let file = |name: &str| {
        let row = format!("{name} 14 KB {day}");
        thing(Role::Cell, name, Effect::Nothing).in_row(&row)
    };
    let things = vec![
        file(old),
        file("letter.txt"),
        button("Rename", Effect::Open(Box::new(rename))),
    ];
    vec![pane(5, "Files", "Papers", things)]
}

pub(super) const RENAME: &str = "Rename draft-notes.txt to meeting-notes.txt";

pub(super) fn rename() -> [Says; 2] {
    [
        says([press("Rename")]),
        says([
            fill("New name", "meeting-notes.txt"),
            press("OK"),
            done("Renamed."),
        ]),
    ]
}

#[test]
fn a_file_is_renamed_without_the_ai_also_on_another_day() {
    let mut memory = Memory::default();
    for day in ["Monday", "Tuesday"] {
        memory.learn(&by_ai(RENAME, files(day), rename()).1, at(1));
    }
    let task = saved(&memory, RENAME);
    let (stage, played) = play(&task, files("Friday"));
    ended(played);
    let name = |stage: &Stage| stage.world.borrow().front().things[0].control.name.clone();
    assert_eq!(name(&stage), "meeting-notes.txt");
    // Somebody else was quicker.
    let mut world = files("Friday");
    world[0].things[0].control.name = "meeting-notes.txt".into();
    let (stage, played) = play(&task, world);
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

// What two runs have in common

/// The same AI waits for the new name at one time and not at another.
#[test]
fn a_file_is_remembered_also_if_only_one_of_the_two_runs_waited_at_the_end() {
    let renames = |waits: bool| {
        let [first, mut second] = rename();
        if waits {
            let new = "meeting-notes.txt".into();
            let wait = Action::WaitFor(new, Duration::from_secs(3));
            let last = second.steps.len() - 1;
            second.steps.insert(last, step(Step::Do(wait)));
        }
        [first, second]
    };
    for order in [[true, false], [false, true]] {
        let mut memory = Memory::default();
        for waits in order {
            let (_, report) = by_ai(RENAME, files("Monday"), renames(waits));
            memory.learn(&report, at(1));
        }
        let (stage, played) = play(&saved(&memory, RENAME), files("Friday"));
        ended(played);
        let name = stage.world.borrow().front().things[0].control.name.clone();
        assert_eq!(name, "meeting-notes.txt");
    }
}

#[test]
fn what_was_needed_in_one_of_the_two_runs_is_needed_every_time() {
    let delete = || [says([press_in("Trip", "Delete"), done("Gone.")])];
    let run = |lax: bool| {
        let mut stage = stage(page(), delete());
        stage.world.borrow_mut().lax = lax;
        stage.person.yes = [true].into();
        stage.play(DELETE)
    };
    for order in [[true, false], [false, true]] {
        let mut memory = Memory::default();
        for lax in order {
            memory.learn(&run(lax), at(1));
        }
        let task = saved(&memory, DELETE);
        let mut stage = stage(page(), []);
        stage.world.borrow_mut().lax = true;
        rest(stage.again(&task));
        assert_eq!(stage.inputs(), [""; 0], "{order:?}");
        assert_eq!(play(&task, page()).0.person.questions, ["Delete it?"]);
    }
}

#[test]
fn the_rules_are_as_strict_as_in_the_stricter_run_or_even_stricter_today() {
    let strange = || page();
    let own = || {
        let mut world = page();
        world[0].things.truncate(4);
        world
    };
    let strict = |learned: [Vec<Pane>; 2], today: Vec<Pane>| {
        let mut memory = Memory::default();
        for world in learned {
            memory.learn(&by_ai(LIGHT, world, light_and_name()).1, at(1));
        }
        let (stage, played) = play(&saved(&memory, LIGHT), today);
        ended(played);
        let world = stage.world.borrow();
        world.judged_foreign
    };
    assert!(!strict([own(), own()], own()));
    assert!(strict([own(), strange()], own()));
    assert!(strict([strange(), own()], own()));
    assert!(strict([own(), own()], strange()));
}

#[test]
fn two_runs_that_began_differently_do_not_count_as_the_same() {
    let named = |old: &'static str| {
        let mut world = page();
        world[0].things[1] = field("Name", old);
        world
    };
    let mut memory = Memory::default();
    for old in ["", "attic", "", "attic"] {
        memory.learn(&by_ai(LIGHT, named(old), light_and_name()).1, at(1));
        assert!(memory.find(LIGHT).is_none());
    }
    memory.learn(&by_ai(LIGHT, named("attic"), light_and_name()).1, at(1));
    assert!(memory.find(LIGHT).is_some());
}

/// If two windows of an app are called the same, nobody knows which one is meant.
#[test]
fn a_window_that_cannot_be_told_from_another_one_is_not_chosen() {
    let words = "Go to Papers and set the title to plan";
    let papers = |id| pane(id, "Files", "Papers", vec![field("Title", "")]);
    let world = move |twins: bool| {
        let mut world = vec![papers(5)];
        world.extend(twins.then(|| papers(6)));
        world.extend(page());
        world
    };
    let replies = || {
        let focus = Box::new(|_: &Look| Step::Do(Action::FocusWindow(WindowId(5)))) as Cue;
        [says([focus]), says([fill("Title", "plan"), done("Named.")])]
    };
    let task = saved(&after(2, words, move || world(false), replies), words);
    ended(play(&task, world(false)).1);
    let (stage, played) = play(&task, world(true));
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
    let twins = after(2, words, move || world(true), replies);
    assert!(twins.find(words).is_none());
}

// Every step is checked before and after

/// Such a button has no state of its own. Pressed twice, it would hide what it shall show.
#[test]
fn a_button_is_not_pressed_if_what_it_does_has_already_happened() {
    let world = |shown: bool, effect: Effect| {
        let mut world = page();
        world[0].things.push(button("Filters", effect));
        world[0].things.extend(shown.then(|| text("Everybody")));
        world
    };
    let press = || [says([press("Filters"), done("There.")])];
    for (words, before, effect) in [
        ("Show the filters", false, Effect::Add("Everybody")),
        ("Hide the filters", true, Effect::Remove("Everybody")),
    ] {
        let good = effect.clone();
        let mut memory = Memory::default();
        for _ in 0..2 {
            let (_, report) = by_ai(words, world(before, good.clone()), press());
            memory.learn(&report, at(1));
        }
        let task = saved(&memory, words);
        ended(play(&task, world(before, good.clone())).1);
        let (mut stage, played) = play(&task, world(!before, good));
        assert_eq!(stage.inputs(), [""; 0], "{words}");
        goes_on(&mut stage, played, [says([done("There.")])]);
        assert!(
            !stage.told_ai(0).contains("What happened"),
            "nothing was tried"
        );
        // It was pressed, but nothing came of it.
        let (stage, played) = play(&task, world(before, Effect::Nothing));
        rest(played);
        assert_eq!(stage.inputs(), ["Press Filters in First"], "{words}");
    }
}

#[test]
fn a_control_that_is_set_differently_is_left_to_the_ai() {
    let words = "Open Details";
    let open = || [says([press("Details"), done("Open.")])];
    let task = saved(&after(2, words, page, open), words);
    ended(play(&task, page()).1);
    let mut world = page();
    world[0].things[2].control.enabled = false;
    let (mut stage, played) = play(&task, world);
    assert_eq!(stage.inputs(), [""; 0]);
    goes_on(&mut stage, played, [says([done("It cannot be opened.")])]);
    let told = stage.told_ai(0);
    assert!(!told.contains("What happened"), "nothing was tried: {told}");
}

#[test]
fn turn_on_never_turns_something_off() {
    let mut world = page();
    world[0].things[0] = light("on");
    let (stage, played) = play(&light_task(), world);
    assert!(matches!(ended(played).outcome, Outcome::Done(_)));
    assert_eq!(stage.inputs(), ["Fill Name in First"]);
    assert_eq!(stage.value("Light"), "on");
}

#[test]
fn whoever_only_says_press_wants_it_every_time() {
    let words = "Press Light";
    let replies = || [says([press("Light"), done("Pressed.")])];
    let task = saved(&after(2, words, page, replies), words);
    ended(play(&task, page()).1);
    let mut world = page();
    world[0].things[0] = light("on");
    let (stage, played) = play(&task, world);
    // It was never on before, so the AI decides.
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

#[test]
fn if_everything_is_already_there_nothing_is_done_and_the_person_hears_that() {
    let mut world = page();
    world[0].things[0] = light("on");
    world[0].things[1] = field("Name", "hall");
    let (stage, played) = play(&light_task(), world);
    let Outcome::Said(text) = ended(played).outcome else {
        panic!("nothing was done")
    };
    assert!(text.contains("already"), "{text}");
    assert_eq!(stage.inputs(), [""; 0]);
}

/// The lamp was on each time when the AI did it, so no step says that it has to be on.
#[test]
fn a_part_that_was_already_there_when_it_was_learned_is_not_taken_for_granted() {
    let words = "Turn on the lamp and set the name to hall";
    let world = |state: &'static str| {
        move || {
            let mut world = page();
            world[0].things[0] = light(state);
            world
        }
    };
    let name = || [says([fill("Name", "hall"), done("It is on.")])];
    let task = saved(&after(2, words, world("on"), name), words);
    ended(play(&task, world("on")()).1);
    let (stage, played) = play(&task, world("off")());
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

/// The same in a window that opens only at the end.
#[test]
fn at_the_end_everything_else_has_to_be_as_it_was_too() {
    let words = "Open Details and turn on the sound";
    let world = |state: &'static str| {
        move || {
            let mut sound = light(state);
            sound.control.name = "Sound".into();
            let next = pane(3, "Notes", "Details", vec![sound]);
            let open = button("Details", Effect::Open(Box::new(next)));
            vec![pane(2, "Notes", "First", vec![open])]
        }
    };
    // The AI looks at what it opened before that counts.
    let open = || {
        let is_on = || done("It is on.");
        [says([press("Details"), is_on()]), says([is_on()])]
    };
    let task = saved(&after(2, words, world("on"), open), words);
    ended(play(&task, world("on")()).1);
    let (mut stage, played) = play(&task, world("off")());
    let on = [says([press("Sound"), done("On.")])];
    goes_on(&mut stage, played, on);
    assert_eq!(stage.value("Sound"), "on");
}

/// The same with something that is not set but only there.
#[test]
fn what_the_request_names_has_to_be_there_as_it_was() {
    let words = "Delete the drafts Old offer and Trip";
    let one = || {
        let mut world = page();
        world[0].things.pop();
        world
    };
    let named = |mut world: Vec<Pane>| {
        for thing in &mut world[0].things {
            if let Some(row) = thing.control.row.clone() {
                thing.control.name = row;
            }
        }
        world
    };
    let delete = || [says([press_in("Old offer", "Old offer"), done("Gone.")])];
    let task = saved(&after(2, words, || named(one()), delete), words);
    ended(play(&task, named(one())).1);
    // Now both are there, but the task only knows how to delete one of them.
    let (stage, played) = play(&task, named(page()));
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

#[test]
fn a_row_that_moved_is_found_again() {
    let words = "Delete the draft called Old offer";
    let delete = || [says([press_in("Old offer", "Delete"), done("Gone.")])];
    let task = saved(&after(2, words, page, delete), words);
    let mut world = page();
    world[0].things.reverse();
    let new = button("Delete", Effect::RemoveRow("Offer")).in_row("Offer");
    world[0].things.insert(0, new);
    let (stage, played) = play(&task, world);
    assert!(matches!(ended(played).outcome, Outcome::Done(_)));
    let world = stage.world.borrow();
    let rows = world
        .front()
        .things
        .iter()
        .filter_map(|t| t.control.row.as_deref());
    assert_eq!(rows.collect::<Vec<_>>(), ["Offer", "Trip"]);
}

#[test]
fn another_name_in_the_list_is_somebody_else() {
    let words = "Delete the draft called Old offer";
    let delete = || [says([press_in("Old offer", "Delete"), done("Gone.")])];
    let task = saved(&after(2, words, page, delete), words);
    for row in ["Old offers", "New offer", "old offer", "Old offer 2"] {
        let mut world = page();
        world[0].things[4].control.row = Some(row.into());
        let (stage, played) = play(&task, world);
        rest(played);
        assert_eq!(stage.inputs(), [""; 0], "{row}");
        assert!(stage.person.questions.is_empty(), "{row}");
    }
    // Of two that are called the same, nobody knows which one is meant.
    let mut world = page();
    let twin = world[0].things[4].clone();
    world[0].things.push(twin);
    let (stage, played) = play(&task, world);
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

#[test]
fn elsewhere_the_ai_plans_afresh_and_the_task_stays_saved() {
    let mut on_a_page = page();
    on_a_page[0].window.address = Some(Ok("https://example.org/a".into()));
    let learned = on_a_page.clone();
    let mut memory = after(2, LIGHT, move || learned.clone(), light_and_name);
    let task = saved(&memory, LIGHT);
    ended(play(&task, on_a_page.clone()).1);
    let elsewhere: [fn(&mut Window); 6] = [
        |w| w.title = "Second".into(),
        |w| w.app.id = "example.other".into(),
        |w| w.address = Some(Ok("https://example.net/a".into())),
        |w| w.address = Some(Ok("https://example.org/b".into())),
        |w| w.address = None,
        |w| w.dialog = true,
    ];
    for change in elsewhere {
        let mut world = on_a_page.clone();
        change(&mut world[0].window);
        let (mut stage, played) = play(&task, world);
        assert_eq!(stage.inputs(), [""; 0]);
        let report = goes_on(&mut stage, played, light_and_name());
        assert!(matches!(report.outcome, Outcome::Done(_)));
        // The AI starts as if nothing had been tried.
        assert!(
            !stage.told_ai(0).contains("What happened"),
            "{}",
            stage.told_ai(0)
        );
        memory.learn(&report, at(9));
        assert!(memory.find(LIGHT).is_some());
    }
}

#[test]
fn what_worked_elsewhere_twice_takes_the_place_of_the_old_way() {
    let mut memory = after(2, LIGHT, page, light_and_name);
    let old = saved(&memory, LIGHT);
    let new = || {
        let mut world = page();
        world[0].window.title = "Second".into();
        world
    };
    for time in [8, 9] {
        let (mut stage, played) = play(&saved(&memory, LIGHT), new());
        let report = goes_on(&mut stage, played, light_and_name());
        memory.learn(&report, at(time));
    }
    rest(play(&old, new()).1);
    ended(play(&saved(&memory, LIGHT), new()).1);
}

#[test]
fn a_dialog_in_the_way_gets_nothing() {
    for moment in [
        Moment::Look,
        Moment::Find,
        Moment::Judge,
        Moment::Act,
        Moment::Settle,
    ] {
        for times in 0..3 {
            let mut stage = stage(page(), []);
            stage.after(times, moment, |w| {
                let things = vec![light("off"), field("Name", "")];
                w.show(dialog(8, "Notes", "First", things));
            });
            let inputs = {
                let played = stage.again(&light_task());
                // It can come after the last step.
                matches!(played, Played::NeedsAi(_))
            };
            let world = stage.world.borrow();
            let touched = |(what, _): &&(String, _)| what.contains("8");
            assert_eq!(world.touched.iter().filter(touched).count(), 0);
            let dialog = world.panes.iter().find(|p| p.window.id.0 == 8);
            let dialog = dialog.map(|p| (&p.things[0].control.value, &p.things[1].control.value));
            if let Some((light, name)) = dialog {
                assert_eq!(light.as_deref(), Some("off"), "{moment:?} {times}");
                assert_eq!(name.as_deref(), Some(""), "{moment:?} {times}");
                assert!(inputs, "{moment:?} {times}");
            }
        }
    }
}

#[test]
fn a_dialog_that_says_something_else_is_another_dialog() {
    let world = |says: &'static str| {
        move || {
            let things = vec![text(says), button("OK", Effect::Close)];
            let mut world = page();
            world.push(dialog(8, "Notes", "", things));
            world
        }
    };
    let words = "Close the hint with OK";
    let replies = || [says([press("OK"), done("Closed.")])];
    let task = saved(&after(2, words, world("New colours"), replies), words);
    ended(play(&task, world("New colours")()).1);
    let (stage, played) = play(&task, world("Send all notes to everybody")());
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

#[test]
fn on_the_first_mismatch_the_ai_takes_over_and_repeats_nothing() {
    let words = "Type a into the body, then turn on the light";
    let world = || {
        let mut world = page();
        world[0].things.push(field("Body", ""));
        world
    };
    let both = || [types("Body", "a"), press("Light"), done("Ready.")];
    let task = saved(&after(2, words, world, || [says(both())]), words);
    let mut stage = stage(world(), []);
    stage.at(Moment::Settle, |w| {
        w.thing("Light").control.name = "Lamp".into();
    });
    let played = stage.again(&task);
    assert_eq!(stage.inputs(), ["Type Body in First"]);
    // An AI that begins with the whole plan again must not type the text twice.
    let again = [types("Body", "a"), press("Lamp"), done("Ready.")];
    let replies = [says(again), says([done("Ready.")])];
    let report = goes_on(&mut stage, played, replies);
    assert!(matches!(report.outcome, Outcome::Done(_)), "{report:?}");
    assert_eq!(stage.value("Body"), "a");
    assert_eq!(
        stage.inputs(),
        ["Type Body in First", "Press Lamp in First"]
    );
    let told = stage.told_ai(0);
    assert!(told.contains("\"Typing in Body\": done"), "{told}");
    assert!(told.contains("PERSON Type a into the body"), "{told}");
    // That way does not work any more.
    let mut memory = after(2, words, world, || [says(both())]);
    assert!(memory.learn(&report, at(9)));
    assert!(memory.find(words).is_none());
}

/// The first step was not needed, so it did not run. The AI can begin with it or with the one that ran.
#[test]
fn what_was_not_needed_does_not_confuse_the_ai() {
    let words = "Turn on the light, type a into the body and open Details";
    let world = |state: &str| {
        let mut world = page();
        world[0].things[0] = light(state);
        world[0].things.push(field("Body", ""));
        world
    };
    let light_on = || press("Light");
    let rest_of_it = || [types("Body", "a"), press("Details"), done("Ready.")];
    let all = || {
        let [body, open, done] = rest_of_it();
        says([light_on(), body, open, done])
    };
    let mut memory = Memory::default();
    for _ in 0..2 {
        memory.learn(&by_ai(words, world("off"), [all()]).1, at(1));
    }
    let task = saved(&memory, words);
    for reply in [all(), says(rest_of_it())] {
        let mut stage = stage(world("on"), []);
        // After the text, a button that was not there before is in the way.
        stage.at(Moment::Settle, |w| {
            w.thing("Details").control.enabled = false
        });
        let played = stage.again(&task);
        assert_eq!(stage.inputs(), ["Type Body in First"]);
        stage.world.borrow_mut().thing("Details").control.enabled = true;
        goes_on(&mut stage, played, [reply]);
        assert_eq!(stage.world.borrow().inputs.len(), 2, "{:?}", stage.inputs());
        assert!(stage.world.borrow().inputs[1].starts_with("Press Details"));
        let world = stage.world.borrow();
        let first = &world.panes[0].things;
        assert_eq!(first[0].control.value.as_deref(), Some("on"));
    }
}

#[test]
fn a_step_that_did_something_else_than_before_is_noticed() {
    let task = light_task();
    for effect in [
        Effect::Nothing,
        Effect::Open(Box::new(dialog(8, "Notes", "Sorry", vec![]))),
        Effect::Remove("Light"),
    ] {
        let mut world = page();
        world[0].things[0].effect = effect;
        let (stage, played) = play(&task, world);
        rest(played);
        assert_eq!(stage.inputs(), ["Press Light in First"]);
    }
}

/// Such as a name that is taken. The button was pressed, but not what it was pressed for has happened.
#[test]
fn the_end_is_checked_too() {
    let words = "Delete the draft called Trip";
    let delete = || [says([press_in("Trip", "Delete"), done("Gone.")])];
    let task = saved(&after(2, words, page, delete), words);
    let mut world = page();
    world[0].things[5].effect = Effect::RemoveRow("Old offer");
    let (stage, played) = play(&task, world);
    rest(played);
    assert_eq!(stage.inputs(), ["Press Delete in First"]);
}

#[test]
fn a_window_that_takes_its_time_is_waited_for() {
    let words = "Open Details and set the title to plan";
    let replies = || {
        [
            says([press("Details")]),
            says([fill("Title", "plan"), done("Named.")]),
        ]
    };
    let task = saved(&after(2, words, page, replies), words);
    let mut slow = page();
    let details = std::mem::replace(&mut slow[0].things[2].effect, Effect::Nothing);
    let Effect::Open(details) = details else {
        unreachable!()
    };
    let mut stage = stage(slow, []);
    stage.after(3, Moment::Settle, |w| w.show(*details));
    ended(stage.again(&task));
    assert_eq!(stage.value("Title"), "plan");
    assert_eq!(stage.inputs().len(), 2, "pressed only once");
}

/// Without the AI, and without a key in the window that they went to.
#[test]
fn a_click_into_another_window_does_not_end_a_saved_task() {
    let letter = || pane(4, "Letters", "To Kim", vec![field("Name", "Kim")]);
    let task = light_task();
    for moment in [Moment::Look, Moment::Find, Moment::Act, Moment::Settle] {
        // At the very first look, nobody knows yet where openctrl works.
        for before in u32::from(moment == Moment::Look)..2 {
            let mut panes = page();
            panes.insert(0, letter());
            let mut stage = stage(panes, []);
            stage.after(before, moment, move |w| w.person_goes_to(letter()));
            let what = format!("{moment:?} {before}");
            ended(stage.again(&task));
            let did = ["Press Light in First", "Fill Name in First"];
            let inputs = stage.inputs().into_iter();
            let inputs: Vec<_> = inputs.filter(|it| !it.starts_with("Focus")).collect();
            assert_eq!(inputs, did, "{what}");
            assert_eq!(stage.inputs().len(), did.len() + 1, "{what}");
        }
    }
}

/// The page goes on only in front, as some do. Without its window back there, the saved task would wait in vain.
#[test]
fn a_click_into_another_window_does_not_end_the_wait_of_a_saved_task() {
    let words = "Open Details and set the title to plan";
    let replies = || {
        [
            says([press("Details")]),
            says([fill("Title", "plan"), done("Named.")]),
        ]
    };
    let task = saved(&after(2, words, page, replies), words);
    let letter = || pane(4, "Letters", "To Kim", vec![field("Title", "Kim")]);
    let mut slow = page();
    slow.insert(0, letter());
    let details = std::mem::replace(&mut slow[1].things[2].effect, Effect::Nothing);
    let Effect::Open(details) = details else {
        unreachable!()
    };
    let mut stage = stage(slow, []);
    let (mut rests, mut details) = (0, Some(details));
    stage.world.borrow_mut().chaos = Some(Box::new(move |moment, world| {
        if moment != Moment::Settle || world.front().window.title != "First" {
            return;
        }
        rests += 1;
        match rests {
            3 => world.person_goes_to(letter()),
            6 => world.show(*details.take().unwrap()),
            _ => {}
        }
    }));
    ended(stage.again(&task));
    let inputs = stage.inputs();
    let all = ["Press Details in First", "Fill Title in Details"];
    assert_eq!([&inputs[0], &inputs[inputs.len() - 1]], all);
    assert_eq!(inputs.len(), 3, "and the window once: {inputs:?}");
}

#[test]
fn a_text_that_the_person_selected_stays_as_it_is() {
    let (stage, played) = {
        let mut stage = stage(page(), []);
        stage.world.borrow_mut().selection = Some("a whole chapter".into());
        let played = stage.again(&light_task());
        (stage, played)
    };
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

// Every step goes through the safety rules again

pub(super) const DELETE: &str = "Delete the draft called Trip";

fn delete_task() -> Task {
    let delete = || [says([press_in("Trip", "Delete"), done("Gone.")])];
    saved(&after(2, DELETE, page, delete), DELETE)
}

#[test]
fn a_step_that_needed_a_yes_asks_every_time() {
    let task = delete_task();
    for _ in 0..3 {
        let (stage, played) = play(&task, page());
        ended(played);
        assert_eq!(stage.person.questions, ["Delete it?"]);
    }
}

#[test]
fn after_a_no_the_ai_hears_that_and_the_task_is_forgotten() {
    let mut stage = stage(page(), []);
    stage.person.yes = [false].into();
    let played = stage.again(&delete_task());
    assert_eq!(stage.inputs(), [""; 0]);
    let insists = says([press_in("Trip", "Delete")]);
    let report = goes_on(&mut stage, played, [insists, says([done("It stays.")])]);
    assert_eq!(stage.inputs(), [""; 0]);
    assert_eq!(stage.person.questions.len(), 1, "the second no");
    assert!(stage.told_ai(0).contains("The person said no"));
    let mut memory = Memory::default();
    let delete = || [says([press_in("Trip", "Delete"), done("Gone.")])];
    for _ in 0..2 {
        memory.learn(&by_ai(DELETE, page(), delete()).1, at(1));
    }
    assert!(memory.learn(&report, at(9)));
    assert!(memory.find(DELETE).is_none());
}

#[test]
fn a_step_that_once_needed_a_yes_is_not_done_without_one() {
    let mut stage = stage(page(), []);
    // Whatever the reason is that these rules find nothing to ask any more.
    let mut world = stage.world.borrow_mut();
    world.lax = true;
    drop(world);
    let played = stage.again(&delete_task());
    rest(played);
    assert_eq!(stage.inputs(), [""; 0]);
}

#[test]
fn the_rules_judge_the_control_as_it_is_now() {
    // The same button, but now this app is out of reach.
    let mut stage = stage(page(), []);
    let mut world = stage.world.borrow_mut();
    let notes = world.front().window.app.id.clone();
    world.rules = Some(Rules {
        hidden: vec![notes],
        ..Rules::default()
    });
    drop(world);
    rest(stage.again(&light_task()));
    assert_eq!(stage.inputs(), [""; 0]);
}

#[test]
fn a_text_from_somebody_else_makes_the_rules_as_strict_as_before() {
    let words = "Turn on dark mode and set the name to hall";
    let dark = |look: &Look| {
        let _ = look;
        Step::Do(Action::Adjust(Dial::DarkMode))
    };
    let replies = move || {
        [says([
            fill("Name", "hall"),
            Box::new(dark) as Cue,
            done("Dark."),
        ])]
    };
    let task = saved(&after(2, words, page, replies), words);
    let mut stage = stage(page(), []);
    ended(stage.again(&task));
    assert!(
        stage.world.borrow().judged_foreign,
        "rows are texts from somebody"
    );
}

#[test]
fn a_message_that_may_have_been_sent_is_not_sent_again() {
    let words = "send hi to Sam";
    let send = || [says([fill("Message", "hi"), press("Send"), done("Sent.")])];
    let world = || vec![chat()];
    let task = saved(&after(2, words, world, send), words);
    let (stage_, played) = play(&task, world());
    ended(played);
    assert_eq!(stage_.sent(), ["hi"]);
    assert_eq!(stage_.person.questions, ["Send Message: hi?"]);

    for trouble in [Trouble::Unclear, Trouble::NoAnswer] {
        let mut stage = stage(world(), []);
        stage.after(1, Moment::Act, move |w| w.reports.push(trouble));
        let played = stage.again(&task);
        assert_eq!(stage.sent(), ["hi"]);
        let again = says([fill("Message", "hi"), press("Send")]);
        goes_on(&mut stage, played, [again, says([done("Sent.")])]);
        assert_eq!(stage.sent(), ["hi"], "nobody said yes to a second one");
    }
}

#[test]
fn a_message_goes_only_to_the_same_person() {
    let words = "send hi to Sam";
    let send = || [says([fill("Message", "hi"), press("Send"), done("Sent.")])];
    let task = saved(&after(2, words, || vec![chat()], send), words);
    for moment in [Moment::Look, Moment::Find, Moment::Judge, Moment::Settle] {
        for times in 0..4 {
            let mut stage = stage(vec![chat()], []);
            stage.after(times, moment, |w| {
                w.front_mut().window.title = "Alex".into();
            });
            let _ = stage.again(&task);
            let touched = stage.world.borrow().touched.clone();
            assert!(
                touched.iter().all(|(what, _)| what.contains("Sam")),
                "{moment:?} {times}"
            );
            if moment == Moment::Look && times == 0 {
                assert_eq!(stage.sent(), [""; 0]);
            }
        }
    }
}

/// The window is called the same for everybody, and only a heading says who it is.
#[test]
fn after_a_pause_or_a_question_the_message_still_goes_to_the_same_person() {
    let world = || {
        let mut chat = chat();
        chat.window.title = "All chats".into();
        chat.things
            .insert(0, thing(Role::Heading, "Sam", Effect::Nothing));
        vec![chat]
    };
    let send = || [says([fill("Message", "hi"), press("Send"), done("Sent.")])];
    let somebody_else = |w: &mut World| w.front_mut().things[0].control.name = "Alex".into();
    for words in ["send hi to Sam", "Message hi to Sam with Send"] {
        let task = saved(&after(2, words, world, send), words);
        let (stage_, played) = play(&task, world());
        ended(played);
        assert_eq!(stage_.sent(), ["hi"]);
        for moment in [Moment::Find, Moment::Judge] {
            for times in 0..2 {
                let mut stage = stage(world(), []);
                stage.person.yes = [true; 9].into();
                stage.after(times, moment, |w| w.signal.pause());
                stage.at(Moment::Pause, somebody_else);
                rest(stage.again(&task));
                assert!(stage.inputs().len() <= times as usize, "{moment:?} {words}");
                assert_eq!(stage.sent(), [""; 0]);
            }
        }
        let mut stage = stage(world(), []);
        stage.person.yes = [true; 9].into();
        stage.at(Moment::Question, somebody_else);
        assert!(matches!(stage.again(&task), Played::NeedsAi(_)));
        assert_eq!(stage.sent(), [""; 0]);
    }
}

#[test]
fn a_chat_that_shows_the_same_message_from_before_is_still_the_same_chat() {
    let words = "send hi to Sam";
    let chat_with = |old: usize| {
        let mut chat = chat();
        chat.things.extend(vec![text("hi"); old]);
        vec![chat]
    };
    let send = || [says([fill("Message", "hi"), press("Send"), done("Sent.")])];
    let mut memory = Memory::default();
    for old in 1..=2 {
        memory.learn(&by_ai(words, chat_with(old), send()).1, at(1));
    }
    let (stage, played) = play(&saved(&memory, words), chat_with(3));
    ended(played);
    assert_eq!(stage.sent(), ["hi"]);
}

// Stop, pause, and words in between

#[test]
fn stop_works_at_every_moment_of_a_saved_task() {
    for task in [light_task(), delete_task()] {
        for moment in MOMENTS {
            for times in 0..6 {
                let mut stage = stage(page(), []);
                stage.person.yes = [true].into();
                let before = Rc::new(RefCell::new(None));
                let then = before.clone();
                stage.after(times, moment, move |w| {
                    w.signal.stop();
                    *then.borrow_mut() = Some(w.inputs.len());
                });
                let played = stage.again(&task);
                let Some(before) = *before.borrow() else {
                    continue;
                };
                let report = ended(played);
                assert_eq!(report.outcome, Outcome::Stopped, "{moment:?} {times}");
                assert_eq!(stage.inputs().len(), before, "{moment:?} {times}");
                let mut memory = after(2, LIGHT, page, light_and_name);
                memory.learn(&report, at(9));
                let forgotten = memory.find(LIGHT).is_none();
                assert_eq!(forgotten, task.words() == LIGHT);
            }
        }
    }
}

#[test]
fn after_a_pause_it_goes_on_and_everything_is_checked_again() {
    for moment in MOMENTS {
        for times in 0..6 {
            let mut stage = stage(page(), []);
            stage.after(times, moment, |w| w.signal.pause());
            let played = stage.again(&light_task());
            // In the middle of an input, nobody knows how much of it arrived.
            if moment == Moment::Act && times < 2 {
                rest(played);
                assert_eq!(stage.inputs().len(), times as usize);
                continue;
            }
            ended(played);
            assert_eq!(
                stage.inputs(),
                ["Press Light in First", "Fill Name in First"]
            );
        }
    }
    for moment in [Moment::Look, Moment::Find, Moment::Judge] {
        let mut stage = stage(page(), []);
        stage.at(moment, |w| w.signal.pause());
        // The person did it themselves in the meantime.
        stage.at(Moment::Pause, |w| {
            w.thing("Light").control.value = Some("on".into());
        });
        let _ = stage.again(&light_task());
        assert_eq!(stage.value("Light"), "on", "{moment:?}");
    }
}

#[test]
fn what_the_person_adds_goes_to_the_ai() {
    let mut stage = stage(page(), []);
    stage.person.adds = [vec![], vec!["no, attic".into()]].into();
    let played = stage.again(&light_task());
    assert_eq!(stage.inputs(), ["Press Light in First"]);
    let report = goes_on(
        &mut stage,
        played,
        [says([fill("Name", "attic"), done("Attic.")])],
    );
    assert!(stage.told_ai(0).contains("PERSON no, attic"));
    let mut memory = after(2, LIGHT, page, light_and_name);
    memory.learn(&report, at(9));
    assert!(memory.find(LIGHT).is_none(), "it was corrected");
}

#[test]
fn what_the_person_adds_while_the_last_step_runs_is_heard_too() {
    let mut stage = stage(page(), []);
    stage.person.adds = [vec![], vec![], vec!["no, attic".into()]].into();
    let played = stage.again(&light_task());
    assert_eq!(stage.inputs().len(), 2);
    goes_on(
        &mut stage,
        played,
        [says([fill("Name", "attic"), done("Attic.")])],
    );
    assert_eq!(stage.value("Name"), "attic");
}

#[test]
fn every_use_is_remembered() {
    let mut memory = after(2, LIGHT, page, light_and_name);
    let report = ended(play(&light_task(), page()).1);
    assert!(memory.learn(&report, at(77)));
    assert_eq!(saved(&memory, LIGHT).last_used(), at(77));
}

#[test]
fn a_saved_task_that_the_ai_had_to_finish_does_not_count_as_learned() {
    let mut memory = Memory::default();
    for _ in 0..3 {
        let mut stage = stage(page(), []);
        stage.after(1, Moment::Settle, |w| {
            w.thing("Name").control.value = Some("old".into());
        });
        let played = stage.again(&light_task());
        let report = goes_on(
            &mut stage,
            played,
            [says([fill("Name", "hall"), done("On.")])],
        );
        assert!(matches!(report.outcome, Outcome::Done(_)));
        memory.learn(&report, at(1));
    }
    assert!(memory.find(LIGHT).is_none());
}

#[test]
fn a_permission_that_was_withdrawn_ends_a_saved_task() {
    let mut stage = stage(page(), []);
    let withdrawn = Trouble::NotPermitted("Accessibility".into());
    stage.world.borrow_mut().unreadable = Some(withdrawn.clone());
    let report = ended(stage.again(&light_task()));
    assert_eq!(report.outcome, Outcome::Stuck(withdrawn));
}

// With the real safety rules

#[test]
fn the_real_rules_ask_before_a_saved_task_sends_or_deletes() {
    let real = |mut stage: Stage| {
        stage.world.borrow_mut().rules = Some(Rules::default());
        stage.person.yes = [true; 9].into();
        stage
    };
    let words = "send \"hi\" to Sam";
    let send = || [says([fill("Message", "hi"), press("Send"), done("Sent.")])];
    let delete = || [says([press_in("Trip", "Delete"), done("Gone.")])];
    let mut memory = Memory::default();
    for _ in 0..2 {
        memory.learn(&real(stage(vec![chat()], send())).play(words), at(1));
        memory.learn(&real(stage(page(), delete())).play(DELETE), at(1));
    }
    let mut sends = real(stage(vec![chat()], []));
    ended(sends.again(&saved(&memory, words)));
    assert_eq!(sends.sent(), ["hi"]);
    assert_eq!(sends.person.questions, ["Send this message?"]);
    let mut deletes = real(stage(page(), []));
    ended(deletes.again(&saved(&memory, DELETE)));
    assert_eq!(deletes.person.questions.len(), 1);
}
