//! The whole drawing: that nothing hidden comes back, that the kept picture is the right one, and that no number breaks it.

use super::samples::{
    Dice, area, at, colorful, every_kind, fill, mark, moved, paper, pixel, sheet, styled,
};
use super::{Letters, Painter, samples};
use crate::mark::{Kind, Mark, MarkId, Shadow, Style};
use crate::sheet::{Sheet, Spotlight};
use openctrl_core::editor::{Color, Cover, Form, Point, Symbol};
use std::sync::Arc;
use tiny_skia::Pixmap;

fn fresh(sheet: &Sheet, zoom: f32, letters: &Letters) -> Pixmap {
    Painter::new(letters.clone()).draw(sheet, zoom)
}

/// Where two pictures of the same size are not the same.
fn first_difference(one: &Pixmap, other: &Pixmap) -> Option<(u32, u32)> {
    assert_eq!((one.width(), one.height()), (other.width(), other.height()));
    let at = one
        .pixels()
        .iter()
        .zip(other.pixels())
        .position(|(one, other)| one != other)?;
    Some((at as u32 % one.width(), at as u32 / one.width()))
}

/// Something that a person could do.
fn change(sheet: &mut Sheet, dice: &mut Dice, next: &mut u32) {
    let count = sheet.marks.len() as u32;
    let chosen = dice.below(count.max(1)) as usize;
    let way = at(dice.below(60) as f32 - 30.0, dice.below(60) as f32 - 30.5);
    match dice.below(8) {
        0..3 if count > 0 => moved(Arc::make_mut(&mut sheet.marks[chosen]), way),
        3 if count > 3 => drop(sheet.marks.remove(chosen)),
        4 if count > 0 => {
            let other = dice.below(count) as usize;
            sheet.marks.swap(chosen, other);
        }
        5 if count > 0 => {
            let style = &mut Arc::make_mut(&mut sheet.marks[chosen]).style;
            style.color = Color::OFFERED[dice.below(5) as usize];
            style.cover = [Cover::BlackOut, Cover::Blur, Cover::Squares][dice.below(3) as usize];
            style.shadow = (dice.below(2) == 0).then(Shadow::default);
        }
        6 if count > 0 => {
            Arc::make_mut(&mut sheet.marks[chosen]).turned = dice.below(360) as f32;
        }
        7 if dice.below(4) == 0 => {
            sheet.whole.spotlight = (dice.below(2) == 0).then(|| Spotlight {
                area: area(60.0, 40.0, 150.0, 90.0),
                round: true,
                dark: 0.6,
                bigger: 1.0 + dice.below(2) as f32,
            });
        }
        _ => {
            let kinds = every_kind(300.0, 200.0);
            let mut new = kinds[dice.below(kinds.len() as u32) as usize].clone();
            new.id = MarkId(*next);
            *next += 1;
            let place = dice.below(count + 1) as usize;
            sheet.marks.insert(place, Arc::new(new));
        }
    }
}

#[test]
fn what_is_kept_is_the_same_as_drawing_everything_anew() {
    let letters = samples::letters();
    for (seed, zoom, steps) in [
        (1, 1.0, 60),
        (2, 0.6, 60),
        (3, 1.25, 60),
        (4, 2.0, 60),
        (5, 5.3, 30),
    ] {
        let mut dice = Dice(seed);
        let mut next = 100;
        let mut sheet = sheet(colorful(300, 200, seed), 1.5, every_kind(300.0, 200.0));
        let mut painter = Painter::new(letters.clone());
        painter.draw(&sheet, zoom);
        for step in 0..steps {
            change(&mut sheet, &mut dice, &mut next);
            let kept = painter.draw(&sheet, zoom);
            let difference = first_difference(&kept, &fresh(&sheet, zoom, &letters));
            assert_eq!(difference, None, "at zoom {zoom}, after step {step}");
        }
    }
}

#[test]
fn another_ground_or_zoom_is_noticed() {
    let letters = samples::letters();
    let mut painter = Painter::new(letters.clone());
    let marks = every_kind(300.0, 200.0);
    let one = sheet(colorful(300, 200, 1), 1.0, marks.clone());
    let other = sheet(colorful(300, 200, 2), 1.0, marks.clone());
    let smaller = sheet(colorful(200, 200, 2), 1.0, marks.clone());
    let finer = sheet(colorful(200, 200, 2), 2.0, marks);
    for (sheet, zoom) in [
        (&one, 1.0),
        (&other, 1.0),
        (&other, 1.5),
        (&smaller, 1.5),
        (&finer, 1.5),
        (&one, 1.0),
    ] {
        let kept = painter.draw(sheet, zoom);
        assert_eq!(first_difference(&kept, &fresh(sheet, zoom, &letters)), None);
    }
}

