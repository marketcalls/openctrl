//! Forms on pages: what a field makes of a text, what it wants, and an error that comes after a button. Whoever does not look
//! believes that all of it is filled in.

use super::Outcome;
use super::fake::*;
use super::stage::{Stage, stage};
use crate::action::{Action, Keys};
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
    let same: [(&str, Takes); 24] = [
        ("03/05/95", |_| "03/05/1995".into()),
        ("5/5/2027", |_| "May 5, 2027".into()),
        ("14:00", |_| "2027-01-15 14:00".into()),
        ("2027-01-15", |_| "Jan 15, 2027 at 2:00 PM".into()),
        ("2027-01-15 2pm", |_| "2027-01-15 14:00".into()),
        ("9:30", |_| "09:30".into()),
        ("9:30", |_| "9:30 AM".into()),
        ("2027-01-15 2:30", |_| "2027-01-15 2:30 AM".into()),
        ("2pm", |_| "2:00 PM".into()),
        ("2:15 p.m.", |_| "14:15".into()),
        ("12am", |_| "00:00".into()),
        ("3/5/2027", |_| "03/05/2027".into()),
        ("3/5/27", |_| "03.05.2027".into()),
        ("25/03/2027", |_| "25 Mar 2027".into()),
        ("2027-03-12", |_| "Fri, March 12, 2027".into()),
        ("12 March 2027", |_| "2027-03-12".into()),
        ("5550102030", |_| "+1 555 010 2030".into()),
        ("95-01-31", |_| "95-1-31".into()),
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
    let other: [(&str, Takes); 22] = [
        ("2030", |_| "+1 2030".into()),
        ("5550102030", |_| "+1234 555 010 2030".into()),
        ("14:00", |_| "2027-01-15 13:00".into()),
        ("2027-01-15 14:00", |_| "2027-01-16 14:00".into()),
        ("2027-01-15 14:00", |_| "2027-01-15 04:00".into()),
        ("10.5", |_| "10.05".into()),
        ("2pm", |_| "2:00 AM".into()),
        ("9:30", |_| "9:03".into()),
        ("9:30", |_| "19:30".into()),
        // The field has kept the half of the day that was there before.
        ("9:30", |_| "9:30 PM".into()),
        ("2027-01-15 2:30", |_| "2027-01-15 2:30 PM".into()),
        ("12/03/2027", |_| "03 Dec 2027".into()),
        ("25/03/2027", |_| "25 May 2027".into()),
        ("3/5/24", |_| "03/05/1924".into()),
        ("2027-03-12", |_| "Dec 3, 2027".into()),
        ("5550102030", |_| "+1 555 010 203".into()),
        ("5550102030", |_| "15550102030".into()),
        ("12 March 2027", |_| "12/03/2028".into()),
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

/// The page reads the day the other way round, and shows that only once something else has the focus.
#[test]
fn a_field_that_changes_when_it_is_left_is_looked_at_before_the_next_step() {
    let turned = |text: &str| match text {
        "12/03/2027" => "03 Dec 2027".into(),
        "2027-03-12" => "Mar 12, 2027".into(),
        other => other.to_owned(),
    };
    let page = |replies: [Says; 2]| {
        let stage = form(field("Date", ""), str::to_owned, replies);
        let mut world = stage.world.borrow_mut();
        world.front_mut().things.push(field("Name", ""));
        world.leaves = Some(turned);
        drop(world);
        stage
    };
    let fills = |date: &'static str| {
        let steps = [fill("Date", date), fill("Name", "Kim"), press("Next")];
        let [date, name, next] = steps;
        says([date, name, next, done("Page two is open.")])
    };
    let again = || {
        says([
            fill("Date", "2027-03-12"),
            press("Next"),
            done("Page two is open."),
        ])
    };
    let mut stage = page([fills("12/03/2027"), again()]);
    let report = stage.play("travel on 12 March 2027, name Kim, and go on");
    assert_eq!(report.outcome, done_with("Page two is open."));
    let inputs = ["Fill Date in Sign up", "Fill Name in Sign up"];
    assert_eq!(stage.inputs()[..2], inputs);
    assert_eq!(stage.inputs().len(), 4, "{:?}", stage.inputs());
    let told = stage.told_ai(1);
    contains(&told, "the field \"Date\" now holds \"03 Dec 2027\"");
    contains(&told, "Nothing after that step was carried out");

    // The same day in other words.
    let mut stage = page([fills("2027-03-12"), nothing_more()]);
    assert_eq!(stage.play("travel on 12 March 2027, name Kim").turns, 1);

    // The last field before the button. Whatever comes after that has to wait for a look, if the page is still there.
    let things = |next: Effect| {
        let date = field("Date", "");
        vec![pane(
            2,
            "Notes",
            "Sign up",
            vec![date, button("Next", next)],
        )]
    };
    let reply = || says([fill("Date", "12/03/2027"), press("Next"), done("Page two.")]);
    for (next, turns) in [
        (Effect::Nothing, 2),
        (Effect::Open(Box::new(second_page())), 1),
    ] {
        let mut stage = self::stage(things(next), [reply(), says([say("It is in December.")])]);
        stage.world.borrow_mut().leaves = Some(turned);
        assert_eq!(stage.play("travel on 12 March 2027").turns, turns);
    }
}

/// Fills the first field and then the second one, where the first one changes as soon as the second one is used.
fn leaves(first: &'static str, text: &'static str, becomes: Takes, then: Says) -> Stage {
    let fields = [first, "City", "Street"].map(|name| field(name, ""));
    let steps = [
        fill(first, text),
        fill("City", "Pune"),
        done("Both are there."),
    ];
    let stage = stage(
        vec![pane(2, "Notes", "Sign up", fields.into())],
        [says(steps), then],
    );
    stage.world.borrow_mut().leaves = Some(becomes);
    stage
}

#[test]
fn a_change_is_told_once() {
    let then = says([fill("Street", "Station Road"), done("All three are there.")]);
    let mut stage = leaves("Name", "Kim Lee", |it| it.replace(" Lee", ""), then);
    let report = stage.play("fill in Kim Lee, Pune, Station Road");
    assert_eq!(
        (report.outcome, report.turns),
        (done_with("All three are there."), 2)
    );
    contains(&stage.told_ai(1), "the field \"Name\" now holds \"Kim\"");
}

/// "B2" in the field above a sheet, or the number of a page. It goes on with the work, and nobody has to hear of that each time.
#[test]
fn a_field_that_goes_on_by_itself_does_not_stop_the_work() {
    let play = |has_return: bool| {
        let next: Takes = |text| match text {
            "B2" => "B3".into(),
            "B3" => "B4".into(),
            other => other.into(),
        };
        let fields = ["Place", "Value"].map(|name| field(name, "")).into();
        let enter = Keys {
            key: "return".into(),
            ..Keys::default()
        };
        let enter = on("Place", move |id| Action::Key(id, enter.clone()));
        let first = [fill("Place", "B2")];
        let first = first.into_iter().chain(has_return.then_some(enter));
        let rest = || [fill("Value", "10"), fill("Value", "20"), done("Both.")];
        let replies = [
            Says {
                steps: first.chain(rest()).collect(),
                ..says([])
            },
            says([fill("Value", "20"), done("Both.")]),
            nothing_more(),
        ];
        let mut stage = stage(vec![pane(2, "Sheets", "Budget", fields)], replies);
        stage.world.borrow_mut().leaves = Some(next);
        let report = stage.play("put 10 and 20 into column B");
        assert_eq!(report.outcome, done_with("Both."));
        report.turns
    };
    assert_eq!(play(true), 1);
    assert_eq!(play(false), 2);
}

/// Otherwise the second one is wrong, and nobody ever hears of it.
#[test]
fn all_fields_that_change_at_once_are_told() {
    let things = ["First day", "Last day"].map(|name| field(name, ""));
    let mut things = Vec::from(things);
    things.push(button("Details", Effect::Nothing));
    let first = says([
        fill("First day", "04/03/2027"),
        fill("Last day", "05/03/2027"),
        press("Details"),
        done("Filled in."),
    ]);
    let mut stage = stage(
        vec![pane(2, "Notes", "Sign up", things)],
        [first, nothing_more()],
    );
    stage.after(2, Moment::Settle, |world| {
        for (at, value) in ["03 Apr 2027", "03 May 2027"].into_iter().enumerate() {
            world.front_mut().things[at].control.value = Some(value.into());
        }
    });
    stage.play("from 4 to 5 March 2027");
    let told = stage.told_ai(1);
    contains(&told, "the field \"First day\" now holds \"03 Apr 2027\"");
    contains(&told, "the field \"Last day\" now holds \"03 May 2027\"");
}

/// That is how people leave a field, too.
#[test]
fn a_field_that_changes_with_the_tab_or_the_return_key_is_looked_at() {
    let turns = |key: &str, text: &'static str, becomes: fn(&str) -> String| {
        let keys = Keys {
            key: key.into(),
            ..Keys::default()
        };
        let key = on("Day", move |id| Action::Key(id, keys.clone()));
        let first = says([fill("Day", text), key, done("Filled in.")]);
        let things = vec![field("Day", ""), field("City", "")];
        let mut stage = stage(
            vec![pane(2, "Notes", "Sign up", things)],
            [first, nothing_more()],
        );
        stage.world.borrow_mut().leaves = Some(becomes);
        let turns = stage.play("on 12 March 2027 at 9:30 with Sam").turns;
        if turns == 2 {
            contains(
                &stage.told_ai(1),
                &format!("now holds \"{}\"", becomes(text)),
            );
        }
        turns
    };
    for key in ["tab", "return"] {
        assert_eq!(
            turns(key, "12/03/2027", |_| "03 Dec 2027".into()),
            2,
            "{key}"
        );
        assert_eq!(
            turns(key, "2027-03-12", |_| "12 Mar 2027".into()),
            1,
            "{key}"
        );
    }
    assert_eq!(turns("return", "9:30", |_| "9:30 PM".into()), 2);
    // The return key chooses what an app offers for these letters, or it sends them.
    assert_eq!(turns("return", "sam", |_| "Sam Miller".into()), 1);
    assert_eq!(turns("return", "12/03/2027", |_| String::new()), 1);
}

