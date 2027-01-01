//! What a person expects of each mark, looked up in the pixels.

use super::*;
use crate::draw::samples::{area, at, fill, mark, paper, pixel, sheet, styled};
use crate::draw::{Painter, samples};
use crate::mark::Shadow;
use openctrl_core::editor::{BubbleForm, Dashes, Direction, Form, Tip};

const WHITE: Color = Color::WHITE;
const BLACK: Color = Color(0, 0, 0);

fn draw(ground: Pixmap, scale: f32, marks: Vec<Mark>) -> Pixmap {
    Painter::new(samples::letters()).draw(&sheet(ground, scale, marks), 1.0)
}

fn on_white(marks: Vec<Mark>) -> Pixmap {
    draw(paper(300, 200, WHITE), 1.0, marks)
}

/// The smallest area around everything that is not white any more.
fn ink(picture: &Pixmap) -> Option<Area> {
    let wide = picture.width() as usize;
    let places = picture.pixels().iter().enumerate().filter(|(_, pixel)| {
        u32::from(pixel.red()) + u32::from(pixel.green()) + u32::from(pixel.blue()) < 700
    });
    let places = places.map(|(at, _)| area((at % wide) as f32, (at / wide) as f32, 1.0, 1.0));
    places.reduce(|all, one| all.with(&one))
}

fn holds(outer: &Area, inner: &Area) -> bool {
    let all = outer.with(inner);
    close(all.width, outer.width, 0.01) && close(all.height, outer.height, 0.01)
}

fn close(one: f32, other: f32, far: f32) -> bool {
    (one - other).abs() <= far
}

#[test]
fn an_arrow_ends_exactly_where_it_points() {
    for tip in [Tip::Head, Tip::Flat, Tip::Plain] {
        for width in [1.0, 4.0, 20.0] {
            let arrow = Kind::Arrow {
                from: at(40.0, 100.0),
                to: at(220.0, 100.0),
                bend: None,
            };
            let arrow = styled(1, arrow, |style| {
                (style.end, style.width, style.shadow) = (tip, width, None);
            });
            let ink = ink(&on_white(vec![arrow])).expect("an arrow");
            let more = if tip == Tip::Plain { width / 2.0 } else { 0.0 };
            assert!(
                close(ink.right(), 220.0 + more, 2.0),
                "{tip:?} {width}: {ink:?}"
            );
            assert!(
                close(ink.x, 40.0 - width / 2.0, 1.5),
                "{tip:?} {width}: {ink:?}"
            );
        }
    }
}

#[test]
fn a_bent_arrow_goes_through_the_point_where_it_is_held() {
    let held = at(150.0, 30.0);
    let arrow = Kind::Arrow {
        from: at(40.0, 150.0),
        to: at(260.0, 150.0),
        bend: Some(held),
    };
    let picture = on_white(vec![mark(1, arrow)]);
    assert_eq!(pixel(&picture, 150, 30), Color::RED);
    let straight = Kind::Line {
        from: at(40.0, 150.0),
        to: at(260.0, 150.0),
        bend: None,
    };
    let picture = on_white(vec![styled(1, straight, |style| style.curved = true)]);
    assert_eq!(
        pixel(&picture, 150, 150),
        WHITE,
        "a curved line is not straight"
    );
}