/// Marks that could bring back what is below a cover at 100, 80 that is 120 wide and 50 high.
fn curious(below_cover: bool) -> Vec<Mark> {
    let first = if below_cover { 1 } else { 1000 };
    let hides = |id, place, cover| {
        styled(id, Kind::Hide(vec![place]), |style| {
            style.cover = cover;
            style.shadow = Some(Shadow::default());
        })
    };
    let magnify = |id, at| {
        styled(
            id,
            Kind::Magnify {
                from: area(85.0, 70.0, 150.0, 70.0),
                at,
            },
            |style| style.form = Form::Box,
        )
    };
    vec![
        magnify(first, area(5.0, 170.0, 300.0, 140.0)),
        magnify(first + 1, area(250.0, 5.0, 75.0, 35.0)),
        hides(first + 2, area(60.0, 60.0, 50.0, 40.0), Cover::Blur),
        hides(first + 3, area(200.0, 100.0, 60.0, 60.0), Cover::Squares),
        mark(
            first + 4,
            Kind::Simplify {
                words: vec![area(90.0, 120.0, 60.0, 20.0)],
                pictures: vec![area(205.0, 75.0, 40.0, 20.0)],
            },
        ),
        mark(
            first + 5,
            Kind::Marker(vec![vec![at(80.0, 90.0), at(240.0, 90.0)]]),
        ),
    ]
}

/// What must be hidden is written into the ground and into a mark there. Then nobody may find out from the picture what it was.
fn secret(seed: u32, turned: f32, more: impl Fn(&mut Vec<Mark>)) -> Sheet {
    let place = area(100.0, 80.0, 120.0, 50.0);
    let mut ground = colorful(340, 320, 7);
    if turned == 0.0 {
        let words = colorful(120, 50, seed);
        for (at, pixel) in words.pixels().iter().enumerate() {
            let at = (at / 120 + 80) * 340 + at % 120 + 100;
            ground.pixels_mut()[at] = *pixel;
        }
    } else {
        // Turned, its corners are elsewhere. This much is covered at every angle.
        fill(
            &mut ground,
            area(142.0, 87.0, 36.0, 36.0),
            Color(seed as u8 * 90, 40, 7),
        );
    }
    let drawing = styled(500, Kind::Shape(area(150.0, 95.0, 20.0, 20.0)), |style| {
        style.inside = Some(Color::OFFERED[seed as usize % 5]);
        style.edge = None;
    });
    let mut cover = styled(501, Kind::Hide(vec![place]), |style| {
        style.see_through = 0.9
    });
    cover.turned = turned;
    let mut marks = vec![drawing, cover];
    more(&mut marks);
    sheet(ground, 1.0, marks)
}

fn assert_nobody_can_tell(name: &str, turned: f32, more: impl Fn(&mut Sheet)) {
    let letters = samples::letters();
    for zoom in [1.0, 0.37, 0.75, 1.3, 2.0] {
        let pictures = [1, 2].map(|seed| {
            let mut sheet = secret(seed, turned, |_| {});
            more(&mut sheet);
            fresh(&sheet, zoom, &letters)
        });
        let difference = first_difference(&pictures[0], &pictures[1]);
        assert_eq!(difference, None, "{name} at zoom {zoom}");
    }
}

#[test]
fn what_is_blacked_out_is_gone_whatever_lies_below_or_above() {
    for turned in [0.0, 30.0, 90.0, 217.0] {
        assert_nobody_can_tell("alone", turned, |_| {});
        assert_nobody_can_tell("with marks above", turned, |sheet| {
            sheet.marks.extend(curious(false).into_iter().map(Arc::new));
        });
        assert_nobody_can_tell("with marks below", turned, |sheet| {
            let rest = std::mem::take(&mut sheet.marks);
            sheet.marks = curious(true)
                .into_iter()
                .map(Arc::new)
                .chain(rest)
                .collect();
        });
        assert_nobody_can_tell("with marks between", turned, |sheet| {
            let cover = sheet.marks.pop();
            sheet.marks.extend(curious(true).into_iter().map(Arc::new));
            sheet.marks.extend(cover);
        });
        assert_nobody_can_tell("with a spotlight that shows it bigger", turned, |sheet| {
            sheet.whole.spotlight = Some(Spotlight {
                area: area(90.0, 70.0, 100.0, 60.0),
                round: false,
                dark: 0.5,
                bigger: 1.5,
            });
        });
    }
}

