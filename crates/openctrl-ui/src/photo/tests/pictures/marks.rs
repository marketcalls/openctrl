//! A mark of every tool and every effect on the page, drawn by the real editor, in light and in dark.

use super::*;
use openctrl_core::editor::{
    Amount, At, BubbleForm, Cover, Crop, EdgeForm, EffectSetting, FilterKind, Side, Symbol, Tip,
};

fn on(name: &str) -> At {
    At::Named(name.into())
}

fn put(tool: Tool, at: At, settings: Vec<Setting>) -> Order {
    Order::Put { tool, settings, at }
}

fn form(form: Form) -> Vec<Setting> {
    vec![Setting::Form(form)]
}

/// A line by hand.
fn wave(x: f32, y: f32) -> At {
    let point = |step: u8| {
        let far = f32::from(step);
        at(x + far * 7.0, y + 9.0 * (far * 0.9).sin())
    };
    At::Stroke((0..18).map(point).collect())
}

/// What somebody would do with this tool on the page.
fn shown_by(tool: Tool) -> Vec<Order> {
    let sun = at(579.0, 103.0);
    let words = |words: &str| Setting::Words(words.into());
    match tool {
        Tool::Move => vec![
            put(Tool::Shape, on("the cabin"), form(Form::Circle)),
            put(Tool::Arrow, on("Book"), Vec::new()),
            Order::Choose(Which::Numbers(vec![1])),
        ],
        Tool::Area => vec![Order::Area(Form::Box, on("the cabin"))],
        Tool::SameColor => vec![Order::SameColor(Err(At::Point(sun)), Vec::new())],
        Tool::Crop => vec![Order::Crop(Crop::Off(At::Beyond(
            Box::new(on("Book")),
            Side::Below,
        )))],
        Tool::CutOut => vec![Order::CutOut {
            at: At::Area(area(0.0, 90.0, 780.0, 70.0)),
            across: openctrl_core::editor::Across::LeftToRight,
            edge: Some(EdgeForm::Torn),
            gap: 8.0,
        }],
        Tool::MyStyles => vec![
            Order::Style(OwnStyle::Use("Way".into())),
            put(Tool::Arrow, on("Book"), Vec::new()),
        ],
        Tool::Arrow => vec![
            put(
                tool,
                At::FromTo(
                    Box::new(At::Point(at(60.0, 480.0))),
                    Box::new(At::Point(at(320.0, 420.0))),
                ),
                vec![Setting::Start(Tip::Dot), Setting::Color(Color::BLUE)],
            ),
            put(tool, on("Book"), vec![Setting::Curved(true)]),
        ],
        Tool::Line => vec![put(tool, on("the dates"), Vec::new())],
        Tool::Pen => vec![put(tool, wave(380.0, 470.0), Vec::new())],
        Tool::Marker => vec![put(
            tool,
            At::Each(vec![on("the dates"), on("14 June")]),
            Vec::new(),
        )],
        Tool::Shape => vec![
            put(tool, on("Book"), form(Form::Box)),
            put(tool, on("the cabin"), form(Form::Circle)),
        ],
        Tool::Symbol => vec![
            put(
                tool,
                At::Point(at(330.0, 420.0)),
                vec![Setting::Symbol(Symbol::Star)],
            ),
            put(
                tool,
                At::Beside(Box::new(on("Book")), Side::Below),
                Vec::new(),
            ),
        ],
        Tool::Text => vec![put(
            tool,
            At::Point(at(314.0, 205.0)),
            vec![words("Our cabin"), Setting::Color(Color::WHITE)],
        )],
        Tool::Bubble => vec![
            put(
                tool,
                on("the cabin"),
                vec![words("Ours"), Setting::Bubble(BubbleForm::Thought)],
            ),
            put(tool, on("Book"), vec![words("Free until Friday")]),
        ],
        Tool::Steps => vec![put(
            tool,
            At::Each(vec![on("From"), on("To"), on("Your mail"), on("Book")]),
            Vec::new(),
        )],
        Tool::Magnify => vec![put(tool, on("the cabin"), Vec::new())],
        Tool::Hide => vec![
            put(tool, on("the dates"), vec![Setting::Cover(Cover::Squares)]),
            put(tool, on("Your mail"), Vec::new()),
        ],
        Tool::Simplify => vec![put(
            tool,
            At::Area(area(20.0, 310.0, 300.0, 150.0)),
            Vec::new(),
        )],
        Tool::Fill => vec![Order::Fill(Color::BLUE, on("Book"), Vec::new())],
        Tool::Eraser => vec![Order::Erase(
            wave(540.0, 105.0),
            vec![Setting::Width(Amount::To(20.0))],
        )],
    }
}

