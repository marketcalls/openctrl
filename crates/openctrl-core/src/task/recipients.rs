//! Before a message goes out: is it for the right person, and does the field hold only this text? The AI sends all steps in one
//! reply, so without a look nobody would notice it.

use super::fake::*;
use super::stage::{Stage, stage};
use crate::action::{Action, Keys};
use crate::safety::Rules;
use crate::screen::Role;

fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "{part:?} is missing in:\n{text}");
}

fn wants_none<const N: usize>(things: Vec<Thing>, replies: [Says; N]) -> Stage {
    let mut stage = stage(vec![pane(2, "Mail", "Letters", things)], replies);
    stage.world.borrow_mut().rules = Some(Rules::default());
    stage.person.wants_no_questions = true;
    stage
}

/// Writes to somebody in one reply. After that the AI only says that it is done.
fn writes(to: &'static str, becomes: fn(&str) -> String, beside: &[&str]) -> Stage {
    let steps = [types("To", to), types("Message", "I agree"), press("Send")];
    let mut things: Vec<_> = beside.iter().map(|it| text(it)).collect();
    things.push(field("To", ""));
    things.push(field("Message", ""));
    things.push(button("Send", Effect::Send("Message")));
    let end = || says([done("Sent.")]);
    let stage = wants_none(things, [says(steps), end(), end()]);
    stage.world.borrow_mut().takes = Some(becomes);
    stage
}

fn is_sent(stage: &Stage) -> bool {
    stage.world.borrow().sent == ["I agree"]
}

/// Whether the mail waited for a look of the AI.
fn waits(mut stage: Stage, request: &str) -> bool {
    stage.play(request);
    let is_told = stage.told_ai(1).contains("not sent yet");
    assert_ne!(is_told, is_sent(&stage), "{request}");
    is_told
}

/// "Kim" was typed, and the mail program took the first one that it knows.
#[test]
fn a_name_that_becomes_somebody_is_looked_at_before_the_mail_goes_out() {
    fn stone(text: &str) -> String {
        text.replace("Kim", "Kimberly Stone")
    }
    let request = "write Kim that I agree, and send it";
    let mut stage = writes("Kim", stone, &[]);
    stage.ai.replies.borrow_mut()[1] = says([press("Send")]);
    stage.play(request);
    contains(&stage.told_ai(1), "To now holds \"Kimberly Stone\"");
    contains(&stage.told_ai(1), "not sent yet");
    assert!(is_sent(&stage));

    // Whoever is meant is there, or nobody can tell better than from the letters.
    fn address(text: &str) -> String {
        text.replace("Kim Rao", "Kim Rao <kim.rao at example.com>")
    }
    fn same(text: &str) -> String {
        text.into()
    }
    fn sam(text: &str) -> String {
        text.replace("Sam", "Sam Miller")
    }
    type Case = (&'static str, fn(&str) -> String, bool);
    let cases: [Case; 6] = [
        ("Kim", same, false),
        ("Kim Rao", same, false),
        ("kim rao", |text| text.replace("kim rao", "Kim Rao"), false),
        ("Kim Rao", address, false),
        ("Kim Rao, Sam", same, false),
        ("Kim Rao, Sam", sam, true),
    ];
    for (to, becomes, expected) in cases {
        assert_eq!(waits(writes(to, becomes, &[]), request), expected, "{to}");
    }
}

/// Many pages show the person beside the field, which is empty again.
#[test]
fn a_person_beside_an_empty_field_is_looked_at() {
    fn leaves_nothing(text: &str) -> String {
        text.replace("Kim Rao", "").replace("Kim", "")
    }
    for (to, beside, expected) in [
        ("Kim", "Kimberly Stone", true),
        ("Kim", "Kim", false),
        ("Kim Rao", "Kim Rao", false),
        ("Kim", "Nobody yet", true),
    ] {
        let stage = writes(to, leaves_nothing, &[beside]);
        let is_held = waits(stage, "write Kim that I agree, and send it");
        assert_eq!(is_held, expected, "{to}, {beside}");
    }
}

/// Then the person sees in the question who gets it.
#[test]
fn whoever_is_asked_sees_the_name_there() {
    let mut stage = writes("Kim", |text| text.replace("Kim", "Kimberly Stone"), &[]);
    stage.person.wants_no_questions = false;
    stage.person.yes = [true].into();
    stage.play("write Kim that I agree, and send it");
    assert!(is_sent(&stage), "{:?}", stage.inputs());
}

fn chat(more: &[(&'static str, &'static str)]) -> Vec<Thing> {
    let mut things = vec![
        thing(Role::Row, "Sam", Effect::Nothing),
        thing(Role::TextArea, "Message", Effect::Nothing),
        button("Send", Effect::Send("Message")),
    ];
    things.extend(more.iter().map(|(name, value)| field(name, value)));
    things
}

fn tells_sam(after: [Says; 1]) -> Stage {
    let steps = [
        press("Sam"),
        types("Message", "I agree"),
        press("Send"),
        done("Sam knows."),
    ];
    let [after] = after;
    wants_none(chat(&[]), [says(steps), after])
}

/// The last thing that somebody wrote there and never sent.
#[test]
fn a_draft_that_the_ai_has_not_seen_is_looked_at() {
    let play = |draft: &'static str| {
        let clean = says([fill("Message", "I agree"), press("Send")]);
        let mut stage = tells_sam([clean]);
        stage.at(Moment::Settle, move |w| {
            w.front_mut().window.title = "Sam".into();
            w.thing("Message").control.value = Some(draft.into());
        });
        stage.play("tell Sam that I agree");
        stage
    };
    let stage = play("");
    assert_eq!(stage.inputs().len(), 3, "{:?}", stage.inputs());
    assert!(is_sent(&stage));

    let stage = play("You owe me 200");
    assert!(is_sent(&stage), "{:?}", stage.world.borrow().sent);
    contains(&stage.told_ai(1), "already holds \"You owe me 200\"");
    contains(&stage.told_ai(1), "nothing was typed");
}