#[test]
fn a_cover_that_is_moved_away_and_back_hides_again() {
    let letters = samples::letters();
    let pictures = [1, 2].map(|seed| {
        let mut sheet = secret(seed, 0.0, |marks| marks.extend(curious(false)));
        let mut painter = Painter::new(letters.clone());
        painter.draw(&sheet, 0.8);
        let cover = sheet.marks[1].clone();
        moved(Arc::make_mut(&mut sheet.marks[1]), at(40.0, 20.0));
        painter.draw(&sheet, 0.8);
        sheet.marks[1] = cover;
        painter.draw(&sheet, 0.8)
    });
    assert_eq!(first_difference(&pictures[0], &pictures[1]), None);
}

#[test]
fn a_black_out_has_no_pixel_that_is_only_half_covered() {
    let letters = samples::letters();
    let place = area(20.4, 30.3, 50.5, 20.1);
    for turned in [0.0, 33.0] {
        for zoom in [1.0, 0.7, 1.25, 1.5, 2.0] {
            let mut cover = styled(1, Kind::Hide(vec![place]), |style| {
                style.color = Color::INK;
                style.see_through = 1.0;
            });
            cover.turned = turned;
            let sheet = sheet(paper(100, 80, Color::WHITE), 1.0, vec![cover]);
            let picture = fresh(&sheet, zoom, &letters);
            let (middle, (sin, cos)) = (place.center(), turned.to_radians().sin_cos());
            for (number, color) in picture.pixels().iter().enumerate() {
                let color = Color(color.red(), color.green(), color.blue());
                let (x, y) = (
                    number as u32 % picture.width(),
                    number as u32 / picture.width(),
                );
                let (across, down) = (
                    (x as f32 + 0.5) / zoom - middle.x,
                    (y as f32 + 0.5) / zoom - middle.y,
                );
                let before = at(
                    middle.x + across * cos + down * sin,
                    middle.y + down * cos - across * sin,
                );
                let what = format!("{color:?} at {x}, {y}, zoom {zoom}, turned {turned}");
                if place.has(before) {
                    assert_eq!(color, Color::INK, "{what}");
                } else if turned == 0.0 || zoom == 1.0 {
                    assert!(color == Color::WHITE || color == Color::INK, "{what}");
                }
            }
        }
    }
}

#[test]
fn a_magnifier_shows_blurred_words_only_blurred() {
    let letters = samples::letters();
    let lens = mark(
        1,
        Kind::Magnify {
            from: area(20.0, 20.0, 60.0, 30.0),
            at: area(10.0, 100.0, 180.0, 90.0),
        },
    );
    let mut stripes = paper(200, 200, Color::WHITE);
    for x in 0..40 {
        fill(
            &mut stripes,
            area(x as f32 * 4.0, 15.0, 2.0, 45.0),
            Color(0, 0, 0),
        );
    }
    for cover in [Cover::Blur, Cover::Squares] {
        let hide = styled(
            2,
            Kind::Hide(vec![area(10.0, 10.0, 100.0, 60.0)]),
            |style| {
                style.cover = cover;
            },
        );
        for marks in [
            vec![lens.clone(), hide.clone()],
            vec![hide.clone(), lens.clone()],
        ] {
            let sheet = sheet(stripes.clone(), 1.0, marks);
            let picture = fresh(&sheet, 1.0, &letters);
            for x in 50..150 {
                let Color(one, ..) = pixel(&picture, x, 145);
                assert!(
                    (60..200).contains(&one),
                    "{cover:?} lets a stripe through: {one} at {x}"
                );
            }
        }
    }
}

