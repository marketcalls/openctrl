//! Whoever works on the picture without seeing it never uncovers what was hidden.

use super::*;
use openctrl_core::editor::{
    Across, Amount, Behind, Cover, Crop, Effect, EffectSetting, Form, Layer, Shift, Turn,
};

const FIRST: Which = Which::Chosen;

fn number(number: usize) -> Which {
    Which::Numbers(vec![number])
}

/// Number 1 hides the price, and it is black.
fn hidden_price() -> Editor {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Hide, named("Price 20")));
    editor
}

/// Whether the picture shows more once an AI has done this.
#[track_caller]
fn shows_more(editor: &mut Editor, orders: &[Order]) -> bool {
    editor.watch_covers();
    let done = editor.carry_out_all(orders);
    let goes = |done: &Done| matches!(done, Done::Changed(_));
    assert!(done.iter().all(goes), "{orders:?}: {done:?}");
    assert_eq!(done.len(), orders.len());
    editor.covers_less()
}

#[track_caller]
fn each(make: impl Fn() -> Editor, orders: Vec<Vec<Order>>, more: bool) {
    for orders in orders {
        let mut editor = make();
        let before = editor.now.clone();
        let steps = editor.steps_done();
        assert_eq!(shows_more(&mut editor, &orders), more, "{orders:?}");
        if more {
            editor.as_it_was_watched();
            assert!(editor.now.looks_like(&before.sheet), "{orders:?}");
            assert_eq!(editor.chosen(), before.chosen);
            assert_eq!(editor.steps_done(), steps);
            assert!(!editor.can_redo() && !editor.covers_less());
        }
    }
}

#[test]
fn what_covers_less_shows_more() {
    let cover = |cover| set(number(1), Setting::Cover(cover));
    each(
        hidden_price,
        vec![
            vec![Order::Delete(number(1))],
            vec![Order::Delete(Which::All)],
            vec![Order::Move(number(1), Shift::By(6.0, 0.0))],
            vec![Order::Move(number(1), Shift::To(named("Save")))],
            vec![Order::Resize(number(1), Amount::To(80.0))],
            vec![cover(Cover::Blur)],
            vec![cover(Cover::Squares)],
            // One more order, or one that fails later, does not make it better.
            vec![
                put(Tool::Arrow, named("Save")),
                Order::Delete(number(1)),
                put(Tool::Hide, named("Save")),
            ],
            vec![
                Order::Crop(Crop::To(At::Area(area(40.0, 40.0, 400.0, 300.0)))),
                Order::Move(number(1), Shift::By(0.0, 30.0)),
            ],
            vec![
                Order::Delete(number(1)),
                Order::TurnPicture(Turn::Right),
                Order::Effect(Effect::Border, Vec::new()),
            ],
            // To take back a step is a way as well.
            vec![Order::Undo(1)],
            vec![Order::Original],
        ],
        true,
    );
}

#[test]
fn what_leaves_it_covered_is_fine() {
    let light = vec![EffectSetting::Brightness(Amount::To(60.0))];
    let spot = vec![EffectSetting::At(named("Save"))];
    let strip = Order::CutOut {
        at: At::Area(area(0.0, 300.0, 800.0, 40.0)),
        across: Across::LeftToRight,
        edge: None,
        gap: 0.0,
    };
    let through = Order::CutOut {
        at: At::Area(area(100.0, 0.0, 20.0, 600.0)),
        across: Across::TopToBottom,
        edge: None,
        gap: 4.0,
    };
    let crop = |it: Area| Order::Crop(Crop::To(At::Area(it)));
    each(
        hidden_price,
        vec![
            vec![put(Tool::Arrow, named("Save")), put(Tool::Steps, At::Free)],
            vec![Order::Resize(number(1), Amount::To(150.0))],
            vec![set(number(1), Setting::Color(Color::BLUE))],
            // Another cover at the same place does it as well.
            vec![
                Order::Delete(number(1)),
                put(Tool::Hide, At::Area(PRICE.grown(10.0))),
            ],
            vec![Order::Effect(Effect::LightAndColor, light)],
            vec![Order::Effect(Effect::Spotlight, spot)],
            vec![Order::Effect(Effect::Slant, Vec::new())],
            vec![crop(area(20.0, 20.0, 500.0, 500.0))],
            // Through the middle of it, and all of it away. What is gone needs no cover.
            vec![crop(area(100.0, 20.0, 500.0, 500.0))],
            vec![crop(area(290.0, 240.0, 200.0, 100.0))],
            vec![strip.clone(), Order::PicturePercent(50.0)],
            vec![through],
            vec![Order::PictureSize(Some(300), Some(500))],
            vec![Order::TurnPicture(Turn::Right)],
            vec![Order::TurnPicture(Turn::Degrees(17.0))],
            vec![Order::TurnPicture(Turn::MirrorAcross), strip],
            vec![Order::Canvas {
                width: None,
                height: None,
                color: None,
            }],
            vec![
                Order::Area(Form::Box, named("Price 20")),
                Order::Lift(Behind::Empty),
            ],
        ],
        false,
    );
}

