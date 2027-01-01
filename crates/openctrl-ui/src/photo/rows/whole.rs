//! What is about the whole picture: the twelve effects, its size, its sides and how marks lie to each other.

use super::{Now, Part, Press, Row, Slide, Words, one_of, percent, plainly, signed, switch};
use crate::photo::color::{Ink, only_inside};
use crate::photo::icon::Sign;
use openctrl_core::editor::{
    Amount, At, Color, Corner, EdgeForm, Effect, EffectSetting, FilterKind, Layer, LineUp, Order,
    Side, Sides, Turn, Which,
};
use openctrl_picture::{
    Background, Border, Caption, Curl, Edges, Filter, Light, Replaced, Sheet, Slant, Spotlight,
    Style, Watermark, Whole, WholeShadow,
};

pub fn of_whole(now: &Now) -> Vec<Row> {
    let mut rows = Vec::new();
    for effect in Effect::ALL {
        rows.push(Row::Effect(effect, is_on(&now.sheet.whole, effect)));
        if now.ways.open == Some(Part::Effect(effect)) {
            rows.push(Row::Preview(effect));
            rows.extend(of_effect(effect, now));
        }
    }
    rows.push(Row::Line);
    rows.extend(sizes(now));
    rows.push(Row::Line);
    rows.extend(turns());
    if now.chosen > 0 {
        rows.push(Row::Line);
        rows.extend(of_marks(now.chosen));
    }
    rows.push(Row::Line);
    rows.extend(ways_to_work(now));
    rows.push(act(Sign::Undo, "As it was taken", Order::Original));
    super::unfold(&mut rows, now);
    rows
}

pub fn is_on(whole: &Whole, effect: Effect) -> bool {
    match effect {
        Effect::Shadow => whole.shadow.is_some(),
        Effect::Border => whole.border.is_some(),
        Effect::Edges => whole.edges.is_some(),
        Effect::Caption => whole.caption.is_some(),
        Effect::Slant => whole.slant.is_some(),
        Effect::PageCurl => whole.curl.is_some(),
        Effect::LightAndColor => whole.light.is_some(),
        Effect::Filter => whole.filter.is_some(),
        Effect::ReplaceColor => whole.replaced.is_some(),
        Effect::Spotlight => whole.spotlight.is_some(),
        Effect::Watermark => whole.watermark.is_some(),
        Effect::Background => whole.background.is_some(),
    }
}

/// How an effect begins when its switch is pressed, which is what the design shows.
pub fn begins_with(effect: Effect) -> Vec<EffectSetting> {
    use EffectSetting as Is;
    let to = Amount::To;
    match effect {
        Effect::Shadow => vec![
            Is::Soft(to(18.0)),
            Is::Distance(to(12.0)),
            Is::Dark(to(40.0)),
        ],
        Effect::Border => vec![Is::Color(Color::INK), Is::Width(to(6.0))],
        Effect::Edges => vec![
            Is::Edge(EdgeForm::Torn),
            Is::Sides(Sides::Bottom),
            Is::Size(to(12.0)),
        ],
        Effect::Caption => vec![Is::Date(true), Is::App(true)],
        Effect::Slant => vec![Is::To(Side::Right), Is::Much(to(20.0))],
        Effect::PageCurl => vec![Is::Corner(Corner::BottomRight), Is::Size(to(25.0))],
        Effect::LightAndColor => vec![
            Is::Brightness(to(8.0)),
            Is::Contrast(to(0.0)),
            Is::Colorful(to(12.0)),
            Is::Tone(to(36.0)),
        ],
        Effect::Filter => vec![Is::Filter(FilterKind::Gray), Is::Strength(to(100.0))],
        Effect::ReplaceColor => vec![Is::Color(Color::BLUE), Is::Alike(to(18.0))],
        Effect::Spotlight => vec![
            Is::At(At::Free),
            Is::Round(true),
            Is::Dark(to(62.0)),
            Is::Bigger(to(1.0)),
        ],
        Effect::Watermark => vec![Is::Corner(Corner::BottomRight), Is::SeeThrough(to(30.0))],
        Effect::Background => vec![
            Is::Color(Color::AMBER),
            Is::Room(to(26.0)),
            Is::Corners(to(10.0)),
        ],
    }
}

