//! Whole stories by mouse, with the real editor and the real painter: a mark is drawn, gets another look, is moved, pulled and
//! turned, and everything of it can be taken back and comes again.

use super::*;
use crate::photo::work::is_the_same;
use openctrl_core::editor::{Area, Color, Effect, EffectSetting, Setting, Which};
use openctrl_picture::{Grip, Kind, Painter, Pixmap};

type Spot = (f32, f32);

/// The finished picture, as it would be saved.
fn finished(desk: &Desk, cx: &mut TestAppContext) -> Pixmap {
    Painter::new(letters()).draw(&desk.sheet(cx), 1.0)
}

/// How many pixels in this part are not those of the empty page any more.
fn changed(picture: &Pixmap, part: &Area) -> usize {
    let ground = sheet(1, 1).ground.pixel(0, 0).unwrap();
    let side = |from: f32, size: f32, most: u32| {
        let end = (from + size).ceil().clamp(0.0, most as f32) as u32;
        from.floor().max(0.0) as u32..end
    };
    let rows = side(part.y, part.height, picture.height());
    rows.flat_map(|y| side(part.x, part.width, picture.width()).map(move |x| (x, y)))
        .filter(|(x, y)| picture.pixel(*x, *y) != Some(ground))
        .count()
}

fn frame(desk: &Desk, cx: &mut TestAppContext) -> openctrl_picture::Frame {
    let frames = desk.read(cx, |editor| editor.work.frames());
    assert_eq!(frames.len(), 1, "exactly one is chosen");
    frames[0].clone()
}

fn grip(desk: &Desk, which: Grip, cx: &mut TestAppContext) -> Option<Spot> {
    let grips = frame(desk, cx).grips;
    let found = grips.iter().find(|(grip, _)| *grip == which);
    found.map(|(_, at)| (at.x, at.y))
}

fn take_back(desk: &Desk, cx: &mut TestAppContext) {
    desk.keys(
        if crate::editors::MAC {
            "cmd-z"
        } else {
            "ctrl-z"
        },
        cx,
    );
}

/// The sheet after every step, from the empty one on.
struct Steps(Vec<Sheet>);

impl Steps {
    fn of(desk: &Desk, cx: &mut TestAppContext) -> Steps {
        Steps(vec![desk.sheet(cx)])
    }

    #[track_caller]
    fn next(&mut self, desk: &Desk, what: &str, cx: &mut TestAppContext) {
        let now = desk.sheet(cx);
        let last = self.0.last().unwrap();
        assert!(!is_the_same(last, &now), "{what} changed nothing");
        self.0.push(now);
    }

    /// One press for each of them, all the way back and all the way forward.
    #[track_caller]
    fn all_come_back(&self, desk: &Desk, what: &str, cx: &mut TestAppContext) {
        for (step, sheet) in self.0.iter().enumerate().rev().skip(1) {
            take_back(desk, cx);
            assert!(
                is_the_same(sheet, &desk.sheet(cx)),
                "{what}: back to {step}"
            );
        }
        assert!(!desk.read(cx, |editor| editor.work.can_undo()), "{what}");
        for (step, sheet) in self.0.iter().enumerate().skip(1) {
            desk.click("Redo", cx);
            assert!(is_the_same(sheet, &desk.sheet(cx)), "{what}: again {step}");
        }
    }
}

/// How a tool is used, and what is pressed in its settings after that.
struct Story {
    tool: Tool,
    /// One place is a click, and two or more are a way of the mouse.
    draws: &'static [Spot],
    words: &'static str,
    /// On the mark, but on none of its grips.
    grab: Spot,
    press: &'static str,
}

const fn story(tool: Tool, draws: &'static [Spot], grab: Spot, press: &'static str) -> Story {
    Story {
        tool,
        draws,
        words: "",
        grab,
        press,
    }
}

