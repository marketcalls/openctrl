//! The window of the editor as the design shows it, in light and in dark, and the settings of every tool.

mod marks;

use super::{FakeHost, fonts, letters, preferences};
use crate::photo::color::Ink;
use crate::photo::rows::Part;
use crate::photo::{KeptStyle, LastPicture, PhotoWindow, ready_to_work};
use crate::pictures::save;
use crate::window_bar::{HEIGHT, LEAST_HEIGHT, LEAST_WIDTH, WIDTH};
use gpui::{
    AnyWindowHandle, App, AppContext, Div, FontWeight, HeadlessAppContext, IntoElement,
    ParentElement, Render, Styled, Window, WindowHandle, div, px, rgb, size, svg,
};
use gpui_platform_apple::AppleTextSystem;
use openctrl_core::editor::{
    Amount, Area, Color, Effect, Form, Order, OwnStyle, Point, Setting, ShadowSetting, Tool, Which,
};
use openctrl_core::settings::Appearance;
use openctrl_picture::{About, Kind, Mark, MarkId, Pixmap, Sheet, Style, Thing, ThingKind, Whole};
use std::rc::Rc;
use std::sync::Arc;

/// A small picture on a grid of 800 by 320, each layer with its color.
type Layers = &'static [(u32, &'static str)];

pub const LAKE: Layers = &[
    (0xf3d9b6, "M0 0H800V320H0Z"),
    (0xf9ebd2, "M0 70H800V150H0Z"),
    (0xfff8ea, "M560 92a34 34 0 1 0 68 0a34 34 0 1 0 -68 0"),
    (
        0xa9bbb6,
        "M0 170L90 96L160 140L262 52L352 130L430 88L540 160L640 108L720 150L800 116V230H0Z",
    ),
    (
        0x6f9094,
        "M0 200L120 138L210 184L330 118L450 190L560 150L690 196L800 158V240H0Z",
    ),
    (0xc4d3cb, "M0 222H800V320H0Z"),
    (
        0xe9dfc9,
        "M520 236H680V240H520ZM548 250H660V253H548ZM566 264H640V267H566ZM582 278H622V280H582Z",
    ),
    (
        0x2e5257,
        "M0 216C120 196 220 214 330 226C250 238 120 244 0 246ZM800 206C700 200 640 212 600 224C660 234 740 236 800 236Z",
    ),
    (
        0x234144,
        "M40 164L28.3 192.6H34.8L23.1 218.6H56.9L45.2 192.6H51.7ZM78 176L68.1 200.2H73.6L63.7 222.2H92.3L82.4 200.2H87.9ZM118 170L107.2 196.4H113.2L102.4 220.4H133.6L122.8 196.4H128.8ZM292 186L283.9 205.8H288.4L280.3 223.8H303.7L295.6 205.8H300.1ZM742 158L730.3 186.6H736.8L725.1 212.6H758.9L747.2 186.6H753.7ZM776 170L765.2 196.4H771.2L760.4 220.4H791.6L780.8 196.4H786.8ZM700 178L691.9 197.8H696.4L688.3 215.8H711.7L703.6 197.8H708.1Z",
    ),
    (0x1c3336, "M0 262C160 236 300 262 420 320H0Z"),
    (0x8c3f2b, "M152 222H252V276H152Z"),
    (0x5b2a22, "M140 226L202 182L264 226Z"),
    (0xffc765, "M168 238H190V258H168ZM212 238H234V276H212Z"),
    (0x5b2a22, "M232 186H242V212H232Z"),
];
pub const MAP: Layers = &[
    (0xe6ebdd, "M0 0H800V320H0Z"),
    (0xb9d2e2, "M520 0H800V200C700 220 640 120 520 110Z"),
    (0xcfe0c0, "M60 180H260V300H60ZM360 30H470V120H360Z"),
    (
        0xffffff,
        "M0 140L520 190L800 250V274L520 214L0 164ZM300 0H324L380 320H352ZM80 0H98L140 320H120Z",
    ),
    (
        0xd9482b,
        "M430 150C430 122 474 122 474 150C474 168 452 190 452 190C452 190 430 168 430 150Z",
    ),
];
pub const CHART: Layers = &[
    (0xffffff, "M0 0H800V320H0Z"),
    (
        0xe3dfe5,
        "M70 60H740V62H70ZM70 130H740V132H70ZM70 200H740V202H70ZM70 270H740V273H70Z",
    ),
    (
        0x5c7f9c,
        "M110 190H170V270H110ZM210 150H270V270H210ZM310 170H370V270H310ZM410 110H470V270H410ZM510 130H570V270H510Z",
    ),
    (0xd98324, "M610 70H670V270H610Z"),
];
pub const INVOICE: Layers = &[
    (0xffffff, "M0 0H800V320H0Z"),
    (0x1f1126, "M90 50H300V74H90Z"),
    (
        0xcfc8d3,
        "M90 110H710V122H90ZM90 146H710V158H90ZM90 182H710V194H90ZM90 218H520V230H90Z",
    ),
    (0x1b7a4b, "M560 256H710V282H560Z"),
];
pub const CHAT: Layers = &[
    (0xeef0f2, "M0 0H800V320H0Z"),
    (0xffffff, "M70 50H430V120H70ZM70 220H360V280H70Z"),
    (0xbfd9c4, "M380 138H730V202H380Z"),
];
pub const PLAN: Layers = &[
    (0xf7f4ec, "M0 0H800V320H0Z"),
    (
        0x4d4453,
        "M90 50H710V60H100V270H90ZM700 60H710V270H700ZM90 262H420V272H90ZM500 262H710V272H500ZM380 60H388V170H380ZM388 162H600V170H388Z",
    ),
    (0xd9c9a8, "M130 90H250V170H130ZM450 200H560V240H450Z"),
];
pub const GARDEN: Layers = &[
    (0xdde8ee, "M0 0H800V320H0Z"),
    (0x8fb07b, "M0 170C200 130 500 150 800 190V320H0Z"),
    (0x587c4a, "M0 230C250 200 420 250 800 240V320H0Z"),
    (
        0xc9544a,
        "M150 210a16 16 0 1 0 32 0a16 16 0 1 0 -32 0M260 236a13 13 0 1 0 26 0a13 13 0 1 0 -26 0M560 226a18 18 0 1 0 36 0a18 18 0 1 0 -36 0",
    ),
    (
        0xf0c24b,
        "M380 216a15 15 0 1 0 30 0a15 15 0 1 0 -30 0M660 246a14 14 0 1 0 28 0a14 14 0 1 0 -28 0",
    ),
];

