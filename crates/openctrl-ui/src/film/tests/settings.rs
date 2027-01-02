//! The rows of the settings, without a window.

use super::*;
use crate::film::rows::{End, Now, Press, Pull, Pulled, Row, of_tool, orders_for};
use openctrl_core::album::{self, Does, Search};
use openctrl_core::film::{Kind, Size, Steps, Tracks, What};

fn now<'a>(cutter: &'a Cutter, recorded: &'a Recorded, ways: &'a Ways) -> Now<'a> {
    Now {
        recorded,
        changes: cutter.changes(),
        chosen: cutter.chosen(),
        hidden: cutter.changes().hidden.first().map(|it| it.id),
        here: Millis(21_000),
        ways,
        large: None,
    }
}

/// With a cut, a hidden place, new ends and a sentence to openctrl.
fn changed(recorded: &Recorded) -> Cutter {
    let mut changes = Changes::first(recorded);
    changes.cut_out(part(12_000, 18_000));
    let area = openctrl_core::editor::Area {
        x: 10.0,
        y: 10.0,
        width: 100.0,
        height: 50.0,
    };
    changes.hide(area, part(0, 48_000));
    (changes.start, changes.end) = (Millis(1_000), Some(Millis(47_000)));
    let mut cutter = Cutter::new(Arc::new(recorded.clone()), changes, Steps::default());
    let choose = Order::Choose(Moment::At(Millis(12_000)), Moment::At(Millis(18_000)));
    cutter.carry_out(&choose, Millis(0));
    cutter
}

fn presses(row: &Row) -> Vec<Press> {
    match row {
        Row::Slide(slide) => vec![(slide.gives)(slide.at(0.3)), (slide.gives)(slide.at(0.8))],
        Row::Buttons(all) => all.iter().map(|(_, press)| press.clone()).collect(),
        Row::Strip { choices, .. } => choices.iter().map(|(_, press)| press.clone()).collect(),
        Row::Switch { press, .. } | Row::Do { press, .. } => vec![press.clone()],
        Row::Heading { .. } | Row::Hidden { .. } | Row::Note(_) => Vec::new(),
    }
}

fn orders(row: &Row) -> Vec<Vec<Order>> {
    let orders = presses(row).into_iter().filter_map(|it| match it {
        Press::Orders(orders) => Some(orders),
        _ => None,
    });
    orders.collect()
}

/// No button does nothing but say that it cannot.
#[test]
fn everything_in_the_settings_works() {
    let recorded = recorded();
    for tool in Tool::all() {
        let before = changed(&recorded);
        let rows = of_tool(tool, &now(&before, &recorded, &Ways::default()));
        assert!(matches!(&rows[0], Row::Heading { title, .. } if *title == tool.name()));
        for orders in rows.iter().flat_map(orders) {
            let mut cutter = changed(&recorded);
            let done = cutter.carry_out_all(&orders, Millis(21_000), By::Person);
            let done = done.unwrap_or_else(|why| panic!("{tool:?} {orders:?}: {why}"));
            let refused = done.iter().any(|it| matches!(it, Done::Not(_)));
            // What is chosen already may be pressed again.
            let is_strip = |order: &Order| {
                matches!(
                    order,
                    Order::CameraSize(_) | Order::CameraIn(_) | Order::CameraForm(_)
                )
            };
            assert!(
                !refused || orders.iter().any(is_strip),
                "{tool:?} {orders:?}"
            );
        }
    }
}

/// Whoever looks for one of these finds it at the same place with every tool, and never twice.
#[test]
fn sound_picture_and_saving_are_there_with_every_tool() {
    let recorded = recorded();
    let cutter = changed(&recorded);
    let ways = Ways::default();
    for tool in Tool::all() {
        let rows = of_tool(tool, &now(&cutter, &recorded, &ways));
        let titles = rows.iter().filter_map(|it| match it {
            Row::Heading { title, .. } => Some(*title),
            _ => None,
        });
        let titles: Vec<_> = titles.collect();
        let once: std::collections::BTreeSet<_> = titles.iter().collect();
        assert_eq!(once.len(), titles.len(), "{titles:?}");
        assert_eq!(titles.last(), Some(&"Save as"));
        assert!(
            rows.iter()
                .any(|it| matches!(it, Row::Slide(it) if it.label == "My voice"))
        );
    }
}