/// The same picture with this effect, so that the small picture shows what the switch would do. One that is on stays as it is.
pub fn with_effect(sheet: &Sheet, effect: Effect) -> Sheet {
    let mut sheet = sheet.clone();
    if is_on(&sheet.whole, effect) {
        return sheet;
    }
    let (width, height) = (sheet.ground.width() as f32, sheet.ground.height() as f32);
    let whole = &mut sheet.whole;
    match effect {
        Effect::Shadow => {
            whole.shadow = Some(WholeShadow {
                soft: 18.0,
                distance: 12.0,
                dark: 0.4,
            })
        }
        Effect::Border => {
            whole.border = Some(Border {
                color: Color::INK,
                width: 6.0,
            })
        }
        Effect::Edges => {
            whole.edges = Some(Edges {
                form: EdgeForm::Torn,
                sides: Sides::Bottom,
                size: 12.0,
            })
        }
        Effect::Caption => {
            whole.caption = Some(Caption {
                date: true,
                app: true,
                words: String::new(),
            })
        }
        Effect::Slant => {
            whole.slant = Some(Slant {
                to: Side::Right,
                much: 0.2,
            })
        }
        Effect::PageCurl => {
            whole.curl = Some(Curl {
                corner: Corner::BottomRight,
                size: 0.25,
            })
        }
        Effect::LightAndColor => {
            whole.light = Some(Light {
                brightness: 0.08,
                contrast: 0.0,
                colorful: 0.12,
                tone: 0.36,
            })
        }
        Effect::Filter => {
            whole.filter = Some(Filter {
                kind: FilterKind::Gray,
                strength: 1.0,
            })
        }
        Effect::ReplaceColor => {} // nobody has said yet which color
        Effect::Spotlight => {
            whole.spotlight = Some(Spotlight {
                area: openctrl_core::editor::Area {
                    x: width * 0.3,
                    y: height * 0.25,
                    width: width * 0.4,
                    height: height * 0.5,
                },
                round: true,
                dark: 0.62,
                bigger: 1.0,
            })
        }
        Effect::Watermark => {
            whole.watermark = Some(Watermark {
                words: "Your name".into(),
                picture: None,
                corner: Corner::BottomRight,
                see_through: 0.3,
                size: 24.0,
            })
        }
        Effect::Background => {
            whole.background = Some(Background {
                color: Color::AMBER,
                room: 26.0,
                corners: 10.0,
            })
        }
    }
    sheet
}

fn set(effect: Effect, setting: EffectSetting) -> Press {
    Press::Order(Order::Effect(effect, vec![setting]))
}

fn slide(
    effect: Effect,
    label: &'static str,
    value: f32,
    ends: (f32, f32),
    gives: fn(Amount) -> EffectSetting,
) -> Slide {
    Slide::new(label, value, ends, move |value| {
        set(effect, gives(Amount::To(value)))
    })
}

/// `sheet` has the effect already, so that the color with which it begins has its ring.
fn ink(label: &'static str, ink: Ink, style: &Style, sheet: &Sheet) -> Row {
    Row::Inks {
        label,
        ink,
        now: ink.now(style, sheet),
        open: false,
    }
}

