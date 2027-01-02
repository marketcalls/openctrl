use super::{dress, layout};
use crate::draw::{Letters, under};
use crate::pixels::{resized, turned};
use crate::sheet::*;
use crate::testing::*;
use openctrl_core::editor::{Color, Corner, EdgeForm, Point, Side, Sides, Turn};
use std::sync::{Arc, LazyLock};
use tiny_skia::Pixmap;

/// Loading the fonts takes a moment, so all tests share them.
static LETTERS: LazyLock<Letters> = LazyLock::new(Letters::new);

const SHADOW: WholeShadow = WholeShadow {
    soft: 18.0,
    distance: 12.0,
    dark: 0.4,
};
const BORDER: Border = Border {
    color: Color::INK,
    width: 6.0,
};
const BACKGROUND: Background = Background {
    color: Color::AMBER,
    room: 26.0,
    corners: 10.0,
};

fn finished(sheet: &Sheet, zoom: f32) -> Pixmap {
    let new = dress(under::ground(sheet, zoom), sheet, zoom, &LETTERS);
    assert!(is_sound(&new), "{:?}", sheet.whole);
    new
}

fn with(ground: Pixmap, whole: Whole) -> Pixmap {
    let sheet = sheet(ground, 1.0, whole);
    let new = finished(&sheet, 1.0);
    let place = layout(&sheet);
    assert_eq!(
        size(&new),
        (place.width as u32, place.height as u32),
        "{:?}",
        sheet.whole
    );
    new
}

fn sky() -> Color {
    Color(70, 130, 180)
}

fn page() -> Pixmap {
    plain(400, 300, sky())
}

fn edges(form: EdgeForm, sides: Sides) -> Option<Edges> {
    Some(Edges {
        form,
        sides,
        size: 12.0,
    })
}

/// Each effect alone, and then several and all of them together.
fn every_look() -> Vec<Whole> {
    let none = Whole::default;
    let caption = Caption {
        date: true,
        app: true,
        words: "The cabin that we want".into(),
    };
    let watermark = Watermark {
        words: String::new(),
        picture: Some(SharedPicture(Arc::new(plain(40, 20, Color::RED)))),
        corner: Corner::TopLeft,
        see_through: 0.3,
        size: 24.0,
    };
    let slant = |to| Some(Slant { to, much: 0.3 });
    let mut looks = vec![
        Whole {
            shadow: Some(SHADOW),
            ..none()
        },
        Whole {
            border: Some(BORDER),
            ..none()
        },
        Whole {
            caption: Some(caption.clone()),
            ..none()
        },
        Whole {
            watermark: Some(watermark.clone()),
            ..none()
        },
        Whole {
            background: Some(BACKGROUND),
            ..none()
        },
        Whole {
            curl: Some(Curl {
                corner: Corner::BottomRight,
                size: 0.25,
            }),
            ..none()
        },
    ];
    for to in [Side::Left, Side::Right, Side::Above, Side::Below] {
        looks.push(Whole {
            slant: slant(to),
            ..none()
        });
    }
    for form in EdgeForm::ALL {
        looks.push(Whole {
            edges: edges(form, Sides::All),
            border: Some(BORDER),
            ..none()
        });
    }
    looks.push(Whole {
        shadow: Some(SHADOW),
        border: Some(BORDER),
        edges: edges(EdgeForm::Waves, Sides::Bottom),
        caption: Some(caption),
        slant: slant(Side::Right),
        curl: Some(Curl {
            corner: Corner::TopRight,
            size: 0.2,
        }),
        watermark: Some(watermark),
        background: Some(BACKGROUND),
        ..none()
    });
    looks
}

#[test]
fn without_any_effect_nothing_changes() {
    assert_eq!(with(page(), Whole::default()).data(), page().data());
    let place = layout(&sheet(page(), 2.0, Whole::default()));
    assert_eq!(
        (place.width, place.height, place.sheet),
        (400.0, 300.0, Point::default())
    );
}