/// Cut to this size from its middle.
fn scene(layers: &[(u32, &str)], width: f32, height: f32) -> Div {
    let zoom = (width / 800.0).max(height / 320.0);
    let (wide, high) = (800.0 * zoom, 320.0 * zoom);
    let layers = layers.iter().map(|(color, path)| {
        let source = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="320" viewBox="0 0 800 320"><path d="{path}" fill="black"/></svg>"#
        );
        svg()
            .data(source.as_bytes())
            .absolute()
            .left(px((width - wide) / 2.0))
            .top(px((height - high) / 2.0))
            .w(px(wide))
            .h(px(high))
            .text_color(rgb(*color))
    });
    div()
        .relative()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .overflow_hidden()
        .children(layers)
}

fn text(words: &str, size: f32, line: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(line))
        .text_color(rgb(color))
        .whitespace_nowrap()
        .child(words.to_string())
}

/// With its label above.
fn field(label: &str, value: &str, width: f32) -> Div {
    let value = div()
        .h(px(34.0))
        .flex()
        .items_center()
        .pl(px(11.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(rgb(0xcbd3d0))
        .bg(rgb(0xffffff))
        .child(text(value, 14.0, 18.0, 0x1c2b2b));
    div()
        .w(px(width))
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(text(label, 12.0, 16.0, 0x5d6b6a))
        .child(value)
}

/// A page to book a cabin, as a browser would show it.
struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let words = ["Stay", "Walks", "Boats", "Contact"];
        let header = div()
            .h(px(44.0))
            .flex()
            .items_center()
            .gap(px(22.0))
            .px(px(26.0))
            .child(
                text("Lakeside cabins", 15.0, 20.0, 0x1c3336)
                    .flex_1()
                    .font_weight(FontWeight::BOLD),
            )
            .children(words.map(|word| text(word, 13.0, 18.0, 0x3e5252)));
        let bold = FontWeight::BOLD;
        let price = div()
            .flex()
            .items_end()
            .gap(px(6.0))
            .pt(px(42.0))
            .child(text("186", 28.0, 32.0, 0x1c2b2b).font_weight(bold))
            .child(text("a night", 14.0, 24.0, 0x4d5e5d));
        let cabin = div()
            .w(px(300.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(text("Heron cabin", 25.0, 30.0, 0x1c2b2b).font_weight(bold))
            .child(text("On the north shore, sleeps two", 14.0, 20.0, 0x4d5e5d))
            .child(price);
        let book = div()
            .w(px(120.0))
            .h(px(34.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.0))
            .bg(rgb(0x1f5b5b))
            .child(text("Book", 14.0, 18.0, 0xffffff).font_weight(FontWeight(590.0)));
        let row = || div().flex().items_end().gap(px(12.0));
        let form = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                row()
                    .child(field("From", "12 June", 192.0))
                    .child(field("To", "14 June", 192.0)),
            )
            .child(
                row()
                    .child(field(
                        "Your mail",
                        concat!("name", "@", "example.com"),
                        264.0,
                    ))
                    .child(book),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xfbfaf6))
            .child(header)
            .child(scene(LAKE, 780.0, 250.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .gap(px(30.0))
                    .px(px(26.0))
                    .pt(px(20.0))
                    .child(cabin)
                    .child(form),
            )
    }
}

struct Small(Layers, f32, f32);

impl Render for Small {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        scene(self.0, self.1, self.2)
    }
}