/// The settings below the name of an effect. They show how it begins as long as it is off.
fn of_effect(effect: Effect, now: &Now) -> Vec<Row> {
    let sheet = with_effect(now.sheet, effect);
    let whole = &sheet.whole;
    let rows = match effect {
        Effect::Shadow => whole.shadow.map(shadow),
        Effect::Border => whole.border.map(|border| {
            let width = slide(
                effect,
                "Width",
                border.width,
                (1.0, 24.0),
                EffectSetting::Width,
            );
            vec![
                ink("Color", Ink::Border, now.style, &sheet),
                Row::Slide(width),
            ]
        }),
        Effect::Edges => whole.edges.map(edges),
        Effect::Caption => whole
            .caption
            .as_ref()
            .map(|caption| words_below(caption, now)),
        Effect::Slant => whole.slant.map(slant),
        Effect::PageCurl => whole.curl.map(curl),
        Effect::LightAndColor => whole.light.map(light),
        Effect::Filter => whole.filter.map(filter),
        Effect::ReplaceColor => Some(replaced(whole.replaced, now)),
        Effect::Spotlight => whole.spotlight.map(spotlight),
        Effect::Watermark => whole.watermark.as_ref().map(|mark| watermark(mark, now)),
        Effect::Background => whole.background.map(|background| {
            let (room, corners) = (background.room, background.corners);
            let room = slide(effect, "Room", room, (0.0, 80.0), EffectSetting::Room);
            let corners = slide(
                effect,
                "Corners",
                corners,
                (0.0, 40.0),
                EffectSetting::Corners,
            );
            vec![
                ink("Color", Ink::Background, now.style, &sheet),
                Row::Slide(room),
                Row::Slide(corners),
            ]
        }),
    };
    rows.unwrap_or_default()
}

fn shadow(shadow: WholeShadow) -> Vec<Row> {
    let slide = |label, value, ends, gives| slide(Effect::Shadow, label, value, ends, gives);
    let dark = shadow.dark * 100.0;
    vec![
        Row::Slide(slide("Soft", shadow.soft, (0.0, 45.0), EffectSetting::Soft)),
        Row::Slide(slide(
            "Distance",
            shadow.distance,
            (0.0, 40.0),
            EffectSetting::Distance,
        )),
        Row::Slide(slide("Dark", dark, (0.0, 100.0), EffectSetting::Dark).shown(percent)),
    ]
}

fn edges(edges: Edges) -> Vec<Row> {
    let forms = [
        ("Torn", EdgeForm::Torn),
        ("Waves", EdgeForm::Waves),
        ("Fade", EdgeForm::Fade),
    ];
    let sides = [
        ("All", Sides::All),
        ("Top", Sides::Top),
        ("Bottom", Sides::Bottom),
    ];
    let size = slide(
        Effect::Edges,
        "Size",
        edges.size,
        (1.0, 40.0),
        EffectSetting::Size,
    );
    vec![
        one_of("Form", &forms, edges.form, |form| {
            set(Effect::Edges, EffectSetting::Edge(form))
        }),
        one_of("Where", &sides, edges.sides, |sides| {
            set(Effect::Edges, EffectSetting::Sides(sides))
        }),
        Row::Slide(size),
    ]
}

fn words_below(caption: &Caption, now: &Now) -> Vec<Row> {
    let own = now.ways.own_words || !caption.words.is_empty();
    let change = |setting| set(Effect::Caption, setting);
    let mut rows = vec![
        Row::Switches(vec![switch(
            "Date and time",
            caption.date,
            change(EffectSetting::Date(!caption.date)),
        )]),
        Row::Switches(vec![switch(
            "App or site",
            caption.app,
            change(EffectSetting::App(!caption.app)),
        )]),
        Row::Switches(vec![switch("Own words", own, Press::OwnWords(!own))]),
    ];
    if own {
        rows.push(Row::Words(Words::Caption));
    }
    rows
}

fn slant(slant: Slant) -> Vec<Row> {
    let ways = [
        ("Left", Side::Left),
        ("Right", Side::Right),
        ("Top", Side::Above),
    ];
    let much = slant.much * 100.0;
    let much = slide(
        Effect::Slant,
        "How much",
        much,
        (0.0, 60.0),
        EffectSetting::Much,
    );
    vec![
        one_of("Away to", &ways, slant.to, |to| {
            set(Effect::Slant, EffectSetting::To(to))
        }),
        Row::Slide(much.shown(percent)),
    ]
}