/// A sheet makes something of its own of what is typed, once another cell is chosen.
#[test]
fn what_a_sheet_makes_of_a_value_is_looked_at() {
    fn read(text: &str) -> String {
        let shown = match text {
            "10.5" => "10. Mai",
            "3-4" => "4-Mar",
            "01234" => "1234",
            "1250" => "125",
            "3.14159" => "3.14",
            "10.6" => "11",
            "0.05" => "5%",
            "1200" => "\u{20b9}1,200.00",
            "1234567" => "1.23E+06",
            "99999" => "####",
            "=SUM(B1:B3)" => "6",
            other => other,
        };
        shown.into()
    }
    let tells = |text: &'static str, then: &str| {
        let cells = ["B4", "B5"].map(|name| {
            let mut cell = thing(Role::Cell, name, Effect::Nothing);
            cell.control.value = Some(String::new());
            cell
        });
        let keys = Keys {
            key: then.into(),
            ..Keys::default()
        };
        let next = match then {
            "typed" => None,
            "press" => Some(press("B5")),
            _ => Some(on("B4", move |id| Action::Key(id, keys.clone()))),
        };
        let steps = [types("B4", text)].into_iter().chain(next);
        let first = Says {
            steps: steps.chain([done("Written.")]).collect(),
            ..says([])
        };
        let sheet = pane(2, "Sheets", "Budget", cells.into());
        let mut stage = stage(vec![sheet], [first, nothing_more()]);
        stage.world.borrow_mut().leaves = Some(read);
        let turns = stage.play("put my numbers into column B").turns;
        let shown = read(text.trim_end());
        let told = format!("the cell \"B4\" now holds \"{shown}\"");
        turns > 1 && stage.told_ai(1).contains(&told)
    };
    for then in ["tab", "return", "press"] {
        for text in ["10.5", "3-4", "01234", "1250"] {
            assert!(tells(text, then), "{text} {then}");
        }
        for text in [
            "3.14159",
            "10.6",
            "0.05",
            "1200",
            "1234567",
            "99999",
            "=SUM(B1:B3)",
            "Kim",
            "17",
        ] {
            assert!(!tells(text, then), "{text} {then}");
        }
    }
    assert!(tells("10.5\t", "typed") && tells("01234\n", "typed"));
    assert!(!tells("3.14159\t", "typed"));
    // Until another cell is chosen, the sheet has not read it.
    assert!(!tells("10.5", "typed"));
}