/// A part of another picture hangs over the edge, and the cover lies only on what hangs over. The magnifier looks there, too.
#[test]
fn a_magnifier_shows_nothing_hidden_beside_the_picture() {
    let letters = samples::letters();
    let secret = Arc::new(paper(40, 20, Color::GREEN));
    let piece = Kind::Piece {
        pixels: secret,
        area: area(98.0, 40.0, 40.0, 20.0),
        things: None,
    };
    let hide = Kind::Hide(vec![area(100.0, 38.0, 40.0, 24.0)]);
    let lens = Kind::Magnify {
        from: area(90.0, 30.0, 40.0, 40.0),
        at: area(5.0, 5.0, 80.0, 80.0),
    };
    let plain = |style: &mut Style| (style.form, style.shadow) = (Form::Box, None);
    let marks = vec![mark(1, piece), mark(2, hide), styled(3, lens, plain)];
    let picture = fresh(
        &sheet(paper(100, 100, Color::WHITE), 1.0, marks),
        1.0,
        &letters,
    );
    // Two pixels of it are not covered, and here they are twice as wide.
    let row = (5..85).filter(|x| pixel(&picture, *x, 45) == Color::GREEN);
    assert!(row.count() <= 5);
}

/// Every pixel that shows a clear mark in one picture has to have one in the other picture, at most one pixel beside it.
fn assert_same_places(name: &str, one: &Pixmap, other: &Pixmap, ground: Color) {
    let away = |picture: &Pixmap, x: u32, y: u32| {
        let color = pixel(picture, x, y);
        let parts = [
            (color.0, ground.0),
            (color.1, ground.1),
            (color.2, ground.2),
        ];
        parts
            .into_iter()
            .map(|(one, other)| u32::from(one.abs_diff(other)))
            .sum::<u32>()
    };
    for (one, other) in [(one, other), (other, one)] {
        for y in 1..one.height() - 1 {
            for x in 1..one.width() - 1 {
                if away(one, x, y) < 220 {
                    continue;
                }
                let near = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y)));
                let found = near.into_iter().any(|(x, y)| away(other, x, y) > 60);
                assert!(found, "{name} has nothing at {x}, {y}");
            }
        }
    }
}

#[test]
fn the_screen_shows_everything_where_the_file_has_it() {
    let letters = samples::letters();
    let ground = Color(250, 249, 245);
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for mut one in every_kind(400.0, 300.0) {
            one.style.shadow = None;
            one.style.color = Color::INK;
            one.turned = if scale == 1.5 { 20.0 } else { 0.0 };
            let name = format!("{:?} at scale {scale}", one.kind.tool());
            let sheet = sheet(paper(400, 300, ground), scale, vec![one]);
            let file = fresh(&sheet, 1.0, &letters);
            let screen = super::scaled(&fresh(&sheet, 2.0, &letters), 0.5);
            assert_same_places(&name, &file, &screen, ground);
        }
    }
}

/// Every kind at a place that is none, or only half of one.
fn nowhere(one: f32, other: f32) -> [Kind; 14] {
    let point = at(one, other);
    let place = area(10.0, one, other, 30.0);
    [
        Kind::Arrow {
            from: point,
            to: at(50.0, 50.0),
            bend: Some(point),
        },
        Kind::Line {
            from: at(5.0, 5.0),
            to: at(50.0, 50.0),
            bend: Some(point),
        },
        Kind::Pen(vec![point, at(20.0, 20.0), point]),
        Kind::Marker(vec![vec![], vec![point, at(20.0, 20.0)]]),
        Kind::Shape(place),
        Kind::Symbol(place),
        Kind::Text {
            at: at(20.0, one),
            width: Some(other),
        },
        Kind::Bubble {
            area: place,
            tip: point,
        },
        Kind::Step(point),
        Kind::Magnify {
            from: place,
            at: area(10.0, 10.0, 50.0, 50.0),
        },
        Kind::Magnify {
            from: area(10.0, 10.0, 50.0, 50.0),
            at: place,
        },
        Kind::Hide(vec![place, area(one, other, one, other)]),
        Kind::Simplify {
            words: vec![place],
            pictures: vec![place],
        },
        Kind::Piece {
            pixels: Arc::new(paper(3, 3, Color::RED)),
            area: place,
            things: None,
        },
    ]
}

/// The same mark, but with a style that no design can have.
fn disfigured(mark: &Mark, one: f32, other: f32, cover: Cover) -> Mark {
    let mut mark = mark.clone();
    mark.turned = one;
    let style = &mut mark.style;
    style.cover = cover;
    style.shadow = Some(Shadow {
        soft: one,
        distance: other,
        ..Shadow::default()
    });
    for number in [
        &mut style.size,
        &mut style.width,
        &mut style.edge_width,
        &mut style.start_size,
        &mut style.end_size,
        &mut style.see_through,
        &mut style.line_space,
        &mut style.bigger,
        &mut style.strength,
    ] {
        *number = other;
    }
    mark
}

