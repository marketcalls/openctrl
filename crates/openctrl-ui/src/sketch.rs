//! What openctrl draws over the screen to show or to explain something: marks on what is there, and a board.
//!
//! One window over all of it. Every click goes through, it never has the keyboard, and it exists only as long as it is shown.

mod layout;

use crate::home::Preferences;
use crate::note::{System, close, hidden_window};
use crate::panel::{self, Front, Panel};
use crate::parts::SEMIBOLD;
use crate::place::Display;
use crate::theme::Theme;
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Div, Entity, EventEmitter, FontWeight,
    InteractiveElement, IntoElement, LineCap, LineJoin, ParentElement, PathBuilder, PathStyle,
    Pixels, Point, Render, Rgba, Size, StrokeOptions, Styled, Task, TextRun, WeakEntity, Window,
    WindowHandle, canvas, div, point, px, size,
};
use layout::{Card, Form, Kind, Label, Layout, Piece, without_dot};
use openctrl_core::sketch::{Color, Drawn};
use std::time::Duration;

/// After that nobody looks at it any more.
pub const STAY: Duration = Duration::from_secs(5 * 60);
/// How often to look whether something has changed under it.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

const FONT: &str = ".SystemUIFont";
/// Of every line, and of what sets it apart from the app below.
const LINE: Pixels = px(3.0);
const HALO: Pixels = px(6.0);
/// On a board nothing disturbs it.
const THIN: Pixels = px(2.0);
const HOW_IT_GOES: &str = "Say \u{201c}clear that\u{201d} and this goes away";

pub struct Sketches {
    preferences: Entity<Preferences>,
    pub system: System,
    /// Asked beside the thread of the windows.
    pub front: fn() -> Option<Front>,
    sheet: Option<WindowHandle<Sheet>>,
    /// Opens the window, and closes it when it is time. Dropped with the sketch.
    keeping: Option<Task<()>>,
}

/// Nothing of it can be seen any more, and nobody said so.
pub struct Left;

impl EventEmitter<Left> for Sketches {}

impl Sketches {
    pub fn new(preferences: Entity<Preferences>) -> Sketches {
        Sketches {
            preferences,
            system: System::default(),
            front: panel::front,
            sheet: None,
            keeping: None,
        }
    }

    /// Instead of what was there.
    pub fn show(&mut self, drawn: Drawn, cx: &mut Context<Self>) {
        self.leave(cx);
        let front = self.front;
        let touches = self.system.touches;
        self.keeping = Some(cx.spawn(async move |this, cx| {
            let before = touches();
            let mut has_marks = !drawn.sketch.marks.is_empty();
            let mut under = None;
            if Self::open(&this, drawn, cx).await.is_none() {
                let _ = this.update(cx, |this, cx| this.is_over(cx));
                return;
            }
            let mut left = STAY;
            while !left.is_zero() {
                if has_marks {
                    let now = cx.background_executor().spawn(async move { front() }).await;
                    under = under.or(now);
                    // They clicked, scrolled or went on with something else, so the marks may stand on that now.
                    let went_on = touches() != before;
                    if went_on || now.is_some() && now != under {
                        has_marks = false;
                        let _ = this.update(cx, |this, cx| this.marks_leave(cx));
                    }
                }
                cx.background_executor().timer(LOOK_AGAIN).await;
                left = left.saturating_sub(LOOK_AGAIN);
                let is_there = this.update(cx, |this, _| this.sheet.is_some());
                if !is_there.unwrap_or(false) {
                    return;
                }
            }
            let _ = this.update(cx, |this, cx| this.is_over(cx));
        }));
    }

