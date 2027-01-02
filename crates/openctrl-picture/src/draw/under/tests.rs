use super::ground;
use crate::mark::{Kind, Mark, MarkId, Style};
use crate::sheet::{Filter, Light, Replaced, Sheet, Spotlight, Whole};
use crate::testing::*;
use openctrl_core::editor::{Area, Color, Cover, FilterKind, Tool};
use std::sync::Arc;
use tiny_skia::Pixmap;

fn brightness([red, green, blue, _]: [u8; 4]) -> f32 {
    0.299 * f32::from(red) + 0.587 * f32::from(green) + 0.114 * f32::from(blue)
}

fn changed(ground_picture: Pixmap, whole: Whole) -> Pixmap {
    let new = ground(&sheet(ground_picture, 1.0, whole), 1.0);
    assert!(is_sound(&new));
    new
}

/// A wall with its light and its shadow, the sky, a soft edge between both, and a white window.
fn house() -> Pixmap {
    picture(60, 10, |x, _| match x {
        0..10 => Color(196, 62, 40),
        10..20 => Color(120, 36, 22),
        20..30 => Color(70, 130, 180),
        30 => Color(226, 158, 148),
        31..40 => Color::WHITE,
        40..50 => Color(128, 128, 128),
        _ => Color(250, 236, 234),
    })
}

fn blue_instead_of_red(alike: f32, only_in: Option<Area>) -> Whole {
    let replaced = Replaced {
        from: Color(196, 62, 40),
        to: Color::BLUE,
        alike,
        only_in,
    };
    Whole {
        replaced: Some(replaced),
        ..Whole::default()
    }
}

#[test]
fn without_any_effect_the_ground_stays_as_it_is() {
    assert_eq!(changed(house(), Whole::default()).data(), house().data());
}

#[test]
fn a_replaced_color_keeps_its_light_and_dark() {
    let (old, new) = (house(), changed(house(), blue_instead_of_red(0.18, None)));
    assert!(apart(at(&new, 5, 5), opaque(Color::BLUE)) <= 3);
    let [red, _, blue, _] = at(&new, 15, 5);
    assert!(blue > red + 40, "the shadow of the wall is blue as well");
    assert!(brightness(at(&new, 15, 5)) < brightness(at(&new, 5, 5)) - 20.0);
    for x in [25, 35, 45] {
        assert_eq!(at(&new, x, 5), at(&old, x, 5), "another color at {x}");
    }
    assert!(
        apart(at(&new, 55, 5), at(&old, 55, 5)) <= 2,
        "a pale one is another one"
    );
    // The soft edge of a letter holds a part of the old color, and then a part of the new one.
    let [red, _, blue, _] = at(&new, 30, 5);
    assert!(blue >= red, "{red} {blue}");
}

#[test]
fn a_color_is_replaced_only_where_it_should_be() {
    let (old, whole) = (
        house(),
        blue_instead_of_red(0.18, Some(area(0.0, 0.0, 5.0, 5.0))),
    );
    let new = changed(house(), whole);
    assert!(apart(at(&new, 4, 4), opaque(Color::BLUE)) <= 3);
    assert_eq!(at(&new, 5, 4), at(&old, 5, 4));
    assert_eq!(at(&new, 4, 5), at(&old, 4, 5));
    for nowhere in [area(900.0, 0.0, 5.0, 5.0), area(f32::NAN, 0.0, 5.0, 5.0)] {
        let new = changed(house(), blue_instead_of_red(0.18, Some(nowhere)));
        assert_eq!(new.data(), old.data());
    }
}

#[test]
fn white_paper_gets_a_color_and_its_words_stay() {
    let page = picture(30, 10, |x, _| match x {
        0..10 => Color::WHITE,
        10..20 => Color(236, 236, 236),
        _ => Color::INK,
    });
    let replaced = Replaced {
        from: Color::WHITE,
        to: Color(250, 220, 120),
        alike: 0.18,
        only_in: None,
    };
    let new = changed(
        page,
        Whole {
            replaced: Some(replaced),
            ..Whole::default()
        },
    );
    assert!(apart(at(&new, 5, 5), [250, 220, 120, 255]) <= 2);
    assert!(brightness(at(&new, 15, 5)) < brightness(at(&new, 5, 5)) - 8.0);
    assert_eq!(at(&new, 25, 5), opaque(Color::INK));
}