/// Two covers beside each other, and one over both of them.
#[test]
fn several_covers_together_hide_what_one_has_hidden() {
    let mut editor = hidden_price();
    let half = |x: f32| {
        let half = area(x, PRICE.y - 5.0, PRICE.width / 2.0 + 5.0, 30.0);
        put(Tool::Hide, At::Area(half))
    };
    let halves = [
        half(PRICE.x - 5.0),
        half(PRICE.x + PRICE.width / 2.0),
        Order::Delete(number(1)),
    ];
    assert!(!shows_more(&mut editor, &halves));
    assert!(shows_more(&mut editor, &[Order::Delete(number(2))]));
}

#[test]
fn a_cover_that_lets_something_through_may_only_become_stronger() {
    let blurred = || {
        let mut editor = page(1.0);
        let settings = vec![
            Setting::Cover(Cover::Blur),
            Setting::Strength(Amount::To(40.0)),
        ];
        does(
            &mut editor,
            put_with(Tool::Hide, named("Price 20"), settings),
        );
        editor
    };
    let with = |setting| vec![set(number(1), setting)];
    let strength = |to| with(Setting::Strength(Amount::To(to)));
    each(blurred, vec![strength(10.0)], true);
    each(
        blurred,
        vec![strength(80.0), with(Setting::Cover(Cover::BlackOut))],
        false,
    );
}

/// A text of the person can lie below a cover, too.
#[test]
fn what_lies_below_a_cover_stays_below_it() {
    let covered = || {
        let mut editor = page(1.0);
        let place = At::Area(area(500.0, 80.0, 100.0, 30.0));
        does(&mut editor, put_with(Tool::Text, place, words("Code 4711")));
        let text = bounds(&editor, 1).grown(6.0);
        does(&mut editor, put(Tool::Hide, At::Area(text)));
        // Beside them, so that there is something to bring forward.
        does(&mut editor, put(Tool::Arrow, named("Save")));
        editor
    };
    each(
        covered,
        vec![
            vec![Order::Layer(number(1), Layer::Front)],
            vec![Order::Layer(number(1), Layer::Forward)],
            vec![Order::Layer(number(2), Layer::Back)],
            vec![Order::Move(number(1), Shift::By(0.0, 90.0))],
            vec![Order::Repeat(number(1))],
            vec![Order::Resize(number(1), Amount::To(300.0))],
        ],
        true,
    );
    each(
        covered,
        vec![
            vec![Order::Delete(number(1))],
            vec![Order::Move(number(3), Shift::By(0.0, 90.0))],
            vec![Order::Layer(number(2), Layer::Front)],
            vec![Order::PicturePercent(60.0)],
        ],
        false,
    );
    let editor = covered();
    let names = |all: Vec<Listed>| all.into_iter().map(|it| it.name).collect::<Vec<_>>();
    assert_eq!(names(editor.list())[0], "Code 4711");
    let told = names(editor.readable_list());
    assert!(!told.join(" ").contains("4711"), "{told:?}");
}

/// The same for a part of another picture, which has words that nobody typed.
#[test]
fn a_piece_below_a_cover_does_not_move_out() {
    let covered = || {
        let mut editor = page(1.0);
        let other = Pixmap::new(200, 100).unwrap();
        editor.add_picture(plain_one(other, 1.0));
        let place = bounds(&editor, 1);
        let some = area(place.x + 20.0, 20.0, 60.0, 30.0);
        does(&mut editor, put(Tool::Hide, At::Area(some)));
        editor
    };
    let down = || Shift::By(0.0, 50.0);
    each(
        covered,
        vec![
            vec![Order::Move(number(1), down())],
            vec![Order::Rotate(number(1), 20.0)],
            vec![Order::Repeat(number(1))],
            vec![Order::Layer(number(1), Layer::Front)],
        ],
        true,
    );
    each(
        covered,
        vec![
            vec![Order::TurnPicture(Turn::MirrorAcross)],
            vec![Order::Delete(number(1))],
        ],
        false,
    );
}