fn curl(curl: Curl) -> Vec<Row> {
    let corners = [("Left", Corner::BottomLeft), ("Right", Corner::BottomRight)];
    let size = curl.size * 100.0;
    let size = slide(
        Effect::PageCurl,
        "Size",
        size,
        (5.0, 70.0),
        EffectSetting::Size,
    );
    vec![
        one_of("Corner", &corners, curl.corner, |corner| {
            set(Effect::PageCurl, EffectSetting::Corner(corner))
        }),
        Row::Slide(size.shown(percent)),
    ]
}

fn light(light: Light) -> Vec<Row> {
    let slide = |label, value: f32, gives| {
        let ends = (-100.0, 100.0);
        slide(Effect::LightAndColor, label, value * 100.0, ends, gives).shown(signed)
    };
    let tone = |value: f32| match value.round() {
        tone if tone < 0.0 => "cold".into(),
        tone if tone > 0.0 => "warm".into(),
        tone => plainly(tone),
    };
    vec![
        Row::Slide(slide(
            "Brightness",
            light.brightness,
            EffectSetting::Brightness,
        )),
        Row::Slide(slide("Contrast", light.contrast, EffectSetting::Contrast)),
        Row::Slide(slide("Color", light.colorful, EffectSetting::Colorful)),
        Row::Slide(slide("Tone", light.tone, EffectSetting::Tone).shown(tone)),
    ]
}

fn filter(filter: Filter) -> Vec<Row> {
    let kinds = [
        ("Gray", FilterKind::Gray),
        ("Old", FilterKind::Old),
        ("Pencil", FilterKind::Pencil),
        ("Sharp", FilterKind::Sharp),
    ];
    let strength = filter.strength * 100.0;
    let strength = slide(
        Effect::Filter,
        "Strength",
        strength,
        (0.0, 100.0),
        EffectSetting::Strength,
    );
    vec![
        one_of("", &kinds, filter.kind, |kind| {
            set(Effect::Filter, EffectSetting::Filter(kind))
        }),
        Row::Slide(strength.shown(percent)),
    ]
}

/// Both colors, because without the old one nothing can be replaced. The picture is the best place to take it from.
fn replaced(replaced: Option<Replaced>, now: &Now) -> Vec<Row> {
    let alike = replaced.map_or(18.0, |replaced| replaced.alike);
    let only = replaced.is_some_and(|replaced| replaced.only_in.is_some());
    let takes = now.ways.takes_color == Some(Ink::OldColor);
    let part = EffectSetting::At(only_inside(!only));
    vec![
        ink("Old color", Ink::OldColor, now.style, now.sheet),
        Row::Switches(vec![switch(
            "Take it from the picture",
            takes,
            Press::TakeColor(Ink::OldColor, !takes),
        )]),
        Row::Inks {
            label: "New color",
            ink: Ink::NewColor,
            now: Some(replaced.map_or(Color::BLUE, |replaced| replaced.to)),
            open: false,
        },
        Row::Slide(slide(
            Effect::ReplaceColor,
            "How alike",
            alike,
            (0.0, 100.0),
            EffectSetting::Alike,
        )),
        Row::Switches(vec![switch(
            "Only inside the chosen area",
            only,
            set(Effect::ReplaceColor, part),
        )]),
    ]
}

fn spotlight(light: Spotlight) -> Vec<Row> {
    let forms = [("Circle", true), ("Box", false)];
    let slide = |label, value, ends, gives| {
        Row::Slide(slide(Effect::Spotlight, label, value, ends, gives).shown(percent))
    };
    let bigger = Slide::new(
        "Bigger by",
        light.bigger * 100.0,
        (100.0, 400.0),
        |bigger| {
            let bigger = Amount::To(bigger / 100.0);
            set(Effect::Spotlight, EffectSetting::Bigger(bigger))
        },
    );
    vec![
        one_of("Form", &forms, light.round, |round| {
            set(Effect::Spotlight, EffectSetting::Round(round))
        }),
        slide(
            "Dark",
            light.dark * 100.0,
            (0.0, 100.0),
            EffectSetting::Dark,
        ),
        Row::Slide(bigger.step(5.0).shown(percent)),
    ]
}

