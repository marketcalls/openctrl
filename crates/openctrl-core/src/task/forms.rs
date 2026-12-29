//! Forms on pages: what a field makes of a text, what it wants, and an error that comes after a button. Whoever does not look
//! believes that all of it is filled in.

use super::Outcome;
use super::fake::*;
use super::stage::{Stage, stage};
use crate::ai::Step;
use crate::screen::Role;

/// What a field makes of a text.
type Takes = fn(&str) -> String;

fn say(words: &str) -> Cue {
    step(Step::Say(words.into()))
}

fn done_with(words: &str) -> Outcome {
    Outcome::Done(words.into())
}

fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "{part:?} is missing in:\n{text}");
}

/// A page with this field and a button, and what the field makes of whatever is written into it.
fn form<const N: usize>(field: Thing, takes: Takes, replies: [Says; N]) -> Stage {
    let next = button("Next", Effect::Open(Box::new(second_page())));
    let stage = stage(
        vec![pane(2, "Notes", "Sign up", vec![field, next])],
        replies,
    );
    stage.world.borrow_mut().takes = Some(takes);
    stage
}

fn second_page() -> Pane {
    pane(3, "Notes", "Sign up", vec![text("Page two")])
}

/// A row of boxes that take one digit each.
fn code_page(count: u32, replies: [Says; 1]) -> Stage {
    let mut things = Vec::new();
    for it in crate::boxes::tests::boxes(count, 1, (40.0, 48.0)) {
        let mut one = field(&it.name, "");
        one.control.place = it.place;
        things.push(one);
    }
    things.push(button("Next", Effect::Open(Box::new(second_page()))));
    let stage = stage(vec![pane(2, "Notes", "Your code", things)], replies);
    stage.world.borrow_mut().takes = Some(|text| digits(text).chars().take(1).collect());
    stage
}

#[test]
fn a_code_with_one_box_for_each_digit_is_filled_in() {
    for cue in [fill, types] {
        let reply = says([cue("Digit 1", "4829"), press("Next"), done("Page two.")]);
        let mut stage = code_page(4, [reply]);
        let report = stage.play("the code is 4829, go on");
        assert_eq!((report.outcome, report.turns), (done_with("Page two."), 1));
        assert_eq!(stage.inputs().len(), 5, "{:?}", stage.inputs());
    }
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

fn ten_digits(text: &str) -> String {
    digits(text).chars().take(10).collect()
}

fn filled(name: &'static str, text: &'static str) -> Says {
    says([fill(name, text), press("Next"), done("Page two is open.")])
}

/// "+91 98765 43210" cut after ten digits is the number of somebody else.
#[test]
fn a_field_that_does_not_take_all_of_it_is_looked_at_before_the_next_step() {
    let replies = [
        filled("Phone", "+91 98765 43210"),
        filled("Phone", "9876543210"),
    ];
    let mut form = form(field("Phone", ""), ten_digits, replies);
    let report = form.play("my number is +91 98765 43210, fill it in and go on");
    assert_eq!(report.outcome, done_with("Page two is open."));
    assert_eq!(
        form.inputs(),
        [
            "Fill Phone in Sign up",
            "Fill Phone in Sign up",
            "Press Next in Sign up"
        ]
    );
    let told = form.told_ai(1);
    contains(&told, "now holds \"9198765432\"");
    contains(&told, "Nothing after that step was carried out");
}

#[test]
fn a_field_may_write_a_text_in_its_own_way() {
    let is_fine = |field: Thing, takes: Takes, cue: Cue| {
        let mut form = form(
            field,
            takes,
            [says([cue, press("Next"), done("Page two.")])],
        );
        let report = form.play("fill it in and go on");
        assert_eq!((report.outcome, report.turns), (done_with("Page two."), 1));
    };
    let phone = || field("Phone", "");
    is_fine(
        phone(),
        |it| format!("({it})-"),
        fill("Phone", "98765 43210"),
    );
    is_fine(phone(), digits, fill("Phone", "98765-43210"));
    is_fine(phone(), str::to_uppercase, fill("Phone", "ab12cde"));
    // Behind what is there already.
    is_fine(
        field("Phone", "+91 "),
        str::to_owned,
        types("Phone", "98765"),
    );
    // A name of a place is completed, and an address gets what every address begins with.
    is_fine(
        phone(),
        |it| format!("{it}, Germany"),
        fill("Phone", "Berlin"),
    );
    is_fine(
        phone(),
        |it| format!("https://{it}/"),
        fill("Phone", "example.com"),
    );
    // The address of a mail becomes a card beside the field, and a message is sent.
    is_fine(phone(), |_| String::new(), fill("Phone", "Sam"));
    // Of a long text, the list shows only the beginning, and signs alone say nothing.
    is_fine(
        thing(Role::TextArea, "Phone", Effect::Nothing),
        |it| it.chars().take(3).collect(),
        fill("Phone", "Dear Sam"),
    );
    is_fine(phone(), |_| "-".into(), fill("Phone", "–"));
    let cut = |it: &str| it.chars().take(4).chain(['…']).collect();
    is_fine(phone(), cut, fill("Phone", "Dear Sam"));
    // A tab leads to the next field, and that one is not looked at.
    let first = |it: &str| it.split('\t').next().unwrap_or_default().to_owned();
    is_fine(phone(), first, fill("Phone", "Sam\tKim"));
}

/// Some fields fill in an amount from the right, and some drop its point.
#[test]
fn an_amount_is_the_same_only_with_its_point_at_the_same_place() {
    let turns = |wrote: &'static str, takes: Takes, cue: fn(_, _) -> Cue| {
        let first = says([cue("Amount", wrote), press("Next"), done("Page two.")]);
        let mut form = form(
            field("Amount", ""),
            takes,
            [first, says([say("It is another amount.")])],
        );
        form.play("fill it in and go on").turns
    };
    let same: [(&str, Takes); 6] = [
        ("5", |_| "5.00".into()),
        ("5", |_| "$ 5,00".into()),
        ("1000", |_| "1,000.00".into()),
        ("1.5", |_| "1,50".into()),
        ("05.03.24", |_| "05/03/24".into()),
        ("https://example.com", |_| "example.com".into()),
    ];
    for (wrote, takes) in same {
        assert_eq!(turns(wrote, takes, fill), 1, "{wrote}");
        assert_eq!(turns(wrote, takes, types), 1, "typed: {wrote}");
    }
    let other: [(&str, Takes); 4] = [
        ("100", |_| "1.00".into()),
        ("10.50", |_| "1050".into()),
        ("01234", |_| "1234".into()),
        ("05/03/24", |_| "03/05/24".into()),
    ];
    for (wrote, takes) in other {
        assert_eq!(turns(wrote, takes, fill), 2, "{wrote}");
        assert_eq!(turns(wrote, takes, types), 2, "typed: {wrote}");
    }
}