/// After the key, the field above the sheet shows what is in the next cell.
#[test]
fn the_next_cell_is_no_mistake_in_the_last_one() {
    let turns = |key: &str, has_sheet: bool| {
        let keys = Keys {
            key: key.into(),
            ..Keys::default()
        };
        let mut things = vec![field("Content", "")];
        if has_sheet {
            things.extend(["B5", "B6"].map(|name| thing(Role::Row, name, Effect::Nothing)));
        }
        let steps = [
            fill("Content", "12/03/2027"),
            on("Content", move |id| Action::Key(id, keys.clone())),
            done("Written."),
        ];
        let sheet = pane(2, "Sheets", "Budget", things);
        let mut stage = stage(vec![sheet], [says(steps), nothing_more()]);
        stage.world.borrow_mut().leaves = Some(|_| "13/03/2027".into());
        stage.play("12/03/2027 belongs into B5").turns
    };
    for key in ["tab", "return"] {
        assert_eq!((turns(key, true), turns(key, false)), (1, 2), "{key}");
    }
}

/// The mail app shows a person there and no longer the address.
#[test]
fn an_address_that_becomes_a_person_has_arrived() {
    const KIM: &str = concat!("kim", "@", "example.com");
    let mut stage = leaves("To", KIM, |_| "\u{fffc}".into(), nothing_more());
    let report = stage.play(&format!("write to {KIM} in Pune"));
    assert_eq!(
        (report.outcome, report.turns),
        (done_with("Both are there."), 1)
    );
}