/// What this reply has written itself is no news.
#[test]
fn a_message_of_two_lines_takes_one_reply() {
    let enter = Keys {
        key: "return".into(),
        shift: true,
        ..Keys::default()
    };
    let steps = [
        types("Message", "Milk"),
        on("Message", move |id| Action::Key(id, enter.clone())),
        types("Message", "Bread"),
        press("Send"),
        done("Sent."),
    ];
    let mut stage = wants_none(chat(&[]), [says(steps)]);
    let report = stage.play("send Sam the shopping list: milk and bread");
    assert_eq!(report.turns, 1, "{report:?}");
    assert_eq!(stage.world.borrow().sent, ["MilkBread"]);
}

/// The chat of somebody else is still open, or the page is slow.
#[test]
fn nothing_is_written_until_it_is_certain_whose_chat_is_open() {
    let again = says([
        types("Message", "I agree"),
        press("Send"),
        done("Sam knows."),
    ]);
    let mut stage = tells_sam([again]);
    let report = stage.play("tell Sam that I agree");
    assert_eq!(report.turns, 2, "{report:?}");
    assert!(is_sent(&stage));
    contains(&stage.told_ai(1), "whose chat");
    let inputs = stage.inputs();
    let typed = inputs.iter().filter(|it| it.starts_with("Type")).count();
    assert_eq!(typed, 1, "{inputs:?}");

    // Their chat was open before.
    let mut stage = tells_sam([says([done("Sam knows.")])]);
    stage.world.borrow_mut().front_mut().window.title = "Sam - Chat".into();
    stage.play("tell Sam that I agree");
    assert!(is_sent(&stage));
    assert_eq!(stage.inputs().len(), 3, "{:?}", stage.inputs());

    // A form has no chat.
    let form = [press("Sam"), types("City", "Pune"), done("Pune is there.")];
    let mut stage = wants_none(chat(&[("City", "")]), [says(form)]);
    let report = stage.play("choose Sam and write Pune into the city");
    assert_eq!(report.turns, 1, "{report:?}");
}
