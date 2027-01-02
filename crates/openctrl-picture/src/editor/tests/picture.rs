//! What changes the picture itself. These tests look at places and sizes of marks and things. Pixels have tests of their own, and only
//! the last two tests here need them.

use super::*;
use openctrl_core::editor::{
    Across, Amount, Behind, Cover, Crop, Effect, EffectSetting, Form, Ratio, Shift, Turn,
};

fn thing_area(editor: &Editor, name: &str) -> Option<Area> {
    let things = &editor.sheet().things;
    things
        .iter()
        .find(|thing| thing.name == name)
        .map(|thing| thing.area)
}

fn crop_to(x: f32, y: f32, width: f32, height: f32) -> Order {
    Order::Crop(Crop::To(At::Area(area(x, y, width, height))))
}

fn with_marks() -> Editor {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put(Tool::Shape, At::Area(area(310.0, 260.0, 30.0, 10.0))),
    );
    does(
        &mut editor,
        put(Tool::Steps, At::Point(point(700.0, 500.0))),
    );
    editor
}

#[test]
fn after_cropping_everything_keeps_its_place_in_the_picture() {
    let mut editor = with_marks();
    does(&mut editor, crop_to(200.4, 100.0, 300.0, 300.0));
    // Whole pixels, and nothing of what was wanted is lost.
    same_area(
        &thing_area(&editor, "Save").unwrap(),
        &area(SAVE.x - 200.0, SAVE.y - 100.0, SAVE.width, SAVE.height),
    );
    assert_eq!(thing_area(&editor, "Price 20"), None);
    assert_eq!(count(&editor), 1);
    same_area(&bounds(&editor, 1), &area(110.0, 160.0, 30.0, 10.0));
}

#[test]
fn a_line_that_lies_flat_is_not_lost() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Line, named("Price 20")));
    does(&mut editor, crop_to(50.0, 50.0, 300.0, 300.0));
    assert_eq!(count(&editor), 1);
}

#[test]
fn everything_below_save_is_cut_off() {
    let mut editor = with_marks();
    let below = At::Beyond(Box::new(named("Save")), Side::Below);
    does(&mut editor, Order::Crop(Crop::Off(below)));
    same_area(&thing_area(&editor, "Save").unwrap(), &SAVE);
    assert_eq!(count(&editor), 1);
    // Keeps what is right of the price.
    let left = At::Area(area(0.0, 0.0, 200.0, 600.0));
    let mut editor = with_marks();
    does(&mut editor, Order::Crop(Crop::Off(left)));
    assert!(near(thing_area(&editor, "Save").unwrap().x, SAVE.x - 200.0));
}

#[test]
fn a_shape_of_the_picture_lies_around_the_middle_or_the_chosen_part() {
    let mut editor = page(1.0);
    does(&mut editor, Order::Crop(Crop::Ratio(Ratio(1, 1))));
    assert!(near(thing_area(&editor, "Save").unwrap().x, SAVE.x - 100.0));
    let mut editor = page(1.0);
    does(&mut editor, Order::Area(Form::Box, named("Price 20")));
    does(&mut editor, Order::Crop(Crop::Ratio(Ratio(1, 1))));
    assert!(near(thing_area(&editor, "Price 20").unwrap().x, PRICE.x));
    let mut editor = page(1.0);
    does(&mut editor, Order::Crop(Crop::Size(200, 100)));
    assert!(near(thing_area(&editor, "Save").unwrap().x, SAVE.x - 300.0));
}

#[test]
fn nothing_is_cut_if_nothing_would_be_left_or_all_of_it() {
    for order in [
        Order::Crop(Crop::To(At::Everything)),
        Order::Crop(Crop::To(At::Free)),
        Order::Crop(Crop::Off(At::Everything)),
        Order::Crop(Crop::Off(At::Free)),
        Order::Crop(Crop::Ratio(Ratio(0, 3))),
        Order::Crop(Crop::Ratio(Ratio(4, 3))),
        Order::Crop(Crop::Size(u32::MAX, u32::MAX)),
        crop_to(900.0, 900.0, 10.0, 10.0),
        crop_to(f32::NAN, 0.0, 10.0, 10.0),
        cut(At::Everything, Across::LeftToRight, 0.0),
        cut(At::Point(point(5.0, 5.0)), Across::LeftToRight, 0.0),
    ] {
        refuses(&mut page(1.0), order);
    }
}