/// With settings that show what the effect can do.
fn effects() -> [(Effect, Vec<EffectSetting>); 12] {
    use EffectSetting as Of;
    let much = Of::Much(Amount::To(45.0));
    [
        (Effect::Shadow, vec![Of::Dark(Amount::To(60.0))]),
        (Effect::Border, Vec::new()),
        (Effect::Edges, vec![Of::Edge(EdgeForm::Torn)]),
        (
            Effect::Caption,
            vec![Of::Words("At the lake".into()), Of::Date(true)],
        ),
        (Effect::Slant, vec![much.clone()]),
        (Effect::PageCurl, Vec::new()),
        (Effect::LightAndColor, vec![Of::Colorful(Amount::To(60.0))]),
        (Effect::Filter, vec![Of::Filter(FilterKind::Pencil)]),
        (
            Effect::ReplaceColor,
            vec![Of::From(Color(0x1f, 0x5b, 0x5b)), Of::Color(Color::BLUE)],
        ),
        (Effect::Spotlight, vec![Of::At(on("the cabin"))]),
        (Effect::Watermark, vec![Of::Words("Draft".into())]),
        (Effect::Background, Vec::new()),
    ]
}

#[test]
#[ignore = "draws pictures to look at"]
fn editor_marks() {
    let mut cx = screens();
    let ground = page(&mut cx);
    for dark in [false, true] {
        let look = if dark { "dark" } else { "light" };
        let host = host(&mut cx, dark);
        for tool in Tool::ALL {
            let sheet = sheet(ground.clone(), "Heron cabin", Vec::new());
            let one = window(&mut cx, sheet, host.clone(), dark);
            hear(&mut cx, one, vec![Order::Take(tool)]);
            for order in shown_by(tool) {
                let done = one
                    .update(&mut cx, |editor, window, cx| {
                        editor.hear(vec![order.clone()], window, cx)
                    })
                    .unwrap();
                let ok = matches!(done[..], [openctrl_picture::Done::Changed(_)]);
                assert!(ok, "{order:?}: {done:?}");
            }
            cx.run_until_parked();
            let name = tool.name().to_lowercase().replace(' ', "-");
            save(&mut cx, one.into(), &format!("mark-{look}-{name}.png"));
        }
    }
}

#[test]
#[ignore = "draws pictures to look at"]
fn editor_effects() {
    let mut cx = screens();
    let ground = page(&mut cx);
    for dark in [false, true] {
        let look = if dark { "dark" } else { "light" };
        let host = host(&mut cx, dark);
        for (effect, settings) in effects() {
            let one = window(&mut cx, cabin(ground.clone()), host.clone(), dark);
            one.update(&mut cx, |editor, _, _| {
                editor.ways.whole = true;
                editor.ways.open = Some(Part::Effect(effect));
            })
            .unwrap();
            let order = Order::Effect(effect, settings);
            hear(&mut cx, one, vec![order]);
            let name = effect.name().to_lowercase().replace(' ', "-");
            save(&mut cx, one.into(), &format!("effect-{look}-{name}.png"));
        }
    }
}