    /// A board stays, because it is about nothing on the screen.
    pub fn marks_leave(&mut self, cx: &mut Context<Self>) {
        let Some(window) = self.sheet else { return };
        let stays = window.update(cx, |sheet, _, cx| {
            sheet.layout.marks.clear();
            cx.notify();
            sheet.layout.card.is_some()
        });
        if !stays.unwrap_or(false) {
            return self.is_over(cx);
        }
        // The system draws the shadow, and that of the marks would stay.
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(LOOK_AGAIN).await;
            if let Ok(Some(panel)) = window.update(cx, |_, window, _| Panel::of(window)) {
                panel.renew_shadow();
            }
        })
        .detach();
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.keeping = None;
        close(&mut self.sheet, cx);
    }

    fn is_over(&mut self, cx: &mut Context<Self>) {
        close(&mut self.sheet, cx);
        cx.emit(Left);
    }

    async fn open(this: &WeakEntity<Self>, drawn: Drawn, cx: &mut gpui::AsyncApp) -> Option<()> {
        let window = this.update(cx, |this, cx| {
            let preferences = this.preferences.clone();
            let displays = (this.system.displays)();
            Layout::of(&displays, &drawn, &|_, _, _| Size::default())?; // or there would be an empty window
            Some(cx.open_window(hidden_window(), move |window, cx| {
                let theme = preferences.read(cx).theme(window);
                let sheet = Sheet::new(&displays, &drawn, theme, window);
                cx.new(|_| sheet)
            }))
        });
        let window = window.ok()??.await;
        let window = window
            .inspect_err(|error| eprintln!("openctrl could not draw on the screen: {error}"))
            .ok()?;
        if this
            .update(cx, |this, _| this.sheet = Some(window))
            .is_err()
        {
            let _ = window.update(cx, |_, window, _| window.remove_window());
            return None;
        }
        let at = window.update(cx, |sheet, window, _| {
            (sheet.layout.window, Panel::of(window))
        });
        if let Ok((at, Some(panel))) = at {
            panel.prepare();
            panel.let_clicks_through();
            panel.show(at, false);
        }
        Some(())
    }

    /// Whether marks are there, and whether a board is.
    #[cfg(test)]
    pub fn shown(&self, cx: &App) -> (bool, bool) {
        let sheet = self.sheet.and_then(|window| window.read(cx).ok());
        sheet.map_or((false, false), |sheet| {
            (!sheet.layout.marks.is_empty(), sheet.layout.card.is_some())
        })
    }
}

fn measured(text: &str, kind: Kind, widest: Pixels, window: &Window) -> Size<Pixels> {
    let (letter, row) = kind.size();
    let mut style = window.text_style();
    style.font_family = FONT.into();
    style.font_weight = weight(kind);
    let run: TextRun = style.to_run(text.len());
    let system = window.text_system();
    let lines = system.shape_text(text.to_string().into(), letter, &[run], Some(widest), None);
    let lines = lines.unwrap_or_default();
    let sizes = lines.iter().map(|line| line.size(row));
    let all = sizes.fold(Size::default(), |all: Size<Pixels>, line| {
        size(all.width.max(line.width), all.height + line.height)
    });
    // One point more, or the last word can go to a row of its own. But never wider than asked, or two rows become one.
    size((all.width + px(1.0)).ceil().min(widest), all.height)
}

fn weight(kind: Kind) -> FontWeight {
    match kind {
        Kind::Title => SEMIBOLD,
        Kind::Label | Kind::Text => FontWeight::NORMAL,
    }
}

fn in_theme(color: Color, theme: &Theme) -> Rgba {
    match color {
        Color::Pink => theme.pointer,
        Color::Red => theme.danger,
        Color::Orange => theme.warning,
        Color::Green => theme.success,
        Color::Gray => theme.muted,
    }
}

pub struct Sheet {
    theme: Theme,
    layout: Layout,
}

impl Sheet {
    /// The window knows how large words are.
    pub fn new(displays: &[Display], drawn: &Drawn, theme: Theme, window: &Window) -> Sheet {
        let measure = |text: &str, kind, widest| measured(text, kind, widest, window);
        let layout = Layout::of(displays, drawn, &measure).unwrap_or_else(Layout::nothing);
        Sheet { theme, layout }
    }

    /// Of its window, on the display.
    #[cfg(all(test, target_os = "macos"))]
    pub fn corner(&self) -> Point<Pixels> {
        self.layout.corner
    }
}