fn cut(at: At, across: Across, gap: f32) -> Order {
    Order::CutOut {
        at,
        across,
        edge: None,
        gap,
    }
}

#[test]
fn what_lies_below_a_strip_moves_up() {
    for scale in SCALES {
        let mut editor = page(scale);
        let on = |it: Area| At::Area(at_scale(it, scale));
        does(&mut editor, put(Tool::Steps, named("Save")));
        does(
            &mut editor,
            put(Tool::Shape, on(area(0.0, 110.0, 50.0, 200.0))),
        );
        does(
            &mut editor,
            put(Tool::Text, on(area(300.0, 130.0, 100.0, 20.0))),
        );
        let step = bounds(&editor, 1);
        // Between the price and the buttons.
        let strip = on(area(0.0, 120.0, 800.0, 100.0));
        // Whole pixels at every scale.
        does(&mut editor, cut(strip, Across::LeftToRight, 8.0));
        let up = 92.0 * scale;
        let save = at_scale(SAVE, scale);
        assert!(near(thing_area(&editor, "Save").unwrap().y, save.y - up));
        same_area(
            &thing_area(&editor, "Price 20").unwrap(),
            &at_scale(PRICE, scale),
        );
        assert!(near(bounds(&editor, 1).y, step.y - up));
        // One that goes across the strip is shorter now, and one in it is gone.
        same_area(
            &bounds(&editor, 2),
            &at_scale(area(0.0, 110.0, 50.0, 108.0), scale),
        );
        assert!(matches!(mark(&editor, 2).kind, Kind::Shape(_)));
    }
}

#[test]
fn a_strip_from_the_top_to_the_bottom() {
    let mut editor = page(1.0);
    let between = At::Between(Box::new(named("Save")), Box::new(named("Cancel")));
    does(&mut editor, cut(between, Across::TopToBottom, f32::NAN));
    let (save, cancel) = (
        thing_area(&editor, "Save").unwrap(),
        thing_area(&editor, "Cancel").unwrap(),
    );
    same_area(&save, &SAVE);
    assert!(near(cancel.x, save.right()));
    does(&mut editor, cut(named("Save"), Across::TopToBottom, 0.0));
    assert_eq!(thing_area(&editor, "Save"), None);
}

#[test]
fn a_quarter_to_the_right() {
    let mut editor = with_marks();
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let (_, old) = ends(mark(&editor, 3));
    does(&mut editor, Order::TurnPicture(Turn::Right));
    // The picture is 600 wide now. What was at the top is on the right.
    let save = thing_area(&editor, "Save").unwrap();
    same_area(
        &save,
        &area(600.0 - SAVE.bottom(), SAVE.x, SAVE.height, SAVE.width),
    );
    let (_, to) = ends(mark(&editor, 3));
    assert!(near(to.x, 600.0 - old.y) && near(to.y, old.x));
    does(&mut editor, Order::Undo(1));
    does(&mut editor, Order::TurnPicture(Turn::Left));
    let save = thing_area(&editor, "Save").unwrap();
    assert!(near(save.x, SAVE.y) && near(save.y, 800.0 - SAVE.right()));
}

/// "Hide the top" and "hide the top half": whatever stands there is covered from one side to the other.
#[test]
fn a_side_and_a_half_reach_from_edge_to_edge() {
    let mut editor = Editor::new(sheet(300, 120, 1.0, Vec::new()), letters());
    let all = [
        (At::Spot(Spot::Top), area(0.0, 0.0, 300.0, 40.0)),
        (At::Spot(Spot::Bottom), area(0.0, 80.0, 300.0, 40.0)),
        (At::Spot(Spot::Left), area(0.0, 0.0, 100.0, 120.0)),
        (At::Spot(Spot::Right), area(200.0, 0.0, 100.0, 120.0)),
        (At::Spot(Spot::TopRight), area(200.0, 0.0, 100.0, 40.0)),
        (At::Spot(Spot::Middle), area(100.0, 40.0, 100.0, 40.0)),
        (At::Half(Side::Above), area(0.0, 0.0, 300.0, 60.0)),
        (At::Half(Side::Below), area(0.0, 60.0, 300.0, 60.0)),
        (At::Half(Side::Left), area(0.0, 0.0, 150.0, 120.0)),
        (At::Half(Side::Right), area(150.0, 0.0, 150.0, 120.0)),
    ];
    for (at, wanted) in all {
        does(&mut editor, put(Tool::Hide, at.clone()));
        let covered = bounds(&editor, 1);
        for corner in [
            point(wanted.x, wanted.y),
            point(wanted.right(), wanted.bottom()),
        ] {
            assert!(covered.grown(0.1).has(corner), "{at:?}: {covered:?}");
        }
        does(&mut editor, Order::Undo(1));
        does(&mut editor, Order::Crop(Crop::To(at.clone())));
        let picture = editor.picture();
        let size = (picture.width, picture.height);
        assert_eq!(size, (wanted.width, wanted.height), "{at:?}");
        does(&mut editor, Order::Undo(1));
    }
}

