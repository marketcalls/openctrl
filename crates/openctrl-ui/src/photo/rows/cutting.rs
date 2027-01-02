//! Move, area, same color, crop and cut out.

use super::covering::how_alike;
use super::{AreaWay, Choice, Now, Press, Row, Slide, one_of, set, switch};
use crate::photo::ready::{STRIPS, strip_art};
use openctrl_core::editor::{Across, Behind, Crop, Form, Order, Ratio, Setting, Tool};

pub fn cutting(tool: Tool, now: &Now) -> Vec<Row> {
    match tool {
        Tool::Move => moving(now),
        Tool::Area => area(now),
        Tool::SameColor => same_color(now),
        Tool::Crop => crop(now),
        _ => cut_out(now),
    }
}

fn moving(now: &Now) -> Vec<Row> {
    let (finds, snap) = (now.ways.finds, now.ways.snap);
    vec![
        Row::Switches(vec![switch(
            "Find things in the picture by itself",
            finds,
            Press::Finds(!finds),
        )]),
        Row::Switches(vec![switch(
            "Snap to edges and centers",
            snap,
            Press::Order(Order::Snap(!snap)),
        )]),
    ]
}

fn area(now: &Now) -> Vec<Row> {
    let ways = [
        ("Box", AreaWay::Box),
        ("Circle", AreaWay::Circle),
        ("Corners", AreaWay::Corners),
        ("Freehand", AreaWay::Freehand),
    ];
    let snap = now.ways.snap;
    vec![
        one_of("", &ways, now.ways.area, Press::Way),
        left_behind(now),
        Row::Switches(vec![switch(
            "Snap to what is there",
            snap,
            Press::Order(Order::Snap(!snap)),
        )]),
    ]
}

impl AreaWay {
    /// What the editor draws by itself. The other two are lines that the window follows.
    pub fn form(self) -> Option<Form> {
        match self {
            AreaWay::Box => Some(Form::Box),
            AreaWay::Circle => Some(Form::Circle),
            AreaWay::Corners | AreaWay::Freehand => None,
        }
    }
}

fn left_behind(now: &Now) -> Row {
    let ways = [("Empty", Behind::Empty), ("Filled in", Behind::FilledIn)];
    one_of("Left behind", &ways, now.style.behind, |behind| {
        set(Setting::Behind(behind))
    })
}

fn same_color(now: &Now) -> Vec<Row> {
    let everywhere = now.style.everywhere;
    vec![
        how_alike(now),
        left_behind(now),
        Row::Switches(vec![switch(
            "In the whole picture",
            everywhere,
            set(Setting::Everywhere(!everywhere)),
        )]),
    ]
}

fn crop(now: &Now) -> Vec<Row> {
    let ratios = [
        ("Free", None),
        ("1:1", Some(Ratio(1, 1))),
        ("4:3", Some(Ratio(4, 3))),
        ("16:9", Some(Ratio(16, 9))),
    ];
    let (width, height) = (now.sheet.ground.width(), now.sheet.ground.height());
    let to = |width: u32, height: u32| Press::Order(Order::Crop(Crop::Size(width, height)));
    let side = |label, pixels: u32, gives: Box<dyn Fn(f32) -> Press>| {
        let ends = (1.0, pixels.max(1) as f32);
        // What is cut off does not come back by moving the knob, so it waits for the end.
        Row::Slide(Slide::new(label, pixels as f32, ends, gives).at_the_end())
    };
    vec![
        one_of("Shape", &ratios, now.ways.ratio, Press::Ratio),
        side(
            "Width",
            width,
            Box::new(move |width| to(width.max(1.0) as u32, height)),
        ),
        side(
            "Height",
            height,
            Box::new(move |height| to(width, height.max(1.0) as u32)),
        ),
    ]
}

fn cut_out(now: &Now) -> Vec<Row> {
    let ways = now.ways;
    let strips = STRIPS
        .iter()
        .enumerate()
        .map(|(number, (name, across, edge))| Choice {
            name: (*name).into(),
            art: strip_art(number, &now.paper),
            press: Press::Strip(number),
            chosen: *across == ways.across && *edge == ways.edge,
            darker: false,
        });
    let directions = [
        ("Across", Across::LeftToRight),
        ("Down", Across::TopToBottom),
    ];
    vec![
        Row::Ready(strips.collect()),
        one_of("Direction", &directions, ways.across, Press::Across),
        Row::Slide(Slide::new("Gap", ways.gap, (0.0, 30.0), Press::Gap)),
    ]
}