/// So large in points, and twice that in pixels.
pub fn small(cx: &mut HeadlessAppContext, layers: Layers, width: f32, height: f32) -> Arc<Pixmap> {
    let window = cx
        .open_window(size(px(width), px(height)), |_, cx| {
            cx.new(|_| Small(layers, width, height))
        })
        .unwrap();
    pixmap(cx, window.into())
}

fn pixmap(cx: &mut HeadlessAppContext, window: AnyWindowHandle) -> Arc<Pixmap> {
    cx.run_until_parked();
    let shot = cx.capture_screenshot(window).unwrap();
    let mut picture = Pixmap::new(shot.width(), shot.height()).unwrap();
    picture.data_mut().copy_from_slice(shot.as_raw());
    Arc::new(picture)
}

/// 780 x 520 points of the made-up page, with two pixels for each.
pub fn page(cx: &mut HeadlessAppContext) -> Arc<Pixmap> {
    let window = cx
        .open_window(size(px(780.0), px(520.0)), |_, cx| cx.new(|_| Page))
        .unwrap();
    pixmap(cx, window.into())
}

/// The row below, with the first one on the desk.
pub fn last_pictures(cx: &mut HeadlessAppContext, dark: bool) -> Vec<LastPicture> {
    let first = match dark {
        true => ("Four steps", "Just now", "", LAKE),
        false => ("Heron cabin", "Today, 10:42", "", LAKE),
    };
    let all = [
        first,
        ("Way to the lake", "Today, 09:15", "", MAP),
        ("How to book", "Yesterday", "0:48", GARDEN),
        ("Invoice 2041", "Yesterday", "", INVOICE),
        ("Visitors in May", "Wednesday", "", CHART),
        ("Floor plan", "Wednesday", "", PLAN),
        ("Chat with Mara", "Monday", "", CHAT),
        ("Garden path", "Monday", "", GARDEN),
        ("Boat landing", "28 May", "", MAP),
        ("Invoice 2038", "27 May", "", INVOICE),
        ("Evening", "27 May", "", LAKE),
    ];
    all.iter()
        .enumerate()
        .map(|(place, (name, when, length, layers))| LastPicture {
            number: place as u64,
            name: (*name).into(),
            when: (*when).into(),
            length: (!length.is_empty()).then(|| (*length).into()),
            small: small(cx, layers, 104.0, 58.0),
            open: place == 0,
        })
        .collect()
}