/// Half of a card number is still a part of it, and looks like no card any more.
#[test]
fn a_hidden_number_that_is_cut_later_stays_hidden() {
    let cut: Takes = |text| text.replace(' ', "").chars().take(12).collect();
    let mut stage = leaves("Card", "HIDDEN_CARD_1", cut, nothing_more());
    stage.play("my card is 5500 0000 0000 0004, and the city is Pune");
    assert_eq!(stage.value("Card"), "550000000000");
    let told = stage.told_ai(1);
    contains(&told, "the field \"Card\" does not hold all of it any more");
    assert!(!told.contains("55000000"), "{told}");
}

/// The next page in the same window asks for another person, in a field with the same name at the same place.
#[test]
fn a_field_on_another_page_is_another_field() {
    let play = |goes_on: bool| {
        let things = vec![field("Name", ""), button("Details", Effect::Nothing)];
        let mut page = pane(2, "Browser", "People", things);
        page.window.address = Some(Ok("https://example.com/1".into()));
        let steps = [
            fill("Name", "Kim 4"),
            press("Details"),
            done("The details are open."),
        ];
        let mut stage = stage(vec![page], [says(steps), nothing_more()]);
        stage.after(1, Moment::Settle, move |world| {
            let page = world.front_mut();
            if goes_on {
                page.window.address = Some(Ok("https://example.com/2".into()));
            }
            page.things[0].control.value = Some("Sam 5".into());
        });
        stage.play("write Kim 4 and open the details").turns
    };
    assert_eq!((play(true), play(false)), (1, 2));
}

fn nothing_more() -> Says {
    says([say("There is nothing more to do.")])
}