#[test]
fn light_changes_what_lies_between_black_and_white() {
    let page = || {
        picture(40, 4, |x, _| match x {
            0..10 => Color(0, 0, 0),
            10..20 => Color(120, 120, 120),
            20..30 => Color(200, 90, 60),
            _ => Color::WHITE,
        })
    };
    let with = |light: Light| {
        changed(
            page(),
            Whole {
                light: Some(light),
                ..Whole::default()
            },
        )
    };
    let usual = Light::default();
    assert_eq!(with(usual).data(), page().data());
    let brighter = with(Light {
        brightness: 0.5,
        ..usual
    });
    assert_eq!(at(&brighter, 5, 1), [0, 0, 0, 255]);
    assert_eq!(at(&brighter, 35, 1), opaque(Color::WHITE));
    assert!(at(&brighter, 15, 1)[0] > 145);
    assert!(
        at(
            &with(Light {
                brightness: -0.5,
                ..usual
            }),
            15,
            1
        )[0] < 95
    );
    let flat = with(Light {
        contrast: -1.0,
        ..usual
    });
    assert!(apart(at(&flat, 5, 1), at(&flat, 35, 1)) <= 1);
    let hard = with(Light {
        contrast: 1.0,
        ..usual
    });
    assert_eq!(at(&hard, 35, 1), opaque(Color::WHITE));
    let [red, green, blue, _] = at(
        &with(Light {
            colorful: -1.0,
            ..usual
        }),
        25,
        1,
    );
    assert!(red.abs_diff(green) <= 1 && green.abs_diff(blue) <= 1);
    assert!(
        at(
            &with(Light {
                colorful: 0.5,
                ..usual
            }),
            25,
            1
        )[2] < 60
    );
    let [red, _, blue, _] = at(&with(Light { tone: 0.5, ..usual }), 35, 1);
    assert!(red > blue, "warm");
    let [red, _, blue, _] = at(
        &with(Light {
            tone: -0.5,
            ..usual
        }),
        35,
        1,
    );
    assert!(red < blue, "cold");
    let odd = Light {
        brightness: f32::NAN,
        contrast: f32::NAN,
        colorful: f32::NAN,
        tone: f32::NAN,
    };
    assert_eq!(with(odd).data(), page().data());
}

#[test]
fn every_filter_has_its_look_and_its_strength() {
    let page = || {
        picture(80, 40, |x, y| match (x, y) {
            (38..42, _) => Color::INK,
            (_, 0..20) => Color(224, 54, 44),
            _ => Color(240, 240, 240),
        })
    };
    let with = |kind, strength| {
        let filter = Some(Filter { kind, strength });
        changed(
            page(),
            Whole {
                filter,
                ..Whole::default()
            },
        )
    };
    let gray = with(FilterKind::Gray, 1.0);
    let is_gray = |[red, green, blue, _]: [u8; 4]| red == green && green == blue;
    assert!(is_gray(at(&gray, 5, 5)) && is_gray(at(&gray, 40, 30)));
    let half = at(&with(FilterKind::Gray, 0.5), 5, 5);
    assert!(!is_gray(half) && half[0] < 224 && half[0] > at(&gray, 5, 5)[0]);
    let [red, green, blue, _] = at(&with(FilterKind::Old, 1.0), 5, 30);
    assert!(red > green && green > blue);
    let pencil = with(FilterKind::Pencil, 1.0);
    assert!(brightness(at(&pencil, 5, 35)) > 235.0, "plain paper");
    assert!(brightness(at(&pencil, 39, 35)) < 130.0, "a line");
    let sharp = with(FilterKind::Sharp, 1.0);
    assert!(at(&sharp, 42, 30)[0] > 245 && at(&sharp, 5, 30) == at(&page(), 5, 30));
    for kind in [
        FilterKind::Gray,
        FilterKind::Old,
        FilterKind::Pencil,
        FilterKind::Sharp,
    ] {
        assert_eq!(with(kind, 0.0).data(), page().data());
        assert_eq!(with(kind, f32::NAN).data(), page().data());
        // What one sees through stays like that.
        let filter = Some(Filter {
            kind,
            strength: 1.0,
        });
        let clear = changed(
            Pixmap::new(9, 9).unwrap(),
            Whole {
                filter,
                ..Whole::default()
            },
        );
        assert!(clear.data().iter().all(|byte| *byte == 0));
    }
}