const STORIES: [Story; 12] = [
    story(
        Tool::Arrow,
        &[(100.0, 100.0), (300.0, 200.0)],
        (150.0, 125.0),
        "Color: Blue",
    ),
    story(
        Tool::Line,
        &[(100.0, 100.0), (300.0, 200.0)],
        (150.0, 125.0),
        "Line: Dashes",
    ),
    story(
        Tool::Pen,
        &[
            (100.0, 100.0),
            (160.0, 150.0),
            (220.0, 90.0),
            (300.0, 200.0),
        ],
        (160.0, 145.0),
        "Color: Green",
    ),
    story(
        Tool::Marker,
        &[(100.0, 100.0), (200.0, 100.0), (300.0, 100.0)],
        (150.0, 100.0),
        "Green",
    ),
    story(
        Tool::Shape,
        &[(100.0, 100.0), (300.0, 200.0)],
        (140.0, 100.0),
        "Full blue box",
    ),
    story(Tool::Symbol, &[(200.0, 150.0)], (200.0, 150.0), "Star"),
    Story {
        words: "Our cabin",
        ..story(Tool::Text, &[(200.0, 150.0)], (220.0, 150.0), "Color: Blue")
    },
    Story {
        words: "Free until Friday",
        ..story(Tool::Bubble, &[(300.0, 200.0)], (0.0, 0.0), "Inside: Green")
    },
    story(
        Tool::Steps,
        &[(200.0, 150.0)],
        (200.0, 150.0),
        "Inside: Blue",
    ),
    story(
        Tool::Magnify,
        &[(100.0, 100.0), (160.0, 140.0)],
        (0.0, 0.0),
        "Form: Box",
    ),
    story(
        Tool::Hide,
        &[(100.0, 100.0), (300.0, 200.0)],
        (160.0, 150.0),
        "Squares",
    ),
    story(
        Tool::Simplify,
        &[(20.0, 300.0), (200.0, 360.0)],
        (60.0, 329.0),
        "Color: Blue",
    ),
];

fn draw(desk: &Desk, story: &Story, cx: &mut TestAppContext) {
    desk.take(story.tool, cx);
    let (first, last) = (story.draws[0], story.draws[story.draws.len() - 1]);
    desk.down(first, cx);
    for place in &story.draws[1..] {
        desk.pull(*place, cx);
    }
    desk.up(last, cx);
    if !story.words.is_empty() {
        desk.write(story.words, cx);
        desk.keys("escape", cx);
    }
}

fn size(area: &Area) -> f32 {
    area.width + area.height
}

#[gpui::test]
fn every_mark_is_drawn_changed_moved_pulled_and_turned(cx: &mut TestAppContext) {
    for story in &STORIES {
        let tool = story.tool;
        let desk = Desk::new(cx);
        let mut steps = Steps::of(&desk, cx);
        draw(&desk, story, cx);
        steps.next(&desk, "drawing", cx);
        let [mark] = &desk.sheet(cx).marks[..] else {
            panic!("{tool:?}: one mark");
        };
        assert_eq!(
            (mark.kind.tool(), &mark.style.words[..]),
            (tool, story.words)
        );
        let area = frame(&desk, cx).area;
        let seen = changed(&finished(&desk, cx), &area);
        // A magnifier shows the same gray, so only its edge can be seen.
        assert!(seen > 100, "{tool:?}: {seen} pixels in {area:?}");

        desk.click(story.press, cx);
        steps.next(&desk, story.press, cx);

        let before = frame(&desk, cx).area;
        let grab = match story.grab {
            (0.0, 0.0) => (
                before.x + before.width * 0.3,
                before.y + before.height * 0.3,
            ),
            grab => grab,
        };
        desk.drag(grab, (grab.0 + 40.0, grab.1 + 30.0), cx);
        steps.next(&desk, "moving", cx);
        let after = frame(&desk, cx).area;
        let moved = (after.x - before.x, after.y - before.y);
        let near = (moved.0 - 40.0).abs() < 1.5 && (moved.1 - 30.0).abs() < 1.5;
        assert!(near, "{tool:?}: {moved:?}");

        let corner = grip(&desk, Grip::BottomRight, cx).or(grip(&desk, Grip::End, cx));
        if let Some(from) = corner {
            let before = frame(&desk, cx).area;
            desk.drag(from, (from.0 + 50.0, from.1 + 50.0), cx);
            steps.next(&desk, "pulling", cx);
            let after = frame(&desk, cx).area;
            assert!(size(&after) > size(&before) + 20.0, "{tool:?}: {after:?}");
        }
        if let Some(from) = grip(&desk, Grip::Rotate, cx) {
            desk.drag(from, (from.0 + 40.0, from.1 + 10.0), cx);
            steps.next(&desk, "turning", cx);
            assert!(frame(&desk, cx).turned.abs() > 5.0, "{tool:?}");
        }
        steps.all_come_back(&desk, tool.name(), cx);
    }
}

