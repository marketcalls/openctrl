//! What openctrl draws over the screen, in light and in dark.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

use super::save;
use crate::place::Display;
use crate::sketch::Sheet;
use crate::theme::Theme;
use gpui::{
    AppContext, Bounds, Context, Entity, HeadlessAppContext, IntoElement, ParentElement, Render,
    Styled, Window, div, px, rgb, size,
};
use gpui_platform_apple::AppleTextSystem;
use openctrl_core::drawing::Drawing;
use openctrl_core::screen::Place;
use openctrl_core::sketch::{Board, Color, Drawn, Mark, Shape, Sketch};
use std::sync::Arc;

/// A window of an app with a sketch over it, light and dark.
struct Sketched([(bool, Entity<Sheet>); 2], Vec<Place>);

impl Render for Sketched {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = |(dark, sheet): &(bool, Entity<Sheet>)| {
            let (desk, ground, thing) = match dark {
                true => (rgb(0x101014), rgb(0x2a2a2c), rgb(0x48484a)),
                false => (rgb(0xb9c6d8), rgb(0xffffff), rgb(0xe3dfe5)),
            };
            let things = self.1.iter().map(|place| {
                let at = div().absolute().left(px(place.x)).top(px(place.y));
                let at = at.w(px(place.width)).h(px(place.height));
                at.rounded(px(6.0)).bg(thing)
            });
            let app = div().absolute().left(px(30.0)).top(px(30.0));
            let app = app.w(px(640.0)).h(px(540.0)).rounded(px(10.0)).bg(ground);
            let page = div()
                .relative()
                .w(px(1000.0))
                .h_full()
                .overflow_hidden()
                .bg(desk);
            let corner = sheet.read(cx).corner();
            let over = div().absolute().left(corner.x).top(corner.y).size_full();
            page.child(app)
                .children(things)
                .child(over.child(sheet.clone()))
        };
        div().size_full().flex().children(self.0.iter().map(page))
    }
}

/// On what is there: a frame, a circle, arrows and words, also close together and at the edge.
fn marks() -> Vec<Mark<Place>> {
    let place = |x, y, width, height| Place {
        x,
        y,
        width,
        height,
    };
    let mark = |shape, color, words: &str| Mark {
        shape,
        color,
        words: words.into(),
    };
    let to = |x, y| place(x, y, 0.0, 0.0);
    let path = "M 60 470 C 100 420 140 520 180 460 S 260 420 300 470";
    let lines = Drawing::read(path).unwrap().lines().to_vec();
    vec![
        mark(
            Shape::Frame(place(60.0, 60.0, 120.0, 32.0)),
            Color::Pink,
            "1. Press this",
        ),
        mark(
            Shape::Circle(place(560.0, 60.0, 40.0, 40.0)),
            Color::Green,
            "2. Then this",
        ),
        mark(
            Shape::Arrow {
                from: None,
                to: place(60.0, 180.0, 160.0, 32.0),
            },
            Color::Pink,
            "Write the name here, as it is on the card",
        ),
        mark(
            Shape::Arrow {
                from: Some((560.0, 420.0)),
                to: to(430.0, 330.0),
            },
            Color::Orange,
            "The price falls here",
        ),
        mark(Shape::Lines(lines), Color::Red, ""),
        mark(Shape::Words((330.0, 520.0)), Color::Gray, "மூன்றாவது பொத்தான்"),
    ]
}