/// A name from a list that opened below the field.
#[test]
fn what_was_chosen_for_a_field_is_no_other_text() {
    let mut one = thing(Role::Row, "Munich, Germany", Effect::Nothing);
    one.control.in_list = true;
    let things = vec![field("City", ""), one, button("Next", Effect::Nothing)];
    let reply = says([
        fill("City", "Muenchen"),
        press("Munich, Germany"),
        done("The city is there."),
    ]);
    let mut stage = stage(
        vec![pane(2, "Notes", "Trip", things)],
        [reply, nothing_more()],
    );
    stage.world.borrow_mut().leaves = Some(|_| "Munich, Germany".into());
    assert_eq!(stage.play("put Munich there").turns, 1);
}

/// The list shows a text in one line. Whoever writes it back like that makes one line of a shopping list.
#[test]
fn a_text_does_not_lose_its_lines_by_accident() {
    const PLAN: &str = "Monday: paint the door\nThe key is back on Monday.\nWednesday: rest";
    let play = |cue: &dyn Fn() -> Cue, again: &dyn Fn() -> Cue| {
        let mut text = thing(Role::TextArea, "Plan", Effect::Nothing);
        text.control.value = Some(PLAN.into());
        let replies = [
            says([cue(), done("Saved.")]),
            says([again(), done("Saved.")]),
        ];
        let mut stage = stage(vec![pane(2, "Notes", "Plan", vec![text])], replies);
        let report = stage.play("write Tuesday instead of Monday");
        assert_eq!(report.outcome, done_with("Saved."));
        (report.turns, stage.value("Plan"), stage)
    };
    let one = || {
        fill(
            "Plan",
            "Tuesday: paint the door The key is back on Tuesday. Wednesday: rest",
        )
    };
    let lines = || {
        fill(
            "Plan",
            "Tuesday: paint the door\nThe key is back on Tuesday.\nWednesday: rest",
        )
    };
    let (turns, value, stage) = play(&one, &lines);
    assert_eq!((turns, value.lines().count()), (2, 3));
    assert_eq!(stage.inputs().len(), 1);
    contains(&stage.told_ai(1), "it would lose its lines");
    contains(&stage.told_ai(1), "Nothing after that step was carried out");
    // Whoever means it sends it again.
    let (turns, value, _) = play(&one, &one);
    assert_eq!((turns, value.lines().count()), (2, 1));
    // Two of them belong together now.
    let two = || {
        fill(
            "Plan",
            "Tuesday: paint the door\nThe key is back on Tuesday. Wednesday: rest",
        )
    };
    assert_eq!(play(&two, &lines).0, 1);
    // Another text, and one with its lines.
    assert_eq!(play(&lines, &lines).0, 1);
    assert_eq!(play(&|| fill("Plan", "Buy milk"), &lines).0, 1);

    let words = |old: &'static str, new: &'static str| {
        on("Plan", move |control| Action::Replace {
            control,
            old: old.into(),
            new: new.into(),
        })
    };
    let across = || {
        words(
            "paint the door The key is back on Monday.",
            "paint the door The key is back on Tuesday.",
        )
    };
    assert_eq!(play(&across, &lines).0, 2);
    let whole = || {
        words(
            "paint the door The key is back on Monday.",
            "paint the door\nThe key is back on Tuesday.",
        )
    };
    assert_eq!(play(&whole, &lines).0, 1);
    assert_eq!(
        play(&|| words("Monday: paint", "Tuesday: paint"), &lines).0,
        1
    );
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
    for name in ["Next", "Next step", "Go on", "Forward", "Continue"] {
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
    // Two people, two tabs, or two entries that a page calls only a text.
    fn entry() -> Thing {
        let mut entry = text("Sam Miller");
        entry.control.in_list = true;
        entry
    }
    for two in [
        || thing(Role::Row, "Sam Miller", Effect::Nothing),
        || thing(Role::Tab, "Inbox", Effect::Nothing),
        entry,
    ] {
        let twice = told(vec![two(), two()]);
        contains(&twice, ", looks the same as [1000]");
    }
    let texts = told(vec![text("12:30"), text("12:30")]);
    assert!(!texts.contains(", looks the same as ["), "{texts}");
}
