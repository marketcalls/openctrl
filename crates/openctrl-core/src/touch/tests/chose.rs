//! Whoever wants no questions has ordered what they chose themselves: by its number, by its key or by its whole name.

use super::*;
use crate::wish::Wish;
use std::cell::RefCell;
use std::rc::Rc;

struct NoQuestions;

impl Person for NoQuestions {
    fn show(&mut self, _: Scene) {}

    fn allows(&mut self, question: &Question, _: bool, _: &Signal) -> Consent {
        panic!("{question:?}")
    }

    fn wants_no_questions(&self) -> bool {
        true
    }

    fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<Wish> {
        None
    }

    fn wait_for_resume(&mut self, _: &Signal) {}

    fn added(&mut self) -> Vec<Wish> {
        vec![]
    }
}

fn told(text: &str) -> Told {
    Told {
        words: Some(text.into()),
        ..Told::default()
    }
}

/// By the real rules.
fn order(touch: &Touch, told: &Told, desk: &mut Desk) -> Touched {
    let judge = |action: &Action, target: &Target, told: &Told| {
        Rules::default().judge(action, target, told)
    };
    let system = Some(System::Mac);
    ask_for(touch, told, &mut NoQuestions, desk, system, &judge)
}

fn shop() -> Desk {
    Desk::new(controls(&[
        (Role::Button, "Kaufen"),
        (Role::Button, "Buy now"),
        (Role::TextArea, "Message"),
    ]))
}

fn is_left_out(end: &Touched) -> bool {
    matches!(end, Touched::Over(Outcome::Said(why)) if why.starts_with("Left out"))
}

#[test]
fn a_number_and_a_whole_name_are_an_order() {
    let mut desk = shop();
    let Touched::Which(numbered) = order(&Touch::ShowNumbers, &told("show numbers"), &mut desk)
    else {
        panic!("no numbers");
    };
    for (text, pressed) in [("click 1", "Kaufen"), ("2", "Buy now")] {
        let mut desk = shop();
        let touch = read_number(text, &numbered).unwrap();
        order(&touch, &told(text), &mut desk);
        assert_eq!(desk.pressed(), [pressed], "{text}");
    }
    for text in ["click kaufen", "select kaufen"] {
        let mut desk = shop();
        order(&read(text).unwrap(), &told(text), &mut desk);
        assert_eq!(desk.pressed(), ["Kaufen"], "{text}");
    }
}

/// "Click now" fits "Buy now", but nobody has said "buy".
#[test]
fn a_part_of_a_name_is_no_order() {
    let mut desk = shop();
    let end = order(
        &read("click now").unwrap_or(named("now")),
        &told("click now"),
        &mut desk,
    );
    assert!(is_left_out(&end), "{end:?}");
    assert!(desk.did.is_empty());
}

fn named(name: &str) -> Touch {
    Touch::Named(name.into(), How::Press)
}

/// The person has not seen the translation, so it may name something else.
#[test]
fn a_translation_alone_is_no_choice() {
    let mut desk = shop();
    let lost = Told {
        translated_from: Some("Tamil".into()),
        ..told("click kaufen")
    };
    let end = order(&read("click kaufen").unwrap(), &lost, &mut desk);
    assert!(is_left_out(&end), "{end:?}");
}

/// Return sends in many fields for a message.
#[test]
fn a_key_is_an_order() {
    let mut desk = shop();
    desk.controls[2].focused = true;
    desk.controls[2].value = Some("Hello".into());
    let end = order(
        &read("press enter").unwrap(),
        &told("press enter"),
        &mut desk,
    );
    assert!(matches!(end, Touched::Over(Outcome::Done(_))), "{end:?}");
    assert_eq!(desk.did.len(), 1);
}

#[test]
fn an_item_of_an_open_menu_can_be_chosen_as_well() {
    let send = |text: &str| {
        let mut desk = Desk::with_menus();
        desk.bar[0].1.extend(["Kaufen", "Buy this"]);
        desk.open = Some(0);
        let touch = read(text).unwrap_or(named("this"));
        let end = order(&touch, &told(text), &mut desk);
        (
            is_left_out(&end),
            desk.did.iter().any(|it| matches!(it, Action::Menu(_))),
        )
    };
    assert_eq!(send("click kaufen"), (false, true));
    assert_eq!(send("click this"), (true, false));
}

/// What the rules hear with each step.
fn choices(touch: &Touch, desk: &mut Desk) -> Vec<bool> {
    let heard = Rc::new(RefCell::new(vec![]));
    let hears = heard.clone();
    let judge = move |action: &Action, target: &Target, told: &Told| {
        hears.borrow_mut().push(told.chose_it);
        fake::go(action, target)
    };
    let system = Some(System::Mac);
    ask_for(
        touch,
        &told("as I said"),
        &mut NoQuestions,
        desk,
        system,
        &judge,
    );
    heard.take()
}

/// A dictated text can come from anywhere, and what it is typed into was not chosen by name.
#[test]
fn a_dictated_text_is_no_choice() {
    let mut desk = shop();
    desk.controls[2].focused = true;
    desk.controls[2].value = Some(String::new());
    let types = Touch::Type("Hello".into(), None);
    let heard = choices(&types, &mut desk);
    assert!(!heard.is_empty() && !heard.contains(&true), "{heard:?}");
}

#[test]
fn what_is_dragged_by_its_number_is_chosen() {
    let all = shop().controls;
    let drag = Touch::Move(Box::new(all[0].clone()), Box::new(all[1].clone()));
    assert_eq!(choices(&drag, &mut shop()), [true]);
}

#[test]
fn a_point_of_the_grid_is_chosen_as_well() {
    let mut desk = grid::board(1);
    let numbered = grid::grid("show grid", &mut desk);
    let at = numbered.places()[11];
    desk.written = Some(vec![grid::word("Kaufen", at.x - 20.0, at.y - 6.0)]);
    let touch = read_number("click 12", &numbered).unwrap();
    let end = order(&touch, &told("click 12"), &mut desk);
    assert_eq!(end, done("Clicked there"));
}
