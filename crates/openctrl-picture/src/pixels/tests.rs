use super::*;
use openctrl_core::editor::{Across, Area, Behind, EdgeForm, Turn};
use tiny_skia::PremultipliedColorU8;

const SEEN_THROUGH: [u8; 4] = [0, 0, 0, 0];

fn opaque(color: Color) -> [u8; 4] {
    [color.0, color.1, color.2, 255]
}

/// Draws a picture by asking for the color of each place.
fn picture(width: u32, height: u32, color: impl Fn(u32, u32) -> Color) -> Pixmap {
    let mut new = Pixmap::new(width, height).unwrap();
    for (index, pixel) in new.pixels_mut().iter_mut().enumerate() {
        let Color(red, green, blue) = color(index as u32 % width, index as u32 / width);
        *pixel = PremultipliedColorU8::from_rgba(red, green, blue, 255).unwrap();
    }
    new
}

/// Every pixel has a color of its own, as long as the picture is small.
fn many_colors(width: u32, height: u32) -> Pixmap {
    picture(width, height, |x, y| Color(x as u8, y as u8, 77))
}

fn plain(width: u32, height: u32, color: Color) -> Pixmap {
    picture(width, height, |_, _| color)
}

fn at(picture: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let pixel = picture.pixel(x, y).unwrap();
    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
}