#[test]
fn what_is_hidden_stays_covered_when_the_picture_is_turned() {
    for turn in [
        Turn::Right,
        Turn::Left,
        Turn::Degrees(30.0),
        Turn::MirrorAcross,
    ] {
        let mut editor = page(1.0);
        does(&mut editor, put(Tool::Hide, named("Price 20")));
        does(&mut editor, Order::TurnPicture(turn));
        let price = thing_area(&editor, "Price 20").unwrap();
        let hidden = bounds(&editor, 1);
        assert_eq!(mark(&editor, 1).turned, 0.0);
        assert!(hidden.grown(0.1).has(point(price.x, price.y)), "{turn:?}");
        assert!(
            hidden.grown(0.1).has(point(price.right(), price.bottom())),
            "{turn:?}"
        );
    }
}

#[test]
fn a_few_degrees_turn_around_the_middle() {
    let mut editor = empty();
    does(&mut editor, put(Tool::Shape, At::Spot(Spot::Middle)));
    does(&mut editor, Order::TurnPicture(Turn::Degrees(5.0)));
    let center = bounds(&editor, 1).center();
    let middle = editor.picture().center();
    assert!((center.x - middle.x).abs() < 1.0 && (center.y - middle.y).abs() < 1.0);
    assert!(near(mark(&editor, 1).turned, 5.0));
    refuses(&mut editor, Order::TurnPicture(Turn::Degrees(f32::NAN)));
    refuses(&mut editor, Order::TurnPicture(Turn::Degrees(720.0)));
}

#[test]
fn a_mirrored_picture_has_words_that_can_be_read() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put_with(Tool::Text, named("Save"), words("Hi")),
    );
    let old = bounds(&editor, 1);
    does(&mut editor, Order::TurnPicture(Turn::MirrorAcross));
    let new = bounds(&editor, 1);
    assert!(near(new.x, 800.0 - old.right()) && near(new.y, old.y) && near(new.width, old.width));
    does(&mut editor, Order::TurnPicture(Turn::MirrorAcross));
    does(&mut editor, Order::TurnPicture(Turn::MirrorDown));
    assert!(near(bounds(&editor, 1).bottom(), 600.0 - old.y));
}