fn watermark(mark: &Watermark, now: &Now) -> Vec<Row> {
    let picture = now.ways.watermark_picture || mark.picture.is_some();
    let kinds = [("Words", false), ("Picture", true)];
    let places = [("Corner", Corner::BottomRight), ("Middle", Corner::Middle)];
    let at = match mark.corner {
        Corner::Middle => Corner::Middle,
        _ => Corner::BottomRight,
    };
    let mut rows = vec![one_of("Kind", &kinds, picture, Press::WatermarkPicture)];
    match picture {
        false => rows.push(Row::Words(Words::Watermark)),
        true if now.own_pictures.is_empty() => rows.push(Row::Note(
            "You have no own picture yet. Press “Add your own” to choose one.",
        )),
        true => {
            let all = crate::photo::ready::own_symbols(now.own_pictures, &now.paper);
            let choices = all.into_iter().map(|own| super::Choice {
                press: set(Effect::Watermark, EffectSetting::Picture(own.name.clone())),
                name: own.name,
                art: own.art,
                chosen: false,
                darker: false,
            });
            rows.push(Row::Ready(choices.collect()));
        }
    }
    if picture {
        rows.push(Row::Do {
            sign: Sign::More,
            label: "Add your own",
            detail: "".into(),
            press: Press::AddOwnPicture,
        });
    }
    let seen = mark.see_through * 100.0;
    let seen = slide(
        Effect::Watermark,
        "See-through",
        seen,
        (0.0, 100.0),
        EffectSetting::SeeThrough,
    );
    rows.push(one_of("Where", &places, at, |corner| {
        set(Effect::Watermark, EffectSetting::Corner(corner))
    }));
    rows.push(Row::Slide(seen.shown(percent)));
    rows
}

fn act(sign: Sign, label: &'static str, order: Order) -> Row {
    Row::Do {
        sign,
        label,
        detail: "".into(),
        press: Press::Order(order),
    }
}

fn sizes(now: &Now) -> Vec<Row> {
    let open = |sign, label, part, detail: String| Row::Do {
        sign,
        label,
        detail: detail.into(),
        press: Press::Open(part),
    };
    let (width, height) = (now.sheet.ground.width(), now.sheet.ground.height());
    let mut rows = vec![act(Sign::Trim, "Trim empty edges", Order::TrimEdges)];
    rows.push(open(
        Sign::Resize,
        "Size of the picture",
        Part::Size,
        String::new(),
    ));
    if now.ways.open == Some(Part::Size) {
        let side = |label, now: u32, gives: fn(u32) -> Order| {
            let ends = (1.0, (now * 2).max(2) as f32);
            let gives = move |pixels: f32| Press::Order(gives(pixels.max(1.0) as u32));
            Row::Slide(Slide::new(label, now as f32, ends, gives).at_the_end())
        };
        rows.push(side("Width", width, |width| {
            Order::PictureSize(Some(width), None)
        }));
        rows.push(side("Height", height, |height| {
            Order::PictureSize(None, Some(height))
        }));
    }
    rows.push(open(
        Sign::Canvas,
        "Size of the canvas",
        Part::Canvas,
        String::new(),
    ));
    if now.ways.open == Some(Part::Canvas) {
        let side = |label, now: u32, gives: fn(u32) -> (Option<u32>, Option<u32>)| {
            let ends = (now.max(1) as f32, (now * 2).max(2) as f32);
            let gives = move |pixels: f32| {
                let (width, height) = gives(pixels as u32);
                Press::Order(Order::Canvas {
                    width,
                    height,
                    color: None,
                })
            };
            Row::Slide(Slide::new(label, now as f32, ends, gives).at_the_end())
        };
        rows.push(side("Width", width, |width| (Some(width), None)));
        rows.push(side("Height", height, |height| (None, Some(height))));
    }
    rows.push(open(
        Sign::Tool(openctrl_core::editor::Tool::Fill),
        "Color of the canvas",
        Part::CanvasColor,
        String::new(),
    ));
    if now.ways.open == Some(Part::CanvasColor) {
        rows.push(ink("Color", Ink::Canvas, now.style, now.sheet));
    }
    rows.push(open(
        Sign::Combine,
        "Several pictures in one",
        Part::Another,
        String::new(),
    ));
    if now.ways.open == Some(Part::Another) {
        let last = Order::AddPicture(None);
        rows.push(act(Sign::More, "The last one", last));
        rows.push(Row::Do {
            sign: Sign::More,
            label: "One from a file",
            detail: "".into(),
            press: Press::AddFile,
        });
    }
    rows
}