fn size(picture: &Pixmap) -> (u32, u32) {
    (picture.width(), picture.height())
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

fn mask_of(picture: &Pixmap, has: impl Fn(u32, u32) -> bool) -> Mask {
    let mut mask = Mask::new(picture.width(), picture.height()).unwrap();
    let width = picture.width();
    for (index, covered) in mask.data_mut().iter_mut().enumerate() {
        *covered = 255 * u8::from(has(index as u32 % width, index as u32 / width));
    }
    mask
}

/// How far two colors are from each other, by the channel that differs most.
fn apart(one: [u8; 4], other: [u8; 4]) -> u8 {
    let channels = one.iter().zip(other);
    channels
        .map(|(one, other)| one.abs_diff(other))
        .max()
        .unwrap()
}

/// What no picture may have: a color that is stronger than what can be seen of it.
fn is_sound(picture: &Pixmap) -> bool {
    let pixels = picture.pixels().iter();
    let mut strongest = pixels.map(|p| (p.red().max(p.green()).max(p.blue()), p.alpha()));
    strongest.all(|(color, alpha)| color <= alpha)
}

#[test]
fn cropping_keeps_exactly_the_part() {
    let old = many_colors(40, 30);
    let new = crop(&old, area(10.0, 5.0, 20.0, 12.0)).unwrap();
    assert_eq!(size(&new), (20, 12));
    assert_eq!(at(&new, 0, 0), at(&old, 10, 5));
    assert_eq!(at(&new, 19, 11), at(&old, 29, 16));
    // What was dragged beyond the picture ends at its edge.
    let new = crop(&old, area(-50.0, 20.0, 60.0, 500.0)).unwrap();
    assert_eq!(size(&new), (10, 10));
    assert_eq!(at(&new, 0, 0), at(&old, 0, 20));
}

#[test]
fn nothing_is_left_of_an_area_outside_of_the_picture() {
    let old = many_colors(40, 30);
    for outside in [
        area(50.0, 0.0, 10.0, 10.0),
        area(0.0, 0.0, 0.0, 0.0),
        area(10.0, 10.0, -5.0, -5.0),
        area(f32::NAN, 0.0, 10.0, 10.0),
        area(0.0, 0.0, 10.0, f32::NAN),
    ] {
        assert!(crop(&old, outside).is_none(), "{outside:?}");
    }
    let all = area(
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
        f32::INFINITY,
        f32::INFINITY,
    );
    // From minus infinity by infinity is no place at all.
    assert!(crop(&old, all).is_none());
}

#[test]
fn a_strip_is_taken_out_and_the_rest_moves_together() {
    let old = many_colors(40, 30);
    let new = cut_out(&old, (10.0, 18.0), Across::LeftToRight, None, 0.0).unwrap();
    assert_eq!(size(&new), (40, 22));
    assert_eq!(at(&new, 7, 9), at(&old, 7, 9));
    assert_eq!(at(&new, 7, 10), at(&old, 7, 18));
    assert_eq!(at(&new, 39, 21), at(&old, 39, 29));
    // The same the other way round, and with a gap that one sees through.
    let new = cut_out(&old, (18.0, 10.0), Across::TopToBottom, None, 3.0).unwrap();
    assert_eq!(size(&new), (35, 30));
    assert_eq!(at(&new, 9, 4), at(&old, 9, 4));
    for x in 10..13 {
        assert_eq!(at(&new, x, 4), SEEN_THROUGH);
    }
    assert_eq!(at(&new, 13, 4), at(&old, 18, 4));
}

#[test]
fn a_strip_at_the_edge_of_the_picture_leaves_no_gap() {
    let old = many_colors(40, 30);
    let new = cut_out(
        &old,
        (20.0, 99.0),
        Across::LeftToRight,
        Some(EdgeForm::Torn),
        8.0,
    );
    assert_eq!(size(&new.unwrap()), (40, 20));
    let new = cut_out(&old, (-5.0, 12.0), Across::TopToBottom, None, 8.0).unwrap();
    assert_eq!((size(&new), at(&new, 0, 0)), ((28, 30), at(&old, 12, 0)));
    for nothing_left in [(0.0, 30.0), (-9.0, 400.0), (f32::NAN, 12.0)] {
        assert!(cut_out(&old, nothing_left, Across::LeftToRight, None, 8.0).is_none());
    }
    // Nothing to take out.
    let same = cut_out(&old, (12.0, 12.0), Across::LeftToRight, None, 8.0).unwrap();
    assert_eq!(same.data(), old.data());
}

#[test]
fn nothing_of_the_strip_is_left_at_any_edge() {
    let (kept, secret) = (Color(0, 0, 200), Color(200, 0, 0));
    let old = picture(400, 300, |_, y| {
        if (120..180).contains(&y) {
            secret
        } else {
            kept
        }
    });
    for form in EdgeForm::ALL {
        let new = cut_out(&old, (120.0, 180.0), Across::LeftToRight, Some(form), 8.0).unwrap();
        assert_eq!(
            size(&new),
            (400, 248),
            "marks below move by 52, whatever the edge is"
        );
        assert!(is_sound(&new));
        // Torn paper is a warm white inside, so only a clear red would be the secret.
        let red = |p: &PremultipliedColorU8| p.red().saturating_sub(p.green()) > 5;
        assert!(!new.pixels().iter().any(red), "{form:?}");
        let middle = (0..400).all(|x| at(&new, x, 124) == SEEN_THROUGH);
        assert!(middle, "the gap is open, {form:?}");
        let far = (0..400).all(|x| at(&new, x, 80) == opaque(kept));
        assert!(far, "far from the cut nothing changes, {form:?}");
    }
}

#[test]
fn an_edge_is_the_same_each_time() {
    let old = many_colors(200, 200);
    let cut = || {
        cut_out(
            &old,
            (50.0, 90.0),
            Across::TopToBottom,
            Some(EdgeForm::Torn),
            4.0,
        )
    };
    assert_eq!(cut().unwrap().data(), cut().unwrap().data());
}

#[test]
fn quarters_and_mirrors_move_every_pixel_to_its_place() {
    let old = many_colors(40, 30);
    let corner = at(&old, 0, 0);
    let right = turned(&old, Turn::Right).unwrap();
    assert_eq!((size(&right), at(&right, 29, 0)), ((30, 40), corner));
    assert_eq!(at(&right, 0, 0), at(&old, 0, 29));
    let left = turned(&old, Turn::Left).unwrap();
    assert_eq!((size(&left), at(&left, 0, 39)), ((30, 40), corner));
    let across = turned(&old, Turn::MirrorAcross).unwrap();
    assert_eq!((size(&across), at(&across, 39, 0)), ((40, 30), corner));
    let down = turned(&old, Turn::MirrorDown).unwrap();
    assert_eq!((size(&down), at(&down, 0, 29)), ((40, 30), corner));
}

#[test]
fn going_round_ends_where_it_began() {
    let old = many_colors(37, 21);
    for (there, back) in [
        (Turn::Right, Turn::Left),
        (Turn::MirrorAcross, Turn::MirrorAcross),
        (Turn::MirrorDown, Turn::MirrorDown),
        (Turn::Degrees(90.0), Turn::Degrees(-90.0)),
        (Turn::Degrees(180.0), Turn::Degrees(-540.0)),
        (Turn::Degrees(270.0), Turn::Right),
        (Turn::Degrees(0.0), Turn::Degrees(360.0)),
    ] {
        let there = turned(&old, there).unwrap();
        let again = turned(&there, back).unwrap();
        assert_eq!(size(&again), size(&old));
        assert_eq!(again.data(), old.data());
    }
}

#[test]
fn turning_by_degrees_takes_the_room_it_needs() {
    let color = Color(20, 120, 220);
    let old = plain(200, 100, color);
    let new = turned(&old, Turn::Degrees(30.0)).unwrap();
    // 200 cos 30 + 100 sin 30, and 200 sin 30 + 100 cos 30.
    assert_eq!(size(&new), (224, 187));
    assert!(is_sound(&new));
    assert_eq!(at(&new, 0, 0), SEEN_THROUGH);
    assert_eq!(at(&new, 112, 93), opaque(color));
    // To the right means that the left end goes up.
    let highest = |x: u32| (0..187).find(|y| at(&new, x, *y)[3] > 128).unwrap();
    assert!(highest(60) < highest(200));
    assert!(turned(&old, Turn::Degrees(f32::NAN)).is_none());
    assert!(turned(&old, Turn::Degrees(f32::INFINITY)).is_none());
}

#[test]
fn a_new_size_keeps_colors_and_edges() {
    let (left, right) = (Color(250, 10, 30), Color(10, 20, 240));
    let old = picture(300, 200, |x, _| if x < 150 { left } else { right });
    for (width, height) in [(150, 100), (600, 400), (30, 20), (300, 50), (375, 250)] {
        let new = resized(&old, width, height).unwrap();
        assert_eq!(size(&new), (width, height));
        assert!(is_sound(&new));
        assert!(apart(at(&new, 1, height / 2), opaque(left)) <= 1);
        assert!(apart(at(&new, width - 2, height / 2), opaque(right)) <= 1);
        assert!(new.pixels().iter().all(|pixel| pixel.alpha() == 255));
    }
    let same = resized(&old, 300, 200).unwrap();
    assert_eq!(same.data(), old.data());
}

#[test]
fn a_much_smaller_picture_has_no_noise() {
    // Fine lines of black and white are a quiet gray from far away.
    let old = picture(1600, 900, |x, y| {
        let light = if (x + y) % 2 == 0 { 255 } else { 0 };
        Color(light, light, light)
    });
    let new = resized(&old, 97, 53).unwrap();
    let gray = |pixel: &PremultipliedColorU8| (124..=131).contains(&pixel.red());
    assert!(new.pixels().iter().all(gray));
}

#[test]
fn a_size_that_no_picture_can_have_gives_nothing() {
    let old = plain(20, 10, Color::RED);
    assert!(resized(&old, 0, 10).is_none());
    assert!(resized(&old, 10, 0).is_none());
    assert!(resized(&old, u32::MAX, u32::MAX).is_none());
    assert!(on_canvas(&old, (u32::MAX, 10), Point::default(), None).is_none());
    assert!(on_canvas(&old, (0, 10), Point::default(), None).is_none());
    assert_eq!(size(&resized(&old, 1, 1).unwrap()), (1, 1));
}

#[test]
fn a_canvas_has_its_color_and_the_picture_its_place() {
    let old = many_colors(20, 10);
    let place = Point { x: 5.0, y: 7.4 };
    let new = on_canvas(&old, (40, 30), place, Some(Color::GREEN)).unwrap();
    assert_eq!(size(&new), (40, 30));
    assert_eq!(at(&new, 0, 0), opaque(Color::GREEN));
    assert_eq!(at(&new, 5, 7), at(&old, 0, 0));
    assert_eq!(at(&new, 24, 16), at(&old, 19, 9));
    let clear = on_canvas(&old, (40, 30), place, None).unwrap();
    assert_eq!(at(&clear, 0, 0), SEEN_THROUGH);
    // A smaller canvas cuts it off on every side.
    let corner = Point { x: -4.0, y: -3.0 };
    let less = on_canvas(&old, (6, 5), corner, None).unwrap();
    assert_eq!((size(&less), at(&less, 0, 0)), ((6, 5), at(&old, 4, 3)));
    let far = Point {
        x: 1e9,
        y: f32::NAN,
    };
    let away = on_canvas(&old, (6, 5), far, Some(Color::RED)).unwrap();
    assert_eq!(at(&away, 3, 3), opaque(Color::RED));
}

#[test]
fn empty_edges_are_found_on_every_side() {
    let old = picture(100, 80, |x, y| {
        // A little noise, as a photo has it.
        let noise = ((x * 7 + y * 3) % 3) as u8;
        if (30..70).contains(&x) && (10..75).contains(&y) {
            Color(200, 30, 30)
        } else {
            Color(240 + noise, 240, 240)
        }
    });
    assert_eq!(without_empty_edges(&old), area(30.0, 10.0, 40.0, 65.0));
    // With content up to one edge, only the other ones are empty.
    let old = picture(
        100,
        80,
        |x, _| if x > 90 { Color::RED } else { Color::WHITE },
    );
    assert_eq!(without_empty_edges(&old), area(91.0, 0.0, 9.0, 80.0));
    // Nothing but one color is a picture as well.
    let all = area(0.0, 0.0, 100.0, 80.0);
    assert_eq!(without_empty_edges(&plain(100, 80, Color::BLUE)), all);
    assert_eq!(without_empty_edges(&Pixmap::new(100, 80).unwrap()), all);
}

#[test]
fn the_color_at_a_place() {
    let old = many_colors(40, 30);
    let color = |x, y| color_at(&old, Point { x, y });
    assert_eq!(color(12.0, 7.0), Some(Color(12, 7, 77)));
    assert_eq!(color(12.9, 7.9), Some(Color(12, 7, 77)));
    for (x, y) in [(-1.0, 7.0), (40.0, 7.0), (12.0, 30.5), (f32::NAN, 7.0)] {
        assert_eq!(color(x, y), None);
    }
    let clear = Pixmap::new(4, 4).unwrap();
    assert_eq!(color_at(&clear, Point::default()), None);
}

/// Two red boxes on white, and a dark one.
fn boxes() -> Pixmap {
    picture(120, 60, |x, y| match (x, y) {
        (10..40, 10..50) => Color(224, 54, 44),
        (60..90, 10..50) => Color(220, 58, 40),
        (100..110, 10..50) => Color::INK,
        _ => Color::WHITE,
    })
}

#[test]
fn the_same_color_with_and_without_hanging_together() {
    let old = boxes();
    let covered = |mask: &Mask, x: usize, y: usize| mask.data()[y * 120 + x];
    let everywhere = same_color(&old, Color::RED, None, 10.0).unwrap();
    assert_eq!(covered(&everywhere, 20, 20), 255);
    assert_eq!(covered(&everywhere, 70, 20), 255);
    assert_eq!(covered(&everywhere, 50, 20), 0);
    assert_eq!(covered(&everywhere, 105, 20), 0);
    let here = Some(Point { x: 20.0, y: 20.0 });
    let here = same_color(&old, Color::RED, here, 10.0).unwrap();
    assert_eq!(covered(&here, 39, 49), 255);
    assert_eq!(covered(&here, 70, 20), 0);
    let exactly = same_color(&old, Color(224, 54, 44), None, 0.0).unwrap();
    assert_eq!(covered(&exactly, 20, 20), 255);
    assert_eq!(covered(&exactly, 70, 20), 0);
    // So different that everything is the same.
    let all = same_color(&old, Color::RED, None, 100.0).unwrap();
    assert!(all.data().iter().all(|covered| *covered == 255));
    let beside = same_color(&old, Color::RED, Some(Point { x: -3.0, y: 2.0 }), 10.0);
    assert!(beside.unwrap().data().iter().all(|covered| *covered == 0));
}

#[test]
fn filling_leaves_no_rim_of_the_old_color() {
    // A red button with a white letter, soft at its edges as letters are.
    let button = Color(224, 54, 44);
    let old = picture(60, 40, |x, _| match x {
        30 => Color(240, 155, 150),
        31..36 => Color::WHITE,
        36 => Color(240, 155, 150),
        _ => button,
    });
    let place = Some(Point { x: 5.0, y: 5.0 });
    let part = same_color(&old, button, place, 15.0).unwrap();
    let new = filled(&old, &part, Color::BLUE, 0.0);
    assert!(is_sound(&new));
    assert_eq!(at(&new, 5, 5), opaque(Color::BLUE));
    assert_eq!(at(&new, 33, 5), opaque(Color::WHITE));
    let [red, _, blue, _] = at(&new, 30, 5);
    assert!(
        blue > red,
        "the soft pixel is blue and white now: {red} {blue}"
    );
    // The other half of the button does not hang together with this one.
    assert_eq!(at(&new, 50, 5), opaque(button));
    let half = filled(&old, &part, Color::BLUE, 0.5);
    let [red, _, blue, _] = at(&half, 5, 5);
    assert!(red.abs_diff(130) <= 2 && blue.abs_diff(130) <= 2);
    assert_eq!(filled(&old, &part, Color::BLUE, 1.0).data(), old.data());
}

#[test]
fn filling_works_where_one_sees_through() {
    let old = Pixmap::new(20, 20).unwrap();
    let place = Some(Point { x: 5.0, y: 5.0 });
    let part = same_color(&old, Color(0, 0, 0), place, 10.0).unwrap();
    assert_eq!(
        at(&filled(&old, &part, Color::RED, 0.0), 9, 9),
        opaque(Color::RED)
    );
}

#[test]
fn what_is_taken_out_leaves_a_hole_or_the_ground() {
    let ground = Color(236, 232, 240);
    let sun = |x: u32, y: u32| (x as i32 - 50).pow(2) + (y as i32 - 40).pow(2) < 400;
    let old = picture(
        100,
        80,
        |x, y| if sun(x, y) { Color::AMBER } else { ground },
    );
    let part = mask_of(&old, sun);
    let hole = taken_out(&old, &part, Behind::Empty);
    assert_eq!(at(&hole, 50, 40), SEEN_THROUGH);
    assert_eq!(at(&hole, 5, 5), opaque(ground));
    let whole = taken_out(&old, &part, Behind::FilledIn);
    let plain = whole.pixels().iter();
    let mut plain = plain.map(|p| [p.red(), p.green(), p.blue(), p.alpha()]);
    assert!(plain.all(|pixel| apart(pixel, opaque(ground)) <= 1));
}

#[test]
fn a_softly_changing_ground_goes_on_behind() {
    let sky = |x: u32, y: u32| Color(60 + (x / 2) as u8, 90 + (y / 2) as u8, 200 - (x / 4) as u8);
    let sun = |x: u32, y: u32| (80..200).contains(&x) && (50..130).contains(&y);
    let old = picture(
        300,
        200,
        |x, y| if sun(x, y) { Color::WHITE } else { sky(x, y) },
    );
    let new = taken_out(&old, &mask_of(&old, sun), Behind::FilledIn);
    for (x, y) in [(80, 50), (140, 90), (199, 129), (100, 120), (190, 60)] {
        let (is, should) = (at(&new, x, y), opaque(sky(x, y)));
        assert!(apart(is, should) <= 4, "{x} {y}: {is:?} {should:?}");
    }
    assert_eq!(at(&new, 20, 20), at(&old, 20, 20));
}

#[test]
fn a_neighbor_does_not_smear_into_what_is_filled_in() {
    // Two words in one line. The area around the second one touches a letter of the first one.
    let letter = |x: u32, y: u32| (40..50).contains(&x) && (20..40).contains(&y);
    let word = |x: u32, y: u32| (52..90).contains(&x) && (18..42).contains(&y);
    let old = picture(120, 60, |x, y| {
        if letter(x, y) || (word(x, y) && x % 5 < 3) {
            Color::INK
        } else {
            Color::WHITE
        }
    });
    let chosen = mask_of(&old, |x, y| (50..92).contains(&x) && (16..44).contains(&y));
    let new = taken_out(&old, &chosen, Behind::FilledIn);
    for x in 50..92 {
        assert!(apart(at(&new, x, 30), opaque(Color::WHITE)) <= 2, "{x}");
    }
}

#[test]
fn with_nothing_around_it_there_is_nothing_to_fill_in() {
    let old = plain(30, 20, Color::RED);
    let all = mask_of(&old, |_, _| true);
    let new = taken_out(&old, &all, Behind::FilledIn);
    assert!(new.data().iter().all(|byte| *byte == 0));
    let none = mask_of(&old, |_, _| false);
    for behind in [Behind::Empty, Behind::FilledIn] {
        assert_eq!(taken_out(&old, &none, behind).data(), old.data());
    }
    // One of another size is a mistake, and nothing is changed by it.
    let other = Mask::new(5, 5).unwrap();
    assert_eq!(taken_out(&old, &other, Behind::Empty).data(), old.data());
    assert_eq!(filled(&old, &other, Color::BLUE, 0.0).data(), old.data());
    assert!(lifted(&old, &other).is_none());
}

#[test]
fn a_lifted_part_knows_where_it_was() {
    let old = many_colors(40, 30);
    let part = mask_of(&old, |x, y| {
        (10..20).contains(&x) && (5..25).contains(&y) && (x, y) != (10, 5)
    });
    let (piece, place) = lifted(&old, &part).unwrap();
    assert_eq!(place, area(10.0, 5.0, 10.0, 20.0));
    assert_eq!(size(&piece), (10, 20));
    assert_eq!(at(&piece, 0, 0), SEEN_THROUGH);
    assert_eq!(at(&piece, 3, 4), at(&old, 13, 9));
    assert!(lifted(&old, &mask_of(&old, |_, _| false)).is_none());
}

#[test]
fn the_eraser_is_soft_at_its_edge() {
    let old = plain(200, 100, Color::BLUE);
    let stroke = [Point { x: 40.0, y: 50.0 }, Point { x: 160.0, y: 50.0 }];
    let hard = erased(&old, &stroke, 40.0, 0.0, 0.0);
    assert_eq!(at(&hard, 100, 50), SEEN_THROUGH);
    assert_eq!(at(&hard, 100, 32), SEEN_THROUGH);
    assert_eq!(at(&hard, 100, 28), opaque(Color::BLUE));
    assert_eq!(at(&hard, 10, 50), opaque(Color::BLUE));
    let soft = erased(&old, &stroke, 40.0, 1.0, 0.0);
    assert!(is_sound(&soft));
    let seen = |y| at(&soft, 100, y)[3];
    assert!(seen(50) < 10 && seen(28) == 255);
    assert!((60..200).contains(&seen(40)) && seen(40) < seen(35));
    let half = erased(&old, &stroke, 40.0, 0.0, 0.5);
    assert!(at(&half, 100, 50)[3].abs_diff(128) <= 1);
}

#[test]
fn odd_strokes_of_the_eraser() {
    let old = plain(50, 50, Color::BLUE);
    let place = |x, y| Point { x, y };
    let same = |stroke: &[Point], width| erased(&old, stroke, width, 0.2, 0.0).data() == old.data();
    assert!(same(&[], 10.0));
    assert!(same(&[place(f32::NAN, 5.0)], 10.0));
    assert!(same(&[place(20.0, 20.0)], 0.0));
    assert!(same(&[place(20.0, 20.0)], f32::NAN));
    assert!(same(&[place(-500.0, -500.0), place(-400.0, -600.0)], 10.0));
    // One press without moving is a dot.
    let dot = erased(&old, &[place(20.0, 20.0)], 10.0, 0.0, 0.0);
    assert_eq!(at(&dot, 20, 20), SEEN_THROUGH);
    assert_eq!(at(&dot, 30, 20), opaque(Color::BLUE));
    let wide = erased(&old, &[place(-1e7, 0.0), place(1e7, 50.0)], 1e6, 0.0, 0.0);
    assert!(wide.data().iter().all(|byte| *byte == 0));
}