impl Render for Sheet {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let layout = &self.layout;
        let marks = layout.marks.iter().map(|piece| on_app(piece, &theme));
        let words = layout.marks.iter().filter_map(|piece| {
            let color = in_theme(piece.color, &theme);
            Some(on_ground(piece.label.as_ref()?, color, &theme))
        });
        let all = div()
            .absolute()
            .left(-layout.corner.x)
            .top(-layout.corner.y)
            .size_full()
            .children(marks)
            .children(words)
            .children(layout.card.as_ref().map(|it| card(it, &theme)));
        div().size_full().relative().font_family(FONT).child(all)
    }
}

fn at(place: Bounds<Pixels>) -> Div {
    let (corner, size) = (place.origin, place.size);
    let at = div().absolute().left(corner.x).top(corner.y);
    at.w(size.width).h(size.height)
}

/// With a thin edge in the colour of a card on both sides, so that it can be seen on everything.
fn on_app(piece: &Piece, theme: &Theme) -> AnyElement {
    let color = in_theme(piece.color, theme);
    let halo = theme.surface;
    lines(piece, px(1.0), vec![(HALO, halo), (LINE, color)], None)
}

fn on_card(piece: &Piece, theme: &Theme) -> AnyElement {
    let color = in_theme(piece.color, theme);
    let ground = Rgba { a: 0.12, ..color };
    lines(piece, px(0.0), vec![(THIN, color)], Some(ground))
}

/// `strokes` lie over each other, each with its width.
fn lines(
    piece: &Piece,
    bend: Pixels,
    strokes: Vec<(Pixels, Rgba)>,
    ground: Option<Rgba>,
) -> AnyElement {
    let form = piece.form.clone();
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let origin = bounds.origin;
        if let Some(ground) = ground
            && let Some(path) = outline(&form, PathBuilder::fill(), origin, bend)
        {
            window.paint_path(path, ground);
        }
        for (width, color) in &strokes {
            let style = PathStyle::Stroke(StrokeOptions {
                line_width: (*width).into(),
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..StrokeOptions::default()
            });
            let pen = PathBuilder::default().with_style(style);
            if let Some(path) = outline(&form, pen, origin, bend) {
                window.paint_path(path, *color);
            }
        }
    };
    let whole = canvas(|_, _, _| (), paint);
    whole
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .size(px(1.0))
        .into_any_element()
}

/// Of a corner of a frame.
const ROUND: Pixels = px(7.0);
const HEAD: f32 = 12.0;

/// `bend` is more than nothing for an arrow that swings a little, so that nobody takes it for a line of the app.
fn outline(
    form: &Form,
    mut pen: PathBuilder,
    origin: Point<Pixels>,
    bend: Pixels,
) -> Option<gpui::Path> {
    match form {
        Form::Frame(it) => {
            let round = ROUND.min(it.size.width / 2.0).min(it.size.height / 2.0);
            let it = *it + origin;
            let (left, right, top, bottom) = (it.left(), it.right(), it.top(), it.bottom());
            let both = point(round, round);
            let arc = |pen: &mut PathBuilder, x, y| {
                pen.arc_to(both, px(0.0), false, true, point(x, y));
            };
            pen.move_to(point(left + round, top));
            pen.line_to(point(right - round, top));
            arc(&mut pen, right, top + round);
            pen.line_to(point(right, bottom - round));
            arc(&mut pen, right - round, bottom);
            pen.line_to(point(left + round, bottom));
            arc(&mut pen, left, bottom - round);
            pen.line_to(point(left, top + round));
            arc(&mut pen, left + round, top);
            pen.close();
        }
        Form::Circle(it) => {
            let it = *it + origin;
            let half = point(it.size.width / 2.0, it.size.height / 2.0);
            let middle = it.center();
            pen.move_to(point(it.left(), middle.y));
            pen.arc_to(half, px(0.0), false, true, point(it.right(), middle.y));
            pen.arc_to(half, px(0.0), false, true, point(it.left(), middle.y));
            pen.close();
        }
        Form::Arrow { from, to } => arrow(&mut pen, *from + origin, *to + origin, bend),
        Form::Lines(lines) => {
            // The inside of a line by hand means nothing.
            if matches!(pen.style, PathStyle::Fill(_)) {
                return None;
            }
            for line in lines {
                let mut corners = line.iter().map(|it| *it + origin);
                pen.move_to(corners.next()?);
                corners.for_each(|corner| pen.line_to(corner));
            }
        }
        Form::Nothing => return None,
    }
    pen.build().ok()
}