fn spotlight(area: Area, round: bool, bigger: f32) -> Whole {
    let spotlight = Spotlight {
        area,
        round,
        dark: 0.62,
        bigger,
    };
    Whole {
        spotlight: Some(spotlight),
        ..Whole::default()
    }
}

#[test]
fn a_spotlight_leaves_its_place_bright() {
    let page = || plain(300, 200, Color(242, 213, 176));
    for round in [false, true] {
        let new = changed(page(), spotlight(area(100.0, 80.0, 60.0, 40.0), round, 1.0));
        for (x, y) in [(130, 100), (102, 82), (157, 117)] {
            assert_eq!(at(&new, x, y), at(&page(), x, y), "{round} {x} {y}");
        }
        // 38 of 100 parts of the picture, and the rest is the dark of the design.
        assert!(apart(at(&new, 10, 10), [111, 91, 90, 255]) <= 2);
        let seen: Vec<f32> = (40..130).map(|x| brightness(at(&new, x, 100))).collect();
        assert!(seen.is_sorted(), "it gets brighter step by step");
        let steps = seen
            .windows(2)
            .map(|two| two[1] - two[0])
            .fold(0.0, f32::max);
        assert!(steps < 25.0, "its edge is soft: {steps}");
    }
}

#[test]
fn a_spotlight_without_a_place_shines_on_the_middle() {
    let page = || plain(300, 200, Color::WHITE);
    for nowhere in [
        Area::default(),
        area(900.0, 900.0, 10.0, 10.0),
        area(f32::NAN, 0.0, 10.0, 10.0),
    ] {
        let new = changed(page(), spotlight(nowhere, true, 1.0));
        assert_eq!(at(&new, 150, 100), opaque(Color::WHITE));
        assert!(at(&new, 5, 5)[0] < 130);
    }
}

#[test]
fn a_spotlight_makes_its_place_bigger() {
    // A green box of 20 x 20 in the corner becomes one of 40 x 40, and stays in the picture.
    let page = picture(300, 200, |x, y| {
        let inside = (270..290).contains(&x) && (170..190).contains(&y);
        if inside { Color::GREEN } else { Color::WHITE }
    });
    let new = changed(page, spotlight(area(270.0, 170.0, 20.0, 20.0), false, 2.0));
    let green = |pixel: &[u8; 4]| apart(*pixel, opaque(Color::GREEN)) <= 40;
    let count = new
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| green(pixel))
        .count();
    assert!((1_400..=1_650).contains(&count), "{count}");
    assert!(
        green(&at(&new, 295, 195)),
        "lit up to the corner of the picture"
    );
}

fn mark(kind: Kind, turned: f32, cover: Cover) -> Arc<Mark> {
    let style = Style {
        cover,
        ..Style::of(Tool::Hide)
    };
    Arc::new(Mark {
        id: MarkId(1),
        kind,
        style,
        turned,
        group: None,
        fixed: false,
    })
}

/// Words in a color that is nowhere else, in the middle of a spotlight that makes them bigger.
fn secret() -> Sheet {
    let words = picture(300, 200, |x, y| {
        let inside = (120..180).contains(&x) && (90..110).contains(&y) && (x / 3) % 2 == 0;
        if inside {
            Color(255, 0, 255)
        } else {
            Color(200, 220, 200)
        }
    });
    sheet(
        words,
        1.0,
        spotlight(area(110.0, 80.0, 80.0, 40.0), false, 2.5),
    )
}