#[test]
fn broken_numbers_break_nothing() {
    let letters = samples::letters();
    let bad = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.0,
        -5.0,
        1e30,
        1e-30,
        f32::MAX,
    ];
    let mut marks = Vec::new();
    for (round, &one) in bad.iter().enumerate() {
        let cover = [Cover::BlackOut, Cover::Blur, Cover::Squares][round % 3];
        for &other in &bad {
            let good = every_kind(60.0, 60.0);
            let bad = nowhere(one, other).map(|kind| {
                styled(1, kind, |style| {
                    style.words = "Words".to_owned();
                    style.cover = cover;
                })
            });
            let both = good.iter().chain(&bad);
            marks.extend(both.map(|mark| disfigured(mark, one, other, cover)));
            marks.extend(bad);
        }
    }
    for (id, mark) in (0..).zip(&mut marks) {
        mark.id = MarkId(id);
    }
    for (number, some) in marks.chunks(5).enumerate() {
        let scale = if number % 9 == 0 { f32::NAN } else { 1.0 };
        let sheet = sheet(colorful(60, 60, 3), scale, some.to_vec());
        let picture = fresh(&sheet, 1.0, &letters);
        assert_eq!((picture.width(), picture.height()), (60, 60));
        for area in some.iter().filter_map(|mark| letters.area_of(mark, scale)) {
            assert!(
                area.x.is_finite() && area.width.is_finite() && area.height >= 0.0,
                "{area:?}"
            );
        }
    }
    let sheet = sheet(paper(20, 20, Color::WHITE), 1.0, every_kind(20.0, 20.0));
    for zoom in bad {
        assert!(fresh(&sheet, zoom, &letters).width() > 0, "zoom {zoom}");
    }
}

#[test]
fn what_lies_outside_changes_nothing() {
    let letters = samples::letters();
    let ground = colorful(120, 90, 5);
    for far in [at(5_000.0, 0.0), at(-5_000.0, -4_000.0), at(0.0, 90_000.0)] {
        for mut one in every_kind(120.0, 90.0) {
            if matches!(one.kind, Kind::Magnify { .. }) {
                continue;
            }
            moved(&mut one, far);
            let name = format!("{:?} at {far:?}", one.kind.tool());
            let picture = fresh(&sheet(ground.clone(), 1.0, vec![one]), 1.0, &letters);
            assert_eq!(first_difference(&picture, &ground), None, "{name}");
        }
    }
}

#[test]
fn a_very_long_stroke_is_drawn() {
    let letters = samples::letters();
    let points: Vec<Point> = (0..100_000)
        .map(|step| {
            let turn = step as f32 * 0.01;
            at(
                100.0 + turn.cos() * (step as f32 / 1_200.0),
                100.0 + turn.sin() * (step as f32 / 1_200.0),
            )
        })
        .collect();
    let marks = vec![
        mark(1, Kind::Pen(points.clone())),
        mark(2, Kind::Marker(vec![points])),
    ];
    let picture = fresh(
        &sheet(paper(200, 200, Color::WHITE), 1.0, marks),
        1.0,
        &letters,
    );
    assert_ne!(pixel(&picture, 160, 100), Color::WHITE);
}

#[test]
fn a_symbol_of_the_person_keeps_its_form() {
    let mut painter = Painter::new(samples::letters());
    let own = styled(1, Kind::Symbol(area(10.0, 10.0, 60.0, 60.0)), |style| {
        style.symbol = Symbol::Own("logo".to_owned());
    });
    let sheet = sheet(paper(80, 80, Color::WHITE), 1.0, vec![own]);
    let without = painter.draw(&sheet, 1.0);
    assert!(
        without.pixels().iter().any(|pixel| pixel.green() < 200),
        "a sign that it is missing"
    );
    painter.keep_symbol("logo", Arc::new(paper(40, 20, Color::BLUE)));
    let with = painter.draw(&sheet, 1.0);
    assert_eq!(pixel(&with, 40, 40), Color::BLUE);
    assert_eq!(pixel(&with, 12, 40), Color::BLUE);
    assert_eq!(pixel(&with, 40, 20), Color::WHITE, "twice as wide as high");
}