#[test]
fn what_is_see_through_gets_darker_nowhere() {
    let loops = (0..200).map(|step| {
        let turn = step as f32 * 0.12;
        at(
            100.0 + turn.cos() * 50.0 + step as f32 * 0.4,
            100.0 + turn.sin() * 40.0,
        )
    });
    let kinds = [
        Kind::Arrow {
            from: at(30.0, 30.0),
            to: at(250.0, 150.0),
            bend: None,
        },
        Kind::Pen(loops.collect()),
        Kind::Shape(area(40.0, 40.0, 150.0, 90.0)),
        Kind::Symbol(area(40.0, 40.0, 150.0, 90.0)),
        Kind::Text {
            at: at(20.0, 20.0),
            width: None,
        },
        Kind::Bubble {
            area: area(40.0, 40.0, 120.0, 50.0),
            tip: at(200.0, 180.0),
        },
        Kind::Step(at(100.0, 100.0)),
    ];
    for kind in kinds {
        let mark = styled(1, kind, |style| {
            (style.color, style.number_color) = (BLACK, BLACK);
            (style.edge, style.edge_width) = (Some(BLACK), 3.0);
            style.inside = Some(BLACK);
            (style.start, style.end) = (Tip::Dot, Tip::Head);
            (style.width, style.size) = (12.0, 60.0);
            style.words = "Words".to_owned();
            style.shadow = Some(Shadow {
                color: BLACK,
                ..Shadow::default()
            });
            style.see_through = 0.5;
        });
        let tool = mark.kind.tool();
        let picture = on_white(vec![mark]);
        let darkest = picture.pixels().iter().map(|pixel| pixel.red()).min();
        assert!(
            darkest.is_some_and(|dark| (126..=130).contains(&dark)),
            "{tool:?}: {darkest:?}"
        );
    }
}

#[test]
fn a_shadow_falls_to_each_of_the_nine_sides() {
    let sides = [
        (Direction::TopLeft, -1.0, -1.0),
        (Direction::Top, 0.0, -1.0),
        (Direction::TopRight, 1.0, -1.0),
        (Direction::Left, -1.0, 0.0),
        (Direction::Around, 0.0, 0.0),
        (Direction::Right, 1.0, 0.0),
        (Direction::BottomLeft, -1.0, 1.0),
        (Direction::Bottom, 0.0, 1.0),
        (Direction::BottomRight, 1.0, 1.0),
    ];
    for (direction, x, y) in sides {
        let form = styled(1, Kind::Shape(area(100.0, 60.0, 80.0, 80.0)), |style| {
            (style.edge, style.inside) = (None, Some(WHITE));
            style.shadow = Some(Shadow {
                direction,
                color: BLACK,
                soft: 4.0,
                distance: 10.0,
            });
        });
        let ink = ink(&on_white(vec![form])).expect("a shadow");
        let middle = ink.center();
        // A white box hides most of its shadow, so only the sides where it looks out count.
        let (right, down) = (middle.x - 140.0, middle.y - 100.0);
        let falls = |way: f32, found: f32| {
            if way == 0.0 {
                found.abs() < 1.0
            } else {
                found * way > 2.0
            }
        };
        assert!(falls(x, right) && falls(y, down), "{direction:?}: {ink:?}");
    }
}

#[test]
fn letters_below_a_marker_can_be_read() {
    let stroke = Kind::Marker(vec![vec![at(20.0, 50.0), at(200.0, 50.0)]]);
    for (page, letter) in [(WHITE, BLACK), (Color(24, 24, 30), WHITE)] {
        let mut ground = paper(220, 100, page);
        fill(&mut ground, area(100.0, 45.0, 10.0, 10.0), letter);
        let picture = draw(ground, 1.0, vec![mark(1, stroke.clone())]);
        let (written, marked) = (pixel(&picture, 105, 50), pixel(&picture, 60, 50));
        assert_ne!(marked, page, "it can be seen");
        let apart = (part::light(written) - part::light(marked)).abs();
        assert!(apart > 0.45, "{written:?} on {marked:?}");
    }
}

#[test]
fn strokes_of_a_marker_that_cross_do_not_get_darker() {
    let strokes = vec![
        vec![at(20.0, 50.0), at(200.0, 50.0)],
        vec![at(100.0, 10.0), at(100.0, 90.0)],
    ];
    let picture = on_white(vec![mark(1, Kind::Marker(strokes))]);
    assert_eq!(pixel(&picture, 100, 50), pixel(&picture, 50, 50));
}

/// Places around a bubble at 100, 70 that is 100 wide and 50 high.
const AIMS: [(f32, f32); 8] = [
    (150.0, 180.0),
    (150.0, 10.0),
    (20.0, 95.0),
    (280.0, 95.0),
    (30.0, 20.0),
    (270.0, 20.0),
    (30.0, 170.0),
    (270.0, 170.0),
];