/// "5" behind a 0 that did not go away is fifty.
#[test]
fn a_number_with_more_digits_is_another_number() {
    let replies = [
        filled("Amount", "5"),
        says([say("The field makes 50 of it.")]),
    ];
    let mut form = form(field("Amount", ""), |it| format!("{it}0"), replies);
    assert_eq!(form.play("put 5 there and go on").turns, 2);
    contains(&form.told_ai(1), "now holds \"50\"");
}

/// Nobody knows which of them it was.
#[test]
fn fields_that_look_the_same_are_told_apart_by_their_place() {
    let mut first = field("Phone", "1");
    first.control.place.y = 100.0;
    let mut stage = form(
        field("Phone", ""),
        str::to_owned,
        [filled("Phone", "9876543210")],
    );
    stage.world.borrow_mut().front_mut().things.push(first);
    assert_eq!(stage.play("fill it in and go on").turns, 1);
}

/// "Please enter your PIN code" in red, and the page is still the same.
#[test]
fn done_waits_for_a_look_if_the_page_did_not_go_on() {
    let play = |name: &'static str, effect: Effect| {
        let things = vec![field("Name", ""), button(name, effect)];
        let replies = [
            says([
                fill("Name", "Kim"),
                press(name),
                done("The next page is open."),
            ]),
            says([say("It wants a PIN code.")]),
        ];
        let mut stage = stage(vec![pane(2, "Notes", "Sign up", things)], replies);
        stage.play("fill in my name and go on").turns
    };
    let error = || Effect::Add("Please enter your PIN code");
    for name in ["Next", "Next step", "Go on", "Forward"] {
        assert_eq!(play(name, error()), 2, "{name}");
    }
    assert_eq!(play("Next", Effect::Open(Box::new(second_page()))), 1);
    // This one only looks at what is there.
    assert_eq!(play("Preview", error()), 1);
}

#[test]
fn the_ai_hears_what_a_field_wants() {
    let mut date = field("Date of birth", "");
    date.control.hint = Some("MM/DD/YYYY".into());
    let mut stage = stage(
        vec![pane(2, "Notes", "Sign up", vec![date])],
        [says([done("Seen.")])],
    );
    stage.play("what does it want?");
    contains(&stage.told_ai(0), ", hint \"MM/DD/YYYY\"");
    contains(&stage.told_ai(0), "the way the hint of its field shows it");
}

/// Two free slots at half past ten, one on Tuesday and one on Thursday.
#[test]
fn the_ai_hears_which_of_two_equal_buttons_is_which() {
    let slot = |under: Option<&str>| {
        let mut slot = button("Available", Effect::Nothing).in_row("10:30");
        slot.control.under = under.map(String::from);
        slot
    };
    let told = |things| {
        let mut stage = stage(
            vec![pane(2, "Notes", "Week", things)],
            [says([done("Seen.")])],
        );
        stage.play("which are free?");
        stage.told_ai(0)
    };
    let known = told(vec![slot(Some("Tue 12")), slot(Some("Thu 14"))]);
    contains(&known, "\"Available\" in row \"10:30\" under \"Thu 14\"");
    assert!(!known.contains(", looks the same as ["), "{known}");
    let unknown = told(vec![
        slot(None),
        slot(None),
        button("Next week", Effect::Nothing),
    ]);
    assert_eq!(
        unknown.matches(", looks the same as [1000]").count(),
        1,
        "{unknown}"
    );
}