#[test]
fn the_layout_says_where_every_place_is() {
    // One place that no other pixel looks like.
    let dot = Point { x: 130.0, y: 190.0 };
    for look in every_look() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let ground = picture(400, 300, |x, y| {
                let near =
                    (x as f32 + 0.5 - dot.x).abs() < 4.0 && (y as f32 + 0.5 - dot.y).abs() < 4.0;
                if near {
                    Color(0, 255, 0)
                } else {
                    Color(90, 60, 90)
                }
            });
            let sheet = sheet(ground, scale, look.clone());
            let place = layout(&sheet);
            for zoom in [0.5, 1.0, 1.5] {
                let new = finished(&sheet, zoom);
                let (width, height) = (place.width * zoom, place.height * zoom);
                assert!((new.width() as f32 - width).abs() <= 2.0, "{look:?}");
                assert!((new.height() as f32 - height).abs() <= 2.0, "{look:?}");
                let (mut x, mut y, mut count) = (0.0, 0.0, 0.0);
                for (index, pixel) in new.pixels().iter().enumerate() {
                    if pixel.green() > 200 && pixel.red() < 60 && pixel.blue() < 60 {
                        x += (index as u32 % new.width()) as f32 + 0.5;
                        y += (index as u32 / new.width()) as f32 + 0.5;
                        count += 1.0;
                    }
                }
                let seen = place.from_sheet(dot);
                let off = (x / count / zoom - seen.x).hypot(y / count / zoom - seen.y);
                assert!(
                    count > 0.0 && off < 1.6,
                    "{off} at {zoom}, {scale}: {look:?}"
                );
            }
        }
    }
}