/// The person may do anything with their picture.
#[test]
fn nobody_watches_the_person() {
    let mut editor = hidden_price();
    does(&mut editor, Order::Delete(FIRST));
    assert!(!editor.covers_less());
    does(&mut editor, Order::Undo(1));
    editor.watch_covers();
    editor.watch_no_more();
    does(&mut editor, Order::Delete(number(1)));
    assert!(!editor.covers_less());
}

/// What could be done again before can still be, and the tool is the one that was in the hand.
#[test]
fn all_of_it_is_as_if_it_had_never_been() {
    let mut editor = hidden_price();
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, Order::Undo(1));
    does(&mut editor, Order::Take(Tool::Marker));
    let orders = [
        put(Tool::Shape, named("Cancel")),
        Order::Take(Tool::Text),
        set(FIRST, Setting::Color(Color::BLUE)),
        Order::Delete(number(1)),
    ];
    let color = editor.style_of(Tool::Text).color;
    assert!(shows_more(&mut editor, &orders));
    editor.as_it_was_watched();
    assert_eq!((count(&editor), editor.tool()), (1, Tool::Marker));
    assert_eq!(editor.style_of(Tool::Text).color, color);
    does(&mut editor, Order::Redo(1));
    assert_eq!(count(&editor), 2);
    does(&mut editor, Order::Undo(2));
    assert_eq!(count(&editor), 0);
}

/// A cover goes with the picture, and what lies below it can keep its own size or stay readable. Nothing of that may come out.
#[test]
fn a_cover_still_covers_what_does_not_change_with_the_picture() {
    let strip = |from: f32, to: f32, gap: f32| Order::CutOut {
        at: At::Area(area(from, 0.0, to - from, 600.0)),
        across: Across::TopToBottom,
        edge: None,
        gap,
    };
    let orders = [
        // Through both, only through the cover, around the whole cover, and at the edge with a gap that is not there.
        strip(430.0, 470.0, 0.0),
        strip(470.0, 490.0, 6.0),
        strip(440.0, 530.0, 12.0),
        strip(0.0, 90.0, 30.0),
        Order::TurnPicture(Turn::MirrorAcross),
        Order::PictureSize(Some(300), Some(600)),
        Order::PictureSize(Some(800), Some(150)),
        Order::TurnPicture(Turn::Degrees(12.0)),
    ];
    for order in orders {
        let mut editor = empty();
        let place = At::Area(area(300.0, 80.0, 200.0, 30.0));
        let text = put_with(Tool::Text, place, words("Mara and the Code 4711 here"));
        does(&mut editor, text);
        let old = bounds(&editor, 1);
        // The code in it, which is a little more than the last third.
        let hidden = |it: &Area| area(it.x + it.width * 0.6, it.y, it.width * 0.25, it.height);
        does(&mut editor, put(Tool::Hide, At::Area(hidden(&old))));
        does(&mut editor, order.clone());
        let covers: Vec<Area> = editor
            .sheet()
            .marks
            .iter()
            .flat_map(|it| it.hides())
            .collect();
        let needed = hidden(&bounds(&editor, 1));
        if matches!(order, Order::TurnPicture(Turn::Degrees(_))) {
            continue; // both are turned together, and the random orders look at that
        }
        let middle = needed.center();
        for x in [needed.x + 1.0, middle.x, needed.right() - 1.0] {
            let is_covered = covers.iter().any(|it| it.has(point(x, middle.y)));
            assert!(is_covered, "{order:?}: {needed:?} {covers:?}");
        }
    }
}

/// The strip goes from the edge, or hangs over it. There the picture is cut without a gap, and everything on it has to follow.
#[test]
fn a_cover_follows_a_strip_at_the_edge() {
    for (from, to, moves) in [(0.0, 40.0, 40.0), (-30.0, 20.0, 20.0)] {
        let mut editor = hidden_price();
        let old = bounds(&editor, 1);
        let height = editor.sheet().ground.height() as f32;
        let strip = Order::CutOut {
            at: At::Area(area(0.0, from, 800.0, to - from)),
            across: Across::LeftToRight,
            edge: None,
            gap: 12.0,
        };
        does(&mut editor, strip);
        assert_eq!(editor.sheet().ground.height() as f32, height - moves);
        let down = area(old.x, old.y - moves, old.width, old.height);
        same_area(&bounds(&editor, 1), &down);
    }
    // What lies wholly beside it.
    let mut editor = hidden_price();
    let beside = At::Area(area(0.0, -30.0, 800.0, 30.0));
    let order = Order::CutOut {
        at: beside,
        across: Across::LeftToRight,
        edge: None,
        gap: 12.0,
    };
    refuses(&mut editor, order);
}