#[test]
fn every_bubble_points_to_its_place() {
    for form in BubbleForm::ALL {
        for (x, y) in AIMS {
            for turned in [0.0, 25.0] {
                let kind = Kind::Bubble {
                    area: area(100.0, 70.0, 100.0, 50.0),
                    tip: at(x, y),
                };
                let mut bubble = styled(1, kind, |style| {
                    (style.bubble, style.shadow) = (form, None);
                    (style.inside, style.edge) = (Some(BLACK), Some(BLACK));
                });
                bubble.turned = turned;
                let picture = on_white(vec![bubble]);
                let near = (-4i32..=4).flat_map(|down| (-4i32..=4).map(move |right| (right, down)));
                let found = near.into_iter().any(|(right, down)| {
                    let (x, y) = (x as i32 + right, y as i32 + down);
                    pixel(&picture, x as u32, y as u32) != WHITE
                });
                assert!(found, "{form:?} at {x}, {y}, turned {turned}");
                let beyond = at(x + (x - 150.0) * 0.1, y + (y - 95.0) * 0.1);
                let beyond = pixel(&picture, beyond.x as u32, beyond.y as u32);
                assert_eq!(
                    beyond, WHITE,
                    "{form:?} goes beyond {x}, {y}, turned {turned}"
                );
            }
        }
    }
}

#[test]
fn a_bubble_grows_with_its_words_and_never_over_its_place() {
    let letters = samples::letters();
    let start = area(100.0, 70.0, 60.0, 30.0);
    for form in BubbleForm::ALL {
        for (x, y) in AIMS {
            let mut before = Area::default();
            for count in [0, 1, 4, 30] {
                let kind = Kind::Bubble {
                    area: start,
                    tip: at(x, y),
                };
                let bubble = styled(1, kind, |style| {
                    style.bubble = form;
                    style.words = "Breakfast at nine ".repeat(count);
                });
                let body = super::area(&bubble, 1.0, &letters).expect("an area");
                assert!(
                    !body.has(at(x, y)),
                    "{form:?} covers {x}, {y} with {body:?}"
                );
                assert!(body.width >= start.width && body.height >= start.height);
                let larger = body.width * body.height >= before.width * before.height;
                assert!(larger, "{form:?}: {before:?} {body:?}");
                before = body;
            }
            assert!(
                before.height > 100.0,
                "30 times the words need more lines: {before:?}"
            );
        }
    }
}

#[test]
fn words_stay_inside_of_their_bubble() {
    for form in BubbleForm::ALL {
        for grows in [true, false] {
            let kind = Kind::Bubble {
                area: area(60.0, 40.0, 150.0, 90.0),
                tip: at(135.0, 190.0),
            };
            let bubble = styled(1, kind, |style| {
                (style.bubble, style.grows, style.shadow) = (form, grows, None);
                (style.inside, style.edge) = (Some(WHITE), None);
                style.words = "It is open until Friday at noon".to_owned();
                style.color = BLACK;
                style.size = 16.0;
            });
            let letters = samples::letters();
            let body = super::area(&bubble, 1.0, &letters).expect("an area");
            let mut picture = on_white(vec![bubble]);
            // What is drawn for the tip does not count here.
            fill(
                &mut picture,
                area(0.0, body.bottom() - 6.0, 300.0, 200.0 - body.bottom()),
                WHITE,
            );
            let ink = ink(&picture).expect("words");
            assert!(
                holds(&body, &ink),
                "{form:?}, grows {grows}: {ink:?} {body:?}"
            );
        }
    }
}

#[test]
fn steps_show_their_number_in_their_form() {
    for form in [
        Form::Circle,
        Form::Star,
        Form::Triangle,
        Form::Box,
        Form::Drop,
    ] {
        for number in [1, 27, 5_000] {
            let step = styled(1, Kind::Step(at(150.0, 100.0)), |style| {
                (style.form, style.number, style.size) = (form, number, 60.0);
                (style.color, style.number_color) = (BLACK, WHITE);
                style.shadow = None;
            });
            let picture = on_white(vec![step]);
            let ink = ink(&picture).expect("a step");
            assert!(close(ink.width, 60.0, 4.0), "{form:?}: {ink:?}");
            let inner = (130..170).flat_map(|x| (80..125).map(move |y| (x, y)));
            let light = inner
                .filter(|(x, y)| pixel(&picture, *x, *y) == WHITE)
                .count();
            assert!(light > 15, "{form:?} {number}: {light}");
        }
    }
}