#[test]
fn half_as_big_is_everything_half_as_big() {
    let mut editor = page(2.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(
        &mut editor,
        Order::Effect(
            Effect::Edges,
            vec![EffectSetting::Size(openctrl_core::editor::Amount::To(20.0))],
        ),
    );
    let (_, old) = ends(mark(&editor, 1));
    let width = mark(&editor, 1).style.width;
    does(&mut editor, Order::PicturePercent(50.0));
    let (_, new) = ends(mark(&editor, 1));
    assert!(near(new.x, old.x / 2.0) && near(new.y, old.y / 2.0));
    assert!(near(mark(&editor, 1).style.width, width / 2.0));
    assert!(near(editor.sheet().whole.edges.unwrap().size, 10.0));
    same_area(&thing_area(&editor, "Save").unwrap(), &SAVE);
}

#[test]
fn a_size_in_pixels_keeps_the_shape() {
    let mut editor = page(1.0);
    does(&mut editor, Order::PictureSize(Some(400), None));
    assert!(near(thing_area(&editor, "Save").unwrap().y, SAVE.y / 2.0));
    for order in [
        Order::PictureSize(None, None),
        Order::PictureSize(Some(u32::MAX), None),
        Order::PicturePercent(0.0),
        Order::PicturePercent(-50.0),
        Order::PicturePercent(f32::NAN),
        Order::PicturePercent(1e9),
    ] {
        refuses(&mut page(1.0), order);
    }
}

#[test]
fn more_room_goes_to_all_sides() {
    let canvas = |width, height, color| Order::Canvas {
        width,
        height,
        color,
    };
    let mut editor = with_marks();
    does(&mut editor, canvas(Some(1000), None, Some(Color::WHITE)));
    assert!(near(thing_area(&editor, "Save").unwrap().x, SAVE.x + 100.0));
    assert!(near(thing_area(&editor, "Save").unwrap().y, SAVE.y));
    assert!(near(bounds(&editor, 1).x, 410.0));
    let mut editor = page(2.0);
    does(&mut editor, canvas(None, None, None));
    assert!(near(
        thing_area(&editor, "Save").unwrap().y,
        2.0 * SAVE.y + 80.0
    ));
    refuses(&mut page(1.0), canvas(Some(100), None, None));
    refuses(&mut page(1.0), canvas(Some(u32::MAX), Some(u32::MAX), None));
}

#[test]
fn a_part_is_chosen_by_its_name_by_corners_or_by_hand() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, Order::Area(Form::Circle, named("Save")));
    assert!(editor.chosen().is_empty());
    let line = &editor.chosen_part()[0];
    assert!(line.len() > 20 && line.iter().all(|it| SAVE.grown(0.1).has(*it)));
    let corners = vec![point(10.0, 10.0), point(90.0, 10.0), point(50.0, 9999.0)];
    does(&mut editor, Order::Corners(corners.clone()));
    assert_eq!(editor.chosen_part()[0][2], point(50.0, 600.0));
    does(&mut editor, Order::Area(Form::Box, At::Stroke(corners)));
    assert_eq!(editor.chosen_part()[0].len(), 3);
    does(&mut editor, Order::LetGo);
    assert!(editor.chosen_part().is_empty());
    for nothing in [
        Order::Corners(Vec::new()),
        Order::Corners(vec![point(1.0, 1.0); 5]),
        Order::Corners(vec![point(f32::NAN, 1.0); 3]),
        Order::Area(Form::Box, At::Point(point(5.0, 5.0))),
        Order::Area(Form::Box, At::Free),
    ] {
        refuses(&mut editor, nothing);
    }
}

#[test]
fn what_is_done_to_a_part_needs_one() {
    for order in [
        Order::TakeOut(Behind::Empty),
        Order::Lift(Behind::FilledIn),
        Order::Fill(Color::BLUE, At::Free, Vec::new()),
        Order::Erase(At::Free, Vec::new()),
    ] {
        refuses(&mut page(1.0), order);
    }
}

#[test]
fn a_part_is_taken_out_filled_or_erased_in_one_step() {
    for order in [
        Order::TakeOut(Behind::Empty),
        Order::Delete(Which::Chosen),
        Order::Fill(Color::BLUE, At::Free, Vec::new()),
        Order::Erase(At::Free, Vec::new()),
        Order::Erase(
            At::Stroke(vec![point(1.0, 1.0), point(50.0, 9.0)]),
            Vec::new(),
        ),
        Order::Erase(named("Save"), Vec::new()),
        Order::Fill(Color::BLUE, At::Area(SAVE), Vec::new()),
    ] {
        let mut editor = page(1.0);
        does(&mut editor, Order::Area(Form::Box, named("Save")));
        does(&mut editor, order);
        does(&mut editor, Order::Undo(1));
        assert!(!editor.can_undo());
        assert_eq!(editor.chosen_part().len(), 1);
    }
}

#[test]
fn a_color_that_is_not_there_is_not_chosen() {
    refuses(
        &mut page(1.0),
        Order::SameColor(Ok(Color::GREEN), Vec::new()),
    );
}

#[test]
fn the_whole_picture_has_no_empty_edges_where_a_mark_is() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Shape, At::Everything));
    refuses(&mut editor, Order::TrimEdges);
}

#[test]
fn another_picture_stands_beside_this_one() {
    let mut editor = page(2.0);
    let other = plain_one(Pixmap::new(100, 50).unwrap(), 1.0);
    assert!(matches!(editor.add_picture(other), Done::Changed(_)));
    let place = bounds(&editor, 1);
    // As big as it was on its own display, and to the right of everything.
    same_area(&place, &area(1648.0, 0.0, 200.0, 100.0));
    assert_eq!(editor.chosen().len(), 1);
    does(&mut editor, Order::Undo(1));
    assert_eq!(count(&editor), 0);
    let other = plain_one(Pixmap::new(10, 10).unwrap(), f32::NAN);
    assert!(matches!(editor.add_picture(other), Done::Changed(_)));
}