fn turns() -> Vec<Row> {
    vec![
        act(Sign::Rotate, "Turn right", Order::TurnPicture(Turn::Right)),
        act(Sign::Undo, "Turn left", Order::TurnPicture(Turn::Left)),
        Row::Do {
            sign: Sign::Rotate,
            label: "Turn by",
            detail: "15 degrees".into(),
            press: Press::Order(Order::TurnPicture(Turn::Degrees(15.0))),
        },
        act(
            Sign::MirrorAcross,
            "Mirror left and right",
            Order::TurnPicture(Turn::MirrorAcross),
        ),
        act(
            Sign::MirrorDown,
            "Mirror top and bottom",
            Order::TurnPicture(Turn::MirrorDown),
        ),
    ]
}

/// About the marks that are chosen. Lining up needs two of them, and the same gaps need three.
fn of_marks(chosen: usize) -> Vec<Row> {
    let layer = |sign, label, layer| act(sign, label, Order::Layer(Which::Chosen, layer));
    let line_up = |sign, label, line| act(sign, label, Order::LineUp(Which::Chosen, line));
    let mut rows = vec![
        layer(Sign::Front, "To the front", Layer::Front),
        layer(Sign::Forward, "One forward", Layer::Forward),
        layer(Sign::Backward, "One back", Layer::Backward),
        layer(Sign::Back, "To the back", Layer::Back),
    ];
    if chosen > 1 {
        rows.extend([
            line_up(Sign::Left, "Line up on the left", LineUp::Left),
            line_up(Sign::Center, "Center above each other", LineUp::Center),
            line_up(Sign::Right, "Line up on the right", LineUp::Right),
            line_up(Sign::Top, "Line up at the top", LineUp::Top),
            line_up(Sign::Middle, "Center beside each other", LineUp::Middle),
            line_up(Sign::Bottom, "Line up at the bottom", LineUp::Bottom),
        ]);
    }
    if chosen > 2 {
        rows.push(line_up(Sign::Combine, "Same gaps", LineUp::GapsAcross));
        rows.push(line_up(
            Sign::Combine,
            "Same gaps from top to bottom",
            LineUp::GapsDown,
        ));
    }
    if chosen > 1 {
        rows.push(act(Sign::Group, "Group", Order::Group(Which::Chosen, true)));
    }
    rows.extend([
        act(
            Sign::Ungroup,
            "Take the group apart",
            Order::Group(Which::Chosen, false),
        ),
        act(
            Sign::Flatten,
            "Fix it to the picture",
            Order::Fix(Which::Chosen, true),
        ),
    ]);
    rows
}

/// The grid and snapping, which are ways to work and not part of the picture.
fn ways_to_work(now: &Now) -> Vec<Row> {
    let word = |on| if on { "on" } else { "off" };
    let row = |sign, label, on, order| Row::Do {
        sign,
        label,
        detail: word(on).into(),
        press: Press::Order(order),
    };
    let (grid, snap) = (now.ways.grid, now.ways.snap);
    vec![
        row(Sign::Grid, "Show the grid", grid, Order::Grid(!grid)),
        row(Sign::Snap, "Snap", snap, Order::Snap(!snap)),
    ]
}