#[test]
fn a_magnifier_shows_the_ground_and_the_marks_below_it_bigger() {
    let mut ground = paper(400, 300, WHITE);
    fill(&mut ground, area(40.0, 40.0, 10.0, 10.0), Color::BLUE);
    let full = |id, at, color| {
        styled(id, Kind::Shape(at), |style| {
            (style.edge, style.inside) = (None, Some(color));
            (style.form, style.shadow) = (Form::Box, None);
        })
    };
    let dot = full(1, area(60.0, 40.0, 10.0, 10.0), Color::GREEN);
    let late = full(3, area(50.0, 55.0, 10.0, 10.0), Color::AMBER);
    let lens = Kind::Magnify {
        from: area(35.0, 35.0, 40.0, 40.0),
        at: area(150.0, 80.0, 160.0, 160.0),
    };
    let lens = styled(2, lens, |style| {
        (style.form, style.shadow) = (Form::Box, None);
    });
    let picture = draw(ground, 1.0, vec![dot, lens, late]);
    let count = |color| {
        let pixels = (150..310).flat_map(|x| (80..240).map(move |y| (x, y)));
        pixels
            .filter(|(x, y)| pixel(&picture, *x, *y) == color)
            .count()
    };
    // Four times as wide and as high. The pixels at the edge of the blue box flow into the white ones.
    let (blue, green) = (count(Color::BLUE), count(Color::GREEN));
    assert!((1200..=1700).contains(&blue), "{blue}");
    assert!((1500..=1700).contains(&green), "{green}");
    assert_eq!(count(Color::AMBER), 0, "what lies above it is not in it");
}

#[test]
fn what_cannot_be_made_soft_is_blacked_out() {
    struct Nothing;
    impl Below for Nothing {
        fn seen(&self, _region: Region, _zoom: f32) -> Option<Pixmap> {
            None
        }
    }
    let place = area(10.0, 10.0, 30.0, 20.0);
    let limit = Region::new(100, 80);
    let paper = Paper {
        zoom: 1.0,
        scale: 1.0,
        letters: &samples::letters(),
        own: &HashMap::new(),
        limit,
    };
    let hide = |cover| styled(1, Kind::Hide(vec![place]), |style| style.cover = cover);
    let simple = Kind::Simplify {
        words: vec![place],
        pictures: vec![],
    };
    for mark in [hide(Cover::Blur), hide(Cover::Squares), mark(1, simple)] {
        let mut picture = samples::paper(100, 80, WHITE);
        for layer in layers(&mark, &paper, &Nothing) {
            layer.onto(&mut picture, limit, limit);
        }
        let hidden = (10..40).flat_map(|x| (10..30).map(move |y| (x, y)));
        for (x, y) in hidden {
            assert_ne!(pixel(&picture, x, y), WHITE, "{:?}", mark.style.cover);
        }
    }
}

#[test]
fn simplified_words_cannot_be_read() {
    let mut ground = paper(300, 200, WHITE);
    for x in 0..30 {
        fill(
            &mut ground,
            area(20.0 + x as f32 * 4.0, 50.0, 2.0, 14.0),
            BLACK,
        );
    }
    let word = Kind::Simplify {
        words: vec![area(18.0, 46.0, 124.0, 22.0)],
        pictures: vec![],
    };
    for from_picture in [true, false] {
        let simple = styled(1, word.clone(), |style| {
            (style.colors_from_picture, style.color) = (from_picture, Color::BLUE);
        });
        let picture = draw(ground.clone(), 1.0, vec![simple]);
        assert_ne!(pixel(&picture, 80, 57), WHITE, "there is a bar");
        assert_eq!(pixel(&picture, 80, 47), WHITE, "and paper above it");
        for y in 46..68 {
            let row: Vec<_> = (18..142).map(|x| pixel(&picture, x, y)).collect();
            let changes = row.windows(2).filter(|pair| pair[0] != pair[1]).count();
            assert!(changes <= 10, "row {y} changes {changes} times");
        }
    }
}