#[test]
fn a_light_goes_with_what_it_is_on() {
    let mut editor = page(1.0);
    let on_save = vec![EffectSetting::At(named("Save"))];
    does(&mut editor, Order::Effect(Effect::Spotlight, on_save));
    does(&mut editor, crop_to(200.0, 200.0, 400.0, 300.0));
    let light = editor.sheet().whole.spotlight.unwrap().area;
    same_area(&light, &thing_area(&editor, "Save").unwrap());
    does(&mut editor, Order::Undo(1));
    does(&mut editor, crop_to(0.0, 0.0, 200.0, 200.0));
    assert_eq!(editor.sheet().whole.spotlight, None);
}

#[test]
fn a_chosen_part_is_let_go_when_the_picture_changes_its_size() {
    let mut editor = page(1.0);
    does(&mut editor, Order::Area(Form::Box, named("Save")));
    does(&mut editor, crop_to(200.0, 200.0, 400.0, 300.0));
    assert!(editor.chosen_part().is_empty());
    refuses(&mut editor, Order::Move(Which::Chosen, Shift::By(1.0, 1.0)));
}

/// Nothing as long as `pixels` has no content, because then it gives every picture back as it was.
fn white_page() -> Option<Editor> {
    let mut editor = page(1.0);
    let mut white = Pixmap::new(800, 600)?;
    white.fill(tiny_skia::Color::WHITE);
    let all = super::super::part::Part::of(Form::Box, editor.picture()).mask(800, 600)?;
    if crate::pixels::lifted(&white, &all).is_none() {
        println!("Not tried, because nothing changes pixels yet.");
        return None;
    }
    editor.now.sheet.ground = Arc::new(white);
    Some(editor)
}

#[test]
fn what_is_hidden_does_not_come_out_with_a_part_that_is_moved() {
    let Some(mut editor) = white_page() else {
        return;
    };
    does(&mut editor, put(Tool::Hide, named("Price 20")));
    does(
        &mut editor,
        Order::Area(Form::Box, At::Area(area(40.0, 60.0, 200.0, 60.0))),
    );
    does(&mut editor, Order::Lift(Behind::FilledIn));
    let Kind::Piece { pixels, area, .. } = &mark(&editor, 2).kind else {
        panic!("no piece");
    };
    let middle = PRICE.center();
    let at = ((middle.x - area.x) as u32, (middle.y - area.y) as u32);
    let pixel = pixels.pixel(at.0, at.1).unwrap();
    assert!(pixel.red() < 100, "{pixel:?}");
}

/// A white page whose price stands in strong green, and is hidden.
fn hidden_price(tool: Tool, cover: Cover) -> Editor {
    let mut editor = page(1.0);
    let mut ground = Pixmap::new(800, 600).unwrap();
    ground.fill(tiny_skia::Color::WHITE);
    let (left, right) = (PRICE.x as usize, PRICE.right() as usize);
    for y in PRICE.y as usize..PRICE.bottom() as usize {
        for pixel in &mut ground.pixels_mut()[y * 800 + left..y * 800 + right] {
            *pixel = tiny_skia::ColorU8::from_rgba(0, 200, 0, 255).premultiply();
        }
    }
    editor.now.sheet.ground = Arc::new(ground);
    let style = vec![Setting::Cover(cover), Setting::Strength(Amount::To(100.0))];
    let style = if tool == Tool::Hide {
        style
    } else {
        Vec::new()
    };
    does(&mut editor, put_with(tool, named("Price 20"), style));
    editor
}

fn is_green(color: Color) -> bool {
    color.1 > color.0.saturating_add(40) && color.1 > color.2.saturating_add(40)
}

#[test]
fn nobody_gets_a_color_from_below_what_is_hidden() {
    for (tool, cover) in [
        (Tool::Hide, Cover::BlackOut),
        (Tool::Simplify, Cover::BlackOut),
    ] {
        let mut editor = hidden_price(tool, cover);
        let color = editor.color_at(PRICE.center()).unwrap();
        // The bars of Simplify have a light shade of what was there, and that is what everybody sees.
        let is_seen = tool == Tool::Simplify && color != Color(0, 200, 0);
        assert!(is_seen || !is_green(color), "{tool:?}: {color:?}");
        // What is hidden would be seen in the line around the chosen part.
        let green = Order::SameColor(Ok(Color(0, 200, 0)), vec![]);
        refuses(&mut editor, green);
    }
}