fn arrow(pen: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>, bend: Pixels) {
    if matches!(pen.style, PathStyle::Fill(_)) {
        return;
    }
    let (x, y) = (f32::from(to.x - from.x), f32::from(to.y - from.y));
    let long = x.hypot(y).max(1.0);
    let swing = f32::from(bend) * 0.12;
    let half = point(
        from.x + px(x / 2.0 - y * swing),
        from.y + px(y / 2.0 + x * swing),
    );
    pen.move_to(from);
    pen.curve_to(to, half);
    // The way in which it arrives.
    let (x, y) = (f32::from(to.x - half.x), f32::from(to.y - half.y));
    let arrives = y.atan2(x);
    let head = HEAD.min(long / 2.0);
    let side = |turn: f32| {
        let angle = arrives + std::f32::consts::PI + turn;
        to + point(px(angle.cos() * head), px(angle.sin() * head))
    };
    pen.move_to(side(0.5));
    pen.line_to(to);
    pen.line_to(side(-0.5));
}

fn words(text: &str, kind: Kind) -> Div {
    let (letter, row) = kind.size();
    let words = div().text_size(letter).line_height(row);
    words.font_weight(weight(kind)).child(text.to_string())
}

/// As wide as its place, or it would go on in one row beyond that.
fn in_place(label: &Label) -> Div {
    let words = words(&label.text, Kind::Label);
    let words = words.w_full().debug_selector(|| label.text.clone());
    at(label.place).flex().items_center().child(words)
}

/// Words over an app, which can have any colour.
fn on_ground(label: &Label, color: Rgba, theme: &Theme) -> Div {
    in_place(label)
        .px(layout::BESIDE_WORDS - px(1.0))
        .text_center()
        .rounded(px(7.0))
        .border_1()
        .border_color(color)
        .bg(theme.surface)
        .text_color(theme.text)
}