#[test]
fn a_dashed_edge_has_gaps_all_around() {
    for form in [Form::Box, Form::Circle, Form::Star] {
        for dashes in [Dashes::Dashes, Dashes::Dots] {
            let shape = Kind::Shape(area(50.0, 40.0, 200.0, 120.0));
            let shape = styled(1, shape, |style| {
                (style.form, style.line, style.edge_width) = (form, dashes, 4.0);
            });
            let full = styled(1, shape.kind.clone(), |style| {
                (style.form, style.edge_width) = (form, 4.0);
            });
            let count = |mark| {
                let picture = on_white(vec![mark]);
                picture
                    .pixels()
                    .iter()
                    .filter(|pixel| pixel.green() < 128)
                    .count() as f32
            };
            let share = count(shape) / count(full);
            assert!((0.2..0.8).contains(&share), "{form:?} {dashes:?}: {share}");
        }
    }
}

#[test]
fn every_symbol_fills_its_button() {
    use Symbol::*;
    let all = [
        Check,
        Cross,
        Question,
        Exclamation,
        Plus,
        Minus,
        Info,
        Warning,
        Star,
        Heart,
        Smile,
        Clock,
        Pointer,
        Hand,
        ThumbUp,
        ThumbDown,
        Pin,
        Flag,
        Lamp,
        Lock,
        Fire,
        Eye,
    ];
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for symbol in all {
        for size in [16, 20, 64] {
            let picture = Painter::icon(&symbol, size, Color::INK);
            assert_eq!((picture.width(), picture.height()), (size, size));
            let covered = picture
                .pixels()
                .iter()
                .filter(|pixel| pixel.alpha() > 128)
                .count();
            let share = covered as f32 / (size * size) as f32;
            assert!(
                (0.15..0.95).contains(&share),
                "{symbol:?} at {size}: {share}"
            );
            if size == 64 {
                assert!(
                    !seen.contains(&picture.data().to_vec()),
                    "{symbol:?} is there twice"
                );
                seen.push(picture.take());
            }
        }
    }
    assert_eq!(Painter::icon(&Check, 0, Color::INK).width(), 1);
}

#[test]
fn a_piece_keeps_every_pixel() {
    let mut pixels = paper(30, 20, Color::GREEN);
    fill(&mut pixels, area(5.0, 5.0, 3.0, 3.0), BLACK);
    let piece = Kind::Piece {
        pixels: Arc::new(pixels.clone()),
        area: area(40.0, 50.0, 30.0, 20.0),
        things: None,
    };
    let picture = on_white(vec![mark(1, piece)]);
    for (x, y) in [(0, 0), (5, 5), (7, 7), (8, 8), (29, 19)] {
        assert_eq!(pixel(&picture, 40 + x, 50 + y), pixel(&pixels, x, y));
    }
    assert_eq!(pixel(&picture, 39, 50), WHITE);
    assert_eq!(pixel(&picture, 70, 50), WHITE);
}

#[test]
fn the_area_of_a_mark_is_where_it_is_drawn() {
    let letters = samples::letters();
    for mut one in crate::draw::samples::every_kind(300.0, 200.0) {
        one.style.shadow = None;
        one.style.inside = None;
        let tool = one.kind.tool();
        let more = 3.0 + one.style.width.max(one.style.edge_width) * 2.0;
        let place = letters.area_of(&one, 1.0).expect("an area").grown(more);
        // A tip and the way to what is magnified are not part of it.
        if matches!(
            one.kind,
            Kind::Bubble { .. } | Kind::Magnify { .. } | Kind::Marker(_)
        ) {
            continue;
        }
        let ink = ink(&on_white(vec![one])).expect("something");
        assert!(holds(&place, &ink), "{tool:?}: {ink:?} {place:?}");
    }
}