/// In points of the page, as the design has them on the desk without its margins.
fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x: x * 2.0,
        y: y * 2.0,
        width: width * 2.0,
        height: height * 2.0,
    }
}

fn at(x: f32, y: f32) -> Point {
    Point {
        x: x * 2.0,
        y: y * 2.0,
    }
}

fn sheet(ground: Arc<Pixmap>, title: &str, marks: Vec<(Kind, Style)>) -> Sheet {
    let thing = |name: &str, kind, area| Thing {
        name: name.into(),
        kind,
        area,
    };
    let control = ThingKind::Control;
    let marks = marks.into_iter().zip(1..).map(|((kind, style), id)| {
        Arc::new(Mark {
            id: MarkId(id),
            kind,
            style,
            turned: 0.0,
            group: None,
            fixed: false,
        })
    });
    Sheet {
        ground,
        scale: 2.0,
        things: Arc::new([
            thing(
                "the cabin",
                ThingKind::Image,
                area(136.0, 181.0, 130.0, 98.0),
            ),
            thing("From", control, area(356.0, 314.0, 192.0, 55.0)),
            thing("To", control, area(560.0, 314.0, 192.0, 55.0)),
            thing("Your mail", control, area(356.0, 381.0, 264.0, 55.0)),
            thing("Book", control, area(632.0, 402.0, 120.0, 34.0)),
            thing("the dates", ThingKind::Text, area(366.0, 344.0, 62.0, 18.0)),
            thing("14 June", ThingKind::Text, area(570.0, 344.0, 62.0, 18.0)),
            thing(
                "Heron cabin",
                ThingKind::Text,
                area(26.0, 316.0, 142.0, 28.0),
            ),
            thing(
                "On the north shore, sleeps two",
                ThingKind::Text,
                area(26.0, 351.0, 204.0, 18.0),
            ),
            thing("186", ThingKind::Text, area(26.0, 420.0, 52.0, 28.0)),
        ]),
        marks: marks.collect(),
        whole: Whole::default(),
        about: Arc::new(About {
            app: "Browser".into(),
            title: title.into(),
            taken: [2027, 1, 1, 10, 42, 0],
            unread: None,
        }),
    }
}

fn of(tool: Tool, change: impl FnOnce(&mut Style)) -> Style {
    let mut style = Style::of(tool);
    change(&mut style);
    style
}

/// The first screen of the design.
fn cabin(ground: Arc<Pixmap>) -> Sheet {
    let circle = of(Tool::Shape, |style| {
        (style.form, style.edge) = (Form::Circle, Some(Color::AMBER));
        style.edge_width = 7.0;
    });
    let words = |words: &str, tool, size, color| {
        of(tool, |style| {
            (style.words, style.size) = (words.into(), size);
            (style.color, style.bold) = (color, true);
        })
    };
    let bubble = Style {
        inside: Some(Color::RED),
        edge: None,
        ..words("Free until Friday", Tool::Bubble, 17.0, Color::WHITE)
    };
    let arrow = of(Tool::Arrow, |style| {
        (style.width, style.curved) = (7.0, true);
        (style.start_size, style.end_size) = (3.0, 3.0);
    });
    let marks = vec![
        (Kind::Shape(area(119.0, 170.0, 158.0, 134.0)), circle),
        (
            Kind::Text {
                at: at(314.0, 186.0),
                width: None,
            },
            words("Our cabin", Tool::Text, 30.0, Color::WHITE),
        ),
        (
            Kind::Hide(vec![area(364.0, 407.0, 164.0, 24.0)]),
            Style::of(Tool::Hide),
        ),
        (
            Kind::Bubble {
                area: area(360.0, 474.0, 178.0, 40.0),
                tip: at(449.0, 494.0), // in the bubble, so it has none
            },
            bubble,
        ),
        (
            Kind::Arrow {
                from: at(546.0, 496.0),
                to: at(697.0, 444.0),
                bend: Some(at(640.0, 500.0)),
            },
            arrow,
        ),
    ];
    sheet(ground, "Heron cabin", marks)
}