#[gpui::test]
fn a_line_is_curved_by_its_switch_and_by_its_middle(cx: &mut TestAppContext) {
    for tool in [Tool::Arrow, Tool::Line] {
        let desk = Desk::new(cx);
        let mut steps = Steps::of(&desk, cx);
        desk.take(tool, cx);
        desk.drag((100.0, 300.0), (400.0, 300.0), cx);
        steps.next(&desk, "drawing", cx);
        let curve = |cx: &mut TestAppContext| {
            let mark = desk.sheet(cx).marks[0].clone();
            let (Kind::Arrow { bend, .. } | Kind::Line { bend, .. }) = mark.kind else {
                panic!("no line");
            };
            assert_eq!(
                mark.style.curved,
                bend.is_some(),
                "the switch says the truth"
            );
            bend
        };
        assert_eq!(curve(cx), None);
        desk.click("Curved", cx);
        steps.next(&desk, "the switch", cx);
        let middle = curve(cx).unwrap();
        assert!((middle.y - 300.0).abs() > 10.0, "{middle:?}");
        // The grip lies on the line that is drawn.
        let seen = Area {
            x: middle.x - 2.0,
            y: middle.y - 2.0,
            width: 4.0,
            height: 4.0,
        };
        assert!(changed(&finished(&desk, cx), &seen) > 8);
        desk.click("Curved", cx);
        steps.next(&desk, "the switch again", cx);
        assert_eq!(curve(cx), None);

        let middle = grip(&desk, Grip::Bend, cx).unwrap();
        desk.drag(middle, (250.0, 200.0), cx);
        steps.next(&desk, "pulling the middle", cx);
        let bend = curve(cx).unwrap();
        assert!((bend.x - 250.0).hypot(bend.y - 200.0) < 1.0, "{bend:?}");
        let middle = grip(&desk, Grip::Bend, cx).unwrap();
        desk.drag(middle, (250.0, 301.0), cx);
        steps.next(&desk, "pulling it straight", cx);
        assert_eq!(curve(cx), None);
        steps.all_come_back(&desk, tool.name(), cx);
    }
}

#[gpui::test]
fn the_pixels_of_the_picture_are_filled_erased_and_taken_out(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let pixel = |x, y, cx: &mut TestAppContext| {
        let picture = finished(&desk, cx);
        picture.pixel(x, y).unwrap().demultiply()
    };
    let mut steps = Steps::of(&desk, cx);
    desk.take(Tool::Eraser, cx);
    desk.drag((100.0, 100.0), (300.0, 100.0), cx);
    steps.next(&desk, "erasing", cx);
    assert_eq!(pixel(200, 100, cx).alpha(), 0);
    assert_eq!(pixel(200, 140, cx).alpha(), 255);

    desk.take(Tool::Fill, cx);
    desk.click("Green", cx);
    desk.click_at((400.0, 300.0), cx);
    steps.next(&desk, "filling", cx);
    let filled = pixel(400, 300, cx);
    let Color(red, green, blue) = Color::GREEN;
    assert_eq!(
        (filled.red(), filled.green(), filled.blue()),
        (red, green, blue)
    );
    assert_eq!(
        pixel(200, 100, cx).alpha(),
        0,
        "nothing flows into the hole"
    );

    desk.take(Tool::Area, cx);
    desk.drag((500.0, 200.0), (560.0, 260.0), cx);
    desk.keys("delete", cx);
    steps.next(&desk, "taking a part out", cx);
    assert_eq!(pixel(530, 230, cx).alpha(), 0);

    desk.take(Tool::SameColor, cx);
    desk.click_at((400.0, 300.0), cx);
    let part = desk.read(cx, |editor| editor.work.chosen_part());
    assert!(!part.is_empty());
    desk.keys("delete", cx);
    steps.next(&desk, "taking a color out", cx);
    assert_eq!(pixel(400, 300, cx).alpha(), 0);
    steps.all_come_back(&desk, "pixels", cx);
}