fn card(card: &Card, theme: &Theme) -> Div {
    let pieces = card.pieces.iter().map(|piece| on_card(piece, theme));
    let labels = card.pieces.iter().filter_map(|piece| {
        let label = piece.label.as_ref()?;
        let mut words = in_place(label).text_color(theme.text);
        match piece.form {
            Form::Nothing => {}
            Form::Frame(_) | Form::Circle(_) => words = words.px(px(4.0)).text_center(),
            // The line would go through them.
            Form::Arrow { .. } | Form::Lines(_) => words = words.text_center().bg(theme.surface),
        }
        Some(words)
    });
    let top = card.drawing.map(|it| it.top() - card.place.top());
    let drawn = card
        .drawing
        .map_or(px(0.0), |it| it.size.height + layout::BETWEEN);
    let title = (!card.title.is_empty()).then(|| {
        div()
            .pb(layout::BETWEEN)
            .text_color(theme.text)
            .child(words(&card.title, Kind::Title))
    });
    let text = (!card.text.is_empty()).then(|| {
        let lines = card.text.lines().map(|line| {
            let (indent, rest) = without_dot(line);
            let dot = (indent > px(0.0)).then(|| {
                let dot = div().size(px(5.0)).rounded_full().bg(theme.pointer);
                div()
                    .w(indent)
                    .h(Kind::Text.size().1)
                    .flex_none()
                    .flex()
                    .items_center()
                    .child(dot)
            });
            let rest = words(rest, Kind::Text).flex_1().min_w_0();
            div()
                .flex()
                .min_h(Kind::Text.size().1)
                .children(dot)
                .child(rest)
        });
        let lines = div().flex().flex_col().pb(layout::BETWEEN).children(lines);
        lines.text_color(theme.text)
    });
    let hint = div()
        .text_size(px(12.0))
        .line_height(layout::HINT)
        .text_color(theme.muted)
        .child(HOW_IT_GOES);
    let ground = at(card.place)
        .overflow_hidden()
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.line)
        .bg(theme.surface)
        .px(layout::PADDING - px(1.0))
        .pt(layout::PADDING - px(1.0))
        .flex()
        .flex_col()
        .children(title)
        .children(top.map(|_| div().flex_none().h(drawn)))
        .children(text)
        .child(hint);
    div()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .child(ground)
        .children(pieces)
        .children(labels)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::home::tests::preferences;
    use crate::note::tests::{scroll, system, touch};
    use gpui::{TestAppContext, VisualTestContext};
    use openctrl_core::screen::Place;
    use openctrl_core::sketch::{Board, Mark, Shape, Sketch};
    use std::cell::Cell;
    use std::rc::Rc;

    const ONE: Front = Front {
        window: 1,
        place: Bounds {
            origin: Point {
                x: px(100.0),
                y: px(100.0),
            },
            size: Size {
                width: px(800.0),
                height: px(600.0),
            },
        },
    };
    thread_local!(static FRONT: Cell<Option<Front>> = const { Cell::new(Some(ONE)) });

    pub fn front() -> Option<Front> {
        FRONT.get()
    }

    /// Another one comes to the front.
    pub fn another_window() {
        FRONT.set(Some(Front { window: 2, ..ONE }));
    }

    pub fn drawn(marks: bool, board: bool) -> Drawn {
        let place = Place {
            x: 300.0,
            y: 200.0,
            width: 80.0,
            height: 30.0,
        };
        let mark = Mark {
            shape: Shape::Frame(place),
            color: Color::Pink,
            words: "Press this".into(),
        };
        let rules = Board {
            title: "Rules".into(),
            text: "- Buy low".into(),
            ..Board::default()
        };
        Drawn {
            sketch: Sketch {
                marks: vec![mark; usize::from(marks)],
                board: board.then_some(rules),
            },
            window: None,
            things: vec![],
        }
    }

    struct Desk {
        sketches: Entity<Sketches>,
        left: Rc<Cell<u32>>,
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Desk {
            FRONT.set(Some(ONE));
            let left = Rc::new(Cell::new(0));
            let counts = left.clone();
            let sketches = cx.update(|cx| {
                let preferences = preferences(Rc::default(), cx);
                let sketches = cx.new(|_| Sketches {
                    system: system(),
                    front,
                    ..Sketches::new(preferences)
                });
                let count = move |_, _: &Left, _: &mut App| counts.set(counts.get() + 1);
                cx.subscribe(&sketches, count).detach();
                sketches
            });
            Desk { sketches, left }
        }

        fn show(&self, marks: bool, board: bool, cx: &mut TestAppContext) {
            self.sketches
                .update(cx, |it, cx| it.show(drawn(marks, board), cx));
            cx.run_until_parked();
        }

        /// Marks, a board, and how often it said that nothing is left.
        fn after(&self, time: Duration, cx: &mut TestAppContext) -> (bool, bool, u32) {
            cx.executor().advance_clock(time);
            cx.run_until_parked();
            let (marks, board) = self.sketches.read_with(cx, |it, cx| it.shown(cx));
            (marks, board, self.left.get())
        }
    }

    const SOON: Duration = Duration::from_millis(300);

    #[gpui::test]
    fn a_sketch_stays_while_nothing_changes_and_leaves_after_minutes(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.show(true, true, cx);
        assert_eq!(desk.after(SOON, cx), (true, true, 0));
        let nearly = STAY - Duration::from_secs(1);
        assert_eq!(desk.after(nearly, cx), (true, true, 0));
        assert_eq!(desk.after(Duration::from_secs(2), cx), (false, false, 1));
        cx.update(|cx| assert_eq!(cx.windows().len(), 0));
    }

    /// They would point to something else.
    #[gpui::test]
    fn marks_leave_when_something_changes_under_them_and_a_board_stays(cx: &mut TestAppContext) {
        let moved = || {
            let mut place = ONE.place;
            place.origin.x += px(10.0);
            FRONT.set(Some(Front { place, ..ONE }));
        };
        let changes: [fn(); 4] = [another_window, moved, touch, scroll];
        for (number, change) in changes.into_iter().enumerate() {
            for board in [false, true] {
                let desk = Desk::new(cx);
                desk.show(true, board, cx);
                assert_eq!(desk.after(SOON, cx), (true, board, 0), "{number}");
                change();
                let left = u32::from(!board);
                assert_eq!(desk.after(SOON, cx), (false, board, left), "{number}");
                desk.sketches.update(cx, |it, cx| it.leave(cx));
            }
        }
    }

    /// On Windows nobody can tell which window it is while the bar has the keyboard.
    #[gpui::test]
    fn marks_stay_while_nobody_can_say_what_is_in_front(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        FRONT.set(None);
        desk.show(true, false, cx);
        assert_eq!(desk.after(SOON, cx), (true, false, 0));
        FRONT.set(Some(ONE));
        assert_eq!(desk.after(SOON, cx), (true, false, 0));
        FRONT.set(None);
        assert_eq!(desk.after(SOON, cx), (true, false, 0));
        another_window();
        assert_eq!(desk.after(SOON, cx), (false, false, 1));
    }

    #[gpui::test]
    fn the_next_sketch_takes_the_place_of_the_last_one(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.show(true, false, cx);
        desk.show(false, true, cx);
        assert_eq!(desk.after(SOON, cx), (false, true, 0));
        cx.update(|cx| assert_eq!(cx.windows().len(), 1));
        desk.sketches.update(cx, |it, cx| it.leave(cx));
        cx.run_until_parked();
        assert_eq!(desk.after(SOON, cx), (false, false, 0), "they know it");
        cx.update(|cx| assert_eq!(cx.windows().len(), 0));
    }

    /// The layout says how much room there is for them.
    #[gpui::test]
    fn words_go_on_in_the_next_row_where_the_layout_says_so(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let long = "Write the name here, as it is on the card, and leave out the title";
        let mut drawn = drawn(true, true);
        drawn.sketch.marks[0].words = long.into();
        let mut in_box = drawn.sketch.marks[0].clone();
        in_box.words = "Steps that go to your screen".into();
        in_box.shape = Shape::Frame(Place {
            x: 20.0,
            y: 20.0,
            width: 120.0,
            height: 44.0,
        });
        drawn.sketch.board.as_mut().unwrap().marks = vec![in_box];
        desk.sketches.update(cx, |it, cx| it.show(drawn, cx));
        cx.run_until_parked();
        let sheet = desk.sketches.read_with(cx, |it, _| it.sheet.unwrap());
        let layout = sheet.read_with(cx, |it, _| it.layout.clone()).unwrap();
        let card = layout.card.unwrap();
        let mut wide = |text| {
            sheet.update(cx, |_, window, _| {
                measured(text, Kind::Label, px(240.0), window)
            })
        };
        assert_eq!(
            wide(long).unwrap().width,
            px(240.0),
            "or it is shown in fewer rows"
        );
        assert!(wide("Short").unwrap().width < px(60.0));
        let labels = [&layout.marks[0], &card.pieces[0]].map(|it| it.label.clone().unwrap());
        let mut window = VisualTestContext::from_window(sheet.into(), cx);
        window.simulate_resize(size(px(1500.0), px(900.0)));
        for label in labels {
            let words: &'static str = Box::leak(label.text.clone().into_boxed_str());
            let shown = window.debug_bounds(words).unwrap();
            assert!(shown.size.height > px(30.0), "two rows: {shown:?}");
            assert!(shown.size.width <= label.place.size.width);
            assert!(
                shown.size.height <= label.place.size.height,
                "{shown:?} {label:?}"
            );
        }
    }

    /// Such as on another display that was taken away.
    #[gpui::test]
    fn without_a_display_there_is_no_window(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.sketches
            .update(cx, |it, _| it.system.displays = Vec::new);
        desk.show(true, true, cx);
        assert_eq!(desk.after(SOON, cx), (false, false, 1));
        cx.update(|cx| assert_eq!(cx.windows().len(), 0));
    }
}