/// The dark screen of the design.
fn steps(ground: Arc<Pixmap>) -> Sheet {
    let text = of(Tool::Text, |style| {
        (style.words, style.size) = ("Four steps to the lake".into(), 22.0);
        (style.color, style.bold) = (Color::INK, true);
    });
    let stroke = |x: f32| vec![at(x, 352.0), at(x + 62.0, 352.0)];
    let marker = of(Tool::Marker, |style| style.width = 22.0);
    let step = |number, x, y| {
        let style = of(Tool::Steps, |style| {
            (style.number, style.size) = (number, 32.0);
            style.shadow = Some(openctrl_picture::Shadow::default());
        });
        (Kind::Step(at(x, y)), style)
    };
    let marks = vec![
        (
            Kind::Text {
                at: at(26.0, 58.0),
                width: None,
            },
            text,
        ),
        (Kind::Marker(vec![stroke(362.0), stroke(566.0)]), marker),
        step(1, 526.0, 352.0),
        step(2, 730.0, 352.0),
        step(3, 598.0, 419.0),
        step(4, 730.0, 419.0),
    ];
    sheet(ground, "Four steps to the lake", marks)
}

fn window(
    cx: &mut HeadlessAppContext,
    sheet: Sheet,
    host: Rc<FakeHost>,
    dark: bool,
) -> WindowHandle<PhotoWindow> {
    window_of(cx, (WIDTH, HEIGHT), sheet, host, dark)
}

fn window_of(
    cx: &mut HeadlessAppContext,
    (width, height): (f32, f32),
    sheet: Sheet,
    host: Rc<FakeHost>,
    dark: bool,
) -> WindowHandle<PhotoWindow> {
    let look = match dark {
        true => Appearance::Dark,
        false => Appearance::Light,
    };
    let work = ready_to_work(sheet.into(), letters());
    let preferences = cx.update(|cx| preferences(look, cx));
    let editor = move |window: &mut Window, cx: &mut App| {
        cx.new(|cx| PhotoWindow::new(work, fonts(), host, preferences, window, cx))
    };
    let window = cx.open_window(size(px(width), px(height)), editor).unwrap();
    cx.run_until_parked();
    window
}

fn hear(cx: &mut HeadlessAppContext, window: WindowHandle<PhotoWindow>, orders: Vec<Order>) {
    window
        .update(cx, |editor, window, cx| editor.hear(orders, window, cx))
        .unwrap();
    cx.run_until_parked();
}

fn host(cx: &mut HeadlessAppContext, dark: bool) -> Rc<FakeHost> {
    let host = FakeHost::default();
    *host.last.borrow_mut() = last_pictures(cx, dark);
    let style = |name: &str, tool, style| KeptStyle {
        name: name.into(),
        set: "Work colors".into(),
        tool,
        style,
    };
    *host.styles.borrow_mut() = vec![
        style(
            "Way",
            Tool::Arrow,
            of(Tool::Arrow, |style| {
                (style.width, style.curved) = (7.0, true);
            }),
        ),
        style(
            "Note",
            Tool::Bubble,
            of(Tool::Bubble, |style| {
                (style.inside, style.edge) = (Some(Color::RED), None);
                style.color = Color::WHITE;
            }),
        ),
        style(
            "Count",
            Tool::Steps,
            of(Tool::Steps, |style| style.color = Color::BLUE),
        ),
        style("Mark", Tool::Marker, Style::of(Tool::Marker)),
        style(
            "Green words",
            Tool::Text,
            of(Tool::Text, |style| style.color = Color::GREEN),
        ),
    ];
    Rc::new(host)
}

pub fn screens() -> HeadlessAppContext {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    HeadlessAppContext::with_platform(text, Arc::new(()), renderer)
}

