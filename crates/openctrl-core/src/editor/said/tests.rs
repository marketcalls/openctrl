//! Sentences as people say them, each with the exact orders that it has to be. By topic, so that a missing one is easy to see.

mod asking;
mod design;
mod effects;
mod further;
mod indian;
mod marks;
mod no_orders;
mod odd;
mod several;
mod slides;
mod speech;
mod tools;
mod whole;

use super::color::named as color;
use super::{Seen, understand};
use crate::editor::{Amount, At, Order, Said, Setting, Side, Tool, Which};
use Amount::{Steps, To};

/// A picture on which nothing was put yet.
fn fresh() -> Seen {
    Seen::default()
}

/// Five marks, and one of them is chosen.
fn chosen() -> Seen {
    Seen {
        marks: 5,
        is_chosen: true,
        tool: Tool::Arrow,
        styles: vec!["red".into(), "Big warning".into()],
        ..Seen::default()
    }
}

/// Five marks, and none of them is chosen.
fn marked() -> Seen {
    Seen {
        marks: 5,
        ..Seen::default()
    }
}

/// A part of the picture is chosen.
fn with_part() -> Seen {
    Seen {
        has_part: true,
        ..Seen::default()
    }
}

/// All of them at once, so that one run shows everything that is wrong.
#[track_caller]
fn check(seen: &Seen, expected: Vec<(&str, Vec<Order>)>) {
    let wrong = expected.into_iter().filter_map(|(text, orders)| {
        let said = understand(text, seen);
        let is_right = said == Said::Orders(orders.clone());
        (!is_right).then(|| format!("{text}\n  is  {said:?}\n  not {orders:?}"))
    });
    let wrong: Vec<_> = wrong.collect();
    assert!(
        wrong.is_empty(),
        "{} wrong\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The same for what is no order.
#[track_caller]
fn check_said(seen: &Seen, expected: &Said, texts: &str) {
    let texts = texts.split('|').map(str::trim);
    let wrong = texts.filter_map(|text| {
        let said = understand(text, seen);
        (said != *expected).then(|| format!("{text}\n  is {said:?}"))
    });
    let wrong: Vec<_> = wrong.collect();
    assert!(
        wrong.is_empty(),
        "{} are not {expected:?}\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn put(tool: Tool, settings: Vec<Setting>, at: At) -> Order {
    Order::Put { tool, settings, at }
}

fn set(which: Which, settings: Vec<Setting>) -> Order {
    Order::Set { which, settings }
}

/// What is chosen gets these.
fn it(settings: Vec<Setting>) -> Order {
    set(Which::Chosen, settings)
}

fn at(name: &str) -> At {
    At::Named(name.into())
}

fn each(names: &[&str]) -> At {
    At::Each(names.iter().map(|name| at(name)).collect())
}

fn beside(place: At, side: Side) -> At {
    At::Beside(Box::new(place), side)
}

fn from_to(from: At, to: At) -> At {
    At::FromTo(Box::new(from), Box::new(to))
}

fn beyond(place: At, side: Side) -> At {
    At::Beyond(Box::new(place), side)
}

fn ink(name: &str) -> Setting {
    Setting::Color(color(name))
}

fn words(text: &str) -> Setting {
    Setting::Words(text.into())
}

fn number(number: usize) -> Which {
    Which::Numbers(vec![number])
}