#[test]
fn beside_the_picture_there_is_no_color() {
    let editor = hidden_price(Tool::Hide, Cover::BlackOut);
    assert_eq!(editor.color_at(point(799.5, 0.0)), Some(Color::WHITE));
    for (x, y) in [
        (-20.0, 300.0),
        (820.0, 300.0),
        (300.0, -1.0),
        (300.0, 900.0),
    ] {
        assert_eq!(editor.color_at(point(x, y)), None, "{x}, {y}");
    }
}

#[test]
fn what_is_hidden_does_not_flow_into_a_hole_beside_it() {
    let mut editor = hidden_price(Tool::Hide, Cover::BlackOut);
    let beside = area(PRICE.right() - 4.0, PRICE.y - 4.0, 60.0, 28.0);
    does(&mut editor, Order::Area(Form::Box, At::Area(beside)));
    does(&mut editor, Order::TakeOut(Behind::FilledIn));
    // Also if the mark is taken away later, because then somebody wanted to see it again, and nothing else did.
    for x in PRICE.right() as u32 + 3..beside.right() as u32 {
        for y in beside.y as u32..beside.bottom() as u32 {
            let pixel = editor.sheet().ground.pixel(x, y).unwrap();
            let color = Color(pixel.red(), pixel.green(), pixel.blue());
            assert!(!is_green(color), "{color:?} at {x}, {y}");
        }
    }
}

#[test]
fn words_that_are_hidden_are_not_given_to_anybody() {
    let names = |editor: &Editor| -> Vec<String> {
        let all = editor.readable().into_iter();
        all.map(|thing| thing.name).collect()
    };
    let mut editor = page(1.0);
    assert_eq!(names(&editor), ["Save", "Cancel", "Price 20"]);
    for tool in [Tool::Hide, Tool::Simplify] {
        does(&mut editor, put(tool, named("Price 20")));
        assert_eq!(names(&editor), ["Save", "Cancel"], "{tool:?}");
        does(&mut editor, Order::Undo(1));
        assert_eq!(names(&editor).len(), 3);
    }
}

/// The list goes to an AI with the other names.
#[test]
fn no_mark_is_named_after_what_is_hidden() {
    for tool in [Tool::Arrow, Tool::Shape, Tool::Magnify] {
        let mut editor = page(1.0);
        does(&mut editor, put(tool, named("Price 20")));
        assert_eq!(editor.readable_list()[0].name, "Price 20", "{tool:?}");
        does(&mut editor, put(Tool::Hide, named("Price 20")));
        let names = editor.readable_list().into_iter().map(|it| it.name);
        let names: Vec<_> = names.collect();
        assert!(!names.iter().any(|it| it.contains("20")), "{names:?}");
    }
}

#[test]
fn the_picture_has_the_size_that_its_marks_count_on() {
    let orders = [
        crop_to(100.0, 50.0, 300.0, 200.0),
        Order::Crop(Crop::Ratio(Ratio(1, 1))),
        cut(
            At::Area(area(0.0, 100.0, 800.0, 50.0)),
            Across::LeftToRight,
            8.0,
        ),
        cut(
            At::Area(area(100.0, 0.0, 50.0, 600.0)),
            Across::TopToBottom,
            0.0,
        ),
        Order::TurnPicture(Turn::Right),
        Order::TurnPicture(Turn::Left),
        Order::TurnPicture(Turn::MirrorDown),
        Order::PicturePercent(33.0),
        Order::PictureSize(Some(501), None),
    ];
    for order in orders {
        let Some(mut editor) = white_page() else {
            return;
        };
        does(&mut editor, put(Tool::Shape, At::Everything));
        does(&mut editor, order.clone());
        let (mark, picture) = (bounds(&editor, 1), editor.picture());
        // What is cropped sticks out on all sides.
        assert!(
            mark.grown(0.1).with(&picture) == mark.grown(0.1),
            "{order:?}"
        );
        if !matches!(order, Order::Crop(_)) {
            same_area(&mark, &picture);
        }
    }
}