/// The two screens that the owner approved, each in light and in dark.
#[test]
#[ignore = "draws pictures to look at"]
fn editor() {
    let mut cx = screens();
    let ground = page(&mut cx);
    for dark in [false, true] {
        let name = if dark { "dark" } else { "light" };
        let host = host(&mut cx, dark);
        let least = (LEAST_WIDTH, LEAST_HEIGHT);
        let small = window_of(&mut cx, least, cabin(ground.clone()), host.clone(), dark);
        save(&mut cx, small.into(), &format!("editor-small-{name}.png"));
        let one = window(&mut cx, cabin(ground.clone()), host.clone(), dark);
        let arrow = Order::Choose(Which::Numbers(vec![5]));
        hear(&mut cx, one, vec![Order::Take(Tool::Arrow), arrow]);
        save(&mut cx, one.into(), &format!("editor-{name}.png"));
        let several = window(&mut cx, steps(ground.clone()), host, dark);
        let all = Order::Choose(Which::Numbers(vec![3, 4, 5, 6]));
        hear(&mut cx, several, vec![Order::Take(Tool::Steps), all]);
        save(
            &mut cx,
            several.into(),
            &format!("editor-several-{name}.png"),
        );
    }
}

/// More about a color and about a shadow, and a style of the person that is chosen.
fn unfolded(cx: &mut HeadlessAppContext, sheet: Sheet, host: Rc<FakeHost>) {
    let one = window(cx, sheet, host, false);
    let shadow = Setting::Shadow(ShadowSetting::On(true));
    let shadow = Order::Set {
        which: Which::Chosen,
        settings: vec![shadow],
    };
    hear(cx, one, vec![Order::Take(Tool::Shape), shadow]);
    one.update(cx, |editor, _, cx| {
        editor.ways.any_color = Some(Ink::Edge);
        editor.ways.more_about_shadow = true;
        cx.notify();
    })
    .unwrap();
    cx.run_until_parked();
    save(cx, one.into(), "editor-more.png");
    let style = Order::Style(OwnStyle::Use("Way".into()));
    hear(cx, one, vec![Order::Take(Tool::MyStyles), style]);
    save(cx, one.into(), "editor-tool-my-styles-chosen.png");
}

/// The whole picture with the grid, in a window that is high enough for every row. And the same, looked at closely.
fn all_about_the_picture(cx: &mut HeadlessAppContext, sheet: Sheet, host: Rc<FakeHost>) {
    let one = window_of(cx, (1440.0, 1500.0), sheet, host, false);
    one.update(cx, |editor, _, cx| {
        editor.ways.whole = true;
        editor.ways.open = Some(Part::Another);
        cx.notify();
    })
    .unwrap();
    hear(cx, one, vec![Order::Grid(true)]);
    save(cx, one.into(), "editor-whole-picture.png");
    let closer = Order::Zoom(Some(Amount::To(4.0)));
    hear(cx, one, vec![Order::Grid(false), closer]);
    save(cx, one.into(), "editor-closer.png");
}

/// The settings of every tool, beside each other in one picture would be too wide, so each window is its own.
#[test]
#[ignore = "draws pictures to look at"]
fn editor_settings() {
    let mut cx = screens();
    let ground = page(&mut cx);
    let host = host(&mut cx, false);
    let plain = || sheet(ground.clone(), "Heron cabin", Vec::new());
    for tool in Tool::ALL {
        let one = window(&mut cx, plain(), host.clone(), false);
        hear(&mut cx, one, vec![Order::Take(tool)]);
        let name = tool.name().to_lowercase().replace(' ', "-");
        save(&mut cx, one.into(), &format!("editor-tool-{name}.png"));
    }
    unfolded(&mut cx, plain(), host.clone());
    all_about_the_picture(&mut cx, plain(), host.clone());
    let whole = window(&mut cx, plain(), host, true);
    for effect in Effect::ALL {
        whole
            .update(&mut cx, |editor, _, cx| {
                editor.ways.whole = true;
                editor.ways.open = Some(Part::Effect(effect));
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        let name = effect.name().to_lowercase().replace(' ', "-");
        save(&mut cx, whole.into(), &format!("editor-effect-{name}.png"));
    }
}