fn boards() -> Vec<Board> {
    let mark = |shape, color, words: &str| Mark {
        shape,
        color,
        words: words.into(),
    };
    let frame = |x, y, width, height| {
        Shape::Frame(Place {
            x,
            y,
            width,
            height,
        })
    };
    let arrow = |from, (x, y): (f32, f32)| Shape::Arrow {
        from: Some(from),
        to: Place {
            x,
            y,
            ..Place::default()
        },
    };
    let lines = |path| Shape::Lines(Drawing::read(path).unwrap().lines().to_vec());
    let sold = [
        ("Jan", 60.0),
        ("Feb", 96.0),
        ("Mar", 82.0),
        ("Apr", 150.0),
        ("May", 176.0),
    ];
    let mut chart = vec![mark(lines("M 20 10 V 220 H 430"), Color::Gray, "")];
    for (number, (month, high)) in sold.into_iter().enumerate() {
        let left = 44.0 + 78.0 * number as f32;
        let color = if number == 4 {
            Color::Green
        } else {
            Color::Pink
        };
        let bar = frame(left, 220.0 - high, 44.0, high);
        chart.push(mark(bar, color, &format!("{high}")));
        chart.push(mark(Shape::Words((left + 8.0, 228.0)), Color::Gray, month));
    }
    let flow = vec![
        mark(frame(0.0, 20.0, 120.0, 44.0), Color::Pink, "You speak"),
        mark(arrow((124.0, 42.0), (156.0, 42.0)), Color::Gray, ""),
        mark(frame(160.0, 20.0, 120.0, 44.0), Color::Orange, "Words"),
        mark(arrow((284.0, 42.0), (316.0, 42.0)), Color::Gray, ""),
        mark(
            frame(320.0, 20.0, 120.0, 44.0),
            Color::Green,
            "Steps on your screen",
        ),
        mark(arrow((380.0, 68.0), (380.0, 120.0)), Color::Gray, "look"),
        mark(
            Shape::Circle(Place {
                x: 330.0,
                y: 124.0,
                width: 100.0,
                height: 60.0,
            }),
            Color::Red,
            "Is it done?",
        ),
        mark(arrow((326.0, 154.0), (220.0, 68.0)), Color::Gray, "no"),
    ];
    vec![
        Board {
            title: "Sold in the first five months".into(),
            marks: chart,
            text: "May was the best one so far.".into(),
            corner: None,
        },
        Board {
            title: "How a task runs".into(),
            marks: flow,
            text: "- Several steps go out at once\n- After them it looks again, and it goes on from what is really there, also if \
                   that is something else than it expected"
                .into(),
            corner: None,
        },
        Board {
            title: "The rules from the video".into(),
            text: "- Buy only above the average of 20 days\n- Never risk more than one part in a hundred\n- Sell half at the \
                   first goal\n- வாரத்திற்கு மூன்று முறை மட்டும்\nNo trade in the first fifteen minutes."
                .into(),
            ..Board::default()
        },
    ]
}

#[test]
#[ignore = "draws pictures to look at"]
fn sketches() {
    let place = |x, y, width, height| Place {
        x,
        y,
        width,
        height,
    };
    let mut things = vec![
        place(60.0, 60.0, 120.0, 32.0),
        place(200.0, 60.0, 120.0, 32.0),
        place(560.0, 60.0, 40.0, 40.0),
        place(60.0, 180.0, 160.0, 32.0),
    ];
    things.extend((0..6).map(|row| place(360.0, 180.0 + 30.0 * row as f32, 250.0, 14.0)));
    let only_marks = [(marks(), None)];
    let with_board = boards().into_iter().map(|board| (vec![], Some(board)));
    let all = only_marks.into_iter().chain(with_board);
    for (number, (marks, board)) in all.enumerate() {
        let text = Arc::new(AppleTextSystem::new());
        let renderer = gpui_platform::current_headless_renderer;
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
        let drawn = Drawn {
            sketch: Sketch { marks, board },
            window: Some(place(30.0, 30.0, 640.0, 540.0)),
            things: things.clone(),
        };
        let page = |window: &mut Window, cx: &mut gpui::App| {
            let area = Bounds::new(gpui::Point::default(), size(px(1000.0), px(600.0)));
            let display = Display {
                area,
                all: area,
                scale: 1.0,
            };
            let sheets = [false, true].map(|dark| {
                let theme = Theme::new(dark, None);
                let sheet = Sheet::new(&[display], &drawn, theme, window);
                (dark, cx.new(|_| sheet))
            });
            cx.new(|_| Sketched(sheets, things.clone()))
        };
        let window = cx.open_window(size(px(2000.0), px(600.0)), page).unwrap();
        cx.run_until_parked();
        save(&mut cx, window.into(), &format!("sketch-{number}.png"));
    }
}