#[test]
fn what_is_hidden_does_not_come_back_in_a_bigger_spotlight() {
    // The mean color of the words is no secret. Only the color itself is.
    let leaks = |sheet: &Sheet, zoom: f32| {
        let new = ground(sheet, zoom);
        new.pixels()
            .iter()
            .filter(|p| i32::from(p.red()) > i32::from(p.green()) + 150)
            .count()
    };
    assert!(
        leaks(&secret(), 1.0) > 1_000,
        "without a mark one can read it"
    );
    let place = vec![area(120.0, 90.0, 60.0, 20.0)];
    for zoom in [0.5, 1.0, 2.0] {
        let mut sheet = secret();
        sheet.marks = vec![mark(Kind::Hide(place.clone()), 0.0, Cover::BlackOut)];
        // What the mark covers by itself is drawn later. So only what lies beside it counts.
        let new = ground(&sheet, zoom);
        let width = new.width();
        let beside = new.pixels().iter().enumerate().filter(|(index, pixel)| {
            let (x, y) = (*index as u32 % width, *index as u32 / width);
            let here = openctrl_core::editor::Point {
                x: (x as f32 + 0.5) / zoom,
                y: (y as f32 + 0.5) / zoom,
            };
            !place[0].grown(1.0).has(here) && pixel.red() > pixel.green().saturating_add(25)
        });
        assert_eq!(beside.count(), 0, "zoom {zoom}");
    }
    for (kind, turned, cover) in [
        (Kind::Hide(place.clone()), 180.0, Cover::BlackOut),
        (
            Kind::Simplify {
                words: place.clone(),
                pictures: Vec::new(),
            },
            0.0,
            Cover::BlackOut,
        ),
    ] {
        let mut sheet = secret();
        sheet.marks = vec![mark(kind, turned, cover)];
        assert_eq!(leaks(&sheet, 1.0), 0);
    }
}

#[test]
fn the_screen_shows_the_same_as_the_file() {
    let page = || {
        picture(480, 320, |x, y| {
            let wave =
                ((x as f32 / 37.0).sin() * 60.0 + (y as f32 / 23.0).cos() * 50.0 + 128.0) as u8;
            Color(wave, 255 - wave, (x / 2) as u8)
        })
    };
    let filters = [
        FilterKind::Gray,
        FilterKind::Old,
        FilterKind::Pencil,
        FilterKind::Sharp,
    ];
    let filters = filters.map(|kind| Whole {
        filter: Some(Filter {
            kind,
            strength: 1.0,
        }),
        ..Whole::default()
    });
    let others = [
        blue_instead_of_red(0.3, None),
        spotlight(area(200.0, 100.0, 90.0, 60.0), true, 1.0),
        spotlight(area(200.0, 100.0, 90.0, 60.0), false, 1.7),
    ];
    for whole in filters.into_iter().chain(others) {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let sheet = sheet(page(), scale, whole.clone());
            let file = ground(&sheet, 1.0);
            for zoom in [0.5, 0.75, 1.5] {
                let screen = ground(&sheet, zoom);
                let expected = crate::pixels::resized(&file, screen.width(), screen.height());
                let off = difference(&screen, &expected.unwrap());
                assert!(off < 1.0, "{off} at {zoom} with {scale}: {whole:?}");
            }
        }
    }
}

#[test]
fn odd_sizes_of_the_screen() {
    let sheet = sheet(
        house(),
        1.0,
        spotlight(area(5.0, 2.0, 10.0, 5.0), true, 1.5),
    );
    for (zoom, width) in [(0.0, 1), (f32::NAN, 1), (0.01, 1), (-3.0, 1)] {
        assert_eq!(ground(&sheet, zoom).width(), width);
    }
    // Larger than any picture can be, so it stays as it is.
    assert_eq!(ground(&sheet, 1e9).width(), 60);
}