/// Places go there and back through everything that moves the picture, so a mark lies where the mouse was.
#[gpui::test]
fn marks_are_drawn_and_grabbed_on_a_picture_that_is_dressed(cx: &mut TestAppContext) {
    for effect in [
        Effect::Slant,
        Effect::PageCurl,
        Effect::Border,
        Effect::Background,
        Effect::Caption,
        Effect::Shadow,
    ] {
        let desk = Desk::new(cx);
        desk.hear(vec![Order::Effect(effect, Vec::new())], cx);
        desk.take(Tool::Line, cx);
        desk.drag((100.0, 120.0), (400.0, 220.0), cx);
        let Kind::Line { from, to, .. } = desk.sheet(cx).marks[0].kind else {
            panic!("no line");
        };
        let far = |at: Point, x: f32, y: f32| (at.x - x).hypot(at.y - y);
        // The window counts the mouse in whole points, and a slant makes some of them longer.
        assert!(
            far(from, 100.0, 120.0) < 2.0 && far(to, 400.0, 220.0) < 2.0,
            "{effect:?}"
        );
        let drawn = finished(&desk, cx);
        let sheet = desk.sheet(cx);
        let middle = Painter::new(letters())
            .layout(&sheet)
            .from_sheet(Point { x: 250.0, y: 170.0 });
        let pixel = drawn.pixel(middle.x as u32, middle.y as u32).unwrap();
        let Color(_, green, _) = Color::GREEN;
        assert_eq!(pixel.green(), green, "{effect:?}: the line is there");

        desk.drag((400.0, 220.0), (500.0, 180.0), cx);
        let Kind::Line { from, to, .. } = desk.sheet(cx).marks[0].kind else {
            panic!("no line");
        };
        assert!(far(from, 100.0, 120.0) < 2.0, "{effect:?}");
        assert!(far(to, 500.0, 180.0) < 2.0, "{effect:?}: {to:?}");
    }
}

/// A picture that leans very far is still worked on where somebody sees it.
#[gpui::test]
fn a_shape_is_turned_on_a_picture_that_leans_far(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let much = EffectSetting::Much(openctrl_core::editor::Amount::To(60.0));
    desk.hear(vec![Order::Effect(Effect::Slant, vec![much])], cx);
    desk.take(Tool::Shape, cx);
    desk.drag((300.0, 200.0), (420.0, 280.0), cx);
    let corner = grip(&desk, Grip::BottomRight, cx).unwrap();
    desk.drag(corner, (460.0, 320.0), cx);
    let area = frame(&desk, cx).area;
    assert!((area.right() - 460.0).abs() < 4.0 && (area.bottom() - 320.0).abs() < 4.0);
    let turn = grip(&desk, Grip::Rotate, cx).unwrap();
    desk.drag(turn, (turn.0 + 60.0, turn.1 + 10.0), cx);
    assert!(frame(&desk, cx).turned > 10.0);
}

#[gpui::test]
fn what_is_drawn_by_mouse_can_be_changed_by_voice_and_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Shape, cx);
    desk.drag((100.0, 100.0), (300.0, 200.0), cx);
    let blue = Order::Set {
        which: Which::Chosen,
        settings: vec![Setting::Color(Color::BLUE)],
    };
    desk.hear(vec![blue, Order::Rotate(Which::Chosen, 90.0)], cx);
    let style = |cx: &mut TestAppContext| desk.sheet(cx).marks[0].style.clone();
    assert_eq!(style(cx).edge, Some(Color::BLUE));
    assert_eq!(frame(&desk, cx).turned, 90.0);
    desk.click("Edge: Red", cx);
    assert_eq!(style(cx).edge, Some(Color::RED));
    take_back(&desk, cx);
    take_back(&desk, cx);
    assert_eq!(style(cx).edge, Some(Color::RED));
    assert_eq!(frame(&desk, cx).turned, 0.0);
}