/// What was not recorded cannot be switched on afterwards, so nothing promises it.
#[test]
fn only_what_was_recorded_has_settings() {
    let silent = Recorded {
        tracks: Tracks::default(),
        ..recorded()
    };
    let sound = Recorded {
        kind: Kind::Sound,
        ..recorded()
    };
    let ways = Ways::default();
    for (recorded, no) in [
        (
            &silent,
            ["My voice", "Computer", "Camera", "Pointer and clicks"].as_slice(),
        ),
        (
            &sound,
            ["This moment as a picture", "Moving GIF"].as_slice(),
        ),
    ] {
        let changes = Changes::first(recorded);
        let cutter = Cutter::new(Arc::new(recorded.clone()), changes, Steps::default());
        for tool in Tool::all() {
            for row in of_tool(tool, &now(&cutter, recorded, &ways)) {
                let words = format!("{row:?}");
                let heading = matches!(row, Row::Heading { .. });
                for name in no {
                    assert!(heading || !words.contains(name), "{tool:?}: {words}");
                }
            }
        }
    }
}

/// A part that is a cut already changes, and there is never a second one beside it.
#[test]
fn pulling_a_cut_changes_this_one() {
    let recorded = recorded();
    let mut cutter = changed(&recorded);
    let pull = Pull {
        what: Pulled::Chosen,
        part: part(12_000, 18_000),
        end: End::To,
        to: Millis(20_000),
    };
    let ways = Ways::default();
    let orders = orders_for(pull.what, pull.result(), &now(&cutter, &recorded, &ways));
    cutter
        .carry_out_all(&orders, Millis(0), By::Person)
        .unwrap();
    let out: Vec<_> = cutter
        .changes()
        .cuts
        .iter()
        .filter(|it| it.is_out())
        .collect();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].part, part(12_000, 20_000));
    cutter
        .carry_out_all(&[Order::Undo(1)], Millis(0), By::Person)
        .unwrap();
    assert_eq!(cutter.changes(), changed(&recorded).changes());
}

/// One that moves would stand still if it was hidden anew, and show what it hid.
#[test]
fn a_hidden_place_that_moves_keeps_its_time() {
    let recorded = recorded();
    let mut changes = changed(&recorded).changes().clone();
    let mut second = changes.hidden[0].places[0];
    (second.at, second.area.x) = (Millis(20_000), 300.0);
    changes.hidden[0].places.push(second);
    let cutter = Cutter::new(Arc::new(recorded.clone()), changes, Steps::default());
    let ways = Ways::default();
    let now = now(&cutter, &recorded, &ways);
    assert_eq!(orders_for(Pulled::Hidden, part(0, 9_000), &now), []);
    let rows = of_tool(Tool::Hide, &now);
    assert!(
        !rows
            .iter()
            .any(|it| matches!(it, Row::Slide(it) if it.label == "From"))
    );
}

#[test]
fn neither_end_goes_past_the_other() {
    let mut pull = Pull {
        what: Pulled::Chosen,
        part: part(12_000, 18_000),
        end: End::From,
        to: Millis(30_000),
    };
    assert_eq!(pull.result(), part(17_900, 18_000));
    (pull.end, pull.to) = (End::To, Millis(0));
    assert_eq!(pull.result(), part(12_000, 12_100));
}

/// The same for the two that lead to another window. What they ask the app for stands in `studio/cutting/host.rs`.
#[test]
fn the_words_of_library_and_take_do_the_same() {
    let library = album::read(title::LIBRARY).unwrap();
    assert_eq!(library.does, Does::Show(Search::default()));
    let take = openctrl_core::film::read(title::TAKE).unwrap();
    assert_eq!(take.what, What::AreaByHand);
}

/// Whatever a tooltip tells somebody to say has to be understood, and do the same as the button.
#[test]
fn the_words_of_every_button_do_the_same() {
    let recorded = recorded();
    let cutter = changed(&recorded);
    let of_size = |size| Ways {
        size,
        ..Ways::default()
    };
    let sizes = [Size::Usual, Size::MEDIUM_GIF, Size::SMALL_GIF].map(of_size);
    let seen = cutter.seen(Millis(21_000), false);
    for (ways, tool) in sizes
        .iter()
        .flat_map(|it| Tool::all().map(move |tool| (it, tool)))
    {
        for row in of_tool(tool, &now(&cutter, &recorded, ways)) {
            for press in presses(&row) {
                let Some(words) = press.in_words() else {
                    continue;
                };
                let Said::Orders(said) = understand(&words, &seen) else {
                    panic!("nobody understands {words}");
                };
                if let Press::Orders(orders) = press {
                    assert!(said == orders, "{words}: {said:?}, not {orders:?}");
                }
            }
        }
    }
}