#[test]
fn the_mouse_finds_back_to_every_place() {
    for look in every_look() {
        let sheet = sheet(page(), 1.25, look);
        let place = layout(&sheet);
        for (x, y) in [
            (0.0, 0.0),
            (400.0, 300.0),
            (17.5, 280.0),
            (399.0, 1.0),
            (-30.0, 320.0),
        ] {
            let back = place.to_sheet(place.from_sheet(Point { x, y }));
            assert!((back.x - x).hypot(back.y - y) < 0.05, "{back:?} {x} {y}");
        }
        assert_eq!(place.sheet, place.from_sheet(Point::default()));
        // Far outside there is no such place, but a number has to come out.
        for far in [-1e6, 1e6] {
            let back = place.to_sheet(Point { x: far, y: far });
            assert!(back.x.is_finite() && back.y.is_finite());
            let there = place.from_sheet(Point { x: far, y: far });
            assert!(there.x.is_finite() && there.y.is_finite());
        }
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
    for look in every_look() {
        // A strip with words is another thing, because small letters are drawn in their own way.
        let look = Whole {
            caption: None,
            ..look
        };
        for scale in [1.0, 1.25, 2.0] {
            let sheet = sheet(page(), scale, look.clone());
            let file = finished(&sheet, 1.0);
            for zoom in [0.5, 1.5] {
                let screen = finished(&sheet, zoom);
                let expected = resized(&file, screen.width(), screen.height()).unwrap();
                let off = difference(&screen, &expected);
                assert!(off < 2.5, "{off} at {zoom} with {scale}: {look:?}");
            }
        }
    }
}

#[test]
fn a_border_goes_around_the_picture() {
    let new = with(
        page(),
        Whole {
            border: Some(BORDER),
            ..Whole::default()
        },
    );
    assert_eq!(size(&new), (412, 312));
    for (x, y) in [(0, 0), (411, 311), (5, 100), (200, 306)] {
        assert_eq!(at(&new, x, y), opaque(Color::INK));
    }
    assert_eq!(at(&new, 6, 6), opaque(sky()));
    assert_eq!(at(&new, 405, 305), opaque(sky()));
}

#[test]
fn edges_are_cut_only_where_they_should_be() {
    for form in EdgeForm::ALL {
        let all = with(
            page(),
            Whole {
                edges: edges(form, Sides::All),
                ..Whole::default()
            },
        );
        assert_eq!(size(&all), (400, 300));
        assert_eq!(at(&all, 200, 150), opaque(sky()));
        let missing = |new: &Pixmap, places: &mut dyn Iterator<Item = (u32, u32)>| {
            places.filter(|(x, y)| at(new, *x, *y)[3] < 200).count()
        };
        assert!(
            missing(&all, &mut (0..400).map(|x| (x, 1))) > 60,
            "{form:?}"
        );
        assert!(
            missing(&all, &mut (0..300).map(|y| (398, y))) > 60,
            "{form:?}"
        );
        let below = with(
            page(),
            Whole {
                edges: edges(form, Sides::Bottom),
                ..Whole::default()
            },
        );
        assert_eq!(
            missing(&below, &mut (0..400).map(|x| (x, 0))),
            0,
            "{form:?}"
        );
        assert!(
            missing(&below, &mut (0..400).map(|x| (x, 298))) > 60,
            "{form:?}"
        );
        assert_eq!(
            missing(&below, &mut (0..400).map(|x| (x, 260))),
            0,
            "{form:?}"
        );
    }
}

#[test]
fn round_corners_and_room_on_a_background() {
    let new = with(
        page(),
        Whole {
            background: Some(BACKGROUND),
            ..Whole::default()
        },
    );
    assert_eq!(size(&new), (452, 352));
    assert_eq!(at(&new, 0, 0), opaque(Color::AMBER));
    assert_eq!(
        at(&new, 27, 27),
        opaque(Color::AMBER),
        "the corner is round"
    );
    assert_eq!(at(&new, 26, 176), opaque(sky()));
    assert_eq!(at(&new, 226, 176), opaque(sky()));
}

#[test]
fn a_shadow_lies_below_the_picture_and_takes_its_room() {
    let new = with(
        page(),
        Whole {
            shadow: Some(SHADOW),
            ..Whole::default()
        },
    );
    let place = layout(&sheet(
        page(),
        1.0,
        Whole {
            shadow: Some(SHADOW),
            ..Whole::default()
        },
    ));
    let (left, top) = (place.sheet.x as u32, place.sheet.y as u32);
    assert_eq!(at(&new, left, top), opaque(sky()));
    let below = at(&new, left + 200, top + 304)[3];
    let above = at(&new, left + 200, top - 4)[3];
    assert!(
        below > 60 && below < 115 && above < below,
        "{above} {below}"
    );
    // It ends before the picture does, or one would see a line.
    for (x, y) in [
        (200, new.height() - 1),
        (200, 0),
        (0, 150),
        (new.width() - 1, 150),
    ] {
        assert!(at(&new, x, y)[3] <= 2);
    }
}

#[test]
fn a_slanted_picture_gets_smaller_on_the_far_side() {
    let look = |to| Whole {
        slant: Some(Slant { to, much: 0.2 }),
        ..Whole::default()
    };
    let new = with(page(), look(Side::Right));
    let high = |x: u32| {
        (0..new.height())
            .filter(|y| at(&new, x, *y)[3] > 128)
            .count()
    };
    assert!(high(2) >= 298 && high(new.width() - 3) < 270);
    assert!(new.width() < 400 && new.width() > 320);
    // To the other side it is the same as in a mirror.
    let other = turned(&with(page(), look(Side::Left)), Turn::MirrorAcross).unwrap();
    assert!(difference(&new, &other) < 0.1);
    let above = with(page(), look(Side::Above));
    let wide = |y: u32| {
        (0..above.width())
            .filter(|x| at(&above, *x, y)[3] > 128)
            .count()
    };
    assert!(wide(2) < wide(above.height() - 3));
    let flat = Whole {
        slant: Some(Slant {
            to: Side::Right,
            much: 0.0,
        }),
        ..Whole::default()
    };
    assert_eq!(with(page(), flat).data(), page().data());
}

#[test]
fn a_page_curls_only_at_its_corner() {
    for (corner, (x, y)) in [
        (Corner::TopLeft, (0, 0)),
        (Corner::TopRight, (399, 0)),
        (Corner::BottomLeft, (0, 299)),
        (Corner::BottomRight, (399, 299)),
    ] {
        let curl = Some(Curl { corner, size: 0.25 });
        let new = with(
            page(),
            Whole {
                curl,
                ..Whole::default()
            },
        );
        assert_eq!(size(&new), (400, 300));
        assert!(at(&new, x, y)[3] < 90, "the corner itself is gone");
        assert_eq!(at(&new, 399 - x, 299 - y), opaque(sky()));
        assert_eq!(at(&new, 200, 150), opaque(sky()));
        let paper = new
            .pixels()
            .iter()
            .filter(|p| p.red() > 200 && p.is_opaque())
            .count();
        assert!((400..8_000).contains(&paper), "its back is white: {paper}");
    }
}

#[test]
fn a_caption_lies_below_the_picture() {
    let caption = |words: &str| Caption {
        date: true,
        app: true,
        words: words.into(),
    };
    let height = |caption: Caption| {
        let look = Whole {
            caption: Some(caption),
            ..Whole::default()
        };
        let new = with(page(), look);
        assert_eq!(at(&new, 200, 150), opaque(sky()));
        new.height()
    };
    let facts = height(caption(""));
    assert_eq!(facts, 338);
    assert_eq!(height(caption("Our cabin")), 358);
    assert!(height(caption(&"The cabin at the lake. ".repeat(10))) > 380);
    assert!(height(caption(&"endless".repeat(5_000))) < 700);
    let empty = Caption {
        date: false,
        app: false,
        words: "  ".into(),
    };
    assert_eq!(height(empty), 300, "without words there is no strip");
    let look = Whole {
        caption: Some(caption("")),
        ..Whole::default()
    };
    assert_eq!(at(&with(page(), look), 2, 336), opaque(Color::WHITE));
}

#[test]
fn a_watermark_has_its_corner_and_its_strength() {
    let stamp = SharedPicture(Arc::new(plain(40, 20, Color::RED)));
    let look = |corner, see_through, size| {
        let watermark = Watermark {
            words: String::new(),
            picture: Some(stamp.clone()),
            corner,
            see_through,
            size,
        };
        with(
            page(),
            Whole {
                watermark: Some(watermark),
                ..Whole::default()
            },
        )
    };
    assert_eq!(
        at(&look(Corner::BottomRight, 0.0, 20.0), 380, 280),
        opaque(Color::RED)
    );
    assert_eq!(
        at(&look(Corner::TopLeft, 0.0, 20.0), 18, 18),
        opaque(Color::RED)
    );
    assert_eq!(
        at(&look(Corner::Middle, 0.0, 20.0), 200, 150),
        opaque(Color::RED)
    );
    let half = at(&look(Corner::Middle, 0.5, 20.0), 200, 150);
    assert!(apart(half, [147, 92, 112, 255]) <= 2, "{half:?}");
    assert_eq!(look(Corner::Middle, 1.0, 20.0).data(), page().data());
    // It never covers the whole picture, however big somebody wants it.
    assert_eq!(at(&look(Corner::Middle, 0.0, 1e9), 5, 150), opaque(sky()));
}

#[test]
fn odd_numbers_never_break_a_picture() {
    const ODD: [f32; 6] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -50.0, 0.0, 1e12];
    let draw = |(width, height), scale: f32, whole: Whole| {
        let sheet = sheet(plain(width, height, sky()), scale, whole);
        let place = layout(&sheet);
        assert!(place.width.is_finite() && place.sheet.x.is_finite());
        for zoom in [0.3, 1.0] {
            assert!(finished(&sheet, zoom).width() > 0);
        }
    };
    for odd in ODD {
        for form in EdgeForm::ALL {
            let whole = Whole {
                shadow: Some(WholeShadow {
                    soft: odd,
                    distance: odd,
                    dark: odd,
                }),
                border: Some(Border {
                    color: Color::RED,
                    width: odd,
                }),
                edges: Some(Edges {
                    form,
                    sides: Sides::All,
                    size: odd,
                }),
                slant: Some(Slant {
                    to: Side::Above,
                    much: odd,
                }),
                curl: Some(Curl {
                    corner: Corner::Middle,
                    size: odd,
                }),
                background: Some(Background {
                    color: Color::BLUE,
                    room: odd,
                    corners: odd,
                }),
                ..Whole::default()
            };
            draw((90, 60), 1.0, whole);
        }
    }
    for look in every_look() {
        for size in [(1, 1), (3, 200), (200, 3)] {
            draw(size, 1.0, look.clone());
        }
        draw((40, 40), f32::NAN, look.clone());
    }
}
